//! Shared object inputs. Each object writer maps these references to its own
//! relocation kinds and addend conventions.
use std::collections::HashMap;

pub(super) struct Reloc {
    /// Offset of the instruction word or four-byte operand in `.text`.
    pub offset: usize,
    pub target: Target,
}

pub(super) enum Target {
    Function(usize),
    Data(usize),
    Call(&'static str),
    Got(&'static str),
    DataLow(usize),
    GotLow(&'static str),
}

#[derive(Default)]
pub(super) struct Data {
    pub bytes: Vec<u8>,
    offsets: HashMap<Vec<u8>, usize>,
}

impl Data {
    pub fn intern(&mut self, bytes: &[u8]) -> usize {
        self.intern_aligned(bytes, 1)
    }

    pub fn text_literal(&mut self, bytes: &[u8], word: usize) -> usize {
        let mut literal = vec![0; word]; // immortal reference count
        literal.extend_from_slice(if bytes.is_empty() { &[0] } else { bytes });
        self.intern_aligned(&literal, word) + word
    }

    fn intern_aligned(&mut self, bytes: &[u8], alignment: usize) -> usize {
        if let Some(&offset) = self.offsets.get(bytes)
            && offset % alignment == 0
        {
            return offset;
        }
        let offset = self.bytes.len().next_multiple_of(alignment);
        self.bytes.resize(offset, 0);
        self.bytes
            .extend_from_slice(if bytes.is_empty() { &[0] } else { bytes });
        self.offsets.insert(bytes.to_vec(), offset);
        offset
    }
}
