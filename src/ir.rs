use crate::diagnostic::Span;
use crate::syntax::{Bin, Un};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Int {
        signed: bool,
        bits: u8,
    },
    Bool,
    F32,
    F64,
    Text,
    Bytes(u32),
    ByteRef {
        len: u32,
        writable: bool,
    },
    Record {
        id: usize,
        words: u16,
    },
    Array {
        element: OptionalTy,
        // Zero denotes a growable array; a fixed array is never empty.
        len: u32,
        access: ArrayAccess,
    },
    Optional(OptionalTy),
    Void,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionalTy {
    Int { signed: bool, bits: u8 },
    Bool,
    F32,
    F64,
    Text,
    Record { id: usize, words: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayAccess {
    Local,
    Read,
    Write,
}

impl fmt::Display for Ty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Int { signed, bits } => write!(f, "{}{bits}", if *signed { 'i' } else { 'u' }),
            Self::Bool => f.write_str("bool"),
            Self::F32 => f.write_str("f32"),
            Self::F64 => f.write_str("f64"),
            Self::Text => f.write_str("text"),
            Self::Bytes(len) => write!(f, "u8[{len}]"),
            Self::ByteRef { len, writable } => {
                write!(f, "{}u8[{len}]", if *writable { "mut " } else { "" })
            }
            Self::Record { id, .. } => write!(f, "structure #{id}"),
            Self::Array {
                element,
                len,
                access,
            } => write!(
                f,
                "{}{}[{}]",
                if *access == ArrayAccess::Write {
                    "mut "
                } else {
                    ""
                },
                element.value(),
                if *len == 0 {
                    String::new()
                } else {
                    len.to_string()
                },
            ),
            Self::Optional(_) => write!(f, "{}?", self.inner().expect("optional type")),
            Self::Void => f.write_str("void"),
        }
    }
}

pub const I32: Ty = Ty::Int {
    signed: true,
    bits: 32,
};

pub const MAX_RECORD_WORDS: u16 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub lo: i128,
    pub hi: i128,
}

impl Interval {
    pub fn one(n: i128) -> Self {
        Self { lo: n, hi: n }
    }

    pub fn hull(self, rhs: Self) -> Self {
        Self {
            lo: self.lo.min(rhs.lo),
            hi: self.hi.max(rhs.hi),
        }
    }

    pub fn contains(self, n: i128) -> bool {
        self.lo <= n && n <= self.hi
    }

    pub fn covers(self, rhs: Self) -> bool {
        self.contains(rhs.lo) && self.contains(rhs.hi)
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.lo == self.hi {
            write!(f, "{}", self.lo)
        } else {
            write!(f, "{}..{}", self.lo, self.hi)
        }
    }
}

impl Ty {
    // Slot offsets of the pointers in a value, including record members.
    // An absent option has a zeroed payload, so its pointer slots are safe
    // to visit without inspecting the presence tag.
    pub fn text_slots(self, records: &[Vec<u16>]) -> impl Iterator<Item = u16> + '_ {
        let ty = self.inner().unwrap_or(self);
        let shift = u16::from(ty != self);
        let slots: &[u16] = match ty {
            Self::Text => &[0],
            Self::Record { id, .. } => &records[id],
            _ => &[],
        };
        slots.iter().map(move |offset| offset + shift)
    }

    pub fn array_stride(self, word: i32) -> u64 {
        if self
            == (Self::Int {
                signed: false,
                bits: 8,
            })
        {
            1
        } else {
            u64::from(self.words()) * word as u64
        }
    }

    pub fn words(self) -> u16 {
        match self {
            Self::Void
            | Self::Bytes(_)
            | Self::Array {
                access: ArrayAccess::Local,
                ..
            } => 0,
            Self::Text => 2,
            Self::Optional(element) => 1 + element.value().words(),
            Self::Record { words, .. } => words,
            _ => 1,
        }
    }

    pub fn element(self) -> Option<OptionalTy> {
        Some(match self {
            Self::Int { signed, bits } => OptionalTy::Int { signed, bits },
            Self::Bool => OptionalTy::Bool,
            Self::F32 => OptionalTy::F32,
            Self::F64 => OptionalTy::F64,
            Self::Text => OptionalTy::Text,
            Self::Record { id, words } => OptionalTy::Record { id, words },
            _ => return None,
        })
    }

    pub fn optional(self) -> Option<Self> {
        self.element().map(Self::Optional)
    }

    pub fn inner(self) -> Option<Self> {
        match self {
            Self::Optional(element) => Some(element.value()),
            _ => None,
        }
    }

    pub fn storage_bytes(self, word: u32) -> Option<u32> {
        match self {
            Self::Bytes(len) => Some(len.next_multiple_of(word)),
            Self::Array {
                element,
                len,
                access: ArrayAccess::Local,
            } => Some(if len == 0 {
                3 * word
            } else {
                len * u32::from(element.value().words()) * word
            }),
            _ => None,
        }
    }

    pub fn is_region(self) -> bool {
        matches!(
            self,
            Self::Bytes(_) | Self::ByteRef { .. } | Self::Array { .. }
        )
    }

    pub fn bounds(self) -> Option<Interval> {
        let Self::Int { signed, bits } = self else {
            return None;
        };
        let high_bit = 1i128 << (bits - u8::from(signed));
        Some(Interval {
            lo: if signed { -high_bit } else { 0 },
            hi: high_bit - 1,
        })
    }
}

impl OptionalTy {
    pub fn value(self) -> Ty {
        match self {
            Self::Int { signed, bits } => Ty::Int { signed, bits },
            Self::Bool => Ty::Bool,
            Self::F32 => Ty::F32,
            Self::F64 => Ty::F64,
            Self::Text => Ty::Text,
            Self::Record { id, words } => Ty::Record { id, words },
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Contract {
    pub ty: Ty,
    pub range: Option<Interval>,
}

impl From<Ty> for Contract {
    fn from(ty: Ty) -> Self {
        Self {
            ty,
            range: ty.bounds(),
        }
    }
}

pub struct Program {
    pub functions: Vec<Function>,
    pub entry: usize,
    pub heap_text: bool,
    pub process_args: bool,
    pub record_text: Vec<Vec<u16>>,
}

pub struct Function {
    pub name: String,
    pub params: Vec<Ty>,
    pub ret: Ty,
    pub locals: Vec<Ty>,
    pub blocks: Vec<Block>,
    pub contracts: Vec<Contract>,
    pub return_contract: Contract,
    pub missing_return: Option<usize>,
    pub span: Span,
}

pub struct Block {
    pub ops: Vec<Op>,
    pub end: Term,
    pub widen: bool,
}

pub enum Op {
    Set(usize, Expr),
    Eval(Expr),
}

pub enum Term {
    Jump(usize),
    Branch(Expr, usize, usize),
    Return(Option<Expr>),
    Unreachable,
}

pub struct Expr {
    pub ty: Ty,
    pub kind: Kind,
    pub span: Span,
}

pub enum Kind {
    Int(u128),
    Float(f64),
    Bool(bool),
    Text(String),
    TextLen(Box<Expr>),
    TextByte(Box<Expr>, Box<Expr>),
    ZeroBytes,
    ArrayFill(Box<Expr>, u32),
    ArrayNew,
    ArrayLen(Buffer),
    ArrayPush(Buffer, Box<Expr>),
    ArrayDrop(Buffer, Ty),
    ArrayGet(Buffer, Box<Expr>),
    ArraySet(Buffer, Box<Expr>, Box<Expr>),
    BorrowBytes(Buffer),
    BufferByte(Buffer, Box<Expr>),
    BufferSet(Buffer, Box<Expr>, Box<Expr>),
    WriteBytes(Buffer),
    ReadBytes(Buffer),
    FileOpen(Buffer, Box<Expr>),
    FileTransfer {
        write: bool,
        fd: Box<Expr>,
        buffer: Buffer,
        offset: Box<Expr>,
        count: Box<Expr>,
    },
    FileClose(Box<Expr>),
    ProcessRun {
        executable: Box<Expr>,
        args: Buffer,
    },
    Local(usize),
    MoveLocal(usize),
    DropLocal(usize, Ty),
    TextFromUtf8(Buffer, usize),
    ArgAt {
        index: Box<Expr>,
        count: usize,
        argv: usize,
        validate: usize,
    },
    Record(Vec<Expr>),
    Field(Box<Expr>, u16),
    Call(usize, Vec<Expr>),
    Print(Vec<Expr>),
    Convert(Box<Expr>),
    None,
    Some(Box<Expr>),
    IsSome(Box<Expr>),
    Payload(Box<Expr>),
    Checked(Bin, Box<Expr>, Box<Expr>),
    Unary(Un, Box<Expr>),
    Binary(Bin, Box<Expr>, Box<Expr>),
    Select(Box<Expr>, Box<Expr>, Box<Expr>),
}

// A non-escaping frame region, never a first-class address.
#[derive(Clone, Copy)]
pub struct Buffer {
    pub local: usize,
    pub len: u32,
    pub indirect: bool,
}
