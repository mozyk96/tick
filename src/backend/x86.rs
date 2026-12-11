pub(super) const RAX: u8 = 0;
pub(super) const RCX: u8 = 1;
pub(super) const RDX: u8 = 2;
#[cfg(test)]
const RBX: u8 = 3;
pub(super) const RSP: u8 = 4;
pub(super) const RBP: u8 = 5;
pub(super) const RSI: u8 = 6;
pub(super) const RDI: u8 = 7;
pub(super) const R8: u8 = 8;
pub(super) const R9: u8 = 9;
pub(super) const R10: u8 = 10;
pub(super) const R11: u8 = 11;

#[derive(Default)]
pub(super) struct Code {
    pub bytes: Vec<u8>,
    pub mode32: bool,
}

impl Code {
    pub(super) fn prologue(&mut self) -> usize {
        self.push(RBP);
        self.mov(RBP, RSP);
        if self.mode32 {
            self.raw(&[0x83, 0xe4, 0xf0]); // and esp,-16
            self.raw(&[0x81, 0xec]); // sub esp,imm32
        } else {
            self.raw(&[0x48, 0x81, 0xec]); // sub rsp,imm32
        }
        let field = self.pos();
        self.raw(&[0; 4]);
        field
    }

    pub(super) fn finish_frame(&mut self, field: usize, size: i32) {
        self.bytes[field..field + 4].copy_from_slice(&size.to_le_bytes());
    }

    pub(super) fn cqo(&mut self) {
        if !self.mode32 {
            self.raw(&[0x48]);
        }
        self.raw(&[0x99]);
    }

    pub(super) fn trap(&mut self) {
        self.raw(&[0x0f, 0x0b]); // ud2
    }

    pub(super) fn shift_imm(&mut self, reg: u8, sub: u8, count: u8) {
        self.group(0xc1, reg, sub);
        self.bytes.push(count);
    }

    // VEX.128.W1, map 0F38. The vvvv field encodes the count register.
    pub(super) fn bmi_shift(&mut self, pp: u8) {
        let w = if self.mode32 { 0 } else { 0x80 };
        self.raw(&[0xc4, 0xe2, w | 0x70 | pp, 0xf7, 0xc0]); // [r/e]ax, [r/e]ax, [r/e]cx
    }

    pub(super) fn and_not(&mut self) {
        self.raw(&[
            0xc4,
            0xe2,
            if self.mode32 { 0x78 } else { 0xf8 },
            0xf2,
            0xc1,
        ]);
    }

    pub(super) fn pos(&self) -> usize {
        self.bytes.len()
    }

    pub(super) fn imm(&mut self, dst: u8, val: u64) {
        let val = if self.mode32 {
            val & u64::from(u32::MAX)
        } else {
            val
        };
        if let Ok(low) = u32::try_from(val) {
            self.rex(false, 0, dst, false);
            self.bytes.push(0xb8 | (dst & 7));
            self.raw(&low.to_le_bytes()); // A 32-bit destination zero extends.
        } else if let Ok(low) = i32::try_from(val as i64) {
            self.group(0xc7, dst, 0); // Sign-extended imm32.
            self.raw(&low.to_le_bytes());
        } else {
            self.rex(true, 0, dst, false);
            self.bytes.push(0xb8 | (dst & 7));
            self.raw(&val.to_le_bytes());
        }
    }

    pub(super) fn mov(&mut self, dst: u8, src: u8) {
        self.alu(0x89, dst, src);
    }

    pub(super) fn load(&mut self, dst: u8, base: u8, disp: i32) {
        self.memory(0x8b, dst, base, disp);
    }

    pub(super) fn load_byte(&mut self, dst: u8, base: u8) {
        self.rex(false, dst, base, false);
        self.raw(&[0x0f, 0xb6]); // movzx r32, r/m8
        self.address(dst, base, 0);
    }

    pub(super) fn store(&mut self, base: u8, disp: i32, src: u8) {
        self.memory(0x89, src, base, disp);
    }

    pub(super) fn lea(&mut self, dst: u8, base: u8, disp: i32) {
        self.memory(0x8d, dst, base, disp);
    }

    pub(super) fn rip(&mut self, dst: u8, load: bool) -> usize {
        self.rex(true, dst, 0, false);
        self.bytes.push(if load { 0x8b } else { 0x8d });
        self.modrm(0, dst, 5);
        self.rel32()
    }

    pub(super) fn absolute(&mut self, dst: u8) -> usize {
        debug_assert!(self.mode32 && dst < 8);
        self.raw(&[0xb8 | dst]);
        self.rel32()
    }

    pub(super) fn alu(&mut self, op: u8, dst: u8, src: u8) {
        self.rex(true, src, dst, false);
        self.bytes.push(op);
        self.modrm(3, src, dst);
    }

    pub(super) fn imul(&mut self, dst: u8, src: u8) {
        self.rex(true, dst, src, false);
        self.raw(&[0x0f, 0xaf]);
        self.modrm(3, dst, src);
    }

    pub(super) fn group(&mut self, op: u8, dst: u8, sub: u8) {
        debug_assert!(sub < 8);
        self.rex(true, 0, dst, false);
        self.bytes.push(op);
        self.modrm(3, sub, dst);
    }

    pub(super) fn norm(&mut self, reg: u8, bits: u16, signed: bool) {
        match (bits, signed) {
            (8 | 16, _) => {
                self.rex(signed, reg, reg, bits == 8 && reg >= 4);
                let opcode = if signed { 0xbe } else { 0xb6 };
                self.raw(&[0x0f, opcode + u8::from(bits == 16)]);
            }
            (32, _) if self.mode32 => return,
            (32, true) => {
                self.rex(true, reg, reg, false);
                self.bytes.push(0x63);
            }
            (32, false) => {
                self.rex(false, reg, reg, false);
                self.bytes.push(0x89);
            }
            (64, _) => return,
            _ => unreachable!("unsupported integer width: {bits}"),
        }
        self.modrm(3, reg, reg);
    }

    // cc is the four-bit x86 condition code.
    pub(super) fn set(&mut self, cc: u8, dst: u8) {
        debug_assert!(cc < 16);
        self.rex(false, 0, dst, dst >= 4);
        self.raw(&[0x0f, 0x90 | cc]);
        self.modrm(3, 0, dst);
        self.norm(dst, 8, false);
    }

    pub(super) fn push(&mut self, reg: u8) {
        self.rex(false, 0, reg, false);
        self.bytes.push(0x50 | (reg & 7));
    }

    pub(super) fn adjust_stack(&mut self, amount: i32) {
        if amount == 0 {
            return;
        }

        // The immediate is sign-extended, so ADD can encode i32::MIN directly.
        let (sub, immediate) = match amount.checked_neg() {
            Some(magnitude) if amount < 0 => (5, magnitude),
            _ => (0, amount),
        };
        if let Ok(immediate) = i8::try_from(immediate) {
            self.group(0x83, RSP, sub);
            self.bytes.push(immediate as u8);
        } else {
            self.group(0x81, RSP, sub);
            self.raw(&immediate.to_le_bytes());
        }
    }

    pub(super) fn call(&mut self) -> usize {
        self.bytes.push(0xe8);
        self.rel32()
    }

    // cc is the four-bit x86 condition code; None emits an unconditional jump.
    pub(super) fn jump(&mut self, cc: Option<u8>) -> usize {
        if let Some(cc) = cc {
            debug_assert!(cc < 16);
            self.raw(&[0x0f, 0x80 | cc]);
        } else {
            self.bytes.push(0xe9);
        }
        self.rel32()
    }

    pub(super) fn patch(&mut self, disp: usize, target: usize) -> Result<(), String> {
        let end = disp
            .checked_add(4)
            .filter(|&end| end <= self.pos())
            .ok_or_else(|| format!("invalid rel32 displacement offset: {disp}"))?;
        let relative = i32::try_from(target as i128 - end as i128)
            .map_err(|_| format!("rel32 target {target} out of range from {end}"))?;
        self.bytes[disp..end].copy_from_slice(&relative.to_le_bytes());
        Ok(())
    }

    pub(super) fn leave_ret(&mut self) {
        self.raw(&[0xc9, 0xc3]);
    }

    pub(super) fn windows_epilogue(&mut self) -> usize {
        self.raw(&[0x48, 0x81, 0xc4]); // add rsp, imm32
        let amount = self.pos();
        self.raw(&[0, 0, 0, 0, 0x5d, 0xc3]); // pop rbp; ret
        amount
    }

    // i686: cdecl arguments are still on the caller's stack. EAX is volatile.
    pub(super) fn probe_i686_frame(&mut self, size: i32) -> Result<(), String> {
        self.imm(RAX, size as u64);
        let again = self.pos();
        self.raw(&[0x3d, 0, 0x10, 0, 0]); // cmp eax,4096
        let tail = self.jump(Some(2)); // jb
        self.adjust_stack(-4096);
        self.raw(&[0x85, 0x04, 0x24]); // test [esp],eax (touch the guard page)
        self.raw(&[0x2d, 0, 0x10, 0, 0]); // sub eax,4096
        let jump = self.jump(None);
        self.patch(jump, again)?;
        self.patch(tail, self.pos())?;
        self.alu(0x29, RSP, RAX);
        Ok(())
    }

    pub(super) fn store_byte(&mut self, base: u8, src: u8) {
        self.rex(false, src, base, src >= 4);
        self.raw(&[0x88]);
        self.address(src, base, 0);
    }

    pub(super) fn store_byte_imm(&mut self, base: u8, byte: u8) {
        self.rex(false, 0, base, false);
        self.raw(&[0xc6]);
        self.address(0, base, 0);
        self.raw(&[byte]);
    }

    pub(super) fn f32_to_f64(&mut self, xmm: u8) {
        self.scalar_opcode(0x5a, xmm, xmm, false);
        self.modrm(3, xmm, xmm);
    }

    pub(super) fn raw(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
    }

    pub(super) fn xmm_load(&mut self, xmm: u8, base: u8, disp: i32, double: bool) {
        self.scalar_opcode(0x10, xmm, base, double);
        self.address(xmm, base, disp);
    }

    pub(super) fn xmm_store(&mut self, base: u8, disp: i32, xmm: u8, double: bool) {
        self.scalar_opcode(0x11, xmm, base, double);
        self.address(xmm, base, disp);
    }

    pub(super) fn xmm_to_reg(&mut self, reg: u8, xmm: u8, double: bool) {
        self.xmm_transfer(0x7e, xmm, reg, double);
    }

    pub(super) fn reg_to_xmm(&mut self, xmm: u8, reg: u8, double: bool) {
        self.xmm_transfer(0x6e, xmm, reg, double);
    }

    pub(super) fn fp(&mut self, op: u8, dst: u8, src: u8, double: bool) {
        self.scalar_opcode(op, dst, src, double);
        self.modrm(3, dst, src);
    }

    pub(super) fn avx_scalar(&mut self, op: u8, double: bool) {
        self.raw(&[0xc5, if double { 0xfb } else { 0xfa }, op, 0xc1]); // xmm0, xmm0, xmm1
    }

    pub(super) fn insert_lane1(&mut self, xmm: u8, reg: u8, wide: bool) {
        self.raw(&[0x66]);
        self.rex(wide, xmm, reg, false);
        self.raw(&[0x0f, 0x3a, 0x22]);
        self.modrm(3, xmm, reg);
        self.raw(&[1]);
    }

    pub(super) fn extract_lane1(&mut self, reg: u8, wide: bool) {
        self.raw(&[0x66]);
        self.rex(wide, 0, reg, false);
        self.raw(&[0x0f, 0x3a, 0x16]);
        self.modrm(3, 0, reg);
        self.raw(&[1]);
    }

    pub(super) fn packed_mul(&mut self, wide: bool) {
        if wide {
            // EVEX.128.66.0F38.W1 (AVX-512DQ + VL), no mask.
            self.raw(&[0x62, 0xf2, 0xfd, 0x08, 0x40, 0xc1]); // vpmullq xmm0,xmm0,xmm1
        } else {
            self.raw(&[0x66, 0x0f, 0x38, 0x40, 0xc1]); // pmulld xmm0,xmm1 (SSE4.1)
        }
    }

    pub(super) fn fp_cmp(&mut self, lhs: u8, rhs: u8, double: bool) {
        if double {
            self.bytes.push(0x66);
        }
        self.rex(false, lhs, rhs, false);
        self.raw(&[0x0f, 0x2e]);
        self.modrm(3, lhs, rhs);
    }

    fn rex(&mut self, wide: bool, reg: u8, rm: u8, force: bool) {
        if self.mode32 {
            debug_assert!(reg < 8 && rm < 8 && !force);
            return;
        }
        debug_assert!(reg < 16 && rm < 16);
        let prefix = 0x40 | (u8::from(wide) << 3) | ((reg & 8) >> 1) | (rm >> 3);
        if prefix != 0x40 || force {
            self.bytes.push(prefix);
        }
    }

    fn modrm(&mut self, mode: u8, reg: u8, rm: u8) {
        self.bytes.push((mode << 6) | ((reg & 7) << 3) | (rm & 7));
    }

    fn address(&mut self, reg: u8, base: u8, disp: i32) {
        let base_low = base & 7;
        let mode = if disp == 0 && base_low != 5 {
            0
        } else if i8::try_from(disp).is_ok() {
            1
        } else {
            2
        };
        self.modrm(mode, reg, base);
        if base_low == 4 {
            // RSP/R12 as a base requires SIB with the no-index encoding.
            self.bytes.push(0x24);
        }
        match mode {
            1 => self.bytes.push(disp as u8),
            2 => self.raw(&disp.to_le_bytes()),
            _ => {}
        }
    }

    fn memory(&mut self, op: u8, reg: u8, base: u8, disp: i32) {
        self.rex(true, reg, base, false);
        self.bytes.push(op);
        self.address(reg, base, disp);
    }

    fn rel32(&mut self) -> usize {
        let disp = self.pos();
        self.raw(&[0; 4]);
        disp
    }

    fn scalar_opcode(&mut self, op: u8, reg: u8, rm: u8, double: bool) {
        self.bytes.push(if double { 0xf2 } else { 0xf3 });
        self.rex(false, reg, rm, false);
        self.raw(&[0x0f, op]);
    }

    fn xmm_transfer(&mut self, op: u8, xmm: u8, reg: u8, double: bool) {
        self.bytes.push(0x66);
        self.rex(double, xmm, reg, false);
        self.raw(&[0x0f, op]);
        self.modrm(3, xmm, reg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn immediate_extension_and_shift() {
        let mut code = Code::default();
        code.imm(R9, 0xffff_ffff);
        code.imm(RAX, u64::MAX);
        code.shift_imm(RAX, 4, 3);
        assert_eq!(
            code.bytes,
            [
                0x41, 0xb9, 255, 255, 255, 255, 0x48, 0xc7, 0xc0, 255, 255, 255, 255, 0x48, 0xc1,
                0xe0, 3
            ]
        );
    }

    #[test]
    fn integer_operands() {
        let mut code = Code::default();
        code.imm(R9, 0x0123_4567_89ab_cdef);
        code.mov(R11, RAX);
        code.alu(0x29, RCX, R10);
        code.imul(R8, RDX);
        code.group(0xf7, R11, 7);
        code.group(0xd3, RBX, 4);
        assert_eq!(
            code.bytes,
            [
                0x49, 0xb9, 0xef, 0xcd, 0xab, 0x89, 0x67, 0x45, 0x23, 0x01, // movabs
                0x49, 0x89, 0xc3, // mov
                0x4c, 0x29, 0xd1, // sub
                0x4c, 0x0f, 0xaf, 0xc2, // imul
                0x49, 0xf7, 0xfb, // idiv
                0x48, 0xd3, 0xe3, // shl
            ]
        );
    }

    #[test]
    fn memory_displacements_and_sib() {
        let mut code = Code::default();
        code.load(R8, RBP, 0);
        code.store(RSP, -128, R11);
        code.lea(RDI, 12, 128);
        code.load(RAX, 13, 0);
        code.store(RBX, 0, RDX);
        assert_eq!(
            code.bytes,
            [
                0x4c, 0x8b, 0x45, 0x00, // [rbp + 0]
                0x4c, 0x89, 0x5c, 0x24, 0x80, // [rsp - 128]
                0x49, 0x8d, 0xbc, 0x24, 0x80, 0, 0, 0, // [r12 + 128]
                0x49, 0x8b, 0x45, 0x00, // [r13 + 0]
                0x48, 0x89, 0x13, // [rbx]
            ]
        );
    }

    #[test]
    fn normalization_and_conditions() {
        let mut code = Code::default();
        code.norm(RAX, 8, true);
        code.norm(RDI, 8, false);
        code.norm(R9, 16, true);
        code.norm(RSI, 16, false);
        code.norm(R11, 32, true);
        code.norm(R10, 32, false);
        code.norm(RDX, 64, true);
        code.set(4, RSP);
        code.set(5, R8);
        assert_eq!(
            code.bytes,
            [
                0x48, 0x0f, 0xbe, 0xc0, // movsx rax, al
                0x40, 0x0f, 0xb6, 0xff, // movzx edi, dil
                0x4d, 0x0f, 0xbf, 0xc9, // movsx r9, r9w
                0x0f, 0xb7, 0xf6, // movzx esi, si
                0x4d, 0x63, 0xdb, // movsxd r11, r11d
                0x45, 0x89, 0xd2, // mov r10d, r10d
                0x40, 0x0f, 0x94, 0xc4, // sete spl
                0x40, 0x0f, 0xb6, 0xe4, // movzx esp, spl
                0x41, 0x0f, 0x95, 0xc0, // setne r8b
                0x45, 0x0f, 0xb6, 0xc0, // movzx r8d, r8b
            ]
        );
    }

    #[test]
    fn stack_adjustments() {
        let mut code = Code::default();
        code.push(RBP);
        code.push(R10);
        code.adjust_stack(0);
        code.adjust_stack(-8);
        code.adjust_stack(127);
        code.adjust_stack(-128);
        code.adjust_stack(i32::MIN);
        code.leave_ret();
        assert_eq!(
            code.bytes,
            [
                0x55, 0x41, 0x52, // pushes
                0x48, 0x83, 0xec, 8, // sub rsp, 8
                0x48, 0x83, 0xc4, 127, // add rsp, 127
                0x48, 0x81, 0xec, 128, 0, 0, 0, // sub rsp, 128
                0x48, 0x81, 0xc4, 0, 0, 0, 128, // add rsp, i32::MIN
                0xc9, 0xc3, // leave; ret
            ]
        );
    }

    #[test]
    fn relative_offsets_are_measured_from_the_next_instruction() {
        let mut code = Code::default();
        let call = code.call();
        let jump = code.jump(Some(5));
        let lea = code.rip(R9, false);
        let load = code.rip(RAX, true);
        let unconditional = code.jump(None);
        assert_eq!((call, jump, lea, load, unconditional), (1, 7, 14, 21, 26));

        let end = code.pos();
        code.patch(call, end).unwrap();
        code.patch(jump, 0).unwrap();
        code.patch(lea, lea + 4).unwrap();
        code.patch(load, load + 3).unwrap();
        code.patch(unconditional, end + i32::MAX as usize).unwrap();
        assert!(
            code.patch(unconditional, end + i32::MAX as usize + 1)
                .is_err()
        );
        assert!(code.patch(end - 3, 0).is_err());
        assert!(code.patch(usize::MAX, 0).is_err());
        assert_eq!(
            code.bytes,
            [
                0xe8, 25, 0, 0, 0, // call forward
                0x0f, 0x85, 0xf5, 0xff, 0xff, 0xff, // jne backward
                0x4c, 0x8d, 0x0d, 0, 0, 0, 0, // lea
                0x48, 0x8b, 0x05, 0xff, 0xff, 0xff, 0xff, // mov
                0xe9, 0xff, 0xff, 0xff, 0x7f, // jmp
            ]
        );
    }

    #[test]
    fn scalar_float_operands() {
        let mut code = Code::default();
        code.xmm_load(9, RSP, 0, false);
        code.xmm_store(R10, -8, 2, true);
        code.xmm_to_reg(R11, 1, true);
        code.reg_to_xmm(9, RAX, false);
        code.fp(0x58, 9, 10, true);
        code.fp(0x5e, 2, 1, false);
        code.fp_cmp(10, 1, false);
        code.fp_cmp(1, 10, true);
        assert_eq!(
            code.bytes,
            [
                0xf3, 0x44, 0x0f, 0x10, 0x0c, 0x24, // movss xmm9, [rsp]
                0xf2, 0x41, 0x0f, 0x11, 0x52, 0xf8, // movsd [r10 - 8], xmm2
                0x66, 0x49, 0x0f, 0x7e, 0xcb, // movq r11, xmm1
                0x66, 0x44, 0x0f, 0x6e, 0xc8, // movd xmm9, eax
                0xf2, 0x45, 0x0f, 0x58, 0xca, // addsd xmm9, xmm10
                0xf3, 0x0f, 0x5e, 0xd1, // divss xmm2, xmm1
                0x44, 0x0f, 0x2e, 0xd1, // ucomiss xmm10, xmm1
                0x66, 0x41, 0x0f, 0x2e, 0xca, // ucomisd xmm1, xmm10
            ]
        );
    }
}
