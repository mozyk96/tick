use crate::ir::{OptionalTy, Ty};

use super::elf;
use super::x86::{Code, R8, R9, RAX, RBP, RCX, RDI, RDX, RSI};

const INTEGER_ARGS: [u8; 6] = [RDI, RSI, RDX, RCX, R8, R9];
const INTEGER_RETURNS: [u8; 2] = [RAX, RDX];
const SSE_ARGS: u8 = 8;
const SLOT_BYTES: i32 = 8;
const FIRST_STACK_ARG: i32 = 16;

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
        Ty::Void => &[],
        Ty::Int { .. } | Ty::Bool => &[Int],
        Ty::F32 => &[F32],
        Ty::F64 => &[F64],
        Ty::Text | Ty::Optional(OptionalTy::Int { .. }) => &[Int, Int],
        Ty::Optional(OptionalTy::Text) => &[Int, Int, Int],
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
}

impl Arguments {
    fn new(hidden_return: bool) -> Self {
        Self {
            integer: usize::from(hidden_return),
            sse: 0,
            stack_bytes: 0,
        }
    }

    fn next(&mut self, class: Class) -> Location {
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

pub(super) fn incoming(code: &mut Code, params: &[Ty], locals: &[i32], sret: Option<i32>) {
    debug_assert_eq!(params.len(), locals.len());
    if let Some(slot) = sret {
        code.store(RBP, slot, RDI);
    }
    let mut arguments = Arguments::new(sret.is_some());
    for (&ty, &local) in params.iter().zip(locals) {
        for (part, &class) in parts(ty).iter().enumerate() {
            let slot = local + part as i32 * SLOT_BYTES;
            match arguments.next(class) {
                Location::Integer(reg) => code.store(RBP, slot, reg),
                Location::Sse(reg) => store_float(code, slot, reg, class),
                Location::Stack(offset) => {
                    code.load(RAX, RBP, FIRST_STACK_ARG + offset);
                    code.store(RBP, slot, RAX);
                }
            }
        }
    }
}

pub(super) fn call(
    code: &mut Code,
    args: &[(Class, i32)],
    ret: Ty,
    result: i32,
    target: elf::Target,
    relocs: &mut Vec<elf::Reloc>,
) -> Result<(), String> {
    // Leave room for rounding the outgoing stack area up to 16 bytes.
    if args.len() > ((i32::MAX - 15) / SLOT_BYTES) as usize {
        return Err("too many native call arguments".into());
    }
    let return_parts = parts(ret);
    let hidden_return = return_parts.len() > INTEGER_RETURNS.len();
    if hidden_return {
        code.lea(RDI, RBP, result);
    }

    let mut arguments = Arguments::new(hidden_return);
    let mut stack_slots = Vec::new();
    for &(class, slot) in args {
        match arguments.next(class) {
            Location::Integer(reg) => code.load(reg, RBP, slot),
            Location::Sse(reg) => code.xmm_load(reg, RBP, slot, class == Class::F64),
            Location::Stack(_) => stack_slots.push(slot),
        }
    }
    let stack_padding = arguments.stack_bytes % 16;
    code.adjust_stack(-stack_padding);
    for slot in stack_slots.into_iter().rev() {
        code.load(RAX, RBP, slot);
        code.push(RAX);
    }
    relocs.push(elf::Reloc {
        offset: code.call(),
        target,
    });
    code.adjust_stack(arguments.stack_bytes + stack_padding);

    if !hidden_return {
        for (part, &class) in return_parts.iter().enumerate() {
            let slot = result + part as i32 * SLOT_BYTES;
            match class {
                Class::Int => code.store(RBP, slot, INTEGER_RETURNS[part]),
                Class::F32 | Class::F64 => store_float(code, slot, 0, class),
            }
        }
    }
    Ok(())
}

pub(super) fn return_scalar(code: &mut Code, ret: Ty) {
    if matches!(ret, Ty::F32 | Ty::F64) {
        code.reg_to_xmm(0, RAX, ret == Ty::F64);
    }
}

pub(super) fn return_value(code: &mut Code, ret: Ty, result: i32, sret: Option<i32>) {
    let return_parts = parts(ret);
    if return_parts.len() > INTEGER_RETURNS.len() {
        let pointer = sret.expect("missing hidden native return pointer");
        code.load(RAX, RBP, pointer);
        for part in 0..return_parts.len() as i32 {
            let offset = part * SLOT_BYTES;
            code.load(RDX, RBP, result + offset);
            code.store(RAX, offset, RDX);
        }
    } else {
        for (part, &class) in return_parts.iter().enumerate() {
            let slot = result + part as i32 * SLOT_BYTES;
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
