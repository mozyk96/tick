//! Deterministic x86 COFF with per-function AMD64 unwind records.
use super::object::{Reloc, Target};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default)]
pub(super) struct Unwind {
    pub frame: u32,
    pub prologue: u8,
}

struct Section {
    name: &'static [u8],
    flags: u32,
    bytes: Vec<u8>,
    reloc: Vec<(u32, u32, u16)>,
}

impl Section {
    fn new(name: &'static [u8], flags: u32, bytes: Vec<u8>) -> Self {
        Self {
            name,
            flags,
            bytes,
            reloc: Vec::new(),
        }
    }
}

pub(super) fn object(
    text: Vec<u8>,
    data: Vec<u8>,
    functions: &[(usize, usize, Unwind)],
    relocs: &[Reloc],
) -> Result<Vec<u8>, String> {
    write_object(text, data, functions, relocs, false)
}

pub(super) fn object32(
    text: Vec<u8>,
    data: Vec<u8>,
    functions: &[(usize, usize, Unwind)],
    relocs: &[Reloc],
) -> Result<Vec<u8>, String> {
    write_object(text, data, functions, relocs, true)
}

fn write_object(
    text: Vec<u8>,
    data: Vec<u8>,
    functions: &[(usize, usize, Unwind)],
    relocs: &[Reloc],
    i686: bool,
) -> Result<Vec<u8>, String> {
    const REL32: u16 = 4;
    const ADDR32NB: u16 = 3;
    let mut text = Section::new(b".text", 0x6050_0020, text);
    let rdata = Section::new(b".rdata", 0x4030_0040, data);
    let mut pdata = Section::new(b".pdata", 0x4030_0040, Vec::new());
    let mut xdata = Section::new(b".xdata", 0x4030_0040, Vec::new());
    let mut symbols = Vec::new();
    let mut strings = vec![0; 4];
    symbol(&mut symbols, &mut strings, b".rdata", 0, 2, false, false)?;
    if !i686 {
        symbol(&mut symbols, &mut strings, b".xdata", 0, 4, false, false)?;
    }
    let function_base = if i686 { 1 } else { 2 };
    let mut next = function_base;
    for (i, &(start, size, unwind)) in functions.iter().enumerate() {
        let main = i + 1 == functions.len();
        let name = if main {
            if i686 { "_main" } else { "main" }.into()
        } else {
            format!(".Ltick{i}")
        };
        symbol(
            &mut symbols,
            &mut strings,
            name.as_bytes(),
            u32_at(start)?,
            1,
            main,
            true,
        )?;
        if !i686 {
            let offset = u32_at(pdata.bytes.len())?;
            pdata.reloc.extend([
                (offset, next, ADDR32NB),
                (offset + 4, next, ADDR32NB),
                (offset + 8, 1, ADDR32NB),
            ]);
            push32(&mut pdata.bytes, 0);
            push32(&mut pdata.bytes, u32_at(size)?);
            push32(&mut pdata.bytes, u32_at(xdata.bytes.len())?);
            unwind.encode(&mut xdata.bytes);
        }
        next += 1;
    }
    let mut external = BTreeMap::new();
    for reloc in relocs {
        let offset = u32_at(reloc.offset)?;
        let slot = text
            .bytes
            .get_mut(reloc.offset..reloc.offset + 4)
            .ok_or("invalid COFF relocation")?;
        let mut kind = if i686 { 0x14 } else { REL32 };
        let target = match reloc.target {
            Target::Data(addend) => {
                if i686 {
                    kind = 6;
                } // IMAGE_REL_I386_DIR32
                slot.copy_from_slice(&u32_at(addend)?.to_le_bytes());
                0
            }
            Target::Function(id) if id < functions.len() - 1 => function_base + u32_at(id)?,
            Target::Call(name) => {
                if let Some(&id) = external.get(name) {
                    id
                } else {
                    let decorated;
                    let symbol_name = if i686 {
                        decorated = format!("_{name}");
                        decorated.as_bytes()
                    } else {
                        name.as_bytes()
                    };
                    symbol(&mut symbols, &mut strings, symbol_name, 0, 0, true, true)?;
                    external.insert(name, next);
                    next += 1;
                    next - 1
                }
            }
            _ => return Err("unsupported x86 COFF relocation".into()),
        };
        text.reloc.push((offset, target, kind));
    }
    let sections = if i686 {
        vec![text, rdata]
    } else {
        vec![text, rdata, pdata, xdata]
    };
    let mut object = vec![0; 20 + 40 * sections.len()];
    let machine = if i686 { 0x014cu16 } else { 0x8664u16 };
    object[..2].copy_from_slice(&machine.to_le_bytes());
    object[2] = sections.len() as u8;
    for (i, section) in sections.into_iter().enumerate() {
        let raw = u32_at(object.len())?;
        let size = u32_at(section.bytes.len())?;
        object.extend(section.bytes);
        let relocs = u32_at(object.len())?;
        let count = u16::try_from(section.reloc.len())
            .map_err(|_| "too many relocations for a Tick COFF section")?;
        for (offset, symbol, kind) in section.reloc {
            push32(&mut object, offset);
            push32(&mut object, symbol);
            object.extend(kind.to_le_bytes());
        }
        let h = &mut object[20 + i * 40..60 + i * 40];
        h[..section.name.len()].copy_from_slice(section.name);
        h[16..20].copy_from_slice(&size.to_le_bytes());
        if size != 0 {
            h[20..24].copy_from_slice(&raw.to_le_bytes());
        }
        if count != 0 {
            h[24..28].copy_from_slice(&relocs.to_le_bytes());
        }
        h[32..34].copy_from_slice(&count.to_le_bytes());
        h[36..40].copy_from_slice(&section.flags.to_le_bytes());
    }
    let offset = u32_at(object.len())?;
    object[8..12].copy_from_slice(&offset.to_le_bytes());
    object[12..16].copy_from_slice(&next.to_le_bytes());
    object.extend(symbols);
    let length = u32_at(strings.len())?;
    strings[..4].copy_from_slice(&length.to_le_bytes());
    object.extend(strings);
    Ok(object)
}

impl Unwind {
    fn encode(self, bytes: &mut Vec<u8>) {
        // UWOP_PUSH_NONVOL for RBP; the saved value at push is all unwind
        // needs from RBP. MOV RBP,RSP is not a SET_FPREG operation here.
        let (op, extra) = if self.frame <= 128 {
            (2 | (((self.frame / 8 - 1) as u8) << 4), 0u8)
        } else if self.frame / 8 <= u16::MAX.into() {
            (1, 1)
        } else {
            (0x11, 2)
        };
        let count = 2 + extra;
        bytes.extend([1, self.prologue, count, 0, self.prologue, op]);
        match extra {
            1 => bytes.extend(((self.frame / 8) as u16).to_le_bytes()),
            2 => bytes.extend(self.frame.to_le_bytes()),
            _ => {}
        }
        bytes.extend([1, 0x50]);
        if count % 2 != 0 {
            bytes.extend([0, 0]);
        }
    }
}

fn symbol(
    out: &mut Vec<u8>,
    strings: &mut Vec<u8>,
    name: &[u8],
    value: u32,
    section: u16,
    external: bool,
    function: bool,
) -> Result<(), String> {
    if name.len() <= 8 {
        out.extend_from_slice(name);
        out.resize(out.len() + 8 - name.len(), 0);
    } else {
        push32(out, 0);
        push32(out, u32_at(strings.len())?);
        strings.extend_from_slice(name);
        strings.push(0);
    }
    push32(out, value);
    out.extend(section.to_le_bytes());
    out.extend((if function { 0x20u16 } else { 0 }).to_le_bytes());
    out.extend([if external { 2 } else { 3 }, 0]);
    Ok(())
}

fn push32(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}

fn u32_at(value: usize) -> Result<u32, String> {
    u32::try_from(value).map_err(|_| "Tick COFF object is too large".into())
}
