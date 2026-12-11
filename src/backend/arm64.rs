//! Armv8-A selection and Linux AAPCS64 lowering from verified Tick IR.
use super::{
    a64::*,
    abi::{self, Class},
    division, elf,
    object::{Data, Reloc, Target},
    slp,
};
use crate::{
    ir::{Expr, Function, Kind, Op, Program, Term, Ty},
    syntax::{Bin, Un},
    technology::{Report, Technologies, Technology},
};

const A: u8 = 9;
const B: u8 = 10;
const C: u8 = 11;
const EQ: u8 = 0;
const NE: u8 = 1;

pub(super) fn object(
    program: &Program,
    selected: Technologies,
    report: &mut Report,
) -> Result<Vec<u8>, String> {
    let mut g = Lower {
        code: Code::default(),
        data: Data::default(),
        reloc: Vec::new(),
        locals: Vec::new(),
        used: 0,
        high: 0,
        outgoing: 0,
        selected,
        report,
        heap_text: program.heap_text,
        record_text: &program.record_text,
    };
    let mut ranges = Vec::new();
    for (id, f) in program.functions.iter().enumerate() {
        let at = g.code.pos();
        g.function(id, f)
            .map_err(|err| format!("function {}: {err}", f.name))?;
        ranges.push((at, g.code.pos() - at));
    }
    let at = g.code.pos();
    g.code.word(0xa9bf_7bfd); // stp x29,x30,[sp,#-16]!
    g.code.address(FP, SP, 0);
    if program.process_args {
        g.code.norm(0, 32, false);
        g.code.cmp(0, ZR);
        let empty = g.code.jump(Some(EQ));
        g.code.address(0, 0, -1);
        g.here(empty)?;
        g.code.address(1, 1, 8);
    }
    g.call(Target::Function(program.entry));
    if program.functions[program.entry].ret == Ty::Void {
        g.code.mov(0, ZR);
    }
    g.code.leave();
    elf::object(
        elf::Machine::Aarch64,
        &g.code.0,
        &g.data.bytes,
        &ranges,
        (at, g.code.pos() - at),
        &g.reloc,
    )
}

struct Lower<'a> {
    code: Code,
    data: Data,
    reloc: Vec<Reloc>,
    locals: Vec<i32>,
    used: i32,
    high: i32,
    outgoing: i32,
    selected: Technologies,
    report: &'a mut Report,
    heap_text: bool,
    record_text: &'a [Vec<u16>],
}

// AAPCS64 has independent x0–x7 and v0–v7 argument banks. The private
// ABI flattens Tick's views and optionals like the x86 backend does.
#[derive(Default)]
struct Arguments {
    gpr: u8,
    fp: u8,
    stack: i32,
}

enum Location {
    Gpr(u8),
    Float(u8, bool),
    Stack(i32),
}

impl Arguments {
    fn next(&mut self, class: Class) -> Location {
        match class {
            Class::Int if self.gpr < 8 => {
                let gpr = self.gpr;
                self.gpr += 1;
                Location::Gpr(gpr)
            }
            Class::F32 | Class::F64 if self.fp < 8 => {
                let fp = self.fp;
                self.fp += 1;
                Location::Float(fp, class == Class::F64)
            }
            _ => {
                let offset = self.stack;
                self.stack += 8;
                Location::Stack(offset)
            }
        }
    }
}

impl Lower<'_> {
    fn slot(&mut self, bytes: i32) -> Result<i32, String> {
        self.used = self
            .used
            .checked_add(bytes)
            .filter(|n| *n <= i32::MAX - 32)
            .ok_or("AArch64 frame too large")?;
        self.high = self.high.max(self.used);
        Ok(-self.used)
    }

    fn value_slot(&mut self, ty: Ty) -> Result<i32, String> {
        if let Some(bytes) = ty.storage_bytes(8) {
            return self.slot(bytes as i32);
        }
        self.slot(8 * abi::parts(ty).len() as i32)
    }

    fn function(&mut self, id: usize, f: &Function) -> Result<(), String> {
        self.locals.clear();
        self.used = 0;
        self.high = 0;
        self.outgoing = 0;
        for &ty in &f.locals {
            let slot = self.value_slot(ty)?;
            self.locals.push(slot);
        }
        let hidden = (abi::parts(f.ret).len() > 2)
            .then(|| self.slot(8))
            .transpose()?;
        let fixed = self.used;
        let prologue = self.code.prologue();
        let first_reloc = self.reloc.len();
        if let Some(slot) = hidden {
            self.store(slot, 8);
        }
        let mut args = Arguments::default();
        for (i, &ty) in f.params.iter().enumerate() {
            for (part, &class) in abi::parts(ty).iter().enumerate() {
                let dest = self.locals[i] + part as i32 * 8;
                match args.next(class) {
                    Location::Gpr(reg) => self.store(dest, reg),
                    Location::Float(reg, double) => {
                        self.code.fp_to_int(A, reg, double);
                        self.store(dest, A);
                    }
                    Location::Stack(offset) => {
                        self.code.load(A, FP, 16 + offset);
                        self.store(dest, A);
                    }
                }
            }
        }
        let mut labels = Vec::new();
        if self.heap_text {
            for (&ty, &slot) in f.locals.iter().zip(&self.locals).skip(f.params.len()) {
                for text in ty.text_slots(self.record_text) {
                    self.code.store(FP, slot + i32::from(text) * 8, ZR);
                }
            }
        }
        let mut branches = Vec::new();
        for (i, block) in f.blocks.iter().enumerate() {
            labels.push(self.code.pos());
            let mut ops = block.ops.iter().peekable();
            while let Some(op) = ops.next() {
                if self.selected.contains(Technology::Simd)
                    && ops.peek().is_some_and(|next| self.pack_pair(op, next))
                {
                    ops.next();
                    self.report.add(Technology::Simd, 1);
                    continue;
                }
                match op {
                    Op::Set(local, e) => {
                        let place = self.locals[*local];
                        if self.managed(e.ty) {
                            let value = self.value_slot(e.ty)?;
                            self.value(e, value)?;
                            self.text_refs(e.ty, place, false, false)?;
                            self.copy(value, place, usize::from(e.ty.words()));
                        } else {
                            self.value(e, place)?;
                        }
                    }
                    Op::Eval(e) => {
                        let slot = self.value_slot(e.ty)?;
                        self.value(e, slot)?;
                        self.text_refs(e.ty, slot, false, false)?;
                    }
                }
                self.used = fixed;
            }
            match &block.end {
                Term::Jump(dest) if *dest != i + 1 => branches.push((self.code.jump(None), *dest)),
                Term::Jump(_) => (),
                Term::Branch(e, yes, no) => {
                    self.scalar(e)?;
                    self.code.cmp(A, ZR);
                    if *yes == i + 1 {
                        branches.push((self.code.jump(Some(EQ)), *no));
                    } else {
                        branches.push((self.code.jump(Some(NE)), *yes));
                        if *no != i + 1 {
                            branches.push((self.code.jump(None), *no));
                        }
                    }
                }
                Term::Return(e) => {
                    if let Some(e) = e {
                        if let Kind::Call(callee, args) = &e.kind
                            && *callee == id
                            && self.selected.contains(Technology::TailCall)
                            && !args
                                .iter()
                                .any(|arg| matches!(arg.kind, Kind::BorrowBytes(b) if !b.indirect))
                        {
                            let slots = self.stage(args)?;
                            for (i, (from, arg)) in slots.into_iter().zip(args).enumerate() {
                                self.copy(from, self.locals[i], abi::parts(arg.ty).len());
                            }
                            branches.push((self.code.jump(None), 0));
                            self.report.add(Technology::TailCall, 1);
                            self.used = fixed;
                            continue;
                        } else if let (Some(pointer), Kind::Call(callee, args)) = (hidden, &e.kind)
                            && self.selected.contains(Technology::Memory)
                        {
                            self.invoke(*callee, args, e.ty, 0, Some(pointer))?;
                            self.report.add(Technology::Memory, 1);
                        } else {
                            let parts = abi::parts(e.ty);
                            if parts.len() == 1 {
                                self.scalar(e)?;
                                match parts[0] {
                                    Class::Int => self.code.mov(0, A),
                                    class => self.code.fp_from_int(0, A, class == Class::F64),
                                }
                            } else {
                                let slot = self.value_slot(e.ty)?;
                                self.value(e, slot)?;
                                if let Some(pointer) = hidden {
                                    self.load(8, pointer);
                                    for i in 0..parts.len() as i32 {
                                        self.load(A, slot + i * 8);
                                        self.code.store(8, i * 8, A);
                                    }
                                } else {
                                    for i in 0..parts.len() {
                                        self.load(i as u8, slot + i as i32 * 8);
                                    }
                                }
                            }
                        }
                    }
                    self.code.leave();
                }
                Term::Unreachable => {
                    self.code.word(0xd420_0000);
                } // brk #0
            }
            self.used = fixed;
        }
        for (at, label) in branches {
            self.code.patch(at, labels[label])?;
        }
        let frame = self
            .high
            .checked_add(self.outgoing)
            .and_then(|n| n.checked_add(15))
            .ok_or("AArch64 frame too large")?
            & !15;
        let removed = self.code.finish_frame(prologue, frame);
        // All internal branches lie entirely after the prologue.
        for reloc in &mut self.reloc[first_reloc..] {
            reloc.offset -= removed;
        }
        Ok(())
    }

    fn call(&mut self, target: Target) {
        self.reloc.push(Reloc {
            offset: self.code.word(0x9400_0000),
            target,
        });
    }

    fn pack_pair(&mut self, first: &Op, second: &Op) -> bool {
        let Some(pair) = slp::products(first, second) else {
            return false;
        };
        if pair.bits != 32 {
            return false;
        }
        for (vector, [lo, hi]) in (16..).zip(pair.lanes) {
            self.leaf(lo, A);
            self.code.fp_from_int(vector, A, false);
            self.leaf(hi, A);
            self.code.rr(0x4e0c_1c00, vector, A); // ins vN.s[1],w9
        }
        self.code.rrr(0x0ea0_9c00, 16, 16, 17); // mul v16.2s,v16.2s,v17.2s
        self.code.fp_to_int(A, 16, false);
        self.normalize(A, pair.results[0]);
        self.store(self.locals[pair.destinations[0]], A);
        self.code.rr(0x0e0c_3c00, A, 16); // umov w9,v16.s[1]
        self.normalize(A, pair.results[1]);
        self.store(self.locals[pair.destinations[1]], A);
        true
    }

    fn address(&mut self, reg: u8, data: &[u8]) {
        let offset = self.data.intern(data);
        self.data_address(reg, offset);
    }

    fn data_address(&mut self, reg: u8, offset: usize) {
        self.reloc.push(Reloc {
            offset: self.code.word(0x9000_0000 | u32::from(reg)),
            target: Target::Data(offset),
        });
        self.reloc.push(Reloc {
            offset: self.code.word(0x9100_0000 | (u32::from(reg) * 33)),
            target: Target::DataLow(offset),
        });
    }

    fn load(&mut self, reg: u8, slot: i32) {
        self.code.load(reg, FP, slot);
    }
    fn store(&mut self, slot: i32, reg: u8) {
        self.code.store(FP, slot, reg);
    }

    fn copy(&mut self, from: i32, to: i32, count: usize) {
        if from != to {
            for i in 0..count as i32 {
                self.load(A, from + i * 8);
                self.store(to + i * 8, A);
            }
        }
    }

    // Check the unsigned index in A before forming the address in C.
    fn array_address(&mut self, array: crate::ir::Buffer, element: Ty) -> usize {
        if array.len == 0 {
            self.buffer_address(C, array);
            self.code.load(B, C, 8);
        } else {
            self.code.imm(B, array.len.into());
        }
        self.code.cmp(A, B);
        let outside = self.code.jump(Some(2)); // unsigned >=
        self.code.imm(B, element.array_stride(8));
        self.code.rrr(0x9b00_7c00, A, A, B); // mul
        if array.len == 0 {
            self.code.load(C, C, 0);
        } else {
            self.buffer_address(C, array);
        }
        self.code.rrr(0x8b00_0000, C, C, A);
        outside
    }

    fn managed(&self, ty: Ty) -> bool {
        self.heap_text && ty.text_slots(self.record_text).next().is_some()
    }

    fn text_refs(&mut self, ty: Ty, slot: i32, indirect: bool, retain: bool) -> Result<(), String> {
        if !self.managed(ty) {
            return Ok(());
        }
        for field in ty.text_slots(self.record_text) {
            let offset = i32::from(field) * 8;
            if indirect {
                self.load(C, slot);
                self.code.load(A, C, offset);
            } else {
                self.load(A, slot + offset);
            }
            self.code.cmp(A, ZR);
            let null = self.code.jump(Some(EQ));
            self.code.load(B, A, -8);
            self.code.cmp(B, ZR);
            let immortal = self.code.jump(Some(EQ));
            self.code.address(B, B, if retain { 1 } else { -1 });
            self.code.store(A, -8, B);
            if !retain {
                self.code.cmp(B, ZR);
                let more = self.code.jump(Some(NE));
                self.code.address(0, A, -8);
                self.call(Target::Call("free"));
                self.here(more)?;
            }
            self.here(immortal)?;
            self.here(null)?;
        }
        Ok(())
    }

    fn text_from_utf8(
        &mut self,
        array: crate::ir::Buffer,
        validate: usize,
        dest: i32,
    ) -> Result<(), String> {
        let bytes = self.slot(8)?;
        let length = self.slot(8)?;
        for part in 0..3 {
            self.store(dest + part * 8, ZR);
        }
        self.buffer_address(C, array);
        if array.len == 0 {
            self.code.load(A, C, 0);
            self.store(bytes, A);
            self.code.load(A, C, 8);
            self.store(length, A);
        } else {
            let header = self.slot(24)?;
            self.store(bytes, C);
            self.store(header, C);
            self.code.imm(A, array.len.into());
            self.store(length, A);
            self.store(header + 8, A);
            self.store(header + 16, A);
            self.code.address(C, FP, header);
        }
        self.code.mov(0, C);
        self.copy_utf8(bytes, length, validate, dest)
    }

    fn arg_at(
        &mut self,
        index: &Expr,
        count: usize,
        argv: usize,
        validate: usize,
        dest: i32,
    ) -> Result<(), String> {
        for part in 0..3 {
            self.store(dest + part * 8, ZR);
        }
        self.scalar(index)?;
        self.load(B, self.locals[count]);
        self.code.cmp(A, B);
        let outside = self.code.jump(Some(2)); // unsigned >=
        self.code.imm(B, 8);
        self.code.rrr(0x9b00_7c00, A, A, B);
        self.load(C, self.locals[argv]);
        self.code.rrr(0x8b00_0000, C, C, A);
        self.code.load(0, C, 0);
        let header = self.slot(24)?;
        self.store(header, 0);
        self.call(Target::Call("strlen"));
        self.store(header + 8, 0);
        self.store(header + 16, 0);
        self.code.address(0, FP, header);
        self.copy_utf8(header, header + 8, validate, dest)?;
        self.here(outside)
    }

    // x0 already holds the borrowed byte-array descriptor.
    fn copy_utf8(
        &mut self,
        bytes: i32,
        length: i32,
        validate: usize,
        dest: i32,
    ) -> Result<(), String> {
        self.call(Target::Function(validate));
        self.code.cmp(0, ZR);
        let invalid = self.code.jump(Some(EQ));
        self.load(A, length);
        self.code.imm(B, i64::MAX as u64 - 8);
        self.code.cmp(A, B);
        let oversized = self.code.jump(Some(8)); // unsigned >
        self.code.address(0, A, 8);
        self.call(Target::Call("malloc"));
        self.code.cmp(0, ZR);
        let failed = self.code.jump(Some(EQ));
        self.code.imm(B, 1);
        self.code.store(0, 0, B);
        self.store(dest, B);
        self.code.address(0, 0, 8);
        self.store(dest + 8, 0);
        self.load(2, length);
        self.store(dest + 16, 2);
        self.code.cmp(2, ZR);
        let empty = self.code.jump(Some(EQ));
        self.load(1, bytes);
        self.call(Target::Call("memcpy"));
        self.here(empty)?;
        self.here(failed)?;
        self.here(oversized)?;
        self.here(invalid)
    }

    fn array_drop(&mut self, array: crate::ir::Buffer, element: Ty) -> Result<(), String> {
        let local = self.locals[array.local];
        if self.managed(element) {
            let cursor = self.slot(8)?;
            let remaining = self.slot(8)?;
            if array.len == 0 {
                self.load(A, local);
                self.load(B, local + 8);
            } else {
                self.code.address(A, FP, local);
                self.code.imm(B, array.len.into());
            }
            self.store(cursor, A);
            self.store(remaining, B);
            let next = self.code.pos();
            self.load(A, remaining);
            self.code.cmp(A, ZR);
            let done = self.code.jump(Some(EQ));
            self.text_refs(element, cursor, true, false)?;
            self.load(A, cursor);
            self.code.address(A, A, element.array_stride(8) as i32);
            self.store(cursor, A);
            self.load(A, remaining);
            self.code.address(A, A, -1);
            self.store(remaining, A);
            let back = self.code.jump(None);
            self.code.patch(back, next)?;
            self.here(done)?;
        }
        if array.len == 0 {
            self.load(0, local);
            self.call(Target::Call("free"));
        }
        Ok(())
    }

    fn array_push(
        &mut self,
        array: crate::ir::Buffer,
        value: &Expr,
        dest: i32,
    ) -> Result<(), String> {
        let stride = value.ty.array_stride(8);
        let slot = self.value_slot(value.ty)?;
        self.value(value, slot)?;
        self.buffer_address(C, array);
        self.code.load(A, C, 8);
        self.code.load(B, C, 16);
        self.code.cmp(A, B);
        let room = self.code.jump(Some(3)); // unsigned <
        self.code.imm(A, i64::MAX as u64 / stride / 2);
        self.code.cmp(B, A);
        let too_large = self.code.jump(Some(8)); // unsigned >
        self.code.rrr(0x8b00_0000, B, B, B);
        self.code.cmp(B, ZR);
        let nonzero = self.code.jump(Some(NE));
        self.code.imm(B, 1);
        self.here(nonzero)?;
        let capacity = self.slot(8)?;
        self.store(capacity, B);
        self.code.imm(A, stride);
        self.code.rrr(0x9b00_7c00, 1, B, A);
        self.code.load(0, C, 0);
        self.call(Target::Call("realloc"));
        self.code.cmp(0, ZR);
        let failed = self.code.jump(Some(EQ));
        self.buffer_address(C, array);
        self.code.store(C, 0, 0);
        self.load(B, capacity);
        self.code.store(C, 16, B);
        self.here(room)?;
        self.code.load(A, C, 8);
        self.code.imm(B, stride);
        self.code.rrr(0x9b00_7c00, A, A, B);
        self.code.load(B, C, 0);
        self.code.rrr(0x8b00_0000, B, B, A);
        if stride == 1 {
            self.load(A, slot);
            self.code.rr(0x3900_0000, A, B);
        } else {
            for part in 0..i32::from(value.ty.words()) {
                self.load(A, slot + part * 8);
                self.code.store(B, part * 8, A);
            }
        }
        self.code.load(A, C, 8);
        self.code.imm(B, 1);
        self.code.rrr(0x8b00_0000, A, A, B);
        self.code.store(C, 8, A);
        self.code.imm(A, 1);
        let done = self.code.jump(None);
        self.here(too_large)?;
        self.here(failed)?;
        self.text_refs(value.ty, slot, false, false)?;
        self.code.imm(A, 0);
        self.here(done)?;
        self.store(dest, A);
        Ok(())
    }

    fn stage(&mut self, args: &[Expr]) -> Result<Vec<i32>, String> {
        args.iter()
            .map(|arg| {
                let slot = self.value_slot(arg.ty)?;
                self.value(arg, slot)?;
                Ok(slot)
            })
            .collect()
    }

    fn invoke(
        &mut self,
        callee: usize,
        args: &[Expr],
        ty: Ty,
        dest: i32,
        forward: Option<i32>,
    ) -> Result<(), String> {
        let slots = self.stage(args)?;
        let mut layout = Arguments::default();
        let parts = abi::parts(ty);
        if parts.len() > 2 {
            if let Some(pointer) = forward {
                self.load(8, pointer);
            } else {
                self.code.address(8, FP, dest);
            }
        }
        for (arg, slot) in args.iter().zip(slots) {
            for (part, &class) in abi::parts(arg.ty).iter().enumerate() {
                let from = slot + part as i32 * 8;
                match layout.next(class) {
                    Location::Gpr(reg) => self.load(reg, from),
                    Location::Float(reg, double) => {
                        self.load(A, from);
                        self.code.fp_from_int(reg, A, double);
                    }
                    Location::Stack(offset) => {
                        self.load(A, from);
                        self.code.store(SP, offset, A);
                    }
                }
            }
        }
        self.outgoing = self.outgoing.max(layout.stack);
        self.call(Target::Function(callee));
        if parts.len() <= 2 {
            for (i, &class) in parts.iter().enumerate() {
                match class {
                    Class::Int => self.store(dest + i as i32 * 8, i as u8),
                    _ => {
                        self.code.fp_to_int(A, 0, class == Class::F64);
                        self.store(dest, A);
                    }
                }
            }
        }
        Ok(())
    }

    fn here(&mut self, at: usize) -> Result<(), String> {
        self.code.patch(at, self.code.pos())
    }

    fn buffer_address(&mut self, reg: u8, buffer: crate::ir::Buffer) {
        let slot = self.locals[buffer.local];
        if buffer.indirect {
            self.load(reg, slot);
        } else {
            self.code.address(reg, FP, slot);
        }
    }

    fn optional(&mut self, value: u8, dest: i32) -> Result<(), String> {
        self.code.cmp(value, ZR);
        let failed = self.code.jump(Some(11)); // LT: signed payload below zero
        self.store(dest + 8, value);
        self.code.imm(A, 1);
        let done = self.code.jump(None);
        self.here(failed)?;
        self.store(dest + 8, ZR);
        self.code.imm(A, 0);
        self.here(done)?;
        self.store(dest, A);
        Ok(())
    }

    fn value(&mut self, e: &Expr, dest: i32) -> Result<(), String> {
        let saved = self.used;
        match &e.kind {
            Kind::Text(text) => {
                if self.heap_text {
                    let offset = self.data.text_literal(text.as_bytes(), 8);
                    self.data_address(A, offset);
                } else {
                    self.address(A, text.as_bytes());
                }
                self.store(dest, A);
                self.code.imm(A, text.len() as u64);
                self.store(dest + 8, A);
            }
            Kind::TextLen(text) => {
                let slot = self.value_slot(Ty::Text)?;
                self.value(text, slot)?;
                self.copy(slot + 8, dest, 1);
                self.text_refs(Ty::Text, slot, false, false)?;
            }
            Kind::TextByte(text, index) => {
                let slot = self.value_slot(Ty::Text)?;
                self.value(text, slot)?;
                self.scalar(index)?;
                self.load(B, slot + 8);
                self.store(dest, ZR);
                self.store(dest + 8, ZR);
                self.code.cmp(A, B);
                let outside = self.code.jump(Some(2)); // HS: unsigned index >= length
                self.load(B, slot);
                self.code.rrr(0x8b00_0000, A, B, A); // add
                self.code.rr(0x3940_0000, A, A); // ldrb wA, [xA]
                self.store(dest + 8, A);
                self.code.imm(A, 1);
                self.store(dest, A);
                self.here(outside)?;
                self.text_refs(Ty::Text, slot, false, false)?;
            }
            Kind::ZeroBytes => {
                let Ty::Bytes(len) = e.ty else {
                    return Err("expected buffer storage".into());
                };
                for offset in (0..len as i32).step_by(8) {
                    self.store(dest + offset, ZR);
                }
            }
            Kind::BorrowBytes(buffer) => {
                self.buffer_address(A, *buffer);
                self.store(dest, A);
            }
            Kind::BufferByte(buffer, index) => {
                self.scalar(index)?;
                self.code.imm(B, buffer.len.into());
                self.store(dest, ZR);
                self.store(dest + 8, ZR);
                self.code.cmp(A, B);
                let outside = self.code.jump(Some(2)); // HS: unsigned index >= length
                self.buffer_address(B, *buffer);
                self.code.rrr(0x8b00_0000, A, B, A);
                self.code.rr(0x3940_0000, A, A); // ldrb wA, [xA]
                self.store(dest + 8, A);
                self.code.imm(A, 1);
                self.store(dest, A);
                self.here(outside)?;
            }
            Kind::ReadBytes(buffer) => {
                self.code.imm(0, 0);
                self.buffer_address(1, *buffer);
                self.code.imm(2, buffer.len.into());
                self.call(Target::Call("read"));
                self.code.imm(B, buffer.len.into());
                self.code.cmp(B, 0);
                let error = self.code.jump(Some(3)); // LO: unsigned capacity < result
                self.store(dest + 8, 0);
                self.code.imm(A, 1);
                let done = self.code.jump(None);
                self.here(error)?;
                self.store(dest + 8, ZR);
                self.code.imm(A, 0);
                self.here(done)?;
                self.store(dest, A);
            }
            Kind::FileOpen(path, create) => {
                self.scalar(create)?;
                self.code.cmp(A, ZR);
                let recreate = self.code.jump(Some(NE));
                self.code.imm(1, 0);
                let flags = self.code.jump(None);
                self.here(recreate)?;
                self.code.imm(1, 0x241);
                self.here(flags)?;
                self.buffer_address(0, *path);
                self.code.imm(2, u64::from(path.len - 1));
                self.code.rrr(0x8b00_0000, 2, 0, 2); // add x2, x0, x2
                self.code.rr(0x3940_0000, 2, 2); // ldrb w2, [x2]
                self.code.cmp(2, ZR);
                let invalid = self.code.jump(Some(NE));
                self.code.imm(2, 0o644);
                self.call(Target::Call("open"));
                self.code.norm(0, 32, true);
                let done = self.code.jump(None);
                self.here(invalid)?;
                self.code.imm(0, u64::MAX);
                self.here(done)?;
                self.optional(0, dest)?;
            }
            Kind::FileTransfer {
                write,
                fd,
                buffer,
                offset,
                count,
            } => {
                let fd_slot = self.value_slot(fd.ty)?;
                let offset_slot = self.value_slot(offset.ty)?;
                self.value(fd, fd_slot)?;
                self.value(offset, offset_slot)?;
                self.scalar(count)?;
                self.load(B, offset_slot);
                self.code.imm(C, u64::from(buffer.len));
                self.code.cmp(C, B);
                let bad_offset = self.code.jump(Some(3)); // LO
                self.code.rrr(0xcb00_0000, C, C, B); // sub x11, x11, x10
                self.code.cmp(C, A);
                let bad_count = self.code.jump(Some(3));
                self.code.mov(2, A);
                self.buffer_address(1, *buffer);
                self.code.rrr(0x8b00_0000, 1, 1, B);
                self.load(0, fd_slot);
                self.call(Target::Call(if *write { "write" } else { "read" }));
                let done = self.code.jump(None);
                self.here(bad_offset)?;
                self.here(bad_count)?;
                self.code.imm(0, u64::MAX);
                self.here(done)?;
                self.optional(0, dest)?;
            }
            Kind::FileClose(fd) => {
                self.scalar(fd)?;
                self.code.mov(0, A);
                self.call(Target::Call("close"));
                self.code.cmp(0, ZR);
                self.code.set(A, EQ);
                self.store(dest, A);
            }
            Kind::ProcessRun { .. } => {
                return Err("process_run is not implemented for AArch64".into());
            }
            Kind::Local(i) | Kind::MoveLocal(i) => {
                self.copy(self.locals[*i], dest, abi::parts(e.ty).len());
                if matches!(e.kind, Kind::Local(_)) {
                    self.text_refs(e.ty, dest, false, true)?;
                }
            }
            Kind::DropLocal(index, ty) => {
                let local = self.locals[*index];
                self.text_refs(*ty, local, false, false)?;
                for part in ty.text_slots(self.record_text) {
                    self.store(local + i32::from(part) * 8, ZR);
                }
            }
            Kind::ArrayFill(value, len) => {
                if matches!(e.ty, Ty::Bytes(_)) {
                    self.scalar(value)?;
                    self.code.imm(B, 0x0101_0101_0101_0101);
                    self.code.rrr(0x9b00_7c00, A, A, B);
                    for offset in (0..*len as i32).step_by(8) {
                        self.store(dest + offset, A);
                    }
                } else {
                    let slot = self.value_slot(value.ty)?;
                    self.value(value, slot)?;
                    let words = value.ty.words();
                    for index in 0..*len as i32 {
                        let target = dest + index * i32::from(words) * 8;
                        self.copy(slot, target, usize::from(words));
                        self.text_refs(value.ty, target, false, true)?;
                    }
                    self.text_refs(value.ty, slot, false, false)?;
                }
            }
            Kind::ArrayNew => {
                for index in 0..3 {
                    self.store(dest + 8 * index, ZR);
                }
            }
            Kind::ArrayLen(array) => {
                self.buffer_address(C, *array);
                self.code.load(A, C, 8);
                self.store(dest, A);
            }
            Kind::ArrayPush(array, value) => self.array_push(*array, value, dest)?,
            Kind::ArrayDrop(array, element) => self.array_drop(*array, *element)?,
            Kind::TextFromUtf8(array, validate) => self.text_from_utf8(*array, *validate, dest)?,
            Kind::ArgAt {
                index,
                count,
                argv,
                validate,
            } => self.arg_at(index, *count, *argv, *validate, dest)?,
            Kind::ArrayGet(array, index) => {
                self.scalar(index)?;
                let element = e.ty.inner().expect("array option");
                let words = element.words();
                for offset in 0..i32::from(e.ty.words()) {
                    self.store(dest + offset * 8, ZR);
                }
                let outside = self.array_address(*array, element);
                for part in 0..i32::from(words) {
                    if element.array_stride(8) == 1 {
                        self.code.rr(0x3940_0000, A, C);
                    } else {
                        self.code.load(A, C, part * 8);
                    }
                    self.store(dest + (part + 1) * 8, A);
                }
                self.code.imm(A, 1);
                self.store(dest, A);
                self.text_refs(element, dest + 8, false, true)?;
                self.here(outside)?;
            }
            Kind::ArraySet(array, index, value) => {
                let index_slot = self.slot(8)?;
                self.scalar(index)?;
                self.store(index_slot, A);
                let slot = self.value_slot(value.ty)?;
                self.value(value, slot)?;
                self.load(A, index_slot);
                let words = value.ty.words();
                let outside = self.array_address(*array, value.ty);
                if self.managed(value.ty) {
                    let address = self.slot(8)?;
                    self.store(address, C);
                    self.text_refs(value.ty, address, true, false)?;
                    self.load(C, address);
                }
                for part in 0..i32::from(words) {
                    self.load(A, slot + part * 8);
                    if value.ty.array_stride(8) == 1 {
                        self.code.rr(0x3900_0000, A, C);
                    } else {
                        self.code.store(C, part * 8, A);
                    }
                }
                self.code.imm(A, 1);
                let done = self.code.jump(None);
                self.here(outside)?;
                self.text_refs(value.ty, slot, false, false)?;
                self.code.imm(A, 0);
                self.here(done)?;
                self.store(dest, A);
            }
            Kind::Record(fields) => {
                let slot = self.value_slot(e.ty)?;
                let mut offset = slot;
                for field in fields {
                    self.value(field, offset)?;
                    offset += i32::from(field.ty.words()) * 8;
                }
                self.copy(slot, dest, usize::from(e.ty.words()));
            }
            Kind::Field(record, offset) => {
                let slot = if let Kind::Local(i) = record.kind {
                    self.locals[i]
                } else {
                    let slot = self.value_slot(record.ty)?;
                    self.value(record, slot)?;
                    slot
                };
                self.copy(
                    slot + i32::from(*offset) * 8,
                    dest,
                    usize::from(e.ty.words()),
                );
                self.text_refs(e.ty, dest, false, true)?;
                if !matches!(record.kind, Kind::Local(_)) {
                    self.text_refs(record.ty, slot, false, false)?;
                }
            }
            Kind::None => {
                for i in 0..abi::parts(e.ty).len() as i32 {
                    self.store(dest + i * 8, ZR);
                }
            }
            Kind::Some(e) => {
                self.value(e, dest + 8)?;
                self.code.imm(A, 1);
                self.store(dest, A);
            }
            Kind::IsSome(option) | Kind::Payload(option) => {
                let slot = if let Kind::Local(i) = option.kind {
                    self.locals[i]
                } else {
                    let slot = self.value_slot(option.ty)?;
                    self.value(option, slot)?;
                    slot
                };
                self.copy(
                    slot + if matches!(e.kind, Kind::Payload(_)) {
                        8
                    } else {
                        0
                    },
                    dest,
                    abi::parts(e.ty).len(),
                );
                self.text_refs(e.ty, dest, false, true)?;
                if !matches!(option.kind, Kind::Local(_)) {
                    self.text_refs(option.ty, slot, false, false)?;
                }
            }
            Kind::Select(cond, yes, no) => {
                self.scalar(cond)?;
                self.code.cmp(A, ZR);
                let other = self.code.jump(Some(EQ));
                self.value(yes, dest)?;
                let done = self.code.jump(None);
                self.here(other)?;
                self.value(no, dest)?;
                self.here(done)?;
            }
            Kind::Call(callee, args) => self.invoke(*callee, args, e.ty, dest, None)?,
            Kind::Print(parts) => {
                let scratch = self.slot(64)?;
                let saved = self.used;
                for part in parts {
                    let slot = self.value_slot(part.ty)?;
                    self.value(part, slot)?;
                    self.print(part.ty, slot, scratch)?;
                    self.text_refs(part.ty, slot, false, false)?;
                    self.used = saved;
                }
                self.code.imm(0, u64::from(b'\n'));
                self.call(Target::Call("putchar"));
            }
            Kind::Checked(op, lhs, rhs) => self.checked(*op, lhs, rhs, dest)?,
            _ => {
                self.scalar(e)?;
                self.store(dest, A);
            }
        }
        self.used = saved;
        Ok(())
    }

    fn print(&mut self, ty: Ty, slot: i32, scratch: i32) -> Result<(), String> {
        match ty {
            Ty::Text => {
                self.load(0, slot);
                self.load(2, slot + 8);
            }
            Ty::Bool => {
                self.load(A, slot);
                self.code.cmp(A, ZR);
                let other = self.code.jump(Some(EQ));
                self.address(0, b"true");
                self.code.imm(2, 4);
                let done = self.code.jump(None);
                self.here(other)?;
                self.address(0, b"false");
                self.code.imm(2, 5);
                self.here(done)?;
            }
            Ty::F32 | Ty::F64 | Ty::Int { .. } => {
                self.code.address(0, FP, scratch);
                self.code.imm(1, 64);
                let (name, format): (&str, &[u8]) = match ty {
                    Ty::F32 | Ty::F64 => {
                        self.load(A, slot);
                        self.code.fp_from_int(0, A, ty == Ty::F64);
                        if ty == Ty::F64 {
                            ("strfromd", b"%.17g\0")
                        } else {
                            ("strfromf", b"%.9g\0")
                        }
                    }
                    Ty::Int { signed, .. } => {
                        self.load(3, slot);
                        ("snprintf", if signed { b"%lld\0" } else { b"%llu\0" })
                    }
                    _ => unreachable!(),
                };
                self.address(2, format);
                self.call(Target::Call(name));
                self.code.word(0x7101_001f); // cmp w0,#64
                self.code.rrr(0x1a80_3000, 2, 0, ZR); // csel w2,w0,wzr,lo
                self.code.address(0, FP, scratch);
            }
            _ => return Err("cannot print a non-scalar value".into()),
        }
        self.fwrite_stdout();
        Ok(())
    }

    fn fwrite_stdout(&mut self) {
        self.code.imm(1, 1);
        self.reloc.push(Reloc {
            offset: self.code.word(0x9000_0003),
            target: Target::Got("stdout"),
        });
        self.reloc.push(Reloc {
            offset: self.code.word(0xf940_0063),
            target: Target::GotLow("stdout"),
        });
        self.code.load(3, 3, 0);
        self.call(Target::Call("fwrite"));
    }

    fn leaf(&mut self, e: &Expr, reg: u8) -> bool {
        let imm = match e.kind {
            Kind::Int(i) => i as u64,
            Kind::Bool(b) => u64::from(b),
            Kind::Float(x) if e.ty == Ty::F32 => u64::from((x as f32).to_bits()),
            Kind::Float(x) => x.to_bits(),
            Kind::Local(i) | Kind::MoveLocal(i) => {
                self.load(reg, self.locals[i]);
                return true;
            }
            _ => return false,
        };
        self.code.imm(reg, imm);
        self.normalize(reg, e.ty);
        true
    }

    fn normalize(&mut self, reg: u8, ty: Ty) {
        if let Ty::Int { bits, signed } = ty {
            self.code.norm(reg, bits, signed);
        }
    }

    fn operands(&mut self, lhs: &Expr, rhs: &Expr) -> Result<(), String> {
        self.scalar(lhs)?;
        if !self.leaf(rhs, B) {
            let saved = self.used;
            let spill = self.slot(8)?;
            self.store(spill, A);
            self.scalar(rhs)?;
            self.code.mov(B, A);
            self.load(A, spill);
            self.used = saved;
        }
        Ok(())
    }

    fn scalar(&mut self, e: &Expr) -> Result<(), String> {
        if self.leaf(e, A) {
            return Ok(());
        }
        match &e.kind {
            Kind::WriteBytes(buffer) => {
                self.buffer_address(0, *buffer);
                self.code.imm(2, buffer.len.into());
                self.fwrite_stdout();
                self.code.imm(B, buffer.len.into());
                self.code.cmp(0, B);
                self.code.set(A, EQ);
            }
            Kind::BufferSet(buffer, index, value) => {
                self.operands(index, value)?;
                self.code.imm(C, buffer.len.into());
                self.code.cmp(A, C);
                let outside = self.code.jump(Some(2));
                self.buffer_address(C, *buffer);
                self.code.rrr(0x8b00_0000, A, C, A);
                self.code.rr(0x3900_0000, B, A); // strb wB, [xA]
                self.code.imm(A, 1);
                let done = self.code.jump(None);
                self.here(outside)?;
                self.code.imm(A, 0);
                self.here(done)?;
            }
            Kind::Convert(a) => self.scalar(a)?,
            Kind::Unary(op, a) => {
                self.scalar(a)?;
                match (op, e.ty) {
                    (Un::Neg, Ty::F32 | Ty::F64) => {
                        self.code
                            .imm(B, if e.ty == Ty::F32 { 1 << 31 } else { 1 << 63 });
                        self.code.rrr(0xca00_0000, A, A, B);
                    }
                    (Un::Neg, _) => self.code.rrr(0xcb00_0000, A, ZR, A),
                    (Un::BitNot, _) => self.code.rrr(0xaa20_0000, A, ZR, A),
                    (Un::Not, _) => {
                        self.code.cmp(A, ZR);
                        self.code.set(A, EQ);
                    }
                }
            }
            Kind::Binary(op @ (Bin::And | Bin::Or), lhs, rhs) => {
                self.scalar(lhs)?;
                self.code.cmp(A, ZR);
                let skip = self.code.jump(Some(if *op == Bin::And { EQ } else { NE }));
                self.scalar(rhs)?;
                self.here(skip)?;
            }
            Kind::Binary(op @ (Bin::Div | Bin::Rem), lhs, rhs)
                if self.selected.contains(Technology::FastDiv)
                    && matches!(lhs.ty, Ty::Int { signed: false, .. })
                    && let Kind::Int(divisor) = rhs.kind
                    && let Some((multiplier, shift)) = division::magic(divisor as u64, 64) =>
            {
                self.scalar(lhs)?;
                if *op == Bin::Rem {
                    self.code.mov(C, A);
                }
                self.code.imm(B, multiplier);
                self.code.rrr(0x9bc0_7c00, A, A, B); // umulh
                self.code.rr(0xd340_fc00 | (u32::from(shift) << 16), A, A); // lsr
                if *op == Bin::Rem {
                    self.code.imm(B, divisor as u64);
                    self.code.rrr(0x9b00_8000 | (u32::from(C) << 10), A, A, B); // msub
                }
                self.report.add(Technology::FastDiv, 1);
            }
            Kind::Binary(op, lhs, rhs) => {
                self.operands(lhs, rhs)?;
                if matches!(lhs.ty, Ty::F32 | Ty::F64) {
                    self.float(*op, lhs.ty == Ty::F64)?;
                } else {
                    self.integer(*op, matches!(lhs.ty, Ty::Int { signed: true, .. }))?;
                }
            }
            Kind::Call(..)
            | Kind::Record(_)
            | Kind::Field(..)
            | Kind::ArraySet(..)
            | Kind::ArrayLen(_)
            | Kind::ArrayPush(..)
            | Kind::Select(..)
            | Kind::IsSome(_)
            | Kind::Payload(_)
            | Kind::TextLen(_)
            | Kind::FileOpen(..)
            | Kind::FileTransfer { .. }
            | Kind::FileClose(_) => {
                let saved = self.used;
                let slot = self.value_slot(e.ty)?;
                self.value(e, slot)?;
                self.load(A, slot);
                self.used = saved;
            }
            _ => return Err("expected a scalar AArch64 expression".into()),
        }
        self.normalize(A, e.ty);
        Ok(())
    }

    fn integer(&mut self, op: Bin, signed: bool) -> Result<(), String> {
        use Bin::*;
        let encoding = match op {
            Add => 0x8b00_0000,
            Sub => 0xcb00_0000,
            Mul => 0x9b00_7c00,
            BitAnd => 0x8a00_0000,
            BitOr => 0xaa00_0000,
            BitXor => 0xca00_0000,
            Shl => 0x9ac0_2000,
            Shr if signed => 0x9ac0_2800,
            Shr => 0x9ac0_2400,
            Div | Rem => {
                self.code
                    .rrr(if signed { 0x9ac0_0c00 } else { 0x9ac0_0800 }, C, A, B);
                if op == Rem {
                    self.code.rrr(0x9b00_8000 | (u32::from(A) << 10), A, C, B);
                } else {
                    self.code.mov(A, C);
                }
                return Ok(());
            }
            Eq | Ne | Lt | Le | Gt | Ge => {
                self.code.cmp(A, B);
                self.code.set(
                    A,
                    match (op, signed) {
                        (Eq, _) => EQ,
                        (Ne, _) => NE,
                        (Lt, true) => 11,
                        (Le, true) => 13,
                        (Gt, true) => 12,
                        (Ge, true) => 10,
                        (Lt, false) => 3,
                        (Le, false) => 9,
                        (Gt, false) => 8,
                        _ => 2,
                    },
                );
                return Ok(());
            }
            _ => return Err("unsupported AArch64 integer operator".into()),
        };
        self.code.rrr(encoding, A, A, B);
        Ok(())
    }

    fn float(&mut self, op: Bin, double: bool) -> Result<(), String> {
        use Bin::*;
        let width = if double { 1 << 22 } else { 0 };
        self.code.fp_from_int(16, A, double);
        self.code.fp_from_int(17, B, double);
        let encoding = match op {
            Add => 0x1e20_2800,
            Sub => 0x1e20_3800,
            Mul => 0x1e20_0800,
            Div => 0x1e20_1800,
            Eq | Ne | Lt | Le | Gt | Ge => {
                self.code.rrr(0x1e20_2000 | width, 0, 16, 17); // fcmp
                self.code.set(
                    A,
                    match op {
                        Eq => EQ,
                        Ne => NE,
                        Lt => 4,
                        Le => 9,
                        Gt => 12,
                        _ => 10,
                    },
                );
                return Ok(());
            }
            _ => return Err("unsupported AArch64 floating operator".into()),
        };
        self.code.rrr(encoding | width, 16, 16, 17);
        self.code.fp_to_int(A, 16, double);
        Ok(())
    }

    fn checked(&mut self, op: Bin, lhs: &Expr, rhs: &Expr, dest: i32) -> Result<(), String> {
        use Bin::*;
        let Ty::Int { bits, signed } = lhs.ty else {
            return Err("expected checked integer".into());
        };
        self.operands(lhs, rhs)?;
        let mut fail = Vec::new();
        if matches!(op, Div | Rem) {
            self.code.cmp(B, ZR);
            fail.push(self.code.jump(Some(EQ)));
            if signed {
                self.code.imm(C, (i64::MIN >> (64 - bits)) as u64);
                self.code.cmp(A, C);
                let safe = self.code.jump(Some(NE));
                self.code.imm(C, u64::MAX);
                self.code.cmp(B, C);
                fail.push(self.code.jump(Some(EQ)));
                self.here(safe)?;
            }
            self.integer(op, signed)?;
        } else if bits == 64 && op == Mul {
            self.code
                .rrr(if signed { 0x9b40_7c00 } else { 0x9bc0_7c00 }, C, A, B);
            self.integer(Mul, signed)?;
            if signed {
                self.code.rr(0x937f_fc00, B, A); // asr x10,x9,#63
                self.code.cmp(C, B);
            } else {
                self.code.cmp(C, ZR);
            }
            fail.push(self.code.jump(Some(NE)));
        } else if bits == 64 {
            let (encoding, cond) = match op {
                Add => (0xab00_0000, if signed { 6 } else { 2 }),
                Sub => (0xeb00_0000, if signed { 6 } else { 3 }),
                _ => return Err("unsupported checked AArch64 operator".into()),
            };
            self.code.rrr(encoding, A, A, B);
            fail.push(self.code.jump(Some(cond)));
        } else {
            self.integer(op, signed)?;
            self.code.mov(C, A);
            self.normalize(A, lhs.ty);
            self.code.cmp(C, A);
            fail.push(self.code.jump(Some(NE)));
        }
        self.normalize(A, lhs.ty);
        self.store(dest + 8, A);
        self.code.imm(A, 1);
        let done = self.code.jump(None);
        for failure in fail {
            self.here(failure)?;
        }
        self.store(dest + 8, ZR);
        self.code.mov(A, ZR);
        self.here(done)?;
        self.store(dest, A);
        Ok(())
    }
}
