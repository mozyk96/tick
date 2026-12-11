use super::{
    abi::Convention,
    object::{Data, Reloc, Target},
    x86::*,
};
use crate::ir::Ty;

const FLOAT_CAPACITY: i32 = 64;
const INTEGER_CAPACITY: i32 = 21;

pub(super) fn write(
    code: &mut Code,
    abi: Convention,
    ty: Ty,
    value: i32,
    scratch: i32,
    data: &mut Data,
    relocs: &mut Vec<Reloc>,
) -> Result<(), String> {
    if abi.is_32() {
        return write_i686(code, abi, ty, value, scratch, data, relocs);
    }
    let windows = abi == Convention::Win64;
    let bytes = if windows { R9 } else { RDI };
    // Each formatter leaves the byte pointer in `bytes` and count in RDX.
    match ty {
        Ty::Text => {
            code.load(bytes, RBP, value);
            code.load(RDX, RBP, value + 8);
        }
        Ty::Bool => {
            code.load(RAX, RBP, value);
            code.alu(0x85, RAX, RAX); // test rax, rax
            let is_false = code.jump(Some(0x4));
            address(code, bytes, b"true", data, relocs);
            code.imm(RDX, 4);
            let done = code.jump(None);
            code.patch(is_false, code.pos())?;
            address(code, bytes, b"false", data, relocs);
            code.imm(RDX, 5);
            code.patch(done, code.pos())?;
        }
        Ty::Int { signed, .. } => integer(code, signed, value, scratch, bytes)?,
        Ty::F32 | Ty::F64 => float(code, ty, value, scratch, bytes, data, relocs),
        Ty::Optional(_) => return Err("cannot print an optional value".into()),
        Ty::Void => return Err("cannot print a void value".into()),
        Ty::Bytes(_) | Ty::ByteRef { .. } => return Err("cannot print a buffer directly".into()),
    }

    if windows {
        write_windows(code, relocs);
    } else {
        fwrite_stdout(code, relocs);
    }
    Ok(())
}

fn fwrite_stdout(code: &mut Code, relocs: &mut Vec<Reloc>) {
    code.imm(RSI, 1);
    relocs.push(Reloc {
        offset: code.rip(RCX, true),
        target: Target::Got("stdout"),
    });
    code.load(RCX, RCX, 0);
    call(code, "fwrite", relocs);
}

pub(super) fn write_buffer(
    code: &mut Code,
    abi: Convention,
    slot: i32,
    indirect: bool,
    len: u32,
    relocs: &mut Vec<Reloc>,
) {
    if abi.is_32() {
        buffer_address(code, RAX, slot, indirect);
        code.store(RSP, 4, RAX);
        code.imm(RAX, len.into());
        code.store(RSP, 8, RAX);
        write_i686_bytes(code, abi, relocs);
    } else if abi == Convention::Win64 {
        buffer_address(code, R9, slot, indirect);
        code.imm(RDX, len.into());
        write_windows(code, relocs);
        code.norm(RAX, 32, false); // _write returns int
    } else {
        buffer_address(code, RDI, slot, indirect);
        code.imm(RDX, len.into());
        fwrite_stdout(code, relocs);
    }
    code.imm(RCX, len.into());
    code.alu(0x39, RAX, RCX);
    code.set(4, RAX);
}

pub(super) fn buffer_address(code: &mut Code, reg: u8, slot: i32, indirect: bool) {
    if indirect {
        code.load(reg, RBP, slot);
    } else {
        code.lea(reg, RBP, slot);
    }
}

pub(super) fn read_buffer(
    code: &mut Code,
    abi: Convention,
    slot: i32,
    indirect: bool,
    len: u32,
    relocs: &mut Vec<Reloc>,
) -> Result<(), String> {
    let windows = matches!(abi, Convention::Win32 | Convention::Win64);
    let mode_failed = if windows {
        if abi == Convention::Win32 {
            code.imm(RAX, 0);
            code.store(RSP, 0, RAX);
            code.imm(RAX, 0x8000);
            code.store(RSP, 4, RAX);
        } else {
            code.imm(RCX, 0);
            code.imm(RDX, 0x8000);
        }
        call(code, "_setmode", relocs);
        code.norm(RAX, 32, true);
        code.imm(RCX, u64::MAX);
        code.alu(0x39, RAX, RCX);
        Some(code.jump(Some(4)))
    } else {
        None
    };
    if abi.is_32() {
        code.imm(RAX, 0);
        code.store(RSP, 0, RAX);
        buffer_address(code, RAX, slot, indirect);
        code.store(RSP, 4, RAX);
        code.imm(RAX, len.into());
        code.store(RSP, 8, RAX);
    } else if abi == Convention::Win64 {
        code.imm(RCX, 0);
        buffer_address(code, RDX, slot, indirect);
        code.imm(R8, len.into());
    } else {
        code.imm(RDI, 0);
        buffer_address(code, RSI, slot, indirect);
        code.imm(RDX, len.into());
    }
    call(code, if windows { "_read" } else { "read" }, relocs);
    if abi == Convention::Win64 {
        code.norm(RAX, 32, true);
    }
    if let Some(failed) = mode_failed {
        code.patch(failed, code.pos())?;
    }
    Ok(())
}

fn write_windows(code: &mut Code, relocs: &mut Vec<Reloc>) {
    code.mov(R8, RDX); // unsigned count; source literals are bounded
    code.mov(RDX, R9);
    code.imm(RCX, 1);
    call(code, "_write", relocs);
}

pub(super) fn newline(code: &mut Code, abi: Convention, data: &mut Data, relocs: &mut Vec<Reloc>) {
    if abi.is_32() {
        let byte = code.absolute(RAX);
        relocs.push(Reloc {
            offset: byte,
            target: Target::Data(data.intern(b"\n")),
        });
        code.store(RSP, 4, RAX);
        code.imm(RAX, 1);
        code.store(RSP, 8, RAX);
        write_i686_bytes(code, abi, relocs);
        return;
    }
    if abi == Convention::Win64 {
        address(code, R9, b"\n", data, relocs);
        code.imm(RDX, 1);
        write_windows(code, relocs);
    } else {
        code.imm(RDI, u64::from(b'\n'));
        call(code, "putchar", relocs);
    }
}

fn syscall_name(abi: Convention, posix: &'static str, msvcrt: &'static str) -> &'static str {
    match abi {
        Convention::SysV | Convention::SysV32 => posix,
        Convention::Win64 => msvcrt,
        Convention::Win32 => posix,
    }
}

fn raw_call(code: &mut Code, name: &'static str, relocs: &mut Vec<Reloc>) {
    call(code, name, relocs);
}

// Path pointer stays in RCX; flags are in RAX. Returns the raw file descriptor.
pub(super) fn file_open_call(code: &mut Code, abi: Convention, relocs: &mut Vec<Reloc>) {
    let windows = matches!(abi, Convention::Win32 | Convention::Win64);
    let mode = if windows { 0x180 } else { 0o644 };
    let target = syscall_name(abi, "open", "_open");
    if abi.is_32() {
        code.store(RSP, 0, RCX);
        code.store(RSP, 4, RAX);
        code.imm(RAX, mode);
        code.store(RSP, 8, RAX);
    } else if abi == Convention::Win64 {
        code.mov(RDX, RAX);
        code.imm(R8, mode);
    } else {
        code.mov(RDI, RCX);
        code.mov(RSI, RAX);
        code.imm(RDX, mode);
    }
    raw_call(code, target, relocs);
    code.norm(RAX, 32, true);
}

pub(super) fn file_read_call(
    code: &mut Code,
    abi: Convention,
    slot: i32,
    indirect: bool,
    len: u32,
    relocs: &mut Vec<Reloc>,
) {
    let target = syscall_name(abi, "read", "_read");
    if abi.is_32() {
        code.store(RSP, 0, RAX);
        buffer_address(code, RAX, slot, indirect);
        code.store(RSP, 4, RAX);
        code.imm(RAX, len.into());
        code.store(RSP, 8, RAX);
    } else if abi == Convention::Win64 {
        code.mov(RCX, RAX);
        buffer_address(code, RDX, slot, indirect);
        code.imm(R8, len.into());
    } else {
        code.mov(RDI, RAX);
        buffer_address(code, RSI, slot, indirect);
        code.imm(RDX, len.into());
    }
    raw_call(code, target, relocs);
    code.norm(RAX, 32, true);
}

pub(super) fn file_write_call(
    code: &mut Code,
    abi: Convention,
    slot: i32,
    indirect: bool,
    len: u32,
    relocs: &mut Vec<Reloc>,
) {
    let target = syscall_name(abi, "write", "_write");
    if abi.is_32() {
        code.store(RSP, 0, RAX);
        buffer_address(code, RAX, slot, indirect);
        code.store(RSP, 4, RAX);
        code.imm(RAX, len.into());
        code.store(RSP, 8, RAX);
    } else if abi == Convention::Win64 {
        code.mov(RCX, RAX);
        buffer_address(code, RDX, slot, indirect);
        code.imm(R8, len.into());
    } else {
        code.mov(RDI, RAX);
        buffer_address(code, RSI, slot, indirect);
        code.imm(RDX, len.into());
    }
    raw_call(code, target, relocs);
    code.norm(RAX, 32, true);
}

pub(super) fn file_close_call(code: &mut Code, abi: Convention, relocs: &mut Vec<Reloc>) {
    let target = syscall_name(abi, "close", "_close");
    if abi.is_32() {
        code.store(RSP, 0, RAX);
    } else if abi == Convention::Win64 {
        code.mov(RCX, RAX);
    } else {
        code.mov(RDI, RAX);
    }
    raw_call(code, target, relocs);
    code.norm(RAX, 32, true);
}

pub(super) fn init_windows(code: &mut Code, relocs: &mut Vec<Reloc>) {
    if code.mode32 {
        code.imm(RAX, 1);
        code.store(RSP, 0, RAX);
        code.imm(RAX, 0x8000);
        code.store(RSP, 4, RAX);
    } else {
        code.imm(RCX, 1);
        code.imm(RDX, 0x8000); // _O_BINARY: preserve LF and embedded NULs
    }
    call(code, "_setmode", relocs);
}

fn write_i686_bytes(code: &mut Code, abi: Convention, relocs: &mut Vec<Reloc>) {
    code.imm(RAX, 1);
    code.store(RSP, 0, RAX);
    call(
        code,
        if abi == Convention::Win32 {
            "_write"
        } else {
            "write"
        },
        relocs,
    );
}

fn write_i686(
    code: &mut Code,
    abi: Convention,
    ty: Ty,
    value: i32,
    scratch: i32,
    data: &mut Data,
    relocs: &mut Vec<Reloc>,
) -> Result<(), String> {
    match ty {
        Ty::Text => {
            code.load(RAX, RBP, value);
            code.load(RDX, RBP, value + 4);
        }
        Ty::Bool => {
            code.load(RAX, RBP, value);
            code.alu(0x85, RAX, RAX);
            let is_false = code.jump(Some(4));
            address(code, RAX, b"true", data, relocs);
            code.imm(RDX, 4);
            let done = code.jump(None);
            code.patch(is_false, code.pos())?;
            address(code, RAX, b"false", data, relocs);
            code.imm(RDX, 5);
            code.patch(done, code.pos())?;
        }
        Ty::Int { .. } | Ty::F32 => {
            let format = match ty {
                Ty::F32 => b"%.9g\0".as_slice(),
                Ty::Int { signed: true, .. } => b"%d\0".as_slice(),
                _ => b"%u\0".as_slice(),
            };
            code.lea(RAX, RBP, scratch);
            code.store(RSP, 0, RAX);
            code.imm(RAX, FLOAT_CAPACITY as u64);
            code.store(RSP, 4, RAX);
            address(code, RAX, format, data, relocs);
            code.store(RSP, 8, RAX);
            if ty == Ty::F32 {
                code.xmm_load(0, RBP, value, false);
                code.f32_to_f64(0);
                code.xmm_store(RSP, 12, 0, true);
            } else {
                code.load(RAX, RBP, value);
                code.store(RSP, 12, RAX);
            }
            call(
                code,
                if abi == Convention::Win32 {
                    "__mingw_snprintf"
                } else {
                    "snprintf"
                },
                relocs,
            );
            code.alu(0x31, RDX, RDX);
            code.raw(&[0x83, 0xf8, FLOAT_CAPACITY as u8, 0x0f, 0x42, 0xd0]);
            code.lea(RAX, RBP, scratch);
        }
        _ => return Err("cannot print this value on i686".into()),
    }
    code.store(RSP, 4, RAX);
    code.store(RSP, 8, RDX);
    write_i686_bytes(code, abi, relocs);
    Ok(())
}

fn integer(
    code: &mut Code,
    signed: bool,
    value: i32,
    scratch: i32,
    bytes: u8,
) -> Result<(), String> {
    code.load(RAX, RBP, value);
    if signed {
        code.mov(R8, RAX);
        code.alu(0x85, RAX, RAX); // test rax, rax
        let nonnegative = code.jump(Some(0x9));
        // The signed minimum wraps to its unsigned magnitude.
        code.group(0xf7, RAX, 3); // neg rax
        code.patch(nonnegative, code.pos())?;
    }

    code.lea(bytes, RBP, scratch + INTEGER_CAPACITY);
    code.imm(RCX, 10);
    // Fill backwards at least once, including for zero.
    let digit = code.pos();
    code.alu(0x31, RDX, RDX); // xor rdx, rdx
    code.group(0xf7, RCX, 6); // div rcx
    code.raw(&[0x83, 0xc2, b'0']); // add edx, '0'
    code.group(0xff, bytes, 1); // dec
    code.store_byte(bytes, RDX);
    code.alu(0x85, RAX, RAX); // test rax, rax
    let more = code.jump(Some(0x5));
    code.patch(more, digit)?;

    if signed {
        code.alu(0x85, R8, R8); // test r8, r8
        let nonnegative = code.jump(Some(0x9));
        code.group(0xff, bytes, 1); // dec
        code.store_byte_imm(bytes, b'-');
        code.patch(nonnegative, code.pos())?;
    }
    code.lea(RDX, RBP, scratch + INTEGER_CAPACITY);
    code.alu(0x29, RDX, bytes); // end - start
    Ok(())
}

fn float(
    code: &mut Code,
    ty: Ty,
    value: i32,
    scratch: i32,
    bytes: u8,
    data: &mut Data,
    relocs: &mut Vec<Reloc>,
) {
    let double = ty == Ty::F64;
    let format = if double {
        b"%.17g\0".as_slice()
    } else {
        b"%.9g\0".as_slice()
    };
    if bytes == R9 {
        code.lea(RCX, RBP, scratch);
        code.imm(RDX, FLOAT_CAPACITY as u64);
        address(code, R8, format, data, relocs);
        code.xmm_load(3, RBP, value, double);
        if !double {
            code.f32_to_f64(3);
        }
        // Windows variadic FP arguments use both XMM and integer registers.
        code.xmm_to_reg(R9, 3, true);
        call(code, "__mingw_snprintf", relocs);
    } else {
        code.lea(RDI, RBP, scratch);
        code.imm(RSI, FLOAT_CAPACITY as u64);
        address(code, RDX, format, data, relocs);
        code.xmm_load(0, RBP, value, double);
        call(code, if double { "strfromd" } else { "strfromf" }, relocs);
    }

    // Treat negative and truncated returns alike: write zero bytes.
    code.alu(0x31, RDX, RDX); // xor rdx, rdx
    code.raw(&[0x83, 0xf8, FLOAT_CAPACITY as u8]); // cmp eax, 64
    code.raw(&[0x0f, 0x42, 0xd0]); // cmovb edx, eax
    code.lea(bytes, RBP, scratch);
}

fn address(code: &mut Code, dst: u8, bytes: &[u8], data: &mut Data, relocs: &mut Vec<Reloc>) {
    relocs.push(Reloc {
        offset: if code.mode32 {
            code.absolute(dst)
        } else {
            code.rip(dst, false)
        },
        target: Target::Data(data.intern(bytes)),
    });
}

fn call(code: &mut Code, name: &'static str, relocs: &mut Vec<Reloc>) {
    relocs.push(Reloc {
        offset: code.call(),
        target: Target::Call(name),
    });
}
