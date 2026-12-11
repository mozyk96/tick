use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

pub(super) struct Reloc {
    /// Offset of the four-byte displacement in `.text`.
    pub offset: usize,
    pub target: Target,
}

pub(super) enum Target {
    Function(usize),
    Data(usize),
    Call(&'static str),
    Got(&'static str),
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
    let emit = || object(&text, &[], &functions, (0, 6), &reloc).unwrap();
    let bytes = emit();
    assert_eq!(bytes, emit());
    assert_eq!(&bytes[..7], b"\x7fELF\x02\x01\x01");
    assert_eq!(&bytes[16..20], &[1, 0, 62, 0]);
    assert!(
        object(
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
                (symbol, R_X86_64_PC32, -4)
            }
            Target::Data(offset) => {
                if offset > rodata.len() {
                    return Err(format!("relocation at .rodata+{offset} exceeds .rodata"));
                }
                let offset = i64::try_from(offset)
                    .map_err(|_| String::from(".rodata relocation addend exceeds i64"))?;
                (rodata_symbol, R_X86_64_PC32, offset - 4)
            }
            Target::Call(name) | Target::Got(name) => {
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
                let kind = match reloc.target {
                    Target::Call(_) => R_X86_64_PLT32,
                    _ => R_X86_64_GOTPCREL,
                };
                (symbol, kind, -4)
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
    output[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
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
