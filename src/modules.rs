//! Load local and SDK source modules and resolve their direct imports.

use crate::diagnostic::{Diag, Span};
use crate::semantic::{builtin, local_intrinsic};
use crate::syntax::{self, Expr, ExprKind, Function, Program, Stmt, StmtKind};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAX_FILE_BYTES: usize = syntax::MAX_SOURCE_BYTES;
const MAX_PROJECT_BYTES: usize = 4 * MAX_FILE_BYTES;
const MAX_FILES: usize = 80;
const MAX_IMPORT_DEPTH: usize = 32;

#[derive(Debug)]
pub struct Loaded {
    pub program: Program,
    pub sources: SourceMap,
}

#[derive(Debug)]
pub struct LoadError {
    pub diag: Diag,
    path: PathBuf,
    source: Arc<str>,
    local_span: Span,
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let local = Diag::new(self.diag.code, self.local_span.clone(), &self.diag.message);
        formatter.write_str(&local.render(&self.path.to_string_lossy(), &self.source))
    }
}

impl std::error::Error for LoadError {}

#[derive(Debug, Default)]
pub struct SourceMap {
    files: Vec<SourceFile>,
    bytes: usize,
}

#[derive(Debug)]
struct SourceFile {
    path: PathBuf,
    source: Arc<str>,
    base: usize,
}

impl SourceMap {
    /// Render a diagnostic whose byte span belongs to the flattened program.
    pub fn render(&self, diag: &Diag) -> String {
        self.error(diag.clone()).to_string()
    }

    /// Preserve a diagnostic with the source context needed to display it.
    pub fn error(&self, diag: Diag) -> LoadError {
        let index = self
            .files
            .partition_point(|file| file.base <= diag.span.start);
        let Some(file) = index.checked_sub(1).and_then(|index| self.files.get(index)) else {
            return LoadError {
                diag,
                path: PathBuf::from("<source>"),
                source: Arc::from(""),
                local_span: 0..0,
            };
        };
        let local_span = diag
            .span
            .start
            .saturating_sub(file.base)
            .min(file.source.len())
            ..diag
                .span
                .end
                .saturating_sub(file.base)
                .min(file.source.len());
        LoadError {
            diag,
            path: file.path.clone(),
            source: Arc::clone(&file.source),
            local_span,
        }
    }

    fn add(&mut self, path: PathBuf, source: Arc<str>) -> usize {
        let index = self.files.len();
        let base = self.bytes + index;
        self.bytes += source.len();
        self.files.push(SourceFile { path, source, base });
        index
    }
}

/// Load an entry source and its transitive local and SDK imports.
/// The entry file itself need not exist on disk.
/// Dependency symlink checks assume the project tree is not concurrently replaced.
pub fn load(entry_path: &Path, entry_source: &str) -> Result<Loaded, LoadError> {
    if entry_source.len() > MAX_FILE_BYTES {
        return Err(LoadError {
            diag: limit(0..0, "entry source exceeds 1 MiB"),
            path: entry_path.to_owned(),
            source: Arc::from(""),
            local_span: 0..0,
        });
    }

    let mut loader = Loader {
        sources: SourceMap::default(),
        programs: Vec::new(),
        paths: BTreeMap::new(),
        stack: Vec::new(),
        directory: PathBuf::new(),
        stdlib: std::env::var_os("TICK_STDLIB")
            .filter(|root| !root.is_empty())
            .map(PathBuf::from),
    };
    let root = loader
        .sources
        .add(entry_path.to_owned(), Arc::from(entry_source));
    let program = loader.parse(root)?;
    if let Some(import) = program.imports.first() {
        let span = &import.span;
        let parent = entry_path
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        loader.directory = parent.canonicalize().map_err(|error| {
            loader.sources.error(Diag::new(
                "E_MODULE_IO",
                span.clone(),
                format!(
                    "cannot open module directory `{}`: {error}",
                    parent.display()
                ),
            ))
        })?;
        let Some(file_name) = entry_path.file_name() else {
            return Err(loader.sources.error(Diag::new(
                "E_MODULE_IO",
                span.clone(),
                "entry path must name a file to resolve sibling modules",
            )));
        };
        loader.paths.insert(loader.directory.join(file_name), root);
    }
    loader.visit(root, program, None, false)?;
    loader.flatten()
}

struct Loader {
    sources: SourceMap,
    programs: Vec<Module>,
    paths: BTreeMap<PathBuf, usize>,
    stack: Vec<usize>,
    directory: PathBuf,
    stdlib: Option<PathBuf>,
}

struct Module {
    program: Program,
    alias: Option<String>,
    imports: BTreeMap<String, ImportBinding>,
}

struct ImportBinding {
    target: usize,
    public: bool,
}

impl Loader {
    fn parse(&self, index: usize) -> Result<Program, LoadError> {
        let file = &self.sources.files[index];
        syntax::parse(&file.source).map_err(|mut diag| {
            shift(&mut diag.span, file.base);
            self.sources.error(diag)
        })
    }

    fn visit(
        &mut self,
        index: usize,
        mut program: Program,
        alias: Option<String>,
        sdk: bool,
    ) -> Result<(), LoadError> {
        let base = self.sources.files[index].base;
        if alias.is_some() {
            if let Some(statement) = program.body.first() {
                return Err(self.sources.error(Diag::new(
                    "E_MODULE_BODY",
                    shifted(&statement.span, base),
                    "imported modules cannot contain executable top-level statements",
                )));
            }
            if let Some(main) = program
                .functions
                .iter()
                .find(|function| function.name == "main")
            {
                return Err(self.sources.error(Diag::new(
                    "E_MODULE_BODY",
                    shifted(&main.span, base),
                    "only the entry file can declare `main`",
                )));
            }
        }

        let declarations = std::mem::take(&mut program.imports);
        let mut declared = BTreeSet::new();
        for import in &declarations {
            if !declared.insert(&import.qualifier) {
                return Err(self.sources.error(Diag::new(
                    "E_MODULE_DUPLICATE",
                    shifted(&import.span, base),
                    format!(
                        "module qualifier `{}` is already bound in this file",
                        import.qualifier
                    ),
                )));
            }
        }
        self.programs.push(Module {
            program,
            alias,
            imports: BTreeMap::new(),
        });
        self.stack.push(index);
        for mut import in declarations {
            shift(&mut import.span, base);
            let target = self.dependency(index, sdk, import.sdk, &import.name, import.span)?;
            self.programs[index].imports.insert(
                import.qualifier,
                ImportBinding {
                    target,
                    public: import.public,
                },
            );
        }
        self.stack.pop();
        Ok(())
    }

    fn dependency(
        &mut self,
        from: usize,
        sdk: bool,
        explicit_sdk: bool,
        name: &str,
        span: Span,
    ) -> Result<usize, LoadError> {
        if !valid_module_name(name) {
            return Err(self.sources.error(Diag::new(
                "E_MODULE_NAME",
                span,
                "a module name must be a single identifier",
            )));
        }
        let file = format!("{name}.tk");
        let directory = if sdk {
            self.sources.files[from]
                .path
                .parent()
                .expect("SDK module has a parent")
        } else {
            &self.directory
        };
        let local = directory.join(&file);
        let (path, sdk) = if explicit_sdk {
            let root = self.stdlib.as_ref().ok_or_else(|| {
                self.sources.error(Diag::new(
                    "E_MODULE_IO",
                    span.clone(),
                    "explicit SDK imports require TICK_STDLIB",
                ))
            })?;
            let root = root.canonicalize().map_err(|error| {
                self.sources.error(Diag::new(
                    "E_MODULE_IO",
                    span.clone(),
                    format!(
                        "cannot open SDK module directory `{}`: {error}",
                        root.display()
                    ),
                ))
            })?;
            (root.join(file), true)
        } else {
            match &self.stdlib {
                Some(root)
                    if !sdk
                        && !self.paths.contains_key(&local)
                        && matches!(fs::symlink_metadata(&local), Err(error) if error.kind() == std::io::ErrorKind::NotFound) =>
                {
                    let root = root.canonicalize().map_err(|error| {
                        self.sources.error(Diag::new(
                            "E_MODULE_IO",
                            span.clone(),
                            format!(
                                "cannot open SDK module directory `{}`: {error}",
                                root.display()
                            ),
                        ))
                    })?;
                    (root.join(file), true)
                }
                _ => (local, sdk),
            }
        };
        if let Some(&index) = self.paths.get(&path) {
            if !self.stack.contains(&index) {
                return Ok(index);
            }
            let chain = self
                .stack
                .iter()
                .copied()
                .chain(std::iter::once(index))
                .map(|file| {
                    let path = &self.sources.files[file].path;
                    path.file_name()
                        .unwrap_or(path.as_os_str())
                        .to_string_lossy()
                })
                .collect::<Vec<_>>();
            return Err(self.sources.error(Diag::new(
                "E_MODULE_CYCLE",
                span,
                format!("module import cycle: {}", chain.join(" -> ")),
            )));
        }
        if self.stack.len() > MAX_IMPORT_DEPTH || self.programs.len() >= MAX_FILES {
            return Err(self
                .sources
                .error(limit(span, "module count or import depth limit exceeded")));
        }

        let source = self.read_dependency(&path, &span)?;
        let index = self.sources.add(path.clone(), Arc::from(source));
        self.paths.insert(path, index);
        let program = self.parse(index)?;
        let scope = if sdk {
            format!("$sdk::{name}")
        } else {
            name.to_owned()
        };
        self.visit(index, program, Some(scope), sdk)?;
        Ok(index)
    }

    fn read_dependency(&self, path: &Path, span: &Span) -> Result<String, LoadError> {
        let io_error = |detail: &dyn fmt::Display| {
            self.sources.error(Diag::new(
                "E_MODULE_IO",
                span.clone(),
                format!("cannot load module `{}`: {detail}", path.display()),
            ))
        };
        let metadata = fs::symlink_metadata(path).map_err(|error| io_error(&error))?;
        if !metadata.is_file() {
            return Err(io_error(
                &"expected a regular file, not a symlink or special file",
            ));
        }
        let byte_limit = MAX_FILE_BYTES.min(MAX_PROJECT_BYTES - self.sources.bytes);
        if metadata.len() > byte_limit as u64 {
            return Err(self
                .sources
                .error(limit(span.clone(), "module source byte limit exceeded")));
        }
        let file = File::open(path).map_err(|error| io_error(&error))?;
        let opened = file.metadata().map_err(|error| io_error(&error))?;
        if !opened.is_file() {
            return Err(io_error(&"expected a regular file"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if (metadata.dev(), metadata.ino()) != (opened.dev(), opened.ino()) {
                return Err(io_error(&"module file changed while it was being opened"));
            }
        }
        let mut bytes = Vec::new();
        file.take((byte_limit + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|error| io_error(&error))?;
        if bytes.len() > byte_limit {
            return Err(self
                .sources
                .error(limit(span.clone(), "module source byte limit exceeded")));
        }
        String::from_utf8(bytes).map_err(|error| io_error(&error))
    }

    fn flatten(self) -> Result<Loaded, LoadError> {
        let sources = self.sources;
        let mut programs = self.programs;
        let symbols = programs
            .iter()
            .zip(&sources.files)
            .map(|(module, file)| module.symbols(file.base))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|diag| sources.error(diag))?;
        let imports: Vec<_> = programs
            .iter_mut()
            .map(|module| std::mem::take(&mut module.imports))
            .collect();

        let mut program = Program {
            imports: Vec::new(),
            records: Vec::new(),
            functions: Vec::new(),
            body: Vec::new(),
            heap_text: false,
            process_args: false,
        };
        for (index, mut module) in programs.into_iter().enumerate() {
            let resolver = Resolver {
                index,
                base: sources.files[index].base,
                imports: &imports,
                symbols: &symbols,
            };
            for record in &mut module.program.records {
                resolver
                    .record(record)
                    .map_err(|diag| sources.error(diag))?;
            }
            for function in &mut module.program.functions {
                resolver
                    .function(function)
                    .map_err(|diag| sources.error(diag))?;
            }
            resolver
                .block(&mut module.program.body)
                .map_err(|diag| sources.error(diag))?;
            program.records.append(&mut module.program.records);
            program.functions.append(&mut module.program.functions);
            program.body.append(&mut module.program.body);
            program.heap_text |= module.program.heap_text;
            program.process_args |= module.program.process_args;
        }
        Ok(Loaded { program, sources })
    }
}

fn valid_module_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch == '_' || ch.is_alphabetic())
        && chars.all(|ch| ch == '_' || ch.is_alphanumeric())
}

fn limit(span: Span, message: &str) -> Diag {
    Diag::new("E_MODULE_LIMIT", span, message)
}

fn shifted(span: &Span, base: usize) -> Span {
    span.start + base..span.end + base
}

fn shift(span: &mut Span, base: usize) {
    *span = shifted(span, base);
}

struct Symbol {
    flat_name: String,
    public: bool,
    record: bool,
}

impl Module {
    fn symbols(&self, base: usize) -> Result<BTreeMap<String, Symbol>, Diag> {
        let mut symbols = BTreeMap::new();
        for record in &self.program.records {
            let name = &record.name;
            let symbol = Symbol {
                flat_name: self
                    .alias
                    .as_ref()
                    .map_or_else(|| name.clone(), |alias| format!("{alias}::{name}")),
                public: record.public,
                record: true,
            };
            if crate::semantic::reserved_record_name(name)
                || symbols.insert(name.clone(), symbol).is_some()
            {
                return Err(Diag::new(
                    "E225",
                    shifted(&record.span, base),
                    format!("duplicate or reserved structure `{name}`"),
                ));
            }
        }
        for function in &self.program.functions {
            let name = &function.name;
            let symbol = Symbol {
                flat_name: match &self.alias {
                    Some(alias) => format!("{alias}::{name}"),
                    None => name.clone(),
                },
                public: function.public,
                record: false,
            };
            if builtin(name) || symbols.insert(name.clone(), symbol).is_some() {
                return Err(Diag::new(
                    "E202",
                    shifted(&function.span, base),
                    format!("duplicate or reserved function `{name}`"),
                ));
            }
        }
        Ok(symbols)
    }
}

struct Resolver<'a> {
    index: usize,
    base: usize,
    imports: &'a [BTreeMap<String, ImportBinding>],
    symbols: &'a [BTreeMap<String, Symbol>],
}

impl Resolver<'_> {
    fn type_ast(&self, ty: &mut crate::syntax::TypeAst) -> Result<(), Diag> {
        shift(&mut ty.span, self.base);
        let optional = ty.name.ends_with('?');
        let name = ty.name.strip_suffix('?').unwrap_or(&ty.name);
        let symbol = if name.contains("::") {
            let symbol = self.resolve_call(name, &ty.span)?;
            if !symbol.is_some_and(|symbol| symbol.record) {
                return Err(Diag::new(
                    "E225",
                    ty.span.clone(),
                    format!("`{name}` is not a structure"),
                ));
            }
            symbol
        } else {
            self.symbols[self.index].get(name).filter(|s| s.record)
        };
        if let Some(symbol) = symbol {
            ty.name.clone_from(&symbol.flat_name);
            if optional {
                ty.name.push('?');
            }
        }
        Ok(())
    }

    fn record(&self, record: &mut crate::syntax::Record) -> Result<(), Diag> {
        shift(&mut record.span, self.base);
        for (_, ty, span) in &mut record.fields {
            self.type_ast(ty)?;
            shift(span, self.base);
        }
        record.name = self.symbols[self.index][&record.name].flat_name.clone();
        Ok(())
    }

    fn function(&self, function: &mut Function) -> Result<(), Diag> {
        shift(&mut function.span, self.base);
        for (_, ty, span) in &mut function.params {
            self.type_ast(ty)?;
            shift(span, self.base);
        }
        if let Some(ty) = &mut function.ret {
            self.type_ast(ty)?;
        }
        function.name = self.symbols[self.index][&function.name].flat_name.clone();
        self.block(&mut function.body)
    }

    fn block(&self, statements: &mut [Stmt]) -> Result<(), Diag> {
        for statement in statements {
            shift(&mut statement.span, self.base);
            match &mut statement.kind {
                StmtKind::Let { ty, value, .. } => {
                    if let Some(ty) = ty {
                        self.type_ast(ty)?;
                    }
                    self.expression(value)?;
                }
                StmtKind::Unwrap {
                    ty,
                    value,
                    otherwise,
                    ..
                } => {
                    if let Some(ty) = ty {
                        self.type_ast(ty)?;
                    }
                    self.expression(value)?;
                    self.block(otherwise)?;
                }
                StmtKind::Assign { value, .. } | StmtKind::Expr(value) => self.expression(value)?,
                StmtKind::Return(value) => {
                    if let Some(value) = value {
                        self.expression(value)?;
                    }
                }
                StmtKind::If { cond, yes, no } => {
                    self.expression(cond)?;
                    self.block(yes)?;
                    self.block(no)?;
                }
                StmtKind::While { cond, body } => {
                    self.expression(cond)?;
                    self.block(body)?;
                }
                StmtKind::For {
                    start, end, body, ..
                } => {
                    self.expression(start)?;
                    self.expression(end)?;
                    self.block(body)?;
                }
                StmtKind::Loop(body) => self.block(body)?,
                StmtKind::Break | StmtKind::Continue => {}
            }
        }
        Ok(())
    }

    fn expression(&self, expression: &mut Expr) -> Result<(), Diag> {
        shift(&mut expression.span, self.base);
        match &mut expression.kind {
            ExprKind::Call(name, arguments) => {
                if let Some(symbol) = self.resolve_call(name, &expression.span)? {
                    name.clone_from(&symbol.flat_name);
                } else if local_intrinsic(name).is_some() {
                    // Unspellable marker: an unresolved intrinsic in this
                    // module must not bind to a same-named entry function.
                    name.insert(0, '@');
                }
                for argument in arguments {
                    self.expression(argument)?;
                }
            }
            ExprKind::Unary(_, operand) | ExprKind::Field(operand, _) => {
                self.expression(operand)?
            }
            ExprKind::Binary(_, left, right) => {
                self.expression(left)?;
                self.expression(right)?;
            }
            ExprKind::If(cond, yes, no) => {
                self.expression(cond)?;
                self.expression(yes)?;
                self.expression(no)?;
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::None
            | ExprKind::Name(_) => {}
        }
        Ok(())
    }

    fn resolve_call(&self, name: &str, span: &Span) -> Result<Option<&Symbol>, Diag> {
        if let Some((module, function)) = name.split_once("::").or_else(|| name.rsplit_once('.')) {
            let mut target = self.index;
            for (depth, component) in module.split('.').enumerate() {
                let binding = self.imports[target]
                    .get(component)
                    .filter(|binding| depth == 0 || binding.public)
                    .ok_or_else(|| {
                        Diag::new(
                            "E_MODULE_IMPORT",
                            span.clone(),
                            format!("module `{component}` is not visible in `{module}`"),
                        )
                    })?;
                target = binding.target;
            }
            let Some(symbol) = self.symbols[target]
                .get(function)
                .filter(|symbol| !name.contains('.') || !symbol.record)
            else {
                return Err(Diag::new(
                    "E_MODULE_CALL",
                    span.clone(),
                    format!("module `{module}` has no function `{function}`"),
                ));
            };
            if !symbol.public {
                let category = if symbol.record {
                    "structure"
                } else {
                    "function"
                };
                return Err(Diag::new(
                    "E_MODULE_PRIVATE",
                    span.clone(),
                    format!("{category} `{name}` is private"),
                ));
            }
            return Ok(Some(symbol));
        }
        let symbol = self.symbols[self.index].get(name);
        if symbol.is_none() && !builtin(name) && local_intrinsic(name).is_none() {
            if let Some(binding) = self.imports[self.index].get(name) {
                return match self.symbols[binding.target].get("call") {
                    Some(symbol) if !symbol.record && symbol.public => Ok(Some(symbol)),
                    Some(symbol) if !symbol.record => Err(Diag::new(
                        "E_MODULE_PRIVATE",
                        span.clone(),
                        format!("function `{name}::call` is private"),
                    )),
                    _ => Err(Diag::new(
                        "E_MODULE_CALL",
                        span.clone(),
                        format!("module `{name}` has no public `call` function"),
                    )),
                };
            }
        }
        if symbol.is_none() && self.index != 0 && !builtin(name) && local_intrinsic(name).is_none()
        {
            return Err(Diag::new(
                "E218",
                span.clone(),
                format!("unknown name `{name}`"),
            ));
        }
        Ok(symbol)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Project(PathBuf);

    impl Project {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            loop {
                let directory = std::env::temp_dir().join(format!(
                    "tick-module-tests-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                match fs::create_dir(&directory) {
                    Ok(()) => return Self(directory),
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => panic!("failed to create test project: {error}"),
                }
            }
        }

        fn write(&self, name: &str, source: &str) {
            fs::write(self.0.join(format!("{name}.tk")), source).unwrap();
        }

        fn load(&self, source: &str) -> Result<Loaded, LoadError> {
            load(&self.0.join("entry.tk"), source)
        }
    }

    impl Drop for Project {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn resolves_callable_aliases_and_checks_exported_namespace_edges() {
        let project = Project::new();
        project.write(
            "outer",
            concat!(
                "pub use module(inner) as nested\n",
                "use module(inner) as hidden\n",
                "pub fn call(): i32 { return 2 }\n",
            ),
        );
        project.write(
            "inner",
            "pub fn value(): i32 { return 3 }\nfn secret(): i32 { return 4 }\n",
        );
        let source =
            |call| format!("use module(outer) as alias\nfn main(): i32 {{ return {call} }}\n");
        assert!(
            project
                .load(&source("alias() + alias.nested.value()"))
                .is_ok()
        );
        for (call, code) in [
            ("alias.hidden.value()", "E_MODULE_IMPORT"),
            ("alias.nested.secret()", "E_MODULE_PRIVATE"),
            ("alias.nested.missing()", "E_MODULE_CALL"),
        ] {
            assert_eq!(project.load(&source(call)).unwrap_err().diag.code, code);
        }
        project.write("outer", "fn call(): i32 { return 2 }\n");
        assert_eq!(
            project.load(&source("alias()")).unwrap_err().diag.code,
            "E_MODULE_PRIVATE"
        );
    }

    #[test]
    fn flattens_diamond_imports_and_resolves_same_file_helpers() {
        let project = Project::new();
        project.write(
            "player",
            "use module(shared)\npub fn score(): i32 { return helper() }\n\
             fn helper(): i32 { return shared::number() }\n",
        );
        project.write(
            "enemy",
            "use module(shared)\npub fn score(): i32 { return shared::number() }\n",
        );
        project.write("shared", "pub fn number(): i32 { return 7 }\n");
        let loaded = project
            .load(
                "use module(player)\nuse module(enemy)\nfn main(): i32 {\n\
                    return player::score() + enemy::score()\n}\n",
            )
            .unwrap();
        let names = loaded
            .program
            .functions
            .iter()
            .map(|function| function.name.as_str())
            .collect::<Vec<_>>();
        assert_eq!(
            names,
            [
                "main",
                "player::score",
                "player::helper",
                "shared::number",
                "enemy::score"
            ]
        );
        let player = &loaded.program.functions[1];
        assert!(matches!(
            &player.body[0].kind,
            StmtKind::Return(Some(Expr { kind: ExprKind::Call(name, _), .. }))
            if name == "player::helper"
        ));
        assert!(loaded.program.imports.is_empty());
    }

    #[test]
    fn guards_visibility_and_prevents_transitive_scope_leaks() {
        let project = Project::new();
        project.write(
            "player",
            "use module(shared)\nfn hidden(): i32 { return shared::number() }\n",
        );
        project.write("shared", "pub fn number(): i32 { return 7 }\n");
        for (root_call, code) in [
            ("player::hidden()", "E_MODULE_PRIVATE"),
            ("player::unknown()", "E_MODULE_CALL"),
            ("shared::number()", "E_MODULE_IMPORT"),
        ] {
            let source = format!("use module(player)\nfn main(): i32 {{ return {root_call} }}");
            let error = project.load(&source).unwrap_err();
            assert_eq!(error.diag.code, code);
            assert!(error.to_string().contains("entry.tk:2:"));
        }

        project.write("player", "pub fn foo(): i32 { return root_helper() }\n");
        let error = project
            .load(
                "use module(player)\nfn root_helper(): i32 { return 1 }\n\
             fn main(): i32 { return player::foo() }\n",
            )
            .unwrap_err();
        assert_eq!(error.diag.code, "E218");
        assert!(error.to_string().contains("player.tk:1:"));
    }

    #[test]
    fn imported_modules_share_semantic_builtin_rules() {
        let project = Project::new();
        project.write("player", "pub fn score(): i32 { return i32(7) }\n");
        let source = "use module(player)\nfn main() { print(player::score()) }\n";
        assert!(crate::check_source_at(&project.0.join("entry.tk"), source).is_ok());

        project.write("player", "pub fn i32(): i32 { return 7 }\n");
        let error = project.load(source).unwrap_err();
        assert_eq!(error.diag.code, "E202");
        assert!(error.to_string().contains("player.tk:1:"));
    }

    #[test]
    fn reports_missing_duplicate_and_cyclic_imports_at_the_import_site() {
        let project = Project::new();
        let error = project.load("use module(player)\n").unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_IO");
        assert!(error.to_string().contains("entry.tk:1:"));
        assert!(error.to_string().contains("player.tk"));

        let error = project
            .load("use module(player)\nuse module(player)\n")
            .unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_DUPLICATE");
        assert!(error.to_string().contains("entry.tk:2:"));

        project.write("player", "use module(other)\n");
        project.write("other", "use module(player)\n");
        let error = project.load("use module(player)\n").unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_CYCLE");
        assert!(error.to_string().contains("other.tk:1:"));
        assert!(
            error
                .to_string()
                .contains("entry.tk -> player.tk -> other.tk -> player.tk")
        );

        let error = project.load("use module(entry)\n").unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_CYCLE");
    }

    #[test]
    fn maps_imported_parse_and_ast_diagnostics_to_original_source() {
        let project = Project::new();
        project.write("player", "\npub fn f(: i32 { return 1 }\n");
        let error = project.load("use module(player)\n").unwrap_err();
        assert!(error.to_string().contains("player.tk:2:"));
        project.write("player", "\npub fn f(value: i32): i32 { return value }\n");
        let loaded = project.load("use module(player)\n").unwrap();
        let ty = &loaded.program.functions[0].params[0].1;
        let rendered = loaded
            .sources
            .render(&Diag::new("TEST", ty.span.clone(), "type"));
        assert!(rendered.contains("player.tk:2:17:"));
        assert!(rendered.contains("pub fn f(value: i32): i32"));
        let located = loaded
            .sources
            .error(Diag::new("TEST", ty.span.clone(), "type"));
        assert_eq!(located.to_string(), rendered);
    }

    #[test]
    fn resolves_calls_and_spans_in_optional_fallback_blocks() {
        let project = Project::new();
        project.write(
            "player",
            "fn helper(): i32 { return 7 }\n\
             pub fn score(): i32 {\n\
               let result: i32 = none else { return helper() }\n\
               return result\n\
             }\n",
        );
        let loaded = project.load("use module(player)\n").unwrap();
        let StmtKind::Unwrap {
            value, otherwise, ..
        } = &loaded.program.functions[1].body[0].kind
        else {
            panic!("expected an optional binding");
        };
        assert!(matches!(value.kind, ExprKind::None));
        let StmtKind::Return(Some(call)) = &otherwise[0].kind else {
            panic!("expected a return in the fallback block");
        };
        assert!(matches!(&call.kind, ExprKind::Call(name, _) if name == "player::helper"));
        let rendered =
            loaded
                .sources
                .render(&Diag::new("TEST", call.span.clone(), "fallback call"));
        assert!(rendered.contains("player.tk:3:"));
    }

    #[test]
    fn rejects_imported_entry_points_top_level_code_and_oversized_sources() {
        let project = Project::new();
        for source in ["fn main() {}\n", "print(1)\n"] {
            project.write("player", source);
            let error = project.load("use module(player)\n").unwrap_err();
            assert_eq!(error.diag.code, "E_MODULE_BODY");
            assert!(error.to_string().contains("player.tk:1:"));
        }
        project.write("player", &" ".repeat(MAX_FILE_BYTES + 1));
        let error = project.load("use module(player)\n").unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_LIMIT");
        assert!(error.to_string().contains("entry.tk:1:"));
    }

    #[test]
    fn bounds_import_depth_and_total_file_count() {
        let project = Project::new();
        for index in 0..=MAX_IMPORT_DEPTH {
            project.write(
                &format!("m{index}"),
                &format!("use module(m{})\n", index + 1),
            );
        }
        let error = project.load("use module(m0)\n").unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_LIMIT");
        assert!(
            error
                .to_string()
                .contains(&format!("m{}.tk:1:", MAX_IMPORT_DEPTH - 1))
        );

        let mut entry = String::new();
        for index in 0..MAX_FILES {
            project.write(&format!("m{index}"), "");
            use std::fmt::Write;
            writeln!(entry, "use module(m{index})").unwrap();
        }
        let error = project.load(&entry).unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_LIMIT");
        assert!(
            error
                .to_string()
                .contains(&format!("entry.tk:{MAX_FILES}:"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn refuses_symbolic_links() {
        let project = Project::new();
        let outside = Project::new();
        outside.write("player", "pub fn value(): i32 { return 3 }\n");
        std::os::unix::fs::symlink(outside.0.join("player.tk"), project.0.join("player.tk"))
            .unwrap();
        let error = project.load("use module(player)\n").unwrap_err();
        assert_eq!(error.diag.code, "E_MODULE_IO");
        assert!(error.to_string().contains("symlink"));
    }
}
