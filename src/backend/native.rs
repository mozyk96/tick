//! Direct instruction selection from verified Tick CFGs.
use super::{
    abi::{self, Convention},
    coff,
    cpu::{Cpu, Tune},
    division, elf,
    object::{Data, Reloc, Target},
    runtime, slp,
    x86::*,
};
use crate::ir::{Expr, Function, Kind, Op, Program, Term, Ty};
use crate::syntax::{Bin, Un};
use crate::technology::{Report, Technologies, Technology};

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

pub(super) fn object(
    program: &Program,
    convention: abi::Convention,
    cpu: Cpu,
    selected: Technologies,
    report: &mut Report,
) -> Result<Vec<u8>, String> {
    let entry = program
        .functions
        .get(program.entry)
        .ok_or("program has no entry")?;
    if entry.params.len() != 2 * usize::from(program.process_args)
        || !matches!(entry.ret, Ty::Void | crate::ir::I32)
    {
        return Err("entry function must take no parameters and return void or i32".into());
    }
    let mut code = Code {
        mode32: convention.is_32(),
        ..Code::default()
    };
    let mut data = Data::default();
    let mut relocs = Vec::new();
    let mut symbols = Vec::with_capacity(program.functions.len());
    for (id, function) in program.functions.iter().enumerate() {
        let start = code.pos();
        let unwind = Lower {
            code: &mut code,
            data: &mut data,
            relocs: &mut relocs,
            locals: Vec::new(),
            used: 0,
            high_water: 0,
            held: 0,
            cpu,
            selected,
            report,
            id,
            calls: abi::CallFrame::new(convention),
            heap_text: program.heap_text,
            record_text: &program.record_text,
        }
        .function(function)
        .map_err(|err| format!("function {}: {err}", function.name))?;
        symbols.push((start, code.pos() - start, unwind));
    }
    let start = code.pos();
    let windows = convention == abi::Convention::Win64;
    let entry_frame = abi::SHADOW
        + if windows && program.process_args {
            16
        } else {
            0
        };
    let unwind = if windows || convention.is_32() {
        let area = code.prologue();
        code.finish_frame(area, entry_frame);
        if windows && program.process_args {
            code.store(RBP, -8, RCX);
            code.store(RBP, -16, RDX);
        }
        if matches!(convention, abi::Convention::Win64 | abi::Convention::Win32) {
            runtime::init_windows(&mut code, &mut relocs);
        }
        coff::Unwind {
            frame: entry_frame as u32,
            prologue: 11,
        }
    } else {
        code.push(RBP);
        code.mov(RBP, RSP);
        coff::Unwind::default()
    };
    if program.process_args {
        let (count, argv) = match convention {
            Convention::SysV => (RDI, RSI),
            Convention::Win64 => {
                code.load(RCX, RBP, -8);
                code.load(RDX, RBP, -16);
                (RCX, RDX)
            }
            Convention::SysV32 | Convention::Win32 => {
                code.load(RCX, RBP, 8);
                code.load(RDX, RBP, 12);
                (RCX, RDX)
            }
        };
        code.norm(count, 32, false);
        code.alu(0x85, count, count);
        let empty = code.jump(Some(E));
        code.lea(count, count, -1);
        code.patch(empty, code.pos())?;
        code.lea(argv, argv, convention.word());
        if convention.is_32() {
            code.store(RSP, 0, count);
            code.store(RSP, 4, argv);
        }
    }
    relocs.push(Reloc {
        offset: code.call(),
        target: Target::Function(program.entry),
    });
    if entry.ret == Ty::Void {
        code.alu(0x31, RAX, RAX);
    }
    if windows {
        let area = code.windows_epilogue();
        code.finish_frame(area, entry_frame);
        symbols.push((start, code.pos() - start, unwind));
        return coff::object(code.bytes, data.bytes, &symbols, &relocs);
    }
    if convention == abi::Convention::Win32 {
        code.leave_ret();
        symbols.push((start, code.pos() - start, unwind));
        return coff::object32(code.bytes, data.bytes, &symbols, &relocs);
    }
    code.leave_ret();
    let ranges = symbols
        .iter()
        .map(|&(start, len, _)| (start, len))
        .collect::<Vec<_>>();
    if convention == abi::Convention::SysV32 {
        let main = (start, code.pos() - start);
        return elf::object32(code.bytes, &data.bytes, &ranges, main, &relocs);
    }
    elf::object(
        elf::Machine::X86_64,
        &code.bytes,
        &data.bytes,
        &ranges,
        (start, code.pos() - start),
        &relocs,
    )
}

struct Lower<'a> {
    code: &'a mut Code,
    data: &'a mut Data,
    relocs: &'a mut Vec<Reloc>,
    locals: Vec<i32>,
    used: i32,
    high_water: i32,
    held: usize,
    cpu: Cpu,
    selected: Technologies,
    report: &'a mut Report,
    id: usize,
    calls: abi::CallFrame,
    heap_text: bool,
    record_text: &'a [Vec<u16>],
}

// These caller-saved registers are reserved for live left operands. Limit
// register residence to subtrees lowered without a call or runtime helper.
const TEMP_REGS: [u8; 4] = [R10, R11, R8, R9];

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
        if let Some(bytes) = ty.storage_bytes(self.calls.abi.word() as u32) {
            return self.slots(bytes as i32);
        }
        self.slots(self.calls.abi.word() * abi::parts(ty).len() as i32)
    }

    fn function(mut self, function: &Function) -> Result<coff::Unwind, String> {
        for &ty in &function.locals {
            let slot = self.value_slot(ty)?;
            self.locals.push(slot);
        }
        let sret = self
            .calls
            .abi
            .hidden(function.ret)
            .then(|| self.slots(self.calls.abi.word()))
            .transpose()?;
        let permanent = self.used;
        let start = self.code.pos();
        let first_reloc = self.relocs.len();
        let frame = self.code.prologue();
        abi::incoming(
            self.code,
            self.calls.abi,
            &function.params,
            &self.locals[..function.params.len()],
            sret,
        );
        for (&ty, &slot) in function
            .locals
            .iter()
            .zip(&self.locals)
            .skip(function.params.len())
        {
            if self.heap_text {
                self.code.imm(RAX, 0);
                for text in ty.text_slots(self.record_text) {
                    self.code
                        .store(RBP, slot + i32::from(text) * self.calls.abi.word(), RAX);
                }
            }
        }
        let mut labels = Vec::new();
        let mut branches = Vec::new();
        let mut epilogues = Vec::new();
        for (index, block) in function.blocks.iter().enumerate() {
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
                    Op::Set(local, expr) => {
                        let place = self.locals[*local];
                        if self.managed(expr.ty) {
                            let value = self.value_slot(expr.ty)?;
                            self.expr(expr, value)?;
                            self.text_refs(expr.ty, place, false, false)?;
                            self.copy(value, place, usize::from(expr.ty.words()));
                        } else {
                            self.expr(expr, place)?;
                        }
                    }
                    Op::Eval(expr) => {
                        let dest = self.value_slot(expr.ty)?;
                        self.expr(expr, dest)?;
                        self.text_refs(expr.ty, dest, false, false)?;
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
                        if let Kind::Call(id, args) = &expr.kind
                            && *id == self.id
                            && self.selected.contains(Technology::TailCall)
                            && !args
                                .iter()
                                .any(|arg| matches!(arg.kind, Kind::BorrowBytes(b) if !b.indirect))
                        {
                            let mut values = Vec::with_capacity(args.len());
                            for arg in args {
                                let slot = self.value_slot(arg.ty)?;
                                self.expr(arg, slot)?;
                                values.push((slot, abi::parts(arg.ty).len()));
                            }
                            for (i, (slot, parts)) in values.into_iter().enumerate() {
                                self.copy(slot, self.locals[i], parts);
                            }
                            branches.push((self.code.jump(None), 0));
                            self.report.add(Technology::TailCall, 1);
                            self.used = permanent;
                            continue;
                        } else if let (Some(pointer), Kind::Call(id, args)) = (sret, &expr.kind)
                            && self.selected.contains(Technology::Memory)
                        {
                            self.call(*id, args, expr.ty, abi::Destination::Forward(pointer))?;
                            self.report.add(Technology::Memory, 1);
                        } else if abi::parts(expr.ty).len() == 1 {
                            self.scalar(expr)?;
                            abi::return_scalar(self.code, function.ret);
                        } else {
                            let result = self.value_slot(expr.ty)?;
                            self.expr(expr, result)?;
                            abi::return_value(
                                self.code,
                                self.calls.abi,
                                function.ret,
                                result,
                                sret,
                            );
                        }
                    }
                    if self.calls.abi == abi::Convention::Win64 {
                        epilogues.push(self.code.windows_epilogue());
                    } else {
                        self.code.leave_ret();
                    }
                }
                Term::Unreachable => self.code.trap(),
            }
            self.used = permanent;
        }
        for (offset, target) in branches {
            self.code.patch(offset, labels[target])?;
        }
        let size = self
            .high_water
            .checked_add(self.calls.outgoing)
            .and_then(|size| size.checked_add(15))
            .ok_or("native frame and outgoing call area exceed encodable size")?
            & !15;
        self.code.finish_frame(frame, size);
        for area in epilogues {
            self.code.finish_frame(area, size);
        }
        let mut prologue = frame + 4 - start;
        if size >= 4096 {
            // MinGW's special-convention probe preserves incoming arguments and
            // RAX. Insert before the alloc; all intra-body rel32s stay valid.
            let i686 = self.code.mode32;
            if !i686 && self.calls.abi == abi::Convention::SysV {
                return Ok(coff::Unwind::default());
            }
            let at = frame - if i686 { 2 } else { 3 };
            let mut probe = Code {
                mode32: i686,
                ..Code::default()
            };
            let displacement = if i686 {
                probe.probe_i686_frame(size)?;
                None
            } else {
                probe.imm(RAX, size as u64);
                Some(probe.call())
            };
            let length = probe.pos();
            let removed = if i686 { 6 } else { 0 };
            self.code.bytes.splice(at..at + removed, probe.bytes);
            for reloc in &mut self.relocs[first_reloc..] {
                reloc.offset += length - removed;
            }
            if let Some(displacement) = displacement {
                self.relocs.push(Reloc {
                    offset: at + displacement,
                    target: Target::Call("___chkstk_ms"),
                });
            }
            prologue += length - removed;
        }
        Ok(coff::Unwind {
            frame: size as u32,
            prologue: prologue as u8,
        })
    }

    fn pack_pair(&mut self, first: &Op, second: &Op) -> bool {
        let Some(pair) = slp::products(first, second) else {
            return false;
        };
        if !self.cpu.sse41
            || match pair.bits {
                32 => false,
                64 => !self.cpu.avx512dq_vl || self.code.mode32,
                _ => true,
            }
        {
            return false;
        }
        let wide = pair.bits == 64;
        for (xmm, [lo, hi]) in (0..).zip(pair.lanes) {
            self.leaf(lo, RAX);
            self.code.reg_to_xmm(xmm, RAX, wide);
            self.leaf(hi, RAX);
            self.code.insert_lane1(xmm, RAX, wide);
        }
        self.code.packed_mul(wide);
        self.code.xmm_to_reg(RAX, 0, wide);
        self.normalize(RAX, pair.results[0]);
        self.store(self.locals[pair.destinations[0]], RAX);
        self.code.extract_lane1(RAX, wide);
        self.normalize(RAX, pair.results[1]);
        self.store(self.locals[pair.destinations[1]], RAX);
        true
    }

    fn copy(&mut self, source: i32, dest: i32, count: usize) {
        if source != dest {
            for part in 0..count as i32 {
                self.load(RAX, source + part * self.calls.abi.word());
                self.store(dest + part * self.calls.abi.word(), RAX);
            }
        }
    }

    fn optional_result(&mut self, expr: &Expr, dest: i32) -> Result<(), String> {
        let word = self.calls.abi.word();
        self.code.alu(0x85, RAX, RAX);
        let failed = self.code.jump(Some(8)); // sign flag
        self.store(dest + word, RAX);
        self.code.imm(RAX, 1);
        let done = self.code.jump(None);
        self.here(failed)?;
        self.code.alu(0x31, RAX, RAX);
        self.store(dest + word, RAX);
        self.here(done)?;
        self.store(dest, RAX);
        let _ = expr;
        Ok(())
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

    // Check the unsigned index before forming the address of a typed element.
    // The successful path puts the address in RCX.
    fn array_address(&mut self, array: crate::ir::Buffer, element: Ty) -> usize {
        let word = self.calls.abi.word();
        if array.len == 0 {
            runtime::buffer_address(self.code, RCX, self.locals[array.local], array.indirect);
            self.code.load(RDX, RCX, word);
        } else {
            self.code.imm(RDX, array.len.into());
        }
        self.code.alu(0x39, RDX, RAX);
        let outside = self.code.jump(Some(BE));
        self.code.imm(RDX, element.array_stride(word));
        self.code.imul(RAX, RDX);
        if array.len == 0 {
            self.code.load(RCX, RCX, 0);
        } else {
            runtime::buffer_address(self.code, RCX, self.locals[array.local], array.indirect);
        }
        self.code.alu(0x01, RCX, RAX);
        outside
    }

    fn heap(
        &mut self,
        name: &'static str,
        args: &[(abi::Class, i32)],
        ret: Ty,
        dest: i32,
    ) -> Result<(), String> {
        abi::call(
            self.code,
            &mut self.calls,
            args,
            ret,
            abi::Destination::Frame(dest),
            Target::Call(name),
            self.relocs,
        )
    }

    fn managed(&self, ty: Ty) -> bool {
        self.heap_text && ty.text_slots(self.record_text).next().is_some()
    }

    // Literal data is preceded by a zero (immortal) count. A heap text
    // holds a positive count immediately before its bytes. Null pointer
    // slots are either inactive option payloads or cleared locals.
    fn text_refs(&mut self, ty: Ty, slot: i32, indirect: bool, retain: bool) -> Result<(), String> {
        if !self.managed(ty) {
            return Ok(());
        }
        let word = self.calls.abi.word();
        let saved = self.used;
        let freed = if retain { 0 } else { self.slots(word)? };
        for field in ty.text_slots(self.record_text) {
            let offset = i32::from(field) * word;
            if indirect {
                self.load(RCX, slot);
                self.code.load(RAX, RCX, offset);
            } else {
                self.load(RAX, slot + offset);
            }
            self.code.alu(0x85, RAX, RAX);
            let null = self.code.jump(Some(E));
            self.code.load(RDX, RAX, -word);
            self.code.alu(0x85, RDX, RDX);
            let immortal = self.code.jump(Some(E));
            self.code.imm(RCX, 1);
            self.code.alu(if retain { 0x01 } else { 0x29 }, RDX, RCX);
            self.code.store(RAX, -word, RDX);
            if !retain {
                let more = self.code.jump(Some(NE));
                self.code.lea(RAX, RAX, -word);
                self.store(freed, RAX);
                self.heap("free", &[(abi::Class::Int, freed)], Ty::Void, freed)?;
                self.here(more)?;
            }
            self.here(immortal)?;
            self.here(null)?;
        }
        self.used = saved;
        Ok(())
    }

    fn text_from_utf8(
        &mut self,
        array: crate::ir::Buffer,
        validate: usize,
        dest: i32,
    ) -> Result<(), String> {
        let word = self.calls.abi.word();
        let bytes = self.slots(word)?;
        let length = self.slots(word)?;
        let descriptor = self.slots(word)?;
        self.code.alu(0x31, RAX, RAX);
        for part in 0..3 {
            self.store(dest + part * word, RAX);
        }
        runtime::buffer_address(self.code, RCX, self.locals[array.local], array.indirect);
        if array.len == 0 {
            self.code.load(RAX, RCX, 0);
            self.store(bytes, RAX);
            self.code.load(RAX, RCX, word);
            self.store(length, RAX);
        } else {
            let header = self.slots(3 * word)?;
            self.store(bytes, RCX);
            self.store(header, RCX);
            self.code.imm(RAX, array.len.into());
            self.store(length, RAX);
            self.store(header + word, RAX);
            self.store(header + 2 * word, RAX);
            self.code.lea(RCX, RBP, header);
        }
        self.store(descriptor, RCX);
        self.copy_utf8(descriptor, bytes, length, validate, dest)
    }

    fn arg_at(
        &mut self,
        index: &Expr,
        count: usize,
        argv: usize,
        validate: usize,
        dest: i32,
    ) -> Result<(), String> {
        let word = self.calls.abi.word();
        self.code.alu(0x31, RAX, RAX);
        for part in 0..3 {
            self.store(dest + part * word, RAX);
        }
        self.scalar(index)?;
        self.load(RCX, self.locals[count]);
        self.code.alu(0x39, RCX, RAX);
        let outside = self.code.jump(Some(BE));
        self.code.imm(RCX, word as u64);
        self.code.imul(RAX, RCX);
        self.load(RCX, self.locals[argv]);
        self.code.alu(0x01, RCX, RAX);
        self.code.load(RAX, RCX, 0);
        let header = self.slots(word * 3)?;
        let descriptor = self.slots(word)?;
        self.store(header, RAX);
        self.heap(
            "strlen",
            &[(abi::Class::Int, header)],
            Ty::Int {
                signed: false,
                bits: word as u8 * 8,
            },
            header + word,
        )?;
        self.load(RAX, header + word);
        self.store(header + word * 2, RAX);
        self.code.lea(RCX, RBP, header);
        self.store(descriptor, RCX);
        self.copy_utf8(descriptor, header, header + word, validate, dest)?;
        self.here(outside)
    }

    fn process_run(
        &mut self,
        executable: &Expr,
        args: crate::ir::Buffer,
        dest: i32,
    ) -> Result<(), String> {
        if self.calls.abi != Convention::SysV {
            return Err("process_run is only implemented for Linux x86-64".into());
        }
        let word = self.calls.abi.word();
        let ptr_ty = Ty::Int {
            signed: false,
            bits: word as u8 * 8,
        };
        let i32_ty = crate::ir::I32;

        // Initialize result to None (0, 0).
        self.code.alu(0x31, RAX, RAX);
        self.store(dest, RAX);
        self.store(dest + word, RAX);

        let exec_slot = self.value_slot(Ty::Text)?;
        self.expr(executable, exec_slot)?;

        let argc_slot = self.slots(word)?;
        let data_ptr_slot = self.slots(word)?;
        let argv_slot = self.slots(word)?;
        let exec_cstr_slot = self.slots(word)?;
        let idx_slot = self.slots(word)?;
        let elem_ptr_slot = self.slots(word)?;
        let elem_len_slot = self.slots(word)?;
        let alloc_size_slot = self.slots(word)?;
        let elem_size_slot = self.slots(word)?;
        let cstr_slot = self.slots(word)?;
        let zero_slot = self.slots(word)?;
        let res_slot = self.slots(word)?;
        let pipe_slot = self.slots(word)?;
        let flags_slot = self.slots(word)?;
        let pid_slot = self.slots(word)?;
        let fd0_slot = self.slots(word)?;
        let fd1_slot = self.slots(word)?;
        let status_slot = self.slots(word)?;
        let one_slot = self.slots(word)?;
        let buf_addr_slot = self.slots(word)?;
        let wait_res_slot = self.slots(word)?;

        self.code.alu(0x31, RAX, RAX);
        self.store(argv_slot, RAX);
        self.store(exec_cstr_slot, RAX);
        self.store(zero_slot, RAX);

        let mut fail_jumps = Vec::new();

        // Reject empty executable.
        self.load(RAX, exec_slot + word);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(E)));

        // Reject embedded NUL in executable.
        self.heap(
            "memchr",
            &[
                (abi::Class::Int, exec_slot),
                (abi::Class::Int, zero_slot),
                (abi::Class::Int, exec_slot + word),
            ],
            ptr_ty,
            res_slot,
        )?;
        self.load(RAX, res_slot);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(NE)));

        // Allocate NUL-terminated executable string.
        self.load(RAX, exec_slot + word);
        self.code.imm(RCX, 1);
        self.code.alu(0x01, RAX, RCX);
        self.store(alloc_size_slot, RAX);
        self.heap(
            "malloc",
            &[(abi::Class::Int, alloc_size_slot)],
            ptr_ty,
            exec_cstr_slot,
        )?;
        self.load(RAX, exec_cstr_slot);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(E)));

        self.heap(
            "memcpy",
            &[
                (abi::Class::Int, exec_cstr_slot),
                (abi::Class::Int, exec_slot),
                (abi::Class::Int, exec_slot + word),
            ],
            ptr_ty,
            res_slot,
        )?;
        self.load(RCX, exec_cstr_slot);
        self.load(RDX, exec_slot + word);
        self.code.alu(0x01, RCX, RDX);
        self.code.alu(0x31, RAX, RAX);
        self.code.store_byte(RCX, RAX);

        // Load args length and data pointer.
        if args.len == 0 {
            runtime::buffer_address(self.code, RCX, self.locals[args.local], args.indirect);
            self.code.load(RAX, RCX, word);
            self.store(argc_slot, RAX);
            self.code.load(RCX, RCX, 0);
            self.store(data_ptr_slot, RCX);
        } else {
            runtime::buffer_address(self.code, RCX, self.locals[args.local], args.indirect);
            self.store(data_ptr_slot, RCX);
            self.code.imm(RAX, args.len.into());
            self.store(argc_slot, RAX);
        }

        // Allocate argv = calloc(argc + 2, 8).
        self.load(RAX, argc_slot);
        self.code.imm(RCX, 2);
        self.code.alu(0x01, RAX, RCX);
        self.store(alloc_size_slot, RAX);
        self.code.imm(RAX, word as u64);
        self.store(elem_size_slot, RAX);
        self.heap(
            "calloc",
            &[
                (abi::Class::Int, alloc_size_slot),
                (abi::Class::Int, elem_size_slot),
            ],
            ptr_ty,
            argv_slot,
        )?;
        self.load(RAX, argv_slot);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(E)));

        // argv[0] = exec_cstr
        self.load(RCX, argv_slot);
        self.load(RAX, exec_cstr_slot);
        self.code.store(RCX, 0, RAX);

        // Copy each argument into a NUL-terminated C string.
        self.code.alu(0x31, RAX, RAX);
        self.store(idx_slot, RAX);
        let loop_head = self.code.pos();
        self.load(RAX, idx_slot);
        self.load(RCX, argc_slot);
        self.code.alu(0x39, RCX, RAX);
        let loop_done = self.code.jump(Some(BE));

        self.code.imm(RCX, (word * 2) as u64);
        self.code.imul(RAX, RCX);
        self.load(RCX, data_ptr_slot);
        self.code.alu(0x01, RCX, RAX);
        self.code.load(RAX, RCX, 0);
        self.store(elem_ptr_slot, RAX);
        self.code.load(RAX, RCX, word);
        self.store(elem_len_slot, RAX);

        self.code.alu(0x85, RAX, RAX);
        let skip_memchr = self.code.jump(Some(E));
        self.heap(
            "memchr",
            &[
                (abi::Class::Int, elem_ptr_slot),
                (abi::Class::Int, zero_slot),
                (abi::Class::Int, elem_len_slot),
            ],
            ptr_ty,
            res_slot,
        )?;
        self.load(RAX, res_slot);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(NE)));
        self.here(skip_memchr)?;

        self.load(RAX, elem_len_slot);
        self.code.imm(RCX, 1);
        self.code.alu(0x01, RAX, RCX);
        self.store(alloc_size_slot, RAX);
        self.heap(
            "malloc",
            &[(abi::Class::Int, alloc_size_slot)],
            ptr_ty,
            cstr_slot,
        )?;
        self.load(RAX, cstr_slot);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(E)));

        self.load(RAX, elem_len_slot);
        self.code.alu(0x85, RAX, RAX);
        let skip_memcpy = self.code.jump(Some(E));
        self.heap(
            "memcpy",
            &[
                (abi::Class::Int, cstr_slot),
                (abi::Class::Int, elem_ptr_slot),
                (abi::Class::Int, elem_len_slot),
            ],
            ptr_ty,
            res_slot,
        )?;
        self.here(skip_memcpy)?;

        self.load(RCX, cstr_slot);
        self.load(RDX, elem_len_slot);
        self.code.alu(0x01, RCX, RDX);
        self.code.alu(0x31, RAX, RAX);
        self.code.store_byte(RCX, RAX);

        self.load(RAX, idx_slot);
        self.code.imm(RCX, 1);
        self.code.alu(0x01, RAX, RCX);
        self.code.imm(RCX, word as u64);
        self.code.imul(RAX, RCX);
        self.load(RCX, argv_slot);
        self.code.alu(0x01, RCX, RAX);
        self.load(RAX, cstr_slot);
        self.code.store(RCX, 0, RAX);

        self.load(RAX, idx_slot);
        self.code.imm(RCX, 1);
        self.code.alu(0x01, RAX, RCX);
        self.store(idx_slot, RAX);
        let loop_back = self.code.jump(None);
        self.code.patch(loop_back, loop_head)?;

        self.here(loop_done)?;

        // pipe2(&fds, O_CLOEXEC)
        self.code.lea(RAX, RBP, pipe_slot);
        self.store(buf_addr_slot, RAX);
        self.code.imm(RAX, 0x80000);
        self.store(flags_slot, RAX);
        self.heap(
            "pipe2",
            &[
                (abi::Class::Int, buf_addr_slot),
                (abi::Class::Int, flags_slot),
            ],
            i32_ty,
            res_slot,
        )?;
        self.load(RAX, res_slot);
        self.code.norm(RAX, 32, true);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(NE)));

        self.load(RAX, pipe_slot);
        self.code.norm(RAX, 32, true);
        self.store(fd0_slot, RAX);
        self.load(RAX, pipe_slot + 4);
        self.code.norm(RAX, 32, true);
        self.store(fd1_slot, RAX);

        // fork()
        self.heap("fork", &[], i32_ty, pid_slot)?;
        self.load(RAX, pid_slot);
        self.code.norm(RAX, 32, true);
        self.code.alu(0x85, RAX, RAX);
        let is_child = self.code.jump(Some(E));
        let fork_failed = self.code.jump(Some(8)); // SF=1 (< 0)

        // Parent path
        self.heap("close", &[(abi::Class::Int, fd1_slot)], i32_ty, res_slot)?;
        self.code.alu(0x31, RAX, RAX);
        self.store(status_slot, RAX);
        self.code.lea(RAX, RBP, status_slot);
        self.store(buf_addr_slot, RAX);
        self.code.imm(RAX, 4);
        self.store(one_slot, RAX);
        self.heap(
            "read",
            &[
                (abi::Class::Int, fd0_slot),
                (abi::Class::Int, buf_addr_slot),
                (abi::Class::Int, one_slot),
            ],
            ptr_ty,
            res_slot,
        )?;
        self.heap(
            "close",
            &[(abi::Class::Int, fd0_slot)],
            i32_ty,
            wait_res_slot,
        )?;
        self.code.alu(0x31, RAX, RAX);
        self.store(flags_slot, RAX);
        self.heap(
            "waitpid",
            &[
                (abi::Class::Int, pid_slot),
                (abi::Class::Int, buf_addr_slot),
                (abi::Class::Int, flags_slot),
            ],
            i32_ty,
            wait_res_slot,
        )?;

        self.load(RAX, res_slot);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(G)));

        self.load(RAX, wait_res_slot);
        self.code.norm(RAX, 32, true);
        self.code.alu(0x85, RAX, RAX);
        fail_jumps.push(self.code.jump(Some(8)));

        self.load(RAX, status_slot);
        self.code.imm(RCX, 0x7f);
        self.code.alu(0x21, RAX, RCX);
        fail_jumps.push(self.code.jump(Some(NE)));

        // WEXITSTATUS(status) = (status >> 8) & 0xff
        self.load(RAX, status_slot);
        self.code.imm(RCX, 8);
        self.code.group(0xd3, RAX, 5);
        self.code.imm(RCX, 0xff);
        self.code.alu(0x21, RAX, RCX);
        self.store(dest + word, RAX);
        self.code.imm(RAX, 1);
        self.store(dest, RAX);
        let parent_done = self.code.jump(None);

        // Fork failed path: close both pipe fds and cleanup
        self.here(fork_failed)?;
        self.heap("close", &[(abi::Class::Int, fd0_slot)], i32_ty, res_slot)?;
        self.heap("close", &[(abi::Class::Int, fd1_slot)], i32_ty, res_slot)?;
        fail_jumps.push(self.code.jump(None));

        // Child path
        self.here(is_child)?;
        self.heap("close", &[(abi::Class::Int, fd0_slot)], i32_ty, res_slot)?;
        self.heap(
            "execvp",
            &[
                (abi::Class::Int, exec_cstr_slot),
                (abi::Class::Int, argv_slot),
            ],
            i32_ty,
            res_slot,
        )?;
        self.code.imm(RAX, 1);
        self.store(status_slot, RAX);
        self.store(one_slot, RAX);
        self.code.lea(RAX, RBP, status_slot);
        self.store(buf_addr_slot, RAX);
        self.heap(
            "write",
            &[
                (abi::Class::Int, fd1_slot),
                (abi::Class::Int, buf_addr_slot),
                (abi::Class::Int, one_slot),
            ],
            ptr_ty,
            res_slot,
        )?;
        self.heap("close", &[(abi::Class::Int, fd1_slot)], i32_ty, res_slot)?;
        self.code.imm(RAX, 127);
        self.store(status_slot, RAX);
        self.heap(
            "_exit",
            &[(abi::Class::Int, status_slot)],
            Ty::Void,
            res_slot,
        )?;

        // Cleanup path
        for jump in fail_jumps {
            self.here(jump)?;
        }
        self.here(parent_done)?;

        self.load(RAX, argv_slot);
        self.code.alu(0x85, RAX, RAX);
        let skip_argv_free = self.code.jump(Some(E));
        self.code.imm(RAX, 1);
        self.store(idx_slot, RAX);
        let free_loop = self.code.pos();
        self.load(RAX, idx_slot);
        self.load(RCX, argc_slot);
        self.code.alu(0x39, RCX, RAX);
        let free_loop_done = self.code.jump(Some(B)); // argc < idx
        self.code.imm(RCX, word as u64);
        self.code.imul(RAX, RCX);
        self.load(RCX, argv_slot);
        self.code.alu(0x01, RCX, RAX);
        self.code.load(RAX, RCX, 0);
        self.store(cstr_slot, RAX);
        self.code.alu(0x85, RAX, RAX);
        let skip_elem_free = self.code.jump(Some(E));
        self.heap("free", &[(abi::Class::Int, cstr_slot)], Ty::Void, res_slot)?;
        self.here(skip_elem_free)?;
        self.load(RAX, idx_slot);
        self.code.imm(RCX, 1);
        self.code.alu(0x01, RAX, RCX);
        self.store(idx_slot, RAX);
        let free_back = self.code.jump(None);
        self.code.patch(free_back, free_loop)?;
        self.here(free_loop_done)?;
        self.heap("free", &[(abi::Class::Int, argv_slot)], Ty::Void, res_slot)?;
        self.here(skip_argv_free)?;

        self.load(RAX, exec_cstr_slot);
        self.code.alu(0x85, RAX, RAX);
        let skip_exec_free = self.code.jump(Some(E));
        self.heap(
            "free",
            &[(abi::Class::Int, exec_cstr_slot)],
            Ty::Void,
            res_slot,
        )?;
        self.here(skip_exec_free)?;

        self.text_refs(Ty::Text, exec_slot, false, false)
    }

    fn copy_utf8(
        &mut self,
        descriptor: i32,
        bytes: i32,
        length: i32,
        validate: usize,
        dest: i32,
    ) -> Result<(), String> {
        let word = self.calls.abi.word();
        let pointer_ty = Ty::Int {
            signed: false,
            bits: word as u8 * 8,
        };
        let result = self.slots(word)?;
        abi::call(
            self.code,
            &mut self.calls,
            &[(abi::Class::Int, descriptor)],
            Ty::Bool,
            abi::Destination::Frame(result),
            Target::Function(validate),
            self.relocs,
        )?;
        self.load(RAX, result);
        self.code.alu(0x85, RAX, RAX);
        let invalid = self.code.jump(Some(E));
        let size = self.slots(word)?;
        let limit = if word == 4 {
            i32::MAX as u64
        } else {
            i64::MAX as u64
        };
        self.load(RAX, length);
        self.code.imm(RCX, limit - word as u64);
        self.code.alu(0x39, RAX, RCX);
        let oversized = self.code.jump(Some(A));
        self.code.lea(RAX, RAX, word);
        self.store(size, RAX);
        self.heap("malloc", &[(abi::Class::Int, size)], pointer_ty, result)?;
        self.load(RAX, result);
        self.code.alu(0x85, RAX, RAX);
        let failed = self.code.jump(Some(E));
        self.code.imm(RCX, 1);
        self.code.store(RAX, 0, RCX);
        self.store(dest, RCX);
        self.code.lea(RAX, RAX, word);
        self.store(dest + word, RAX);
        self.load(RCX, length);
        self.store(dest + 2 * word, RCX);
        self.code.alu(0x85, RCX, RCX);
        let empty = self.code.jump(Some(E));
        self.heap(
            "memcpy",
            &[
                (abi::Class::Int, dest + word),
                (abi::Class::Int, bytes),
                (abi::Class::Int, length),
            ],
            pointer_ty,
            result,
        )?;
        self.here(empty)?;
        self.here(failed)?;
        self.here(oversized)?;
        self.here(invalid)
    }

    fn array_drop(
        &mut self,
        array: crate::ir::Buffer,
        element: Ty,
        dest: i32,
    ) -> Result<(), String> {
        let word = self.calls.abi.word();
        let local = self.locals[array.local];
        if self.managed(element) {
            let cursor = self.slots(word)?;
            let remaining = self.slots(word)?;
            if array.len == 0 {
                self.load(RAX, local);
                self.load(RCX, local + word);
            } else {
                self.code.lea(RAX, RBP, local);
                self.code.imm(RCX, array.len.into());
            }
            self.store(cursor, RAX);
            self.store(remaining, RCX);
            let next = self.code.pos();
            self.load(RAX, remaining);
            self.code.alu(0x85, RAX, RAX);
            let done = self.code.jump(Some(E));
            self.text_refs(element, cursor, true, false)?;
            self.load(RAX, cursor);
            self.code.lea(RAX, RAX, element.array_stride(word) as i32);
            self.store(cursor, RAX);
            self.load(RAX, remaining);
            self.code.lea(RAX, RAX, -1);
            self.store(remaining, RAX);
            let back = self.code.jump(None);
            self.code.patch(back, next)?;
            self.here(done)?;
        }
        if array.len == 0 {
            self.heap("free", &[(abi::Class::Int, local)], Ty::Void, dest)?;
        }
        Ok(())
    }

    fn array_push(
        &mut self,
        array: crate::ir::Buffer,
        value: &Expr,
        dest: i32,
    ) -> Result<(), String> {
        let word = self.calls.abi.word();
        let stride = value.ty.array_stride(word);
        let bound = (if word == 4 {
            i32::MAX as u64
        } else {
            i64::MAX as u64
        }) / stride
            / 2;
        let value_slot = self.value_slot(value.ty)?;
        self.expr(value, value_slot)?;
        runtime::buffer_address(self.code, RCX, self.locals[array.local], array.indirect);
        self.code.load(RAX, RCX, word);
        self.code.load(RDX, RCX, 2 * word);
        self.code.alu(0x39, RAX, RDX);
        let room = self.code.jump(Some(B));
        self.code.imm(RAX, bound);
        self.code.alu(0x39, RDX, RAX);
        let too_large = self.code.jump(Some(A));
        self.code.alu(0x01, RDX, RDX);
        let nonzero = self.code.jump(Some(NE));
        self.code.imm(RDX, 1);
        self.here(nonzero)?;
        let new_cap = self.slots(word)?;
        let bytes = self.slots(word)?;
        let pointer = self.slots(word)?;
        self.store(new_cap, RDX);
        self.code.imm(RAX, stride);
        self.code.imul(RDX, RAX);
        self.store(bytes, RDX);
        self.code.load(RAX, RCX, 0);
        self.store(pointer, RAX);
        self.heap(
            "realloc",
            &[(abi::Class::Int, pointer), (abi::Class::Int, bytes)],
            Ty::Int {
                signed: false,
                bits: word as u8 * 8,
            },
            pointer,
        )?;
        self.load(RAX, pointer);
        self.code.alu(0x85, RAX, RAX);
        let failed = self.code.jump(Some(E));
        runtime::buffer_address(self.code, RCX, self.locals[array.local], array.indirect);
        self.code.store(RCX, 0, RAX);
        self.load(RDX, new_cap);
        self.code.store(RCX, 2 * word, RDX);
        self.here(room)?;
        self.code.load(RAX, RCX, word);
        self.code.imm(RDX, stride);
        self.code.imul(RAX, RDX);
        self.code.load(RDX, RCX, 0);
        self.code.alu(0x01, RDX, RAX);
        if stride == 1 {
            self.load(RAX, value_slot);
            self.code.store_byte(RDX, RAX);
        } else {
            for part in 0..i32::from(value.ty.words()) {
                self.load(RAX, value_slot + part * word);
                self.code.store(RDX, part * word, RAX);
            }
        }
        self.code.load(RAX, RCX, word);
        self.code.imm(RDX, 1);
        self.code.alu(0x01, RAX, RDX);
        self.code.store(RCX, word, RAX);
        self.code.imm(RAX, 1);
        let done = self.code.jump(None);
        self.here(too_large)?;
        self.here(failed)?;
        self.text_refs(value.ty, value_slot, false, false)?;
        self.code.alu(0x31, RAX, RAX);
        self.here(done)?;
        self.store(dest, RAX);
        Ok(())
    }

    fn expr(&mut self, expr: &Expr, dest: i32) -> Result<(), String> {
        let saved = self.used;
        self.emit_slot(expr, dest)?;
        self.used = saved;
        Ok(())
    }

    fn emit_slot(&mut self, expr: &Expr, dest: i32) -> Result<(), String> {
        let count = abi::parts(expr.ty).len();
        let word = self.calls.abi.word();
        match &expr.kind {
            Kind::Text(text) => {
                let address = if self.code.mode32 {
                    self.code.absolute(RAX)
                } else {
                    self.code.rip(RAX, false)
                };
                let offset = if self.heap_text {
                    self.data.text_literal(text.as_bytes(), word as usize)
                } else {
                    self.data.intern(text.as_bytes())
                };
                self.relocs.push(Reloc {
                    offset: address,
                    target: Target::Data(offset),
                });
                self.store(dest, RAX);
                self.code.imm(RAX, text.len() as u64);
                self.store(dest + word, RAX);
            }
            Kind::TextLen(text) => {
                let slot = self.value_slot(Ty::Text)?;
                self.expr(text, slot)?;
                self.copy(slot + word, dest, 1);
                self.text_refs(Ty::Text, slot, false, false)?;
            }
            Kind::TextByte(text, index) => {
                let slot = self.value_slot(Ty::Text)?;
                self.expr(text, slot)?;
                self.scalar(index)?;
                self.load(RCX, slot + word);
                self.code.alu(0x31, RDX, RDX);
                self.store(dest, RDX);
                self.store(dest + word, RDX);
                self.code.alu(0x39, RCX, RAX); // cmp length, index
                let outside = self.code.jump(Some(BE));
                self.load(RCX, slot);
                self.code.alu(0x01, RAX, RCX);
                self.code.load_byte(RAX, RAX);
                self.store(dest + word, RAX);
                self.code.imm(RAX, 1);
                self.store(dest, RAX);
                self.here(outside)?;
                self.text_refs(Ty::Text, slot, false, false)?;
            }
            Kind::ZeroBytes => {
                let Ty::Bytes(len) = expr.ty else {
                    return Err("expected buffer storage".into());
                };
                self.code.alu(0x31, RAX, RAX);
                for offset in (0..len as i32).step_by(word as usize) {
                    self.store(dest + offset, RAX);
                }
            }
            Kind::BorrowBytes(buffer) => {
                runtime::buffer_address(self.code, RAX, self.locals[buffer.local], buffer.indirect);
                self.store(dest, RAX);
            }
            Kind::ArrayFill(value, len) => {
                if matches!(expr.ty, Ty::Bytes(_)) {
                    self.scalar(value)?;
                    self.code.imm(RCX, 0x0101_0101_0101_0101);
                    self.code.imul(RAX, RCX);
                    for offset in (0..*len as i32).step_by(word as usize) {
                        self.store(dest + offset, RAX);
                    }
                } else {
                    let slot = self.value_slot(value.ty)?;
                    self.expr(value, slot)?;
                    let words = value.ty.words();
                    let stride = i32::from(words) * word;
                    for index in 0..*len as i32 {
                        let target = dest + stride * index;
                        self.copy(slot, target, usize::from(words));
                        self.text_refs(value.ty, target, false, true)?;
                    }
                    self.text_refs(value.ty, slot, false, false)?;
                }
            }
            Kind::ArrayNew => {
                self.code.alu(0x31, RAX, RAX);
                for index in 0..3 {
                    self.store(dest + index * word, RAX);
                }
            }
            Kind::ArrayLen(array) => {
                runtime::buffer_address(self.code, RCX, self.locals[array.local], array.indirect);
                self.code.load(RAX, RCX, word);
                self.store(dest, RAX);
            }
            Kind::ArrayPush(array, value) => self.array_push(*array, value, dest)?,
            Kind::ArrayDrop(array, element) => self.array_drop(*array, *element, dest)?,
            Kind::TextFromUtf8(array, validate) => self.text_from_utf8(*array, *validate, dest)?,
            Kind::ArgAt {
                index,
                count,
                argv,
                validate,
            } => self.arg_at(index, *count, *argv, *validate, dest)?,
            Kind::ProcessRun { executable, args } => {
                self.process_run(executable, *args, dest)?;
            }
            Kind::ArrayGet(array, index) => {
                self.scalar(index)?;
                self.code.alu(0x31, RDX, RDX);
                for offset in 0..count as i32 {
                    self.store(dest + offset * word, RDX);
                }
                let element = expr.ty.inner().expect("array option");
                let words = element.words();
                let outside = self.array_address(*array, element);
                for part in 0..i32::from(words) {
                    if element.array_stride(word) == 1 {
                        self.code.load_byte(RAX, RCX);
                    } else {
                        self.code.load(RAX, RCX, part * word);
                    }
                    self.store(dest + (part + 1) * word, RAX);
                }
                self.code.imm(RAX, 1);
                self.store(dest, RAX);
                self.text_refs(element, dest + word, false, true)?;
                self.here(outside)?;
            }
            Kind::ArraySet(array, index, value) => {
                let index_slot = self.slots(word)?;
                self.scalar(index)?;
                self.store(index_slot, RAX);
                let slot = self.value_slot(value.ty)?;
                self.expr(value, slot)?;
                self.load(RAX, index_slot);
                let words = value.ty.words();
                let outside = self.array_address(*array, value.ty);
                if self.managed(value.ty) {
                    let address = self.slots(word)?;
                    self.store(address, RCX);
                    self.text_refs(value.ty, address, true, false)?;
                    self.load(RCX, address);
                }
                for part in 0..i32::from(words) {
                    self.load(RAX, slot + part * word);
                    if value.ty.array_stride(word) == 1 {
                        self.code.store_byte(RCX, RAX);
                    } else {
                        self.code.store(RCX, part * word, RAX);
                    }
                }
                self.code.imm(RAX, 1);
                let done = self.code.jump(None);
                self.here(outside)?;
                self.text_refs(value.ty, slot, false, false)?;
                self.code.alu(0x31, RAX, RAX);
                self.here(done)?;
                self.store(dest, RAX);
            }
            Kind::BufferByte(buffer, index) => {
                self.scalar(index)?;
                self.code.imm(RCX, buffer.len.into());
                self.code.alu(0x31, RDX, RDX);
                self.store(dest, RDX);
                self.store(dest + word, RDX);
                self.code.alu(0x39, RCX, RAX);
                let outside = self.code.jump(Some(BE));
                runtime::buffer_address(self.code, RCX, self.locals[buffer.local], buffer.indirect);
                self.code.alu(0x01, RAX, RCX);
                self.code.load_byte(RAX, RAX);
                self.store(dest + word, RAX);
                self.code.imm(RAX, 1);
                self.store(dest, RAX);
                self.here(outside)?;
            }
            Kind::BufferSet(..) | Kind::WriteBytes(_) => {
                self.scalar(expr)?;
                self.store(dest, RAX);
            }
            Kind::ReadBytes(buffer) => {
                runtime::read_buffer(
                    self.code,
                    self.calls.abi,
                    self.locals[buffer.local],
                    buffer.indirect,
                    buffer.len,
                    self.relocs,
                )?;
                self.code.imm(RCX, buffer.len.into());
                self.code.alu(0x39, RCX, RAX);
                let error = self.code.jump(Some(B));
                self.store(dest + word, RAX);
                self.code.imm(RAX, 1);
                let done = self.code.jump(None);
                self.here(error)?;
                self.code.alu(0x31, RAX, RAX);
                self.store(dest + word, RAX);
                self.here(done)?;
                self.store(dest, RAX);
            }
            Kind::FileOpen(path, create) => {
                let slot = self.locals[path.local];
                self.scalar(create)?;
                self.code.alu(0x85, RAX, RAX);
                let recreate = self.code.jump(Some(NE));
                let windows = matches!(self.calls.abi, Convention::Win32 | Convention::Win64);
                self.code.imm(RAX, if windows { 0x8000 } else { 0 });
                let flags = self.code.jump(None);
                self.here(recreate)?;
                self.code.imm(RAX, if windows { 0x8301 } else { 0x241 });
                self.here(flags)?;
                runtime::buffer_address(self.code, RCX, slot, path.indirect);
                if path.indirect {
                    self.code.load(RDX, RBP, slot);
                    self.code.imm(RSI, (path.len - 1).into());
                    self.code.alu(0x01, RDX, RSI);
                } else {
                    self.code.lea(RDX, RBP, slot + path.len as i32 - 1);
                }
                self.code.load_byte(RSI, RDX);
                self.code.alu(0x85, RSI, RSI);
                let invalid = self.code.jump(Some(NE));
                runtime::file_open_call(self.code, self.calls.abi, self.relocs);
                let done = self.code.jump(None);
                self.here(invalid)?;
                self.code.imm(RAX, u64::MAX);
                self.here(done)?;
                self.optional_result(expr, dest)?;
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
                self.expr(fd, fd_slot)?;
                self.expr(offset, offset_slot)?;
                self.scalar(count)?;
                self.load(RCX, offset_slot);
                self.code.imm(RDX, buffer.len.into());
                self.code.alu(0x39, RDX, RCX); // len - offset, without using a wrapped result
                let bad_offset = self.code.jump(Some(B));
                self.code.alu(0x29, RDX, RCX);
                self.code.alu(0x39, RDX, RAX);
                let bad_count = self.code.jump(Some(B));
                self.code.mov(RDX, RAX);
                self.load(RAX, fd_slot);
                runtime::file_transfer_call(
                    self.code,
                    self.calls.abi,
                    self.locals[buffer.local],
                    buffer.indirect,
                    *write,
                    self.relocs,
                );
                let done = self.code.jump(None);
                self.here(bad_offset)?;
                self.here(bad_count)?;
                self.code.imm(RAX, u64::MAX);
                self.here(done)?;
                self.optional_result(expr, dest)?;
            }
            Kind::FileClose(fd) => {
                self.scalar(fd)?;
                runtime::file_close_call(self.code, self.calls.abi, self.relocs);
                self.code.alu(0x85, RAX, RAX);
                self.code.set(E, RAX);
                self.code.norm(RAX, 8, false);
                self.store(dest, RAX);
            }
            Kind::Local(index) | Kind::MoveLocal(index) => {
                self.copy(self.locals[*index], dest, count);
                if matches!(expr.kind, Kind::Local(_)) {
                    self.text_refs(expr.ty, dest, false, true)?;
                }
            }
            Kind::DropLocal(index, ty) => {
                let local = self.locals[*index];
                self.text_refs(*ty, local, false, false)?;
                self.code.alu(0x31, RAX, RAX);
                for part in ty.text_slots(self.record_text) {
                    self.store(local + i32::from(part) * word, RAX);
                }
            }
            Kind::Record(fields) => {
                // Stage every field before overwriting a possibly aliased
                // destination, e.g. pair = Pair(pair.right, pair.left).
                let slot = self.value_slot(expr.ty)?;
                let mut offset = slot;
                for field in fields {
                    self.expr(field, offset)?;
                    offset += i32::from(field.ty.words()) * word;
                }
                self.copy(slot, dest, count);
            }
            Kind::Field(record, offset) => {
                let source = if let Kind::Local(index) = record.kind {
                    self.locals[index]
                } else {
                    let slot = self.value_slot(record.ty)?;
                    self.expr(record, slot)?;
                    slot
                };
                self.copy(source + i32::from(*offset) * word, dest, count);
                self.text_refs(expr.ty, dest, false, true)?;
                if !matches!(record.kind, Kind::Local(_)) {
                    self.text_refs(record.ty, source, false, false)?;
                }
            }
            Kind::None => {
                self.code.alu(0x31, RAX, RAX);
                for part in 0..count as i32 {
                    self.store(dest + part * word, RAX);
                }
            }
            Kind::Some(value) => {
                self.expr(value, dest + word)?;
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
                self.copy(source + i32::from(payload) * word, dest, count);
                self.text_refs(expr.ty, dest, false, true)?;
                if !matches!(option.kind, Kind::Local(_)) {
                    self.text_refs(option.ty, source, false, false)?;
                }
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
                self.call(*index, args, expr.ty, abi::Destination::Frame(dest))?;
            }
            Kind::Print(parts) => {
                let scratch = self.slots(64)?;
                let part_base = self.used;
                for part in parts {
                    let value = self.value_slot(part.ty)?;
                    self.expr(part, value)?;
                    runtime::write(
                        self.code,
                        self.calls.abi,
                        part.ty,
                        value,
                        scratch,
                        self.data,
                        self.relocs,
                    )?;
                    self.text_refs(part.ty, value, false, false)?;
                    self.used = part_base;
                }
                runtime::newline(self.code, self.calls.abi, self.data, self.relocs);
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

    fn call(
        &mut self,
        index: usize,
        args: &[Expr],
        ty: Ty,
        dest: abi::Destination,
    ) -> Result<(), String> {
        let mut slots = Vec::new();
        for arg in args {
            let slot = self.value_slot(arg.ty)?;
            self.expr(arg, slot)?;
            slots.extend(
                abi::parts(arg.ty)
                    .iter()
                    .enumerate()
                    .map(|(part, &class)| (class, slot + self.calls.abi.word() * part as i32)),
            );
        }
        abi::call(
            self.code,
            &mut self.calls,
            &slots,
            ty,
            dest,
            Target::Function(index),
            self.relocs,
        )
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
            Kind::Local(index) | Kind::MoveLocal(index) => {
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
            let count = if self.code.mode32 {
                0
            } else if self.cpu.tune == Tune::Zen3 {
                4
            } else {
                2
            };
            if let Some(&reg) = TEMP_REGS[..count]
                .get(self.held)
                .filter(|_| straight_scalar(rhs))
            {
                self.code.mov(reg, RAX);
                self.held += 1;
                self.scalar(rhs)?;
                self.held -= 1;
                self.code.mov(RCX, RAX);
                self.code.mov(RAX, reg);
            } else {
                let spill = self.slots(self.calls.abi.word())?;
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
            Kind::WriteBytes(buffer) => runtime::write_buffer(
                self.code,
                self.calls.abi,
                self.locals[buffer.local],
                buffer.indirect,
                buffer.len,
                self.relocs,
            ),
            Kind::BufferSet(buffer, index, value) => {
                self.operands(index, value)?;
                self.code.imm(RDX, buffer.len.into());
                self.code.alu(0x39, RDX, RAX);
                let outside = self.code.jump(Some(BE));
                runtime::buffer_address(self.code, RDX, self.locals[buffer.local], buffer.indirect);
                self.code.alu(0x01, RAX, RDX);
                self.code.store_byte(RAX, RCX);
                self.code.imm(RAX, 1);
                let done = self.code.jump(None);
                self.here(outside)?;
                self.code.alu(0x31, RAX, RAX);
                self.here(done)?;
            }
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
            Kind::Binary(Bin::BitAnd, lhs, rhs)
                if self.cpu.bmi1 && matches!(lhs.kind, Kind::Unary(Un::BitNot, _)) =>
            {
                let Kind::Unary(_, arg) = &lhs.kind else {
                    unreachable!()
                };
                self.operands(arg, rhs)?;
                self.code.and_not();
                self.normalize(RAX, expr.ty);
            }
            Kind::Binary(op @ (Bin::Div | Bin::Rem), lhs, rhs)
                if self.selected.contains(Technology::FastDiv)
                    && matches!(lhs.ty, Ty::Int { signed: false, .. })
                    && let Kind::Int(divisor) = rhs.kind
                    && let Some((multiplier, shift)) =
                        division::magic(divisor as u64, self.calls.abi.word() as u8 * 8) =>
            {
                self.scalar(lhs)?;
                let original = if *op == Bin::Rem {
                    let slot = self.slots(self.calls.abi.word())?;
                    self.store(slot, RAX);
                    Some(slot)
                } else {
                    None
                };
                self.code.imm(RCX, multiplier);
                self.code.group(0xf7, RCX, 4); // mul; high word in RDX
                self.code.mov(RAX, RDX);
                self.code.shift_imm(RAX, 5, shift);
                if let Some(slot) = original {
                    self.code.imm(RCX, divisor as u64);
                    self.code.imul(RAX, RCX);
                    self.load(RCX, slot);
                    self.code.alu(0x29, RCX, RAX);
                    self.code.mov(RAX, RCX);
                }
                self.normalize(RAX, expr.ty);
                self.report.add(Technology::FastDiv, 1);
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
            Kind::Call(..)
            | Kind::Select(..)
            | Kind::Record(_)
            | Kind::Field(..)
            | Kind::ArraySet(..)
            | Kind::ArrayLen(_)
            | Kind::ArrayPush(..)
            | Kind::IsSome(_)
            | Kind::Payload(_)
            | Kind::TextLen(_)
            | Kind::FileOpen(..)
            | Kind::FileTransfer { .. }
            | Kind::FileClose(_) => {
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
            Shl | Shr if self.cpu.bmi2 => self.code.bmi_shift(match (op, signed) {
                (Shl, _) => 1,
                (_, true) => 2,
                _ => 3,
            }),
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
                if self.cpu.avx {
                    self.code.avx_scalar(opcode, double);
                } else {
                    self.code.fp(opcode, 0, 1, double);
                }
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
        let word = self.calls.abi.word();
        let machine_bits = word as u8 * 8;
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
            if op == Mul && !signed && bits == machine_bits {
                self.code.group(0xf7, RCX, 4); // unsigned full product; CF iff high half != 0
            } else {
                self.integer(op, lhs.ty)?;
            }
            if bits == machine_bits {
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
        self.store(dest + word, RAX);
        self.code.imm(RAX, 1);
        let done = self.code.jump(None);
        for failure in failures {
            self.here(failure)?;
        }
        self.code.alu(0x31, RAX, RAX);
        self.store(dest + word, RAX);
        self.here(done)?;
        self.store(dest, RAX);
        Ok(())
    }
}
