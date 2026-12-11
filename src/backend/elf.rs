use super::object::{Reloc, Target};
use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Machine {
    X86_64,
    Aarch64,
}
const TEXT: u16 = 1;
const RODATA: u16 = 2;
const SYMTAB: u16 = 4;
const STRTAB: u16 = 5;
const SHSTRTAB: u16 = 6;

const SHT_PROGBITS: u32 = 1;
const SHT_SYMTAB: u32 = 2;
const SHT_STRTAB: u32 = 3;
const SHT_RELA: u32 = 4;
const SHF_ALLOC: u64 = 2;
const SHF_EXECINSTR: u64 = 4;
const SHF_INFO_LINK: u64 = 0x40;

const STB_LOCAL_FUNC: u8 = 0x02;
const STB_LOCAL_SECTION: u8 = 0x03;
const STB_GLOBAL_NOTYPE: u8 = 0x10;
const STB_GLOBAL_FUNC: u8 = 0x12;

const R_X86_64_PC32: u32 = 2;
const R_X86_64_PLT32: u32 = 4;
const R_X86_64_GOTPCREL: u32 = 9;

const ELF_HEADER_SIZE: u16 = 64;
const SECTION_HEADER_SIZE: u16 = 64;
const SYMBOL_SIZE: u64 = 24;
const RELA_SIZE: u64 = 24;

#[cfg(test)]
#[test]
fn object_is_relocatable_and_deterministic() {
    let text = [0xe8, 0, 0, 0, 0, 0xc3, 0xc3];
    let functions = [(6, 1)];
    let reloc = [Reloc {
        offset: 1,
        target: Target::Function(0),
    }];
    let emit = || object(Machine::X86_64, &text, &[], &functions, (0, 6), &reloc).unwrap();
    let bytes = emit();
    assert_eq!(bytes, emit());
    assert_eq!(&bytes[..7], b"\x7fELF\x02\x01\x01");
    assert_eq!(&bytes[16..20], &[1, 0, 62, 0]);
    assert!(
        object(
            Machine::X86_64,
            &text,
            &[],
            &functions,
            (0, 6),
            &[Reloc {
                offset: text.len() - 3,
                target: Target::Function(0)
            }]
        )
        .is_err()
    );
}

pub(super) fn object(
    machine: Machine,
    text: &[u8],
    rodata: &[u8],
    functions: &[(usize, usize)],
    main: (usize, usize),
    relocs: &[Reloc],
) -> Result<Vec<u8>, String> {
    let mut strings = vec![0];
    let mut symbols = vec![0; SYMBOL_SIZE as usize]; // Reserved null symbol.
    let rodata_symbol = push_symbol(&mut symbols, 0, STB_LOCAL_SECTION, RODATA, (0, 0))?;
    let mut function_symbols = Vec::with_capacity(functions.len());
    for (index, &range) in functions.iter().enumerate() {
        let name = format!("tick_fn_{index}");
        validate_function(text, &name, range)?;
        let name = push_string(&mut strings, &name)?;
        function_symbols.push(push_symbol(
            &mut symbols,
            name,
            STB_LOCAL_FUNC,
            TEXT,
            range,
        )?);
    }
    validate_function(text, "main", main)?;
    let name = push_string(&mut strings, "main")?;
    let first_global = push_symbol(&mut symbols, name, STB_GLOBAL_FUNC, TEXT, main)?;

    let mut external_symbols = BTreeMap::new();
    let mut rela = Vec::new();
    let arm = machine == Machine::Aarch64;
    for reloc in relocs {
        if !matches!(reloc.offset.checked_add(4), Some(end) if end <= text.len()) {
            return Err(format!("relocation at {} exceeds .text", reloc.offset));
        }
        // The relocation place is the start of disp32. The CPU adds disp32 to
        // the address immediately after that field.
        let (symbol, kind, addend) = match reloc.target {
            Target::Function(index) => {
                let symbol = *function_symbols
                    .get(index)
                    .ok_or_else(|| format!("relocation references unknown function {index}"))?;
                (
                    symbol,
                    if arm { 283 } else { R_X86_64_PC32 },
                    if arm { 0 } else { -4 },
                )
            }
            Target::Data(offset) | Target::DataLow(offset) => {
                if offset > rodata.len() {
                    return Err(format!("relocation at .rodata+{offset} exceeds .rodata"));
                }
                let offset = i64::try_from(offset)
                    .map_err(|_| String::from(".rodata relocation addend exceeds i64"))?;
                match (arm, &reloc.target) {
                    (true, Target::DataLow(_)) => (rodata_symbol, 277, offset), // ADD_ABS_LO12_NC
                    (true, _) => (rodata_symbol, 275, offset),                  // ADR_PREL_PG_HI21
                    (false, Target::DataLow(_)) => {
                        return Err("invalid AMD64 data relocation".into());
                    }
                    (false, _) => (rodata_symbol, R_X86_64_PC32, offset - 4),
                }
            }
            Target::Call(name) | Target::Got(name) | Target::GotLow(name) => {
                let symbol = match external_symbols.entry(name) {
                    Entry::Occupied(entry) => *entry.get(),
                    Entry::Vacant(entry) => {
                        let name = push_string(&mut strings, name)?;
                        *entry.insert(push_symbol(
                            &mut symbols,
                            name,
                            STB_GLOBAL_NOTYPE,
                            0,
                            (0, 0),
                        )?)
                    }
                };
                let kind = match (arm, &reloc.target) {
                    (true, Target::Call(_)) => 283, // CALL26
                    (true, Target::Got(_)) => 311,  // ADR_GOT_PAGE
                    (true, _) => 312,               // LD64_GOT_LO12_NC
                    (false, Target::Call(_)) => R_X86_64_PLT32,
                    (false, Target::Got(_)) => R_X86_64_GOTPCREL,
                    (false, _) => return Err("invalid AMD64 GOT relocation".into()),
                };
                (symbol, kind, if arm { 0 } else { -4 })
            }
        };
        rela.extend_from_slice(&(reloc.offset as u64).to_le_bytes());
        let info = (u64::from(symbol) << 32) | u64::from(kind);
        rela.extend_from_slice(&info.to_le_bytes());
        rela.extend_from_slice(&addend.to_le_bytes());
    }

    let mut section_strings = vec![0];
    let mut sections = [
        Section::new(".text", SHT_PROGBITS, 16, text),
        Section::new(".rodata", SHT_PROGBITS, 16, rodata),
        Section::new(".rela.text", SHT_RELA, 8, &rela),
        Section::new(".symtab", SHT_SYMTAB, 8, &symbols),
        Section::new(".strtab", SHT_STRTAB, 1, &strings),
        Section::new(".shstrtab", SHT_STRTAB, 1, &[]),
        Section::new(".note.GNU-stack", SHT_PROGBITS, 1, &[]),
    ];
    sections[0].flags = SHF_ALLOC | SHF_EXECINSTR;
    sections[1].flags = SHF_ALLOC;
    sections[2].flags = SHF_INFO_LINK;
    sections[2].link = u32::from(SYMTAB);
    sections[2].info = u32::from(TEXT);
    sections[2].entry_size = RELA_SIZE;
    sections[3].link = u32::from(STRTAB);
    sections[3].info = first_global;
    sections[3].entry_size = SYMBOL_SIZE;
    for section in &mut sections {
        section.name_offset = push_string(&mut section_strings, section.name)?;
    }
    sections[usize::from(SHSTRTAB) - 1].data = &section_strings;

    let mut output = vec![0; usize::from(ELF_HEADER_SIZE)];
    for section in &mut sections {
        align(&mut output, section.alignment);
        section.offset = output.len() as u64;
        output.extend_from_slice(section.data);
    }
    align(&mut output, 8);
    let section_header_offset = output.len() as u64;
    output.resize(output.len() + usize::from(SECTION_HEADER_SIZE), 0);
    for section in &sections {
        section.write_header(&mut output);
    }

    output[..7].copy_from_slice(b"\x7fELF\x02\x01\x01"); // ELF64, little-endian, version 1.
    output[16..18].copy_from_slice(&1u16.to_le_bytes()); // ET_REL
    let machine = if arm { 183u16 } else { 62 }; // EM_AARCH64 / EM_X86_64
    output[18..20].copy_from_slice(&machine.to_le_bytes());
    output[20..24].copy_from_slice(&1u32.to_le_bytes()); // EV_CURRENT
    output[40..48].copy_from_slice(&section_header_offset.to_le_bytes());
    output[52..54].copy_from_slice(&ELF_HEADER_SIZE.to_le_bytes());
    output[58..60].copy_from_slice(&SECTION_HEADER_SIZE.to_le_bytes());
    output[60..62].copy_from_slice(&(sections.len() as u16 + 1).to_le_bytes());
    output[62..64].copy_from_slice(&SHSTRTAB.to_le_bytes());
    Ok(output)
}

fn validate_function(text: &[u8], name: &str, (start, size): (usize, usize)) -> Result<(), String> {
    if !matches!(start.checked_add(size), Some(end) if end <= text.len()) {
        return Err(format!("symbol {name} exceeds .text"));
    }
    Ok(())
}

pub(super) fn object32(
    mut text: Vec<u8>,
    rodata: &[u8],
    functions: &[(usize, usize)],
    main: (usize, usize),
    relocs: &[Reloc],
) -> Result<Vec<u8>, String> {
    const HEADER: usize = 52;
    const SECTION: usize = 40;
    let mut strings = vec![0];
    let mut symbols = vec![0; 16];
    let ro = symbol32(&mut symbols, 0, STB_LOCAL_SECTION, RODATA, (0, 0))?;
    let mut locals = Vec::with_capacity(functions.len());
    for (i, &range) in functions.iter().enumerate() {
        let name = format!("tick_fn_{i}");
        validate_function(&text, &name, range)?;
        let name = push_string(&mut strings, &name)?;
        locals.push(symbol32(&mut symbols, name, STB_LOCAL_FUNC, TEXT, range)?);
    }
    validate_function(&text, "main", main)?;
    let name = push_string(&mut strings, "main")?;
    let global = symbol32(&mut symbols, name, STB_GLOBAL_FUNC, TEXT, main)?;
    let mut external = BTreeMap::new();
    let mut rel = Vec::new();
    for relocation in relocs {
        let offset = elf32_word(relocation.offset)?;
        let slot = text
            .get_mut(relocation.offset..relocation.offset + 4)
            .ok_or("invalid ELF32 relocation")?;
        let (symbol, kind, addend) = match relocation.target {
            Target::Function(i) => (
                *locals.get(i).ok_or("unknown ELF32 function")?,
                2,
                (-4i32) as u32,
            ), // R_386_PC32
            Target::Data(i) if i < rodata.len() => (ro, 1, elf32_word(i)?), // R_386_32
            Target::Call(name) => {
                let symbol = match external.entry(name) {
                    Entry::Occupied(item) => *item.get(),
                    Entry::Vacant(item) => {
                        let name = push_string(&mut strings, name)?;
                        *item.insert(symbol32(&mut symbols, name, STB_GLOBAL_NOTYPE, 0, (0, 0))?)
                    }
                };
                (symbol, 4, (-4i32) as u32) // R_386_PLT32
            }
            _ => return Err("invalid i386 ELF relocation".into()),
        };
        if symbol >= (1 << 24) {
            return Err("ELF32 relocation symbol index too large".into());
        }
        slot.copy_from_slice(&addend.to_le_bytes());
        rel.extend(offset.to_le_bytes());
        rel.extend(((symbol << 8) | kind).to_le_bytes());
    }
    let mut names = vec![0];
    let mut sections = [
        Section::new(".text", SHT_PROGBITS, 16, &text),
        Section::new(".rodata", SHT_PROGBITS, 16, rodata),
        Section::new(".rel.text", 9, 4, &rel), // SHT_REL
        Section::new(".symtab", SHT_SYMTAB, 4, &symbols),
        Section::new(".strtab", SHT_STRTAB, 1, &strings),
        Section::new(".shstrtab", SHT_STRTAB, 1, &[]),
        Section::new(".note.GNU-stack", SHT_PROGBITS, 1, &[]),
    ];
    sections[0].flags = SHF_ALLOC | SHF_EXECINSTR;
    sections[1].flags = SHF_ALLOC;
    sections[2].flags = SHF_INFO_LINK;
    sections[2].link = u32::from(SYMTAB);
    sections[2].info = u32::from(TEXT);
    sections[2].entry_size = 8;
    sections[3].link = u32::from(STRTAB);
    sections[3].info = global;
    sections[3].entry_size = 16;
    for section in &mut sections {
        section.name_offset = push_string(&mut names, section.name)?;
    }
    sections[5].data = &names;
    let mut out = vec![0; HEADER];
    for section in &mut sections {
        align(&mut out, section.alignment);
        section.offset = u64::from(elf32_word(out.len())?);
        out.extend_from_slice(section.data);
    }
    align(&mut out, 4);
    let table = elf32_word(out.len())?;
    out.resize(out.len() + SECTION, 0);
    for s in &sections {
        for word in [
            s.name_offset,
            s.kind,
            s.flags as u32,
            0,
            s.offset as u32,
            elf32_word(s.data.len())?,
            s.link,
            s.info,
            s.alignment as u32,
            s.entry_size as u32,
        ] {
            out.extend(word.to_le_bytes());
        }
    }
    out[..7].copy_from_slice(b"\x7fELF\x01\x01\x01");
    out[16..24].copy_from_slice(&[1, 0, 3, 0, 1, 0, 0, 0]); // ET_REL, EM_386, EV_CURRENT
    out[32..36].copy_from_slice(&table.to_le_bytes());
    out[40..42].copy_from_slice(&(HEADER as u16).to_le_bytes());
    out[46..48].copy_from_slice(&(SECTION as u16).to_le_bytes());
    out[48..50].copy_from_slice(&(sections.len() as u16 + 1).to_le_bytes());
    out[50..52].copy_from_slice(&SHSTRTAB.to_le_bytes());
    Ok(out)
}

fn symbol32(
    out: &mut Vec<u8>,
    name: u32,
    info: u8,
    section: u16,
    (offset, size): (usize, usize),
) -> Result<u32, String> {
    let index = elf32_word(out.len() / 16)?;
    out.extend(name.to_le_bytes());
    out.extend(elf32_word(offset)?.to_le_bytes());
    out.extend(elf32_word(size)?.to_le_bytes());
    out.extend([info, 0]);
    out.extend(section.to_le_bytes());
    Ok(index)
}

fn elf32_word(n: usize) -> Result<u32, String> {
    u32::try_from(n).map_err(|_| "Tick ELF32 object is too large".into())
}

fn push_string(table: &mut Vec<u8>, name: &str) -> Result<u32, String> {
    if name.is_empty() || name.as_bytes().contains(&0) {
        return Err(format!("invalid ELF name {name:?}"));
    }
    let offset = u32::try_from(table.len()).map_err(|_| "ELF string table exceeds u32")?;
    table.extend_from_slice(name.as_bytes());
    table.push(0);
    Ok(offset)
}

fn push_symbol(
    table: &mut Vec<u8>,
    name: u32,
    info: u8,
    section: u16,
    (start, size): (usize, usize),
) -> Result<u32, String> {
    let index = u32::try_from(table.len() / SYMBOL_SIZE as usize)
        .map_err(|_| "ELF symbol index exceeds u32")?;
    table.extend_from_slice(&name.to_le_bytes());
    table.extend_from_slice(&[info, 0]); // Default visibility.
    table.extend_from_slice(&section.to_le_bytes());
    table.extend_from_slice(&(start as u64).to_le_bytes());
    table.extend_from_slice(&(size as u64).to_le_bytes());
    Ok(index)
}

fn align(output: &mut Vec<u8>, alignment: usize) {
    output.resize(output.len().next_multiple_of(alignment), 0);
}

struct Section<'a> {
    name: &'static str,
    name_offset: u32,
    kind: u32,
    flags: u64,
    offset: u64,
    data: &'a [u8],
    link: u32,
    info: u32,
    alignment: usize,
    entry_size: u64,
}

impl<'a> Section<'a> {
    fn new(name: &'static str, kind: u32, alignment: usize, data: &'a [u8]) -> Self {
        Self {
            name,
            name_offset: 0,
            kind,
            flags: 0,
            offset: 0,
            data,
            link: 0,
            info: 0,
            alignment,
            entry_size: 0,
        }
    }

    fn write_header(&self, output: &mut Vec<u8>) {
        output.extend_from_slice(&self.name_offset.to_le_bytes());
        output.extend_from_slice(&self.kind.to_le_bytes());
        output.extend_from_slice(&self.flags.to_le_bytes());
        output.extend_from_slice(&0u64.to_le_bytes()); // No virtual address.
        output.extend_from_slice(&self.offset.to_le_bytes());
        output.extend_from_slice(&(self.data.len() as u64).to_le_bytes());
        output.extend_from_slice(&self.link.to_le_bytes());
        output.extend_from_slice(&self.info.to_le_bytes());
        output.extend_from_slice(&(self.alignment as u64).to_le_bytes());
        output.extend_from_slice(&self.entry_size.to_le_bytes());
    }
}
