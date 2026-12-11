mod a64;
mod abi;
mod arm64;
mod coff;
mod cpu;
mod division;
mod elf;
mod native;
mod object;
#[cfg(feature = "cranelift-reference")]
mod reference;
mod runtime;
mod slp;
mod x86;

use crate::BuildOptions;
use crate::ir::Program;
use crate::technology::{PASSES, Report, Stage, Technologies, Technology};
use std::fs;
use std::io::ErrorKind;
#[cfg(unix)]
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

const LINUX_X64: &str = "x86_64-unknown-linux-gnu";
pub const DEFAULT_TARGET: &str = if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    "x86_64-pc-windows-gnu"
} else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
    "aarch64-unknown-linux-gnu"
} else {
    LINUX_X64
};

#[derive(Clone, Copy, Default)]
pub enum Backend {
    #[default]
    Native,
    Cranelift,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Linux64,
    Windows64,
    Linux32,
    Windows32,
    Arm64,
}

impl Target {
    fn parse(target: &str) -> Result<Self, String> {
        if matches!(
            target,
            "x86_64-pc-windows-gnu" | "x86_64-w64-mingw32" | "x86_64-windows-gnu"
        ) {
            return Ok(Self::Windows64);
        }
        if matches!(target, "aarch64-linux-gnu" | "aarch64-unknown-linux-gnu") {
            return Ok(Self::Arm64);
        }
        if matches!(target, "i686-linux-gnu" | "i686-unknown-linux-gnu") {
            return Ok(Self::Linux32);
        }
        if matches!(
            target,
            "i686-pc-windows-gnu" | "i686-w64-mingw32" | "i686-windows-gnu"
        ) {
            return Ok(Self::Windows32);
        }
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
            return Err(format!(
                "unsupported target {target:?}; use x86_64 or i686 GNU/Linux or Windows GNU, or AArch64 GNU/Linux"
            ));
        }
        Ok(Self::Linux64)
    }

    fn host(self) -> bool {
        match self {
            Self::Linux64 => cfg!(all(
                target_os = "linux",
                target_arch = "x86_64",
                target_env = "gnu"
            )),
            Self::Windows64 => cfg!(all(target_os = "windows", target_arch = "x86_64")),
            Self::Arm64 => cfg!(all(
                target_os = "linux",
                target_arch = "aarch64",
                target_env = "gnu"
            )),
            Self::Linux32 => cfg!(all(
                target_os = "linux",
                target_arch = "x86",
                target_env = "gnu"
            )),
            Self::Windows32 => cfg!(all(target_os = "windows", target_arch = "x86")),
        }
    }

    fn is_32(self) -> bool {
        matches!(self, Self::Linux32 | Self::Windows32)
    }

    fn executable(self) -> &'static str {
        if matches!(self, Self::Windows64 | Self::Windows32) {
            "program.exe"
        } else {
            "program"
        }
    }

    fn driver(self) -> &'static str {
        match self {
            Self::Windows64 | Self::Windows32 if self.host() => "gcc",
            Self::Windows64 => "x86_64-w64-mingw32-gcc",
            Self::Windows32 => "i686-w64-mingw32-gcc",
            _ if self.host() => "cc",
            Self::Linux64 => "x86_64-linux-gnu-gcc",
            Self::Linux32 => "i686-linux-gnu-gcc",
            Self::Arm64 => "aarch64-linux-gnu-gcc",
        }
    }
}

pub fn validate_target(target: &str, cpu: &str) -> Result<(), String> {
    let platform = Target::parse(target)?;
    if platform == Target::Arm64 {
        if !matches!(cpu, "generic" | "armv8-a") {
            return Err(format!(
                "unsupported CPU {cpu:?} for AArch64; use generic or armv8-a"
            ));
        }
    } else if platform.is_32() {
        cpu::Cpu::i686(cpu)?;
    } else {
        cpu::Cpu::select(cpu)?;
    }
    Ok(())
}

pub(crate) fn pointer_bits(target: &str) -> Result<u8, String> {
    Ok(if Target::parse(target)?.is_32() {
        32
    } else {
        64
    })
}

pub fn executable_name(target: &str) -> Result<&'static str, String> {
    Ok(Target::parse(target)?.executable())
}

pub fn validate_execution(target: &str, cpu: &str) -> Result<(), String> {
    let platform = Target::parse(target)?;
    let compat32 = cfg!(target_arch = "x86_64")
        && (cfg!(target_os = "linux") && platform == Target::Linux32
            || cfg!(target_os = "windows") && platform == Target::Windows32);
    if !platform.host() && !compat32 {
        return Err(format!(
            "cannot execute {target} on this host; use tick build and run the executable on the target (or use Wine/QEMU as appropriate)"
        ));
    }
    if platform == Target::Arm64 {
        Ok(())
    } else if platform.is_32() {
        #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
        if std::arch::is_x86_feature_detected!("sse2") {
            return Ok(());
        }
        Err("executing i686 output requires SSE2".into())
    } else {
        cpu::validate_execution(cpu)
    }
}

pub fn emit(
    program: &Program,
    output: &Path,
    options: BuildOptions<'_>,
    selected: Technologies,
    report: &mut Report,
) -> Result<(), String> {
    let BuildOptions {
        target,
        cpu,
        release,
        backend,
        ..
    } = options;
    let platform = Target::parse(target)?;
    validate_target(target, cpu)?;
    if matches!(backend, Backend::Cranelift)
        && let Some(pass) = PASSES
            .iter()
            .find(|p| matches!(p.stage, Stage::Selection) && selected.contains(p.technology))
    {
        return Err(format!(
            "--{} is incompatible with --backend cranelift",
            pass.name
        ));
    }
    match backend {
        Backend::Native => {
            let object = if platform == Target::Arm64 {
                arm64::object(program, selected, report)?
            } else {
                if selected.contains(Technology::Simd) && platform.is_32() {
                    return Err(
                        "--simd currently requires x86-64; i686 SLP is not implemented".into(),
                    );
                }
                let features = if platform.is_32() {
                    cpu::Cpu::i686(cpu)?
                } else {
                    cpu::Cpu::select(cpu)?
                };
                if selected.contains(Technology::Simd) && !features.sse41 {
                    return Err(format!(
                        "--simd requires SSE4.1; CPU {cpu:?} does not provide it (select x86-64-v2 or newer)"
                    ));
                }
                let abi = match platform {
                    Target::Windows64 => abi::Convention::Win64,
                    Target::Windows32 => abi::Convention::Win32,
                    Target::Linux64 => abi::Convention::SysV,
                    Target::Linux32 => abi::Convention::SysV32,
                    Target::Arm64 => unreachable!(),
                };
                native::object(program, abi, features, selected, report)?
            };
            link(&object, output, target, platform)
        }
        Backend::Cranelift => {
            if platform != Target::Linux64 || !platform.host() {
                return Err(
                    "the Cranelift reference requires x86-64 GNU/Linux output and host".into(),
                );
            }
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

fn link(object: &[u8], output: &Path, target: &str, platform: Target) -> Result<(), String> {
    let output = std::path::absolute(output).map_err(|err| format!("output path: {err}"))?;
    let parent = output
        .parent()
        .ok_or("output path has no parent directory")?;
    let temp = TemporaryDirectory::new(parent)?;
    let object_path = temp.0.join("program.o");
    let executable = temp.0.join(platform.executable());
    fs::write(&object_path, object)
        .map_err(|err| format!("write {}: {err}", object_path.display()))?;
    let driver = std::env::var_os("TICK_LINKER").unwrap_or_else(|| platform.driver().into());
    let mut command = Command::new(&driver);
    if let Some(sysroot) = std::env::var_os("TICK_SYSROOT") {
        command.arg("--sysroot").arg(sysroot);
    }
    command.arg(&object_path);
    match platform {
        Target::Windows64 | Target::Windows32 => {
            command.args(["-Wl,--nxcompat,--dynamicbase", "-static-libgcc"])
        }
        Target::Linux32 => command.args(["-no-pie", "-Wl,-z,noexecstack"]),
        _ => command.arg("-Wl,-z,noexecstack"),
    };
    let result = command.arg("-o").arg(&executable)
        .output()
        .map_err(|err| format!("run linker driver {driver:?} for {target}: {err}; install the target GCC toolchain or set TICK_LINKER to its driver"))?;
    if !result.status.success() {
        return Err(format!(
            "linker driver {driver:?} for {target} failed ({}): {}\ncheck the target CRT and libraries; set TICK_SYSROOT if they are in a separate sysroot",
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
        let _ = fs::remove_file(self.0.join("program.exe"));
        let _ = fs::remove_dir(&self.0);
    }
}
