//! x86-64 compatibility ceilings and independent instruction-selection policy.

#[derive(Clone, Copy)]
pub(super) struct Cpu {
    pub sse41: bool,
    pub avx: bool,
    pub bmi1: bool,
    pub bmi2: bool,
    pub avx512dq_vl: bool,
    pub tune: Tune,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tune {
    Generic,
    Zen3,
}

pub(super) const CPU_NAMES: &str =
    "generic, native, x86-64-v1, x86-64-v2, x86-64-v3, x86-64-v4 or znver3";

impl Cpu {
    pub fn i686(name: &str) -> Result<Self, String> {
        match name {
            "generic" | "i686" => Self::select("generic"),
            "native" => {
                let cpu = native()?;
                // The i686 selector uses legacy SSE2 scalar operations and
                // optionally the 32-bit BMI forms, never EVEX or XMM8+.
                Ok(Self {
                    bmi1: cpu.bmi1,
                    bmi2: cpu.bmi2,
                    ..Self::select("generic")?
                })
            }
            _ => Err(format!(
                "unsupported CPU {name:?} for i686; use generic, i686 or native"
            )),
        }
    }

    pub fn select(name: &str) -> Result<Self, String> {
        let level = match name {
            "generic" | "x86-64-v1" => 1,
            "x86-64-v2" => 2,
            "x86-64-v3" | "znver3" => 3,
            "x86-64-v4" => 4,
            "native" => return native(),
            _ => return Err(format!("unsupported CPU {name:?}; expected {CPU_NAMES}")),
        };
        Ok(Self {
            sse41: level >= 2,
            avx: level >= 3,
            bmi1: level >= 3,
            bmi2: level >= 3,
            avx512dq_vl: level >= 4,
            tune: if name == "znver3" {
                Tune::Zen3
            } else {
                Tune::Generic
            },
        })
    }
}

#[cfg(target_arch = "x86_64")]
pub(super) fn validate_execution(name: &str) -> Result<(), String> {
    use std::arch::{is_x86_feature_detected as has, x86_64::__cpuid};
    let level = match name {
        "x86-64-v2" => 2,
        "x86-64-v3" | "znver3" => 3,
        "x86-64-v4" => 4,
        _ => return Ok(()), // generic/v1 or runtime detection, already validated
    };
    let lahf = __cpuid(0x8000_0000).eax >= 0x8000_0001 && (__cpuid(0x8000_0001).ecx & 1) != 0;
    let v2 = lahf
        && has!("cmpxchg16b")
        && has!("sse3")
        && has!("ssse3")
        && has!("sse4.1")
        && has!("sse4.2")
        && has!("popcnt");
    let v3 = has!("avx")
        && has!("avx2")
        && has!("bmi1")
        && has!("bmi2")
        && has!("f16c")
        && has!("fma")
        && has!("lzcnt")
        && has!("movbe");
    let v4 = has!("avx512f")
        && has!("avx512bw")
        && has!("avx512cd")
        && has!("avx512dq")
        && has!("avx512vl");
    if !v2 || level >= 3 && !v3 || level == 4 && !v4 {
        return Err(format!(
            "host CPU or OS vector state does not meet {name}; use --cpu native or build without running"
        ));
    }
    Ok(())
}

#[cfg(not(target_arch = "x86_64"))]
pub(super) fn validate_execution(_: &str) -> Result<(), String> {
    Err("cannot execute x86-64 output on this compiler host".into())
}

#[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
fn native() -> Result<Cpu, String> {
    use std::arch::is_x86_feature_detected as has;
    #[cfg(target_arch = "x86")]
    use std::arch::x86::__cpuid;
    #[cfg(target_arch = "x86_64")]
    use std::arch::x86_64::__cpuid;

    let vendor = __cpuid(0);
    let sig = __cpuid(1).eax;
    let family = (sig >> 8) & 0xf;
    let family = family + if family == 0xf { (sig >> 20) & 0xff } else { 0 };
    let model = ((sig >> 12) & 0xf0) | ((sig >> 4) & 0xf);
    // Vermeer, Milan and Cezanne/Barcelo. Family 19h also includes Zen 4.
    let zen3 = vendor.ebx.to_le_bytes() == *b"Auth"
        && vendor.edx.to_le_bytes() == *b"enti"
        && vendor.ecx.to_le_bytes() == *b"cAMD"
        && family == 0x19
        && matches!(model, 0x01 | 0x21 | 0x50);
    // std's feature detector gates AVX on OSXSAVE and XCR0 (XMM/YMM),
    // and AVX-512 on opmask, ZMM_Hi256 and Hi16_ZMM state as well.
    Ok(Cpu {
        sse41: has!("sse4.1"),
        avx: has!("avx"),
        bmi1: has!("bmi1"),
        bmi2: has!("bmi2"),
        avx512dq_vl: has!("avx512f") && has!("avx512dq") && has!("avx512vl"),
        tune: if zen3 { Tune::Zen3 } else { Tune::Generic },
    })
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
fn native() -> Result<Cpu, String> {
    Err("--cpu native for x86-64 requires an x86-64 compiler host; select an explicit CPU".into())
}
