mod abi;
mod elf;
mod native;
#[cfg(feature = "cranelift-reference")]
mod reference;
mod runtime;
mod x86;

use crate::ir::Program;
use std::fs;
use std::io::ErrorKind;
#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const TARGET: &str = "x86_64-unknown-linux-gnu";

#[derive(Clone, Copy, Default)]
pub enum Backend {
    #[default]
    Native,
    Cranelift,
}

pub fn validate_target(target: &str, cpu: &str) -> Result<(), String> {
    // Vendor does not affect this backend. Keep beta.1's vendor and explicit ELF
    // spellings without pulling in a general target parser on the native path.
    let core = target.strip_suffix("-elf").unwrap_or(target);
    let supported = core == "x86_64-linux-gnu"
        || core
            .strip_prefix("x86_64-")
            .and_then(|rest| rest.strip_suffix("-linux-gnu"))
            .is_some_and(|vendor| {
                vendor
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_lowercase)
                    && vendor
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            });
    if !supported {
        return Err(format!("unsupported target {target:?}; expected {TARGET}"));
    }
    if !matches!(
        cpu,
        "generic" | "native" | "x86-64-v1" | "x86-64-v2" | "x86-64-v3"
    ) {
        return Err(format!(
            "unsupported CPU {cpu:?}; expected generic, native, x86-64-v1, x86-64-v2 or x86-64-v3"
        ));
    }
    if !cfg!(all(
        target_arch = "x86_64",
        target_os = "linux",
        target_env = "gnu"
    )) {
        return Err(format!(
            "native linking for {TARGET} requires a {TARGET} host"
        ));
    }
    Ok(())
}

pub fn emit(
    program: &Program,
    output: &Path,
    cpu: &str,
    release: bool,
    backend: Backend,
) -> Result<(), String> {
    validate_target(TARGET, cpu)?;
    match backend {
        // The selector emits only v1 instructions, legal under all accepted profiles.
        Backend::Native => link(&native::object(program)?, output),
        Backend::Cranelift => {
            #[cfg(feature = "cranelift-reference")]
            {
                if !matches!(cpu, "generic" | "native" | "x86-64-v1") {
                    return Err(
                        "the Cranelift reference supports only generic, native and x86-64-v1"
                            .into(),
                    );
                }
                reference::emit(
                    program,
                    output,
                    if cpu == "native" { cpu } else { "generic" },
                    release,
                )
            }
            #[cfg(not(feature = "cranelift-reference"))]
            {
                let _ = release;
                Err("Cranelift reference backend not built (enable cranelift-reference)".into())
            }
        }
    }
}

fn link(object: &[u8], output: &Path) -> Result<(), String> {
    let output = std::path::absolute(output).map_err(|err| format!("output path: {err}"))?;
    let parent = output
        .parent()
        .ok_or("output path has no parent directory")?;
    let temp = TemporaryDirectory::new(parent)?;
    let object_path = temp.0.join("program.o");
    let executable = temp.0.join("program");
    fs::write(&object_path, object)
        .map_err(|err| format!("write {}: {err}", object_path.display()))?;
    let result = Command::new("cc")
        .arg(&object_path)
        .arg("-Wl,-z,noexecstack")
        .arg("-o")
        .arg(&executable)
        .output()
        .map_err(|err| format!("run system linker driver cc: {err}"))?;
    if !result.status.success() {
        return Err(format!(
            "system linker driver cc failed ({}): {}",
            result.status,
            String::from_utf8_lossy(&result.stderr).trim()
        ));
    }
    fs::rename(&executable, &output).map_err(|err| format!("replace {}: {err}", output.display()))
}

struct TemporaryDirectory(PathBuf);

impl TemporaryDirectory {
    fn new(parent: &Path) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        #[cfg(unix)]
        let builder = {
            let mut builder = fs::DirBuilder::new();
            builder.mode(0o700);
            builder
        };
        #[cfg(not(unix))]
        let builder = fs::DirBuilder::new();
        for _ in 0..128 {
            let index = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".tick-link-{}-{index}", std::process::id()));
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(err) if err.kind() == ErrorKind::AlreadyExists => (),
                Err(err) => return Err(format!("create {}: {err}", path.display())),
            }
        }
        Err(format!(
            "could not create a temporary link directory in {}",
            parent.display()
        ))
    }
}

impl Drop for TemporaryDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_file(self.0.join("program.o"));
        let _ = fs::remove_file(self.0.join("program"));
        let _ = fs::remove_dir(&self.0);
    }
}
