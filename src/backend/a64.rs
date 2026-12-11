//! Little-endian A64 instruction encoding (Armv8-A).
pub(super) const FP: u8 = 29;
pub(super) const SP: u8 = 31;
pub(super) const ZR: u8 = 31;
const ADDR: u8 = 17;

#[derive(Default)]
pub(super) struct Code(pub Vec<u8>);

impl Code {
    pub fn pos(&self) -> usize {
        self.0.len()
    }

    pub fn word(&mut self, word: u32) -> usize {
        let at = self.pos();
        self.0.extend(word.to_le_bytes());
        at
    }

    pub fn update(&mut self, at: usize, word: u32) {
        self.0[at..at + 4].copy_from_slice(&word.to_le_bytes());
    }

    pub fn rrr(&mut self, op: u32, dst: u8, lhs: u8, rhs: u8) {
        self.word(op | (u32::from(rhs) << 16) | (u32::from(lhs) << 5) | u32::from(dst));
    }

    pub fn rr(&mut self, op: u32, dst: u8, src: u8) {
        self.word(op | (u32::from(src) << 5) | u32::from(dst));
    }

    pub fn imm(&mut self, dst: u8, value: u64) {
        if value == 0 {
            self.word(0xd280_0000 | u32::from(dst));
            return;
        }
        let negative = (value as i64) < 0;
        let (mut rest, first) = if negative {
            (!value, 0x9280_0000)
        } else {
            (value, 0xd280_0000)
        };
        let mut op = first;
        for i in 0..4u32 {
            let part = rest as u16;
            rest >>= 16;
            if part != 0 || (i == 3 && op == first) {
                let bits = if op == first || !negative {
                    part
                } else {
                    !part
                };
                self.word(op | (i << 21) | (u32::from(bits) << 5) | u32::from(dst));
                op = 0xf280_0000;
            }
        }
    }

    pub fn mov(&mut self, dst: u8, src: u8) {
        self.rrr(0xaa00_0000, dst, ZR, src);
    }

    pub fn address(&mut self, dst: u8, base: u8, disp: i32) {
        let magnitude = disp.unsigned_abs();
        if magnitude < 4096 {
            self.rr(
                (if disp < 0 { 0xd100_0000 } else { 0x9100_0000 }) | (magnitude << 10),
                dst,
                base,
            );
        } else {
            self.imm(ADDR, magnitude.into());
            // Extended register form accepts SP as the base.
            self.rrr(
                if disp < 0 { 0xcb20_6000 } else { 0x8b20_6000 },
                dst,
                base,
                ADDR,
            );
        }
    }

    fn memory(&mut self, load: bool, reg: u8, base: u8, disp: i32) {
        if (0..32768).contains(&disp) && disp % 8 == 0 {
            self.rr(
                (if load { 0xf940_0000 } else { 0xf900_0000 }) | ((disp as u32 / 8) << 10),
                reg,
                base,
            );
        } else if (-256..256).contains(&disp) {
            self.rr(
                (if load { 0xf840_0000 } else { 0xf800_0000 }) | ((disp as u32 & 511) << 12),
                reg,
                base,
            );
        } else {
            self.address(ADDR, base, disp);
            self.memory(load, reg, ADDR, 0);
        }
    }

    pub fn load(&mut self, dst: u8, base: u8, offset: i32) {
        self.memory(true, dst, base, offset);
    }

    pub fn store(&mut self, base: u8, offset: i32, src: u8) {
        self.memory(false, src, base, offset);
    }

    pub fn norm(&mut self, reg: u8, bits: u8, signed: bool) {
        if bits < 64 {
            self.rr(
                (if signed { 0x9340_0000 } else { 0xd340_0000 }) | (u32::from(bits - 1) << 10),
                reg,
                reg,
            );
        }
    }

    pub fn cmp(&mut self, lhs: u8, rhs: u8) {
        self.rrr(0xeb00_0000, ZR, lhs, rhs);
    }

    pub fn set(&mut self, dst: u8, cond: u8) {
        self.rrr(0x9a80_0400 | (u32::from(cond ^ 1) << 12), dst, ZR, ZR);
    }

    pub fn jump(&mut self, cond: Option<u8>) -> usize {
        if let Some(cond) = cond {
            self.word(0x5400_0040 | u32::from(cond ^ 1)); // inverse condition skips B
        }
        self.word(0x1400_0000)
    }

    pub fn patch(&mut self, at: usize, target: usize) -> Result<(), String> {
        let delta = (target as i128 - at as i128) / 4;
        if !(-(1 << 25)..(1 << 25)).contains(&delta) {
            return Err("AArch64 branch exceeds ±128 MiB".into());
        }
        self.update(at, 0x1400_0000 | (delta as u32 & 0x03ff_ffff));
        Ok(())
    }

    pub fn fp_from_int(&mut self, vector: u8, reg: u8, double: bool) {
        self.rr(if double { 0x9e67_0000 } else { 0x1e27_0000 }, vector, reg);
    }

    pub fn fp_to_int(&mut self, reg: u8, vector: u8, double: bool) {
        self.rr(if double { 0x9e66_0000 } else { 0x1e26_0000 }, reg, vector);
    }

    pub fn prologue(&mut self) -> usize {
        self.word(0xa9bf_7bfd); // stp x29,x30,[sp,#-16]!
        self.address(FP, SP, 0);
        // The fixed-size prologue is patched once the frame high-water mark
        // is known. Large frames guard against skipping a stack guard page.
        let at = self.pos();
        for _ in 0..9 {
            self.word(0xd503_201f); // nop
        }
        at
    }

    pub fn finish_frame(&mut self, at: usize, size: i32) -> usize {
        if size < 4096 {
            self.update(at, 0xd100_03ff | ((size as u32) << 10));
            self.0.drain(at + 4..at + 36);
            return 32;
        }
        let size = size as u32;
        let words = [
            0xd280_0010 | ((size & 0xffff) << 5), // movz x16,#low
            0xf2a0_0010 | ((size >> 16) << 5),    // movk x16,#high,lsl #16
            0xf140_061f,                          // cmp x16,#4096
            0x5400_00a3,                          // b.lo +20
            0xd140_07ff,                          // sub sp,sp,#4096
            0xf900_03ff,                          // str xzr,[sp]
            0xd140_0610,                          // sub x16,x16,#4096
            0x17ff_fffb,                          // b -20
            0xcb30_63ff,                          // sub sp,sp,x16,uxtx
        ];
        for (i, w) in words.into_iter().enumerate() {
            self.update(at + i * 4, w);
        }
        0
    }

    pub fn leave(&mut self) {
        self.address(SP, FP, 0);
        self.word(0xa8c1_7bfd); // ldp x29,x30,[sp],#16
        self.word(0xd65f_03c0); // ret
    }
}
