use crate::diagnostic::Span;
use crate::syntax::{Bin, Un};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ty {
    Int { signed: bool, bits: u8 },
    Bool,
    F32,
    F64,
    Text,
    Bytes(u32),
    ByteRef { len: u32, writable: bool },
    Record { id: usize, words: u16 },
    Optional(OptionalTy),
    Void,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionalTy {
    Int { signed: bool, bits: u8 },
    Text,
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
    pub fn words(self) -> u16 {
        match self {
            Self::Void | Self::Bytes(_) => 0,
            Self::Text | Self::Optional(OptionalTy::Int { .. }) => 2,
            Self::Optional(OptionalTy::Text) => 3,
            Self::Record { words, .. } => words,
            _ => 1,
        }
    }

    pub fn optional(self) -> Option<Self> {
        Some(Self::Optional(match self {
            Self::Int { signed, bits } => OptionalTy::Int { signed, bits },
            Self::Text => OptionalTy::Text,
            _ => return None,
        }))
    }

    pub fn inner(self) -> Option<Self> {
        Some(match self {
            Self::Optional(OptionalTy::Int { signed, bits }) => Self::Int { signed, bits },
            Self::Optional(OptionalTy::Text) => Self::Text,
            _ => return None,
        })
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
    Local(usize),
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
