use super::native::Data;
use super::{elf, x86::*};
use crate::ir::Ty;

const FLOAT_CAPACITY: i32 = 64;
const INTEGER_CAPACITY: i32 = 21;

pub(super) fn write(
    code: &mut Code,
    ty: Ty,
    value: i32,
    scratch: i32,
    data: &mut Data,
    relocs: &mut Vec<elf::Reloc>,
) -> Result<(), String> {
    // Each formatter leaves the byte pointer and count in fwrite's argument registers.
    match ty {
        Ty::Text => {
            code.load(RDI, RBP, value);
            code.load(RDX, RBP, value + 8);
        }
        Ty::Bool => {
            code.load(RAX, RBP, value);
            code.alu(0x85, RAX, RAX); // test rax, rax
            let is_false = code.jump(Some(0x4));
            address(code, RDI, b"true", data, relocs);
            code.imm(RDX, 4);
            let done = code.jump(None);
            code.patch(is_false, code.pos())?;
            address(code, RDI, b"false", data, relocs);
            code.imm(RDX, 5);
            code.patch(done, code.pos())?;
        }
        Ty::Int { signed, .. } => integer(code, signed, value, scratch)?,
        Ty::F32 | Ty::F64 => float(code, ty, value, scratch, data, relocs),
        Ty::Optional(_) => return Err("cannot print an optional value".into()),
        Ty::Void => return Err("cannot print a void value".into()),
    }

    code.imm(RSI, 1);
    relocs.push(elf::Reloc {
        offset: code.rip(RCX, true),
        target: elf::Target::Got("stdout"),
    });
    code.load(RCX, RCX, 0);
    call(code, "fwrite", relocs);
    Ok(())
}

fn integer(code: &mut Code, signed: bool, value: i32, scratch: i32) -> Result<(), String> {
    code.load(RAX, RBP, value);
    if signed {
        code.mov(R8, RAX);
        code.alu(0x85, RAX, RAX); // test rax, rax
        let nonnegative = code.jump(Some(0x9));
        // The signed minimum wraps to its unsigned magnitude.
        code.group(0xf7, RAX, 3); // neg rax
        code.patch(nonnegative, code.pos())?;
    }

    code.lea(RDI, RBP, scratch + INTEGER_CAPACITY);
    code.imm(RCX, 10);
    // Fill backwards at least once, including for zero.
    let digit = code.pos();
    code.alu(0x31, RDX, RDX); // xor rdx, rdx
    code.group(0xf7, RCX, 6); // div rcx
    code.raw(&[0x83, 0xc2, b'0']); // add edx, '0'
    code.group(0xff, RDI, 1); // dec rdi
    code.raw(&[0x88, 0x17]); // mov byte ptr [rdi], dl
    code.alu(0x85, RAX, RAX); // test rax, rax
    let more = code.jump(Some(0x5));
    code.patch(more, digit)?;

    if signed {
        code.alu(0x85, R8, R8); // test r8, r8
        let nonnegative = code.jump(Some(0x9));
        code.group(0xff, RDI, 1); // dec rdi
        code.raw(&[0xc6, 0x07, b'-']); // mov byte ptr [rdi], '-'
        code.patch(nonnegative, code.pos())?;
    }
    code.lea(RDX, RBP, scratch + INTEGER_CAPACITY);
    code.alu(0x29, RDX, RDI); // sub rdx, rdi
    Ok(())
}

fn float(
    code: &mut Code,
    ty: Ty,
    value: i32,
    scratch: i32,
    data: &mut Data,
    relocs: &mut Vec<elf::Reloc>,
) {
    let double = ty == Ty::F64;
    let (name, format) = if double {
        ("strfromd", &b"%.17g\0"[..])
    } else {
        ("strfromf", &b"%.9g\0"[..])
    };
    code.lea(RDI, RBP, scratch);
    code.imm(RSI, FLOAT_CAPACITY as u64);
    address(code, RDX, format, data, relocs);
    code.xmm_load(0, RBP, value, double);
    call(code, name, relocs);

    // Treat negative and truncated returns alike: write zero bytes.
    code.alu(0x31, RDX, RDX); // xor rdx, rdx
    code.raw(&[0x83, 0xf8, FLOAT_CAPACITY as u8]); // cmp eax, 64
    code.raw(&[0x0f, 0x42, 0xd0]); // cmovb edx, eax
    code.lea(RDI, RBP, scratch);
}

fn address(code: &mut Code, dst: u8, bytes: &[u8], data: &mut Data, relocs: &mut Vec<elf::Reloc>) {
    relocs.push(elf::Reloc {
        offset: code.rip(dst, false),
        target: elf::Target::Data(data.intern(bytes)),
    });
}

fn call(code: &mut Code, name: &'static str, relocs: &mut Vec<elf::Reloc>) {
    relocs.push(elf::Reloc {
        offset: code.call(),
        target: elf::Target::Call(name),
    });
}
