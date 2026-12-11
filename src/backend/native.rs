//! Direct instruction selection from verified Tick CFGs.
use super::{abi, elf, runtime, x86::*};
use crate::ir::{Expr, Function, Kind, Op, Program, Term, Ty};
use crate::syntax::{Bin, Un};
use std::collections::HashMap;

const O: u8 = 0;
const B: u8 = 2;
const E: u8 = 4;
const NE: u8 = 5;
const BE: u8 = 6;
const A: u8 = 7;
const P: u8 = 10;
const NP: u8 = 11;
const L: u8 = 12;
const GE: u8 = 13;
const LE: u8 = 14;
const G: u8 = 15;

#[derive(Default)]
pub(super) struct Data {
    bytes: Vec<u8>,
    offsets: HashMap<Vec<u8>, usize>,
}

impl Data {
    pub(super) fn intern(&mut self, bytes: &[u8]) -> usize {
        if let Some(&offset) = self.offsets.get(bytes) {
            return offset;
        }
        let offset = self.bytes.len();
        self.bytes
            .extend_from_slice(if bytes.is_empty() { &[0] } else { bytes });
        self.offsets.insert(bytes.to_vec(), offset);
        offset
    }
}

pub(super) fn object(program: &Program) -> Result<Vec<u8>, String> {
    let entry = program
        .functions
        .get(program.entry)
        .ok_or("program has no entry")?;
    if !entry.params.is_empty() || !matches!(entry.ret, Ty::Void | crate::ir::I32) {
        return Err("entry function must take no parameters and return void or i32".into());
    }
    let mut code = Code::default();
    let mut data = Data::default();
    let mut relocs = Vec::new();
    let mut symbols = Vec::with_capacity(program.functions.len());
    for function in &program.functions {
        let start = code.pos();
        Lower {
            code: &mut code,
            data: &mut data,
            relocs: &mut relocs,
            locals: Vec::new(),
            used: 0,
            high_water: 0,
            held: 0,
        }
        .function(function)
        .map_err(|err| format!("function {}: {err}", function.name))?;
        symbols.push((start, code.pos() - start));
    }
    let start = code.pos();
    code.push(RBP);
    code.mov(RBP, RSP);
    relocs.push(elf::Reloc {
        offset: code.call(),
        target: elf::Target::Function(program.entry),
    });
    if entry.ret == Ty::Void {
        code.alu(0x31, RAX, RAX);
    }
    code.leave_ret();
    elf::object(
        &code.bytes,
        &data.bytes,
        &symbols,
        (start, code.pos() - start),
        &relocs,
    )
}

struct Lower<'a> {
    code: &'a mut Code,
    data: &'a mut Data,
    relocs: &'a mut Vec<elf::Reloc>,
    locals: Vec<i32>,
    used: i32,
    high_water: i32,
    held: usize,
}

// These caller-saved registers are reserved for live left operands. Limit
// register residence to subtrees lowered without a call or runtime helper.
const TEMP_REGS: [u8; 2] = [R10, R11];

fn straight_scalar(expr: &Expr) -> bool {
    match &expr.kind {
        Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::Local(_) => true,
        Kind::Unary(_, arg) | Kind::Convert(arg) => straight_scalar(arg),
        Kind::Binary(_, lhs, rhs) => straight_scalar(lhs) && straight_scalar(rhs),
        _ => false,
    }
}

impl Lower<'_> {
    fn slots(&mut self, bytes: i32) -> Result<i32, String> {
        self.used = self
            .used
            .checked_add(bytes)
            .filter(|n| *n <= i32::MAX - 15)
            .ok_or("native stack frame exceeds encodable size")?;
        self.high_water = self.high_water.max(self.used);
        Ok(-self.used)
    }

    fn value_slot(&mut self, ty: Ty) -> Result<i32, String> {
        self.slots(8 * abi::parts(ty).len() as i32)
    }

    fn function(mut self, function: &Function) -> Result<(), String> {
        for &ty in &function.locals {
            let slot = self.value_slot(ty)?;
            self.locals.push(slot);
        }
        let sret = (abi::parts(function.ret).len() > 2)
            .then(|| self.slots(8))
            .transpose()?;
        let permanent = self.used;
        let frame = self.code.prologue();
        abi::incoming(
            self.code,
            &function.params,
            &self.locals[..function.params.len()],
            sret,
        );
        let mut labels = Vec::new();
        let mut branches = Vec::new();
        for (index, block) in function.blocks.iter().enumerate() {
            labels.push(self.code.pos());
            for op in &block.ops {
                match op {
                    Op::Set(local, expr) => self.expr(expr, self.locals[*local])?,
                    Op::Eval(expr) => {
                        let dest = self.value_slot(expr.ty)?;
                        self.expr(expr, dest)?;
                    }
                }
                self.used = permanent;
            }
            match &block.end {
                Term::Jump(target) => {
                    if *target != index + 1 {
                        branches.push((self.code.jump(None), *target));
                    }
                }
                Term::Branch(cond, yes, no) => {
                    self.scalar(cond)?;
                    self.code.alu(0x85, RAX, RAX);
                    if *yes == index + 1 {
                        branches.push((self.code.jump(Some(E)), *no));
                    } else {
                        branches.push((self.code.jump(Some(NE)), *yes));
                        if *no != index + 1 {
                            branches.push((self.code.jump(None), *no));
                        }
                    }
                }
                Term::Return(expr) => {
                    if let Some(expr) = expr {
                        if abi::parts(expr.ty).len() == 1 {
                            self.scalar(expr)?;
                            abi::return_scalar(self.code, function.ret);
                        } else {
                            let result = self.value_slot(expr.ty)?;
                            self.expr(expr, result)?;
                            abi::return_value(self.code, function.ret, result, sret);
                        }
                    }
                    self.code.leave_ret();
                }
                Term::Unreachable => self.code.trap(),
            }
            self.used = permanent;
        }
        for (offset, target) in branches {
            self.code.patch(offset, labels[target])?;
        }
        self.code.finish_frame(frame, (self.high_water + 15) & !15);
        Ok(())
    }

    fn copy(&mut self, source: i32, dest: i32, count: usize) {
        if source != dest {
            for part in 0..count as i32 {
                self.load(RAX, source + part * 8);
                self.store(dest + part * 8, RAX);
            }
        }
    }

    fn load(&mut self, reg: u8, offset: i32) {
        self.code.load(reg, RBP, offset);
    }

    fn store(&mut self, offset: i32, reg: u8) {
        self.code.store(RBP, offset, reg);
    }

    fn here(&mut self, offset: usize) -> Result<(), String> {
        self.code.patch(offset, self.code.pos())
    }

    fn expr(&mut self, expr: &Expr, dest: i32) -> Result<(), String> {
        let saved = self.used;
        self.emit_slot(expr, dest)?;
        self.used = saved;
        Ok(())
    }

    fn emit_slot(&mut self, expr: &Expr, dest: i32) -> Result<(), String> {
        let count = abi::parts(expr.ty).len();
        match &expr.kind {
            Kind::Text(text) => {
                let address = self.code.rip(RAX, false);
                let offset = self.data.intern(text.as_bytes());
                self.relocs.push(elf::Reloc {
                    offset: address,
                    target: elf::Target::Data(offset),
                });
                self.store(dest, RAX);
                self.code.imm(RAX, text.len() as u64);
                self.store(dest + 8, RAX);
            }
            Kind::Local(index) => self.copy(self.locals[*index], dest, count),
            Kind::None => {
                self.code.alu(0x31, RAX, RAX);
                for part in 0..count as i32 {
                    self.store(dest + part * 8, RAX);
                }
            }
            Kind::Some(value) => {
                self.expr(value, dest + 8)?;
                self.code.imm(RAX, 1);
                self.store(dest, RAX);
            }
            Kind::IsSome(option) | Kind::Payload(option) => {
                let source = if let Kind::Local(index) = option.kind {
                    self.locals[index]
                } else {
                    let slot = self.value_slot(option.ty)?;
                    self.expr(option, slot)?;
                    slot
                };
                let payload = matches!(expr.kind, Kind::Payload(_));
                self.copy(source + i32::from(payload) * 8, dest, count);
            }
            Kind::Select(cond, yes, no) => {
                self.scalar(cond)?;
                self.code.alu(0x85, RAX, RAX);
                let otherwise = self.code.jump(Some(E));
                self.expr(yes, dest)?;
                let done = self.code.jump(None);
                self.here(otherwise)?;
                self.expr(no, dest)?;
                self.here(done)?;
            }
            Kind::Call(index, args) => {
                let mut slots = Vec::new();
                for arg in args {
                    let slot = self.value_slot(arg.ty)?;
                    self.expr(arg, slot)?;
                    slots.extend(
                        abi::parts(arg.ty)
                            .iter()
                            .enumerate()
                            .map(|(part, &class)| (class, slot + 8 * part as i32)),
                    );
                }
                abi::call(
                    self.code,
                    &slots,
                    expr.ty,
                    dest,
                    elf::Target::Function(*index),
                    self.relocs,
                )?;
            }
            Kind::Print(parts) => {
                let scratch = self.slots(64)?;
                let part_base = self.used;
                for part in parts {
                    let value = self.value_slot(part.ty)?;
                    self.expr(part, value)?;
                    runtime::write(self.code, part.ty, value, scratch, self.data, self.relocs)?;
                    self.used = part_base;
                }
                self.code.imm(RDI, u64::from(b'\n'));
                self.relocs.push(elf::Reloc {
                    offset: self.code.call(),
                    target: elf::Target::Call("putchar"),
                });
            }
            Kind::Checked(op, lhs, rhs) => self.checked(*op, lhs, rhs, dest)?,
            Kind::Int(_)
            | Kind::Float(_)
            | Kind::Bool(_)
            | Kind::Convert(_)
            | Kind::Unary(_, _)
            | Kind::Binary(_, _, _) => {
                self.scalar(expr)?;
                self.store(dest, RAX);
            }
        }
        Ok(())
    }

    // Values live in a fixed accumulator at expression boundaries. An atomic
    // RHS can use RCX directly; more complex operands may need live temporaries.
    fn leaf(&mut self, expr: &Expr, reg: u8) -> bool {
        let bits = match expr.kind {
            Kind::Int(value) => {
                let Ty::Int { bits, signed } = expr.ty else {
                    unreachable!()
                };
                let shift = 64 - bits;
                let shifted = (value as u64) << shift;
                if signed {
                    ((shifted as i64) >> shift) as u64
                } else {
                    shifted >> shift
                }
            }
            Kind::Float(value) if expr.ty == Ty::F32 => u64::from((value as f32).to_bits()),
            Kind::Float(value) => value.to_bits(),
            Kind::Bool(value) => u64::from(value),
            Kind::Local(index) => {
                self.load(reg, self.locals[index]);
                return true;
            }
            _ => return false,
        };
        self.code.imm(reg, bits);
        true
    }

    fn scalar(&mut self, expr: &Expr) -> Result<(), String> {
        let saved = self.used;
        if !self.leaf(expr, RAX) {
            self.compute(expr)?;
        }
        self.used = saved;
        Ok(())
    }

    fn normalize(&mut self, reg: u8, ty: Ty) {
        if let Ty::Int { bits, signed } = ty {
            self.code.norm(reg, u16::from(bits), signed);
        }
    }

    fn operands(&mut self, lhs: &Expr, rhs: &Expr) -> Result<(), String> {
        self.scalar(lhs)?;
        if !self.leaf(rhs, RCX) {
            if let Some(&reg) = TEMP_REGS.get(self.held).filter(|_| straight_scalar(rhs)) {
                self.code.mov(reg, RAX);
                self.held += 1;
                self.scalar(rhs)?;
                self.held -= 1;
                self.code.mov(RCX, RAX);
                self.code.mov(RAX, reg);
            } else {
                let spill = self.slots(8)?;
                self.store(spill, RAX);
                self.scalar(rhs)?;
                self.code.mov(RCX, RAX);
                self.load(RAX, spill);
            }
        }
        Ok(())
    }

    fn compute(&mut self, expr: &Expr) -> Result<(), String> {
        match &expr.kind {
            Kind::Convert(arg) => {
                self.scalar(arg)?;
                self.normalize(RAX, expr.ty);
            }
            Kind::Unary(op, arg) => {
                self.scalar(arg)?;
                match (op, arg.ty) {
                    (Un::Neg, Ty::F32 | Ty::F64) => {
                        self.code
                            .imm(RCX, if arg.ty == Ty::F32 { 1 << 31 } else { 1 << 63 });
                        self.code.alu(0x31, RAX, RCX);
                    }
                    (Un::Neg, _) => self.code.group(0xf7, RAX, 3),
                    (Un::BitNot, _) => self.code.group(0xf7, RAX, 2),
                    (Un::Not, _) => {
                        self.code.alu(0x85, RAX, RAX);
                        self.code.set(E, RAX);
                    }
                }
                self.normalize(RAX, expr.ty);
            }
            Kind::Binary(op @ (Bin::And | Bin::Or), lhs, rhs) => {
                self.scalar(lhs)?;
                self.code.alu(0x85, RAX, RAX);
                let shortcut = self.code.jump(Some(if *op == Bin::And { E } else { NE }));
                self.scalar(rhs)?;
                self.here(shortcut)?;
            }
            Kind::Binary(op @ (Bin::Shl | Bin::Shr), lhs, rhs)
                if matches!(rhs.kind, Kind::Int(_)) =>
            {
                let Kind::Int(count) = rhs.kind else {
                    unreachable!()
                };
                let Ty::Int { signed, .. } = lhs.ty else {
                    unreachable!()
                };
                self.scalar(lhs)?;
                self.code.shift_imm(
                    RAX,
                    match (*op, signed) {
                        (Bin::Shl, _) => 4,
                        (_, true) => 7,
                        _ => 5,
                    },
                    count as u8,
                );
                self.normalize(RAX, expr.ty);
            }
            Kind::Binary(op, lhs, rhs) => {
                self.operands(lhs, rhs)?;
                if matches!(lhs.ty, Ty::F32 | Ty::F64) {
                    self.float(*op, lhs.ty == Ty::F64)?;
                } else {
                    self.integer(*op, lhs.ty)?;
                    self.normalize(RAX, expr.ty);
                }
            }
            Kind::Call(..) | Kind::Select(..) | Kind::IsSome(_) | Kind::Payload(_) => {
                let slot = self.value_slot(expr.ty)?;
                self.expr(expr, slot)?;
                self.load(RAX, slot);
            }
            _ => return Err("expected a scalar IR expression".into()),
        }
        Ok(())
    }

    fn integer(&mut self, op: Bin, ty: Ty) -> Result<(), String> {
        use Bin::*;
        let signed = matches!(ty, Ty::Int { signed: true, .. });
        match op {
            Add => self.code.alu(0x01, RAX, RCX),
            Sub => self.code.alu(0x29, RAX, RCX),
            Mul => self.code.imul(RAX, RCX),
            Div | Rem => self.divide(op, signed),
            BitAnd => self.code.alu(0x21, RAX, RCX),
            BitOr => self.code.alu(0x09, RAX, RCX),
            BitXor => self.code.alu(0x31, RAX, RCX),
            Shl => self.code.group(0xd3, RAX, 4),
            Shr => self.code.group(0xd3, RAX, if signed { 7 } else { 5 }),
            Eq | Ne | Lt | Le | Gt | Ge => {
                self.code.alu(0x39, RAX, RCX);
                let condition = match (op, signed) {
                    (Eq, _) => E,
                    (Ne, _) => NE,
                    (Lt, true) => L,
                    (Le, true) => LE,
                    (Gt, true) => G,
                    (Ge, true) => GE,
                    (Lt, false) => B,
                    (Le, false) => BE,
                    (Gt, false) => A,
                    (Ge, false) => 3, // above or equal
                    _ => unreachable!(),
                };
                self.code.set(condition, RAX);
            }
            _ => return Err("unsupported integer operator".into()),
        }
        Ok(())
    }

    fn divide(&mut self, op: Bin, signed: bool) {
        if signed {
            self.code.cqo();
        } else {
            self.code.alu(0x31, RDX, RDX);
        }
        self.code.group(0xf7, RCX, if signed { 7 } else { 6 });
        if op == Bin::Rem {
            self.code.mov(RAX, RDX);
        }
    }

    fn float(&mut self, op: Bin, double: bool) -> Result<(), String> {
        use Bin::*;
        self.code.reg_to_xmm(0, RAX, double);
        self.code.reg_to_xmm(1, RCX, double);
        match op {
            Add | Sub | Mul | Div => {
                let opcode = match op {
                    Add => 0x58,
                    Sub => 0x5c,
                    Mul => 0x59,
                    _ => 0x5e,
                };
                self.code.fp(opcode, 0, 1, double);
                self.code.xmm_to_reg(RAX, 0, double);
            }
            Eq | Ne | Lt | Le | Gt | Ge => {
                // Compare reversed for < and <= so unordered is false with JA/JAE.
                if matches!(op, Lt | Le) {
                    self.code.fp_cmp(1, 0, double);
                } else {
                    self.code.fp_cmp(0, 1, double);
                }
                match op {
                    Eq | Ne => {
                        self.code.set(if op == Eq { E } else { NE }, RAX);
                        self.code.set(if op == Eq { NP } else { P }, RCX);
                        self.code.alu(if op == Eq { 0x21 } else { 0x09 }, RAX, RCX);
                    }
                    Lt | Gt => self.code.set(A, RAX),
                    _ => self.code.set(3, RAX),
                }
            }
            _ => return Err("unsupported floating-point operator".into()),
        }
        Ok(())
    }

    fn checked(&mut self, op: Bin, lhs: &Expr, rhs: &Expr, dest: i32) -> Result<(), String> {
        use Bin::*;
        let Ty::Int { bits, signed } = lhs.ty else {
            return Err("checked arithmetic requires an integer".into());
        };
        self.operands(lhs, rhs)?;
        let mut failures = Vec::new();
        if matches!(op, Div | Rem) {
            self.code.alu(0x85, RCX, RCX);
            failures.push(self.code.jump(Some(E)));
            if signed {
                self.code.imm(RDX, (i64::MIN >> (64 - bits)) as u64);
                self.code.alu(0x39, RAX, RDX);
                let safe = self.code.jump(Some(NE));
                self.code.imm(RDX, u64::MAX);
                self.code.alu(0x39, RCX, RDX);
                failures.push(self.code.jump(Some(E)));
                self.here(safe)?;
            }
            self.divide(op, signed);
        } else if matches!(op, Add | Sub | Mul) {
            if op == Mul && !signed && bits == 64 {
                self.code.group(0xf7, RCX, 4); // unsigned full product; CF iff high half != 0
            } else {
                self.integer(op, lhs.ty)?;
            }
            if bits == 64 {
                failures.push(self.code.jump(Some(if signed { O } else { B })));
            } else {
                self.code.mov(RDX, RAX);
                self.normalize(RAX, lhs.ty);
                self.code.alu(0x39, RAX, RDX);
                failures.push(self.code.jump(Some(NE)));
            }
        } else {
            return Err("unsupported checked operator".into());
        }
        self.store(dest + 8, RAX);
        self.code.imm(RAX, 1);
        let done = self.code.jump(None);
        for failure in failures {
            self.here(failure)?;
        }
        self.code.alu(0x31, RAX, RAX);
        self.store(dest + 8, RAX);
        self.here(done)?;
        self.store(dest, RAX);
        Ok(())
    }
}
