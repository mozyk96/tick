use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tick::tkc::{self, Value};
use tick::{
    Backend, BuildOptions, DEFAULT_TARGET, PASSES, Technologies, check_source_at_for_target,
    compile_source_at, compile_source_at_with_options, executable_name, validate_execution,
    validate_target,
};

const MANIFEST: &str = "project.tkc";
const DEFAULT_ENTRY: &str = "src/main.tk";
const MAX_TEXT_BYTES: u64 = 1024 * 1024;
const BUILD_PREFIX: &str = "tick-build-";
const BUILD_MARKER: &str = ".tick-build";
const PROGRAM: &str = "program";
const WIN_PROGRAM: &str = "program.exe";
const HELLO: &str = "fn main() {\n    print(\"Hello, Tick!\")\n}\n";
const HELP: &str = "Tick native compiler

Usage: tick <command> [options]

  --version, version                  Show the Tick version
  init                                Scaffold a project here
  new <name>                          Scaffold a new project directory
  build [path]                        Build a project or .tk file
  run [path] [-- <args>...]            Build and run a project or .tk file
  check [path]                        Check a project or .tk file
  test [project] [--filter name]      Build and run independent tests/*.tk
  fmt [file.tk|file.tkc] [--check]    Format source or TKC, or check formatting
  clean [path]                        Remove Tick-generated build artifacts
  doctor                              Verify that native compilation works

Build, run, and test accept --target <triple>,
--cpu <generic|native|x86-64-v1|x86-64-v2|x86-64-v3|x86-64-v4|znver3|i686|armv8-a>,
--backend <native|cranelift> and --profile <debug|release> (or --release).
Independent optimizations: --sccp --const-fold --math-opt --dce --prune-functions
--tail-call --memory-opt --fast-div --simd. Use --explain-opt for a pass report.
Build also accepts -o, --output <file> (must not already exist).
Omit the path to find project.tkc in the current directory or its ancestors.";

type CliResult<T> = Result<T, String>;
type Object = BTreeMap<String, Value>;

pub fn run(arguments: impl IntoIterator<Item = OsString>) -> CliResult<i32> {
    let mut arguments = arguments.into_iter();
    let command = arguments.next();
    let arguments: Vec<_> = arguments.collect();
    match command.as_deref().and_then(|command| command.to_str()) {
        None if command.is_none() => {
            println!("{HELP}");
            Ok(0)
        }
        Some("-h" | "--help" | "help") => {
            if !arguments.is_empty() {
                return Err("usage: tick --help".into());
            }
            println!("{HELP}");
            Ok(0)
        }
        Some("-V" | "--version" | "version") => {
            require_count(&arguments, 0, "tick --version")?;
            println!("tick {}", env!("CARGO_PKG_VERSION"));
            Ok(0)
        }
        Some(
            command @ ("init" | "new" | "build" | "run" | "check" | "test" | "fmt" | "clean"
            | "doctor"),
        ) => {
            if arguments.as_slice() == ["--help"] || arguments.as_slice() == ["-h"] {
                println!("{HELP}");
                return Ok(0);
            }
            match command {
                "init" => scaffold(&arguments, false),
                "new" => scaffold(&arguments, true),
                "fmt" => format_config(&arguments),
                "doctor" => {
                    require_count(&arguments, 0, "tick doctor")?;
                    doctor()
                }
                _ => work(command, &arguments),
            }
        }
        _ => Err(format!(
            "error: unknown command {:?}; see tick --help",
            command.unwrap_or_default()
        )),
    }
}

fn require_count(arguments: &[OsString], count: usize, usage: &str) -> CliResult<()> {
    if arguments.len() == count {
        Ok(())
    } else {
        Err(format!("usage: {usage}"))
    }
}

#[derive(Default)]
struct Options {
    input: Option<PathBuf>,
    output: Option<PathBuf>,
    target: Option<String>,
    cpu: Option<String>,
    backend: Option<Backend>,
    profile: Option<Profile>,
    optimization: Option<bool>,
    technologies: Technologies,
    explain: bool,
    program_args: Vec<OsString>,
    test_filter: Option<String>,
}

#[derive(Clone, Copy, Default)]
enum Profile {
    #[default]
    Debug,
    Release,
}

impl Options {
    fn parse(command: &str, arguments: &[OsString]) -> CliResult<Self> {
        let mut options = Self::default();
        let mut arguments = arguments.iter();
        let build_options = matches!(command, "build" | "run" | "test");
        while let Some(argument) = arguments.next() {
            if argument == "--" && command == "run" {
                options.program_args.extend(arguments.cloned());
                break;
            }
            let text = argument.to_string_lossy();
            if !text.starts_with('-') {
                set_once(&mut options.input, PathBuf::from(argument), "input path")?;
                continue;
            }
            let text = argument
                .to_str()
                .ok_or("error: option names and inline option values must be UTF-8")?;
            let (flag, inline) = text
                .split_once('=')
                .map_or((text, None), |(flag, value)| (flag, Some(value)));
            let mut value = || {
                inline
                    .map(OsString::from)
                    .or_else(|| arguments.next().cloned())
                    .filter(|value| !value.is_empty() && !value.to_string_lossy().starts_with('-'))
                    .ok_or_else(|| format!("error: {flag} requires a value"))
            };
            let string_value = |value: OsString| {
                value
                    .into_string()
                    .map_err(|_| format!("error: {flag} requires UTF-8 text"))
            };
            match flag {
                "--filter" if command == "test" => {
                    set_once(&mut options.test_filter, string_value(value()?)?, flag)?;
                }
                "--explain-opt" if build_options && inline.is_none() => {
                    options.explain = true;
                }
                "--release" if build_options && inline.is_none() => {
                    set_once(&mut options.profile, Profile::Release, "build profile")?;
                }
                "--profile" if build_options => {
                    let profile = match string_value(value()?)?.as_str() {
                        "debug" => Profile::Debug,
                        "release" => Profile::Release,
                        _ => return Err("error: supported profiles are debug and release".into()),
                    };
                    set_once(&mut options.profile, profile, "build profile")?;
                }
                "--opt" if build_options => {
                    let optimize = optimization(&string_value(value()?)?)?;
                    set_once(&mut options.optimization, optimize, flag)?;
                }
                "--target" if build_options => {
                    set_once(&mut options.target, string_value(value()?)?, flag)?;
                }
                "--cpu" if build_options => {
                    set_once(&mut options.cpu, string_value(value()?)?, flag)?;
                }
                "--backend" if build_options => {
                    let backend = match string_value(value()?)?.as_str() {
                        "native" => Backend::Native,
                        "cranelift" => Backend::Cranelift,
                        _ => {
                            return Err("error: supported backends are native and cranelift".into());
                        }
                    };
                    set_once(&mut options.backend, backend, flag)?;
                }
                "-o" | "--output" if command == "build" => {
                    set_once(&mut options.output, PathBuf::from(value()?), "--output")?;
                }
                _ => {
                    if build_options
                        && inline.is_none()
                        && let Some(pass) = PASSES
                            .iter()
                            .find(|p| flag.strip_prefix("--") == Some(p.name))
                    {
                        options.technologies.insert(pass.technology);
                        continue;
                    }
                    return Err(format!(
                        "error: unsupported option {text:?} for tick {command}"
                    ));
                }
            }
        }
        Ok(options)
    }
}

fn set_once<T>(slot: &mut Option<T>, value: T, label: &str) -> CliResult<()> {
    if slot.is_some() {
        return Err(format!("error: specify {label} only once"));
    }
    *slot = Some(value);
    Ok(())
}

fn optimization(level: &str) -> CliResult<bool> {
    match level {
        "0" => Ok(false),
        "3" => Ok(true),
        _ => Err(format!(
            "error: unsupported optimization level {level:?}; use 0 or 3"
        )),
    }
}

struct Input {
    root: PathBuf,
    entry: PathBuf,
    manifest: Option<PathBuf>,
}

impl Input {
    fn find(path: Option<&Path>) -> CliResult<Self> {
        if let Some(path) = path {
            let actual = io_at(path, path.canonicalize())?;
            if actual.is_dir() {
                return Self::project(actual);
            }
            if actual.is_file() && path.extension().is_some_and(|ext| ext == "tk") {
                let root = parent(&actual)?.to_owned();
                return Ok(Self {
                    root,
                    entry: actual,
                    manifest: None,
                });
            }
            return Err(format!(
                "error: expected a project directory or .tk file: {}",
                path.display()
            ));
        }
        let current =
            env::current_dir().map_err(|error| format!("error: current directory: {error}"))?;
        for root in current.ancestors() {
            match fs::symlink_metadata(root.join(MANIFEST)) {
                Ok(_) => return Self::project(io_at(root, root.canonicalize())?),
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(error) => return io_at(&root.join(MANIFEST), Err(error)),
            }
        }
        Err(format!(
            "error: no {MANIFEST} found; pass a .tk file or run tick init"
        ))
    }

    fn project(root: PathBuf) -> CliResult<Self> {
        let manifest = root.join(MANIFEST);
        ensure_regular_file(&manifest)?;
        Ok(Self {
            entry: root.join(DEFAULT_ENTRY),
            root,
            manifest: Some(manifest),
        })
    }
}

struct Settings {
    target: String,
    cpu: String,
    debug: bool,
    release: bool,
    technologies: Technologies,
    explain: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            target: DEFAULT_TARGET.into(),
            cpu: "generic".into(),
            debug: false,
            release: true,
            technologies: Technologies::default(),
            explain: false,
        }
    }
}

impl Settings {
    fn load(input: &mut Input) -> CliResult<Self> {
        let Some(manifest) = &input.manifest else {
            return Ok(Self::default());
        };
        let value = read_config(manifest)?;
        Self::from_manifest(input, &value)
            .map_err(|error| format!("{}: {error}", input.root.join(MANIFEST).display()))
    }

    fn from_manifest(input: &mut Input, value: &Value) -> CliResult<Self> {
        let sections = object(value, "manifest")?;
        allow_keys(
            sections,
            "manifest",
            &[
                "project",
                "build",
                "profiles",
                "dependencies",
                "optimizations",
            ],
        )?;
        let project = sections.get("project").ok_or("missing project section")?;
        let project = object(project, "project")?;
        allow_keys(project, "project", &["name", "version", "entry"])?;
        let name = string(project, "name")?.ok_or("missing project.name")?;
        if name.is_empty() {
            return Err("project.name must not be empty".into());
        }
        string(project, "version")?;
        if let Some(entry) = string(project, "entry")? {
            let entry = Path::new(entry);
            if !entry
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
                || entry.extension().is_none_or(|ext| ext != "tk")
            {
                return Err("project.entry must be a relative .tk path without '..'".into());
            }
            input.entry = input.root.join(entry);
        }

        let mut settings = Self::default();
        if let Some(value) = sections.get("optimizations") {
            for (name, value) in object(value, "optimizations")? {
                let Value::Bool(enabled) = value else {
                    return Err(format!("optimizations.{name} must be a boolean"));
                };
                if name == "explain-opt" {
                    settings.explain = *enabled;
                } else if let Some(pass) = PASSES.iter().find(|pass| pass.name == name) {
                    if *enabled {
                        settings.technologies.insert(pass.technology);
                    }
                } else {
                    return Err(format!("unsupported setting optimizations.{name}"));
                }
            }
        }
        if let Some(value) = sections.get("build") {
            let build = object(value, "build")?;
            allow_keys(build, "build", &["target", "cpu"])?;
            if let Some(target) = string(build, "target")? {
                settings.target = target.into();
            }
            if let Some(cpu) = string(build, "cpu")? {
                settings.cpu = cpu.into();
            }
        }
        if let Some(value) = sections.get("profiles") {
            let profiles = object(value, "profiles")?;
            allow_keys(profiles, "profiles", &["debug", "release"])?;
            if let Some(value) = profiles.get("debug") {
                settings.debug = profile_level(value, "profiles.debug", settings.debug)?;
            }
            if let Some(value) = profiles.get("release") {
                settings.release = profile_level(value, "profiles.release", settings.release)?;
            }
        }
        if let Some(value) = sections.get("dependencies")
            && !object(value, "dependencies")?.is_empty()
        {
            return Err(
                "dependency resolution is unsupported in this beta; dependencies must be empty"
                    .into(),
            );
        }
        Ok(settings)
    }
}

fn object<'a>(value: &'a Value, field: &str) -> CliResult<&'a Object> {
    match value {
        Value::Object(object) => Ok(object),
        _ => Err(format!("{field} must be an object")),
    }
}

fn allow_keys(object: &Object, section: &str, keys: &[&str]) -> CliResult<()> {
    if let Some(key) = object.keys().find(|key| !keys.contains(&key.as_str())) {
        return Err(format!("unsupported setting {section}.{key}"));
    }
    Ok(())
}

fn string<'a>(object: &'a Object, key: &str) -> CliResult<Option<&'a str>> {
    match object.get(key) {
        Some(Value::String(value)) => Ok(Some(value)),
        None => Ok(None),
        _ => Err(format!("{key} must be a string")),
    }
}

fn profile_level(value: &Value, name: &str, default: bool) -> CliResult<bool> {
    let profile = object(value, name)?;
    allow_keys(profile, name, &["optimization"])?;
    match profile.get("optimization") {
        Some(Value::Number(level)) => optimization(level),
        None => Ok(default),
        _ => Err(format!("{name}.optimization must be the number 0 or 3")),
    }
}

fn work(command: &str, arguments: &[OsString]) -> CliResult<i32> {
    let options = Options::parse(command, arguments)?;
    let mut input = Input::find(options.input.as_deref())?;
    if command == "clean" {
        return clean(&input.root);
    }
    let settings = Settings::load(&mut input)?;
    let target = options.target.as_deref().unwrap_or(&settings.target);
    let cpu = options.cpu.as_deref().unwrap_or(&settings.cpu);
    let backend = options.backend.unwrap_or_default();
    validate_target(target, cpu).map_err(|error| format!("error: {error}"))?;
    if matches!(command, "run" | "test") {
        validate_execution(target, cpu).map_err(|error| format!("error: {error}"))?;
    }
    let program_name = executable_name(target)?;
    let release = options
        .optimization
        .unwrap_or(match options.profile.unwrap_or_default() {
            Profile::Debug => settings.debug,
            Profile::Release => settings.release,
        });
    let build_options = BuildOptions {
        target,
        cpu,
        release,
        backend,
        technologies: options.technologies.union(settings.technologies),
        explain: options.explain || settings.explain,
    };
    if command == "test" {
        return test_project(&input, build_options, options.test_filter.as_deref());
    }
    let entry = io_at(&input.entry, input.entry.canonicalize())?;
    if input.manifest.is_some() && !entry.starts_with(&input.root) {
        return Err(format!(
            "error: project entry escapes {}",
            input.root.display()
        ));
    }
    let source = read_text(&entry)?;
    if command == "check" {
        check_source_at_for_target(&entry, &source, target)?;
        println!("checked {}", entry.display());
        return Ok(0);
    }
    if command == "run" {
        let directory = ArtifactDirectory::create(&env::temp_dir(), program_name)?;
        let program = directory.program();
        compile_source_at_with_options(&entry, &source, &program, build_options)?;
        return run_program(&program, &options.program_args);
    }
    if let Some(output) = &options.output {
        let destination = match output.parent() {
            Some(path) if !path.as_os_str().is_empty() => path,
            _ => Path::new("."),
        };
        let directory = ArtifactDirectory::create(destination, program_name)?;
        let program = directory.program();
        compile_source_at_with_options(&entry, &source, &program, build_options)?;
        io_at(output, fs::hard_link(program, output))?;
        println!("built {}", output.display());
    } else {
        let build = input.root.join("build");
        ensure_directory(&build)?;
        let mut directory = ArtifactDirectory::create(&build, program_name)?;
        let program = directory.program();
        compile_source_at_with_options(&entry, &source, &program, build_options)?;
        directory.keep()?;
        println!("built {}", program.display());
    }
    Ok(0)
}

fn run_program(program: &Path, arguments: &[OsString]) -> CliResult<i32> {
    let status = io_at(program, Command::new(program).args(arguments).status())?;
    Ok(exit_code(status))
}

fn exit_code(status: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    status.code().unwrap_or(1)
}

fn test_project(input: &Input, options: BuildOptions<'_>, filter: Option<&str>) -> CliResult<i32> {
    if input.manifest.is_none() {
        return Err("error: tick test expects a project directory".into());
    }
    let tests = input.root.join("tests");
    let mut entries = Vec::new();
    let mut filtered = 0;
    if directory_exists(&tests)? {
        for entry in io_at(&tests, fs::read_dir(&tests))? {
            let entry = io_at(&tests, entry)?;
            if entry.path().extension().is_some_and(|ext| ext == "tk")
                && io_at(&entry.path(), entry.file_type())?.is_file()
            {
                if filter.is_none_or(|name| entry.file_name().to_string_lossy().contains(name)) {
                    entries.push(entry.path());
                } else {
                    filtered += 1;
                }
            }
        }
    }
    entries.sort();
    let mut failed = 0;
    for entry in &entries {
        println!("test {}", entry.display());
        match (|| {
            let source = read_text(entry)?;
            let directory =
                ArtifactDirectory::create(&env::temp_dir(), executable_name(options.target)?)?;
            let program = directory.program();
            compile_source_at_with_options(entry, &source, &program, options)?;
            match run_program(&program, &[])? {
                0 => Ok(()),
                code => Err(format!(
                    "{}: test exited with status {code}",
                    entry.display()
                )),
            }
        })() {
            Ok(()) => (),
            Err(error) => {
                eprintln!("{error}");
                failed += 1;
            }
        }
    }
    let passed = entries.len() - failed;
    if filter.is_some() {
        println!("{passed} passed, {failed} failed, {filtered} filtered");
    } else {
        println!("{passed} passed; {failed} failed");
    }
    Ok(i32::from(failed != 0))
}

fn scaffold(arguments: &[OsString], new: bool) -> CliResult<i32> {
    require_count(
        arguments,
        usize::from(new),
        if new { "tick new <name>" } else { "tick init" },
    )?;
    let (root, name) = if new {
        let name = arguments[0].to_str().unwrap_or_default();
        if !valid_project_name(name) {
            return Err("error: name must start with an ASCII letter or digit and contain only letters, digits, '-' or '_'".into());
        }
        (PathBuf::from(name), name.to_owned())
    } else {
        let root =
            env::current_dir().map_err(|error| format!("error: current directory: {error}"))?;
        let name = root
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| valid_project_name(name))
            .unwrap_or("tick-project")
            .to_owned();
        (root, name)
    };

    if new {
        io_at(&root, fs::create_dir(&root))?;
    }
    let manifest = root.join(MANIFEST);
    let entry = root.join(DEFAULT_ENTRY);
    for path in [&manifest, &entry] {
        match fs::symlink_metadata(path) {
            Ok(_) => return Err(format!("error: refusing to overwrite {}", path.display())),
            Err(error) if error.kind() == io::ErrorKind::NotFound => (),
            Err(error) => return io_at(path, Err(error)),
        }
    }
    for directory in ["src", "tests", "build"] {
        ensure_directory(&root.join(directory))?;
    }
    let text = format!(
        r#"project: {{
    name: "{name}"
    version: "0.1.0"
    entry: "{DEFAULT_ENTRY}"
}}

build: {{
    target: "{DEFAULT_TARGET}"
    cpu: "generic"
}}

profiles: {{
    debug: {{
        optimization: 0
    }}
    release: {{
        optimization: 3
    }}
}}
"#
    );
    let text = tkc::serialize(&parse_config(&manifest, &text)?);
    write_new(&entry, HELLO)?;
    write_new(&manifest, &text)?;
    println!("initialized {}", root.display());
    Ok(0)
}

fn valid_project_name(name: &str) -> bool {
    name.as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphanumeric)
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn format_config(arguments: &[OsString]) -> CliResult<i32> {
    let mut path = None;
    let mut check = None;
    for argument in arguments {
        let text = argument.to_string_lossy();
        match text.as_ref() {
            "--check" => set_once(&mut check, true, "--check")?,
            option if option.starts_with('-') => {
                return Err(format!("error: unsupported option {option:?} for tick fmt"));
            }
            _ => set_once(&mut path, PathBuf::from(argument), "input path")?,
        }
    }
    let path = match path {
        Some(path) => path,
        None => Input::find(None)?.root.join(MANIFEST),
    };
    let tick = path.extension().is_some_and(|ext| ext == "tk");
    if !tick && path.extension().is_none_or(|ext| ext != "tkc") {
        return Err("error: tick fmt expects a .tk or .tkc file".into());
    }
    let source = read_text(&path)?;
    let formatted = if tick {
        let mut out = String::new();
        for line in source
            .replace("\r\n", "\n")
            .replace('\r', "\n")
            .split_terminator('\n')
        {
            let line = line.trim_end_matches([' ', '\t']);
            let body = line.trim_start_matches([' ', '\t']);
            out.push_str(&line[..line.len() - body.len()].replace('\t', "    "));
            out.push_str(body);
            out.push('\n');
        }
        out
    } else {
        tkc::serialize(&parse_config(&path, &source)?)
    };
    if check.is_some() {
        if source != formatted {
            let kind = if tick {
                "formatted Tick source"
            } else {
                "canonical TKC"
            };
            return Err(format!("{}: differs from {kind}", path.display()));
        }
    } else {
        io_at(
            Path::new("<stdout>"),
            io::stdout().lock().write_all(formatted.as_bytes()),
        )?;
    }
    Ok(0)
}

fn read_config(path: &Path) -> CliResult<Value> {
    let source = read_text(path)?;
    parse_config(path, &source)
}

fn read_text(path: &Path) -> CliResult<String> {
    let metadata = io_at(path, fs::metadata(path))?;
    if !metadata.is_file() {
        return Err(format!(
            "{}: error: expected a regular file",
            path.display()
        ));
    }
    let mut bytes = Vec::new();
    let file = io_at(path, File::open(path))?;
    io_at(path, file.take(MAX_TEXT_BYTES + 1).read_to_end(&mut bytes))?;
    if bytes.len() as u64 > MAX_TEXT_BYTES {
        return Err(format!("{}: error: input exceeds 1 MiB", path.display()));
    }
    String::from_utf8(bytes)
        .map_err(|error| format!("{}: error: input must be UTF-8: {error}", path.display()))
}

fn parse_config(path: &Path, source: &str) -> CliResult<Value> {
    tkc::parse(source).map_err(|diagnostic| diagnostic.render(&path.to_string_lossy(), source))
}

fn doctor() -> CliResult<i32> {
    println!("tick {}", env!("CARGO_PKG_VERSION"));
    println!("host: {}-{}", env::consts::ARCH, env::consts::OS);
    validate_target(DEFAULT_TARGET, "generic").map_err(|error| format!("error: {error}"))?;
    let directory = ArtifactDirectory::create(&env::temp_dir(), executable_name(DEFAULT_TARGET)?)?;
    let program = directory.program();
    compile_source_at(
        Path::new("<doctor>"),
        "fn main() {}\n",
        &program,
        "generic",
        false,
    )?;
    let code = run_program(&program, &[])?;
    if code != 0 {
        return Err(format!(
            "error: native smoke test exited with status {code}"
        ));
    }
    println!("native compiler and linker: ok ({DEFAULT_TARGET}, generic)");
    Ok(0)
}

struct ArtifactDirectory {
    path: PathBuf,
    keep: bool,
    name: &'static str,
}

impl ArtifactDirectory {
    fn create(parent: &Path, name: &'static str) -> CliResult<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|error| format!("error: system clock: {error}"))?
            .as_nanos();
        let builder = {
            let builder = fs::DirBuilder::new();
            #[cfg(unix)]
            let builder = {
                use std::os::unix::fs::DirBuilderExt;
                let mut builder = builder;
                builder.mode(0o700);
                builder
            };
            builder
        };
        loop {
            let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(
                "{BUILD_PREFIX}{}-{timestamp}-{counter}",
                std::process::id()
            ));
            match builder.create(&path) {
                Ok(()) => {
                    return Ok(Self {
                        path,
                        keep: false,
                        name,
                    });
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => (),
                Err(error) => return io_at(&path, Err(error)),
            }
        }
    }

    fn keep(&mut self) -> CliResult<()> {
        let program = self.program();
        let metadata = ensure_regular_file(&program)?;
        write_new(&self.path.join(BUILD_MARKER), &artifact_stamp(&metadata)?)?;
        self.keep = true;
        Ok(())
    }

    fn program(&self) -> PathBuf {
        self.path.join(self.name)
    }
}

impl Drop for ArtifactDirectory {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_file(self.program());
            let _ = fs::remove_file(self.path.join(BUILD_MARKER));
            let _ = fs::remove_dir(&self.path);
        }
    }
}

fn artifact_stamp(metadata: &fs::Metadata) -> CliResult<String> {
    let modified = metadata
        .modified()
        .and_then(|time| time.duration_since(UNIX_EPOCH).map_err(io::Error::other))
        .map_err(|error| format!("error: reading artifact timestamp: {error}"))?
        .as_nanos();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(format!(
            "tick-build-v1\n{}:{}:{}:{modified}\n",
            metadata.dev(),
            metadata.ino(),
            metadata.len()
        ))
    }
    #[cfg(not(unix))]
    Ok(format!("tick-build-v1\n{}:{modified}\n", metadata.len()))
}

fn clean(root: &Path) -> CliResult<i32> {
    let build = root.join("build");
    let mut removed = 0;
    if directory_exists(&build)? {
        for entry in io_at(&build, fs::read_dir(&build))? {
            let entry = io_at(&build, entry)?;
            let path = entry.path();
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(BUILD_PREFIX)
                && io_at(&path, entry.file_type())?.is_dir()
                && clean_artifact(&path)?
            {
                removed += 1;
            }
        }
    }
    println!("removed {removed} build artifact(s)");
    Ok(0)
}

fn clean_artifact(path: &Path) -> CliResult<bool> {
    let marker = path.join(BUILD_MARKER);
    let program = match fs::symlink_metadata(path.join(PROGRAM)) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => WIN_PROGRAM,
        _ => PROGRAM,
    };
    let program_name = program;
    let program = path.join(program_name);
    let marker_metadata = fs::symlink_metadata(&marker);
    let program_metadata = fs::symlink_metadata(&program);
    let (Ok(marker_metadata), Ok(program_metadata)) = (marker_metadata, program_metadata) else {
        return Ok(false);
    };
    if !marker_metadata.is_file() || marker_metadata.len() > 256 || !program_metadata.is_file() {
        return Ok(false);
    }
    let marker_text = io_at(&marker, fs::read(&marker))?;
    if marker_text != artifact_stamp(&program_metadata)?.as_bytes() {
        return Ok(false);
    }
    for entry in io_at(path, fs::read_dir(path))? {
        let name = io_at(path, entry)?.file_name();
        if name != BUILD_MARKER && name != program_name {
            return Ok(false);
        }
    }
    match fs::remove_file(&program) {
        Ok(()) => (),
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return io_at(&program, Err(error)),
    }
    io_at(&marker, fs::remove_file(&marker))?;
    io_at(path, fs::remove_dir(path))?;
    Ok(true)
}

fn write_new(path: &Path, text: &str) -> CliResult<()> {
    let mut file = io_at(
        path,
        OpenOptions::new().write(true).create_new(true).open(path),
    )?;
    io_at(path, file.write_all(text.as_bytes()))
}

fn ensure_regular_file(path: &Path) -> CliResult<fs::Metadata> {
    let metadata = io_at(path, fs::symlink_metadata(path))?;
    if !metadata.is_file() {
        return Err(format!(
            "error: expected a regular file: {}",
            path.display()
        ));
    }
    Ok(metadata)
}

fn ensure_directory(path: &Path) -> CliResult<()> {
    match fs::create_dir(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists && directory_exists(path)? => {
            Ok(())
        }
        Err(error) => io_at(path, Err(error)),
    }
}

fn directory_exists(path: &Path) -> CliResult<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Ok(_) => Err(format!(
            "error: expected a directory (not a symlink): {}",
            path.display()
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => io_at(path, Err(error)),
    }
}

fn parent(path: &Path) -> CliResult<&Path> {
    path.parent()
        .ok_or_else(|| format!("error: {} has no parent directory", path.display()))
}

fn io_at<T>(path: &Path, result: io::Result<T>) -> CliResult<T> {
    result.map_err(|error| format!("{}: error: {error}", path.display()))
}
