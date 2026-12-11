use crate::ir::{OptionalTy, Ty};

use super::object::{Reloc, Target};
use super::x86::{Code, R8, R9, RAX, RBP, RCX, RDI, RDX, RSI, RSP};

const INTEGER_ARGS: [u8; 6] = [RDI, RSI, RDX, RCX, R8, R9];
const INTEGER_RETURNS: [u8; 2] = [RAX, RDX];
const SSE_ARGS: u8 = 8;
const SLOT_BYTES: i32 = 8;
const WIN_ARGS: [u8; 4] = [RCX, RDX, R8, R9];
pub(super) const SHADOW: i32 = 32;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Convention {
    SysV,
    Win64,
    SysV32,
    Win32,
}

impl Convention {
    pub fn hidden(self, ret: Ty) -> bool {
        parts(ret).len() > if self == Self::Win64 { 1 } else { 2 }
    }

    pub fn word(self) -> i32 {
        if self.is_32() { 4 } else { 8 }
    }

    pub fn is_32(self) -> bool {
        matches!(self, Self::SysV32 | Self::Win32)
    }

    fn hidden_register(self) -> u8 {
        if self == Self::Win64 { RCX } else { RDI }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Int,
    F32,
    F64,
}

pub(super) fn parts(ty: Ty) -> &'static [Class] {
    use Class::{F32, F64, Int};

    // Tick passes text views and optional values as independent scalar parts.
    match ty {
        Ty::Void
        | Ty::Bytes(_)
        | Ty::Array {
            access: crate::ir::ArrayAccess::Local,
            ..
        } => &[],
        Ty::Array { .. } => &[Int],
        Ty::Int { .. } | Ty::Bool | Ty::ByteRef { .. } => &[Int],
        Ty::F32 => &[F32],
        Ty::F64 => &[F64],
        Ty::Text | Ty::Optional(OptionalTy::Int { .. }) => &[Int, Int],
        Ty::Optional(_) | Ty::Record { .. } => {
            const PARTS: [Class; crate::ir::MAX_RECORD_WORDS as usize + 1] =
                [Class::Int; crate::ir::MAX_RECORD_WORDS as usize + 1];
            &PARTS[..usize::from(ty.words())]
        }
    }
}

enum Location {
    Integer(u8),
    Sse(u8),
    Stack(i32),
}

struct Arguments {
    integer: usize,
    sse: u8,
    stack_bytes: i32,
    abi: Convention,
}

impl Arguments {
    fn new(abi: Convention, hidden_return: bool) -> Self {
        Self {
            integer: usize::from(hidden_return),
            sse: 0,
            stack_bytes: match abi {
                Convention::Win64 => SHADOW,
                Convention::SysV32 | Convention::Win32 if hidden_return => 4,
                _ => 0,
            },
            abi,
        }
    }

    fn next(&mut self, class: Class) -> Location {
        if self.abi.is_32() {
            let offset = self.stack_bytes;
            self.stack_bytes += 4;
            return Location::Stack(offset);
        }
        if self.abi == Convention::Win64 {
            if let Some(&reg) = WIN_ARGS.get(self.integer) {
                let position = self.integer as u8;
                self.integer += 1;
                return match class {
                    Class::Int => Location::Integer(reg),
                    Class::F32 | Class::F64 => Location::Sse(position),
                };
            }
            let offset = self.stack_bytes;
            self.stack_bytes += SLOT_BYTES;
            return Location::Stack(offset);
        }
        match class {
            Class::Int if self.integer < INTEGER_ARGS.len() => {
                let reg = INTEGER_ARGS[self.integer];
                self.integer += 1;
                Location::Integer(reg)
            }
            Class::F32 | Class::F64 if self.sse < SSE_ARGS => {
                let reg = self.sse;
                self.sse += 1;
                Location::Sse(reg)
            }
            _ => {
                let offset = self.stack_bytes;
                self.stack_bytes += SLOT_BYTES;
                Location::Stack(offset)
            }
        }
    }
}

pub(super) fn incoming(
    code: &mut Code,
    abi: Convention,
    params: &[Ty],
    locals: &[i32],
    sret: Option<i32>,
) {
    debug_assert_eq!(params.len(), locals.len());
    if let Some(slot) = sret {
        let pointer = if abi.is_32() {
            code.load(RAX, RBP, 8);
            RAX
        } else {
            abi.hidden_register()
        };
        code.store(RBP, slot, pointer);
    }
    let mut arguments = Arguments::new(abi, sret.is_some());
    for (&ty, &local) in params.iter().zip(locals) {
        for (part, &class) in parts(ty).iter().enumerate() {
            let slot = local + part as i32 * abi.word();
            match arguments.next(class) {
                Location::Integer(reg) => code.store(RBP, slot, reg),
                Location::Sse(reg) => store_float(code, slot, reg, class),
                Location::Stack(offset) => {
                    code.load(RAX, RBP, 2 * abi.word() + offset);
                    code.store(RBP, slot, RAX);
                }
            }
        }
    }
}

pub(super) enum Destination {
    Frame(i32),
    Forward(i32),
}

pub(super) fn call(
    code: &mut Code,
    frame: &mut CallFrame,
    args: &[(Class, i32)],
    ret: Ty,
    result: Destination,
    target: Target,
    relocs: &mut Vec<Reloc>,
) -> Result<(), String> {
    // Leave room for rounding the outgoing stack area up to 16 bytes.
    if args.len() > ((i32::MAX - 15 - SHADOW) / SLOT_BYTES) as usize {
        return Err("too many native call arguments".into());
    }
    let return_parts = parts(ret);
    let hidden_return = frame.abi.hidden(ret);
    if hidden_return {
        let reg = if frame.abi.is_32() {
            RAX
        } else {
            frame.abi.hidden_register()
        };
        match result {
            Destination::Frame(slot) => code.lea(reg, RBP, slot),
            Destination::Forward(pointer) => code.load(reg, RBP, pointer),
        }
        if frame.abi.is_32() {
            code.store(RSP, 0, RAX);
        }
    }

    let fixed_stack = frame.abi != Convention::SysV;
    let mut arguments = Arguments::new(frame.abi, hidden_return);
    let mut stack_slots = Vec::new();
    for &(class, slot) in args {
        match arguments.next(class) {
            Location::Integer(reg) => code.load(reg, RBP, slot),
            Location::Sse(reg) => code.xmm_load(reg, RBP, slot, class == Class::F64),
            Location::Stack(offset) if fixed_stack => {
                code.load(RAX, RBP, slot);
                code.store(RSP, offset, RAX);
            }
            Location::Stack(_) => stack_slots.push(slot),
        }
    }
    let mut restore = 0;
    if fixed_stack {
        frame.outgoing = frame.outgoing.max(arguments.stack_bytes);
    } else {
        let padding = arguments.stack_bytes % 16;
        code.adjust_stack(-padding);
        for slot in stack_slots.into_iter().rev() {
            code.load(RAX, RBP, slot);
            code.push(RAX);
        }
        restore = arguments.stack_bytes + padding;
    }
    relocs.push(Reloc {
        offset: code.call(),
        target,
    });
    code.adjust_stack(restore);

    if !hidden_return {
        let Destination::Frame(result) = result else {
            unreachable!()
        };
        for (part, &class) in return_parts.iter().enumerate() {
            let slot = result + part as i32 * frame.abi.word();
            match class {
                Class::Int => code.store(RBP, slot, INTEGER_RETURNS[part]),
                Class::F32 | Class::F64 => store_float(code, slot, 0, class),
            }
        }
    }
    Ok(())
}

pub(super) struct CallFrame {
    pub abi: Convention,
    pub outgoing: i32,
}

impl CallFrame {
    pub fn new(abi: Convention) -> Self {
        // Windows native/runtime calls always have at least four home slots.
        Self {
            abi,
            outgoing: if abi != Convention::SysV { SHADOW } else { 0 },
        }
    }
}

pub(super) fn return_scalar(code: &mut Code, ret: Ty) {
    if matches!(ret, Ty::F32 | Ty::F64) {
        code.reg_to_xmm(0, RAX, ret == Ty::F64);
    }
}

pub(super) fn return_value(
    code: &mut Code,
    abi: Convention,
    ret: Ty,
    result: i32,
    sret: Option<i32>,
) {
    let return_parts = parts(ret);
    if let Some(pointer) = sret {
        code.load(RAX, RBP, pointer);
        for part in 0..return_parts.len() as i32 {
            let offset = part * abi.word();
            code.load(RDX, RBP, result + offset);
            code.store(RAX, offset, RDX);
        }
    } else {
        for (part, &class) in return_parts.iter().enumerate() {
            let slot = result + part as i32 * abi.word();
            match class {
                Class::Int => code.load(INTEGER_RETURNS[part], RBP, slot),
                Class::F32 | Class::F64 => {
                    code.xmm_load(0, RBP, slot, class == Class::F64);
                }
            }
        }
    }
}

fn store_float(code: &mut Code, slot: i32, reg: u8, class: Class) {
    // MOVD clears the high half of RAX so a register-passed f32 fills its slot.
    code.xmm_to_reg(RAX, reg, class == Class::F64);
    code.store(RBP, slot, RAX);
}
