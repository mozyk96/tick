use crate::diagnostic::{Diag, Span};

#[derive(Debug, Clone)]
pub struct Program {
    pub imports: Vec<Import>,
    pub records: Vec<Record>,
    pub functions: Vec<Function>,
    pub body: Vec<Stmt>,
    pub heap_text: bool,
    pub process_args: bool,
}

#[derive(Debug, Clone)]
pub struct Import {
    pub name: String,
    pub qualifier: String,
    pub public: bool,
    pub sdk: bool,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Record {
    pub name: String,
    pub public: bool,
    pub fields: Vec<(String, TypeAst, Span)>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Function {
    pub name: String,
    pub public: bool,
    pub params: Vec<(String, TypeAst, Span)>,
    pub ret: Option<TypeAst>,
    pub body: Vec<Stmt>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct TypeAst {
    pub name: String,
    pub range: Option<(String, String)>,
    pub buffer: Option<(Option<String>, bool)>,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct Stmt {
    pub kind: StmtKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum StmtKind {
    Let {
        name: String,
        mutable: bool,
        ty: Option<TypeAst>,
        value: Expr,
    },
    Unwrap {
        name: String,
        mutable: bool,
        ty: Option<TypeAst>,
        value: Expr,
        otherwise: Vec<Stmt>,
    },
    Assign {
        name: String,
        op: Option<Bin>,
        value: Expr,
    },
    Expr(Expr),
    Return(Option<Expr>),
    If {
        cond: Expr,
        yes: Vec<Stmt>,
        no: Vec<Stmt>,
    },
    While {
        cond: Expr,
        body: Vec<Stmt>,
    },
    For {
        name: String,
        start: Expr,
        end: Expr,
        inclusive: bool,
        body: Vec<Stmt>,
    },
    Loop(Vec<Stmt>),
    Break,
    Continue,
}

#[derive(Debug, Clone)]
pub struct Expr {
    pub kind: ExprKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub enum ExprKind {
    Int(String),
    Float(String),
    Bool(bool),
    Text(String),
    None,
    Name(String),
    Field(Box<Expr>, String),
    Call(String, Vec<Expr>),
    Unary(Un, Box<Expr>),
    Binary(Bin, Box<Expr>, Box<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Un {
    Neg,
    Not,
    BitNot,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Bin {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Pow,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
}

pub(crate) const MAX_SOURCE_BYTES: usize = 1024 * 1024;
const MAX_TOKENS: usize = 100_000;
const MAX_DEPTH: usize = 64;
const SYNTAX: &str = "E_SYNTAX";
const LIMIT: &str = "E_SYNTAX_LIMIT";

pub fn parse(src: &str) -> Result<Program, Diag> {
    if src.len() > MAX_SOURCE_BYTES {
        return Err(Diag::new(LIMIT, 0..0, "source exceeds 1 MiB"));
    }
    Parser {
        tokens: Lexer { src, pos: 0 }.lex()?,
        pos: 0,
    }
    .program()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Ident(String),
    Int(String),
    Float(String),
    Text(String),
    Fn,
    Pub,
    Use,
    Module,
    Let,
    Const,
    Mut,
    Return,
    If,
    Else,
    While,
    For,
    In,
    Loop,
    Break,
    Continue,
    True,
    False,
    None,
    Unsupported(String),
    LeftParen,
    RightParen,
    LeftBrace,
    RightBrace,
    LeftBracket,
    RightBracket,
    Colon,
    PathSeparator,
    Comma,
    Question,
    Dot,
    Range,
    RangeInclusive,
    Newline,
    Assign(Option<Bin>),
    Bin(Bin),
    Not,
    BitNot,
    Eof,
}

struct Token {
    kind: Kind,
    span: Span,
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
}

impl Lexer<'_> {
    fn lex(mut self) -> Result<Vec<Token>, Diag> {
        let mut tokens = Vec::new();
        while let Some(ch) = self.peek() {
            let start = self.pos;
            self.bump();
            let kind = match ch {
                ' ' | '\t' => continue,
                '\n' => Kind::Newline,
                '\r' => {
                    self.eat('\n');
                    Kind::Newline
                }
                '/' if self.eat('/') => {
                    self.line_comment();
                    continue;
                }
                '/' if self.eat('*') => {
                    if !self.block_comment(start)? {
                        continue;
                    }
                    Kind::Newline
                }
                '0'..='9' => self.number(start, ch)?,
                '"' => self.text(start)?,
                ch if ch == '_' || ch.is_alphabetic() => self.ident(start),
                '(' => Kind::LeftParen,
                ')' => Kind::RightParen,
                '{' => Kind::LeftBrace,
                '}' => Kind::RightBrace,
                '[' => Kind::LeftBracket,
                ']' => Kind::RightBracket,
                ':' if self.eat(':') => Kind::PathSeparator,
                ':' => Kind::Colon,
                ',' => Kind::Comma,
                '?' => Kind::Question,
                '.' if self.eat('.') => {
                    if self.eat('=') {
                        Kind::RangeInclusive
                    } else {
                        Kind::Range
                    }
                }
                '.' => Kind::Dot,
                '+' => self.operator(Bin::Add),
                '-' => self.operator(Bin::Sub),
                '*' if self.eat('*') => self.operator(Bin::Pow),
                '*' => self.operator(Bin::Mul),
                '/' => self.operator(Bin::Div),
                '%' => self.operator(Bin::Rem),
                '^' => self.operator(Bin::BitXor),
                '&' if self.eat('&') => Kind::Bin(Bin::And),
                '&' => self.operator(Bin::BitAnd),
                '|' if self.eat('|') => Kind::Bin(Bin::Or),
                '|' => self.operator(Bin::BitOr),
                '<' if self.eat('<') => self.operator(Bin::Shl),
                '>' if self.eat('>') => self.operator(Bin::Shr),
                '<' if self.eat('=') => Kind::Bin(Bin::Le),
                '>' if self.eat('=') => Kind::Bin(Bin::Ge),
                '<' => Kind::Bin(Bin::Lt),
                '>' => Kind::Bin(Bin::Gt),
                '=' if self.eat('=') => Kind::Bin(Bin::Eq),
                '=' => Kind::Assign(None),
                '!' if self.eat('=') => Kind::Bin(Bin::Ne),
                '!' => Kind::Not,
                '~' => Kind::BitNot,
                _ => return Err(self.error(start, format!("unexpected character {ch:?}"))),
            };
            if tokens.len() == MAX_TOKENS {
                return Err(Diag::new(LIMIT, start..self.pos, "too many tokens"));
            }
            tokens.push(Token {
                kind,
                span: start..self.pos,
            });
        }
        tokens.push(Token {
            kind: Kind::Eof,
            span: self.pos..self.pos,
        });
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn eat(&mut self, ch: char) -> bool {
        if self.peek() == Some(ch) {
            self.bump();
            return true;
        }
        false
    }

    fn error(&self, start: usize, message: impl Into<String>) -> Diag {
        Diag::new(SYNTAX, start..self.pos, message)
    }

    fn operator(&mut self, op: Bin) -> Kind {
        if self.eat('=') {
            Kind::Assign(Some(op))
        } else {
            Kind::Bin(op)
        }
    }

    fn line_comment(&mut self) {
        while self.peek().is_some_and(|ch| !matches!(ch, '\r' | '\n')) {
            self.bump();
        }
    }

    fn block_comment(&mut self, start: usize) -> Result<bool, Diag> {
        let mut depth = 1;
        let mut newline = false;
        while let Some(ch) = self.bump() {
            match ch {
                '/' if self.eat('*') => {
                    depth += 1;
                    if depth > MAX_DEPTH {
                        return Err(Diag::new(
                            LIMIT,
                            start..self.pos,
                            "comments nest too deeply",
                        ));
                    }
                }
                '*' if self.eat('/') => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(newline);
                    }
                }
                '\r' | '\n' => newline = true,
                _ => {}
            }
        }
        Err(self.error(start, "unterminated block comment"))
    }

    fn ident(&mut self, start: usize) -> Kind {
        while self.peek().is_some_and(is_ident_continue) {
            self.bump();
        }
        match &self.src[start..self.pos] {
            "fn" => Kind::Fn,
            "pub" => Kind::Pub,
            "use" => Kind::Use,
            "module" => Kind::Module,
            "let" => Kind::Let,
            "const" => Kind::Const,
            "mut" => Kind::Mut,
            "return" => Kind::Return,
            "if" => Kind::If,
            "else" => Kind::Else,
            "while" => Kind::While,
            "for" => Kind::For,
            "in" => Kind::In,
            "loop" => Kind::Loop,
            "break" => Kind::Break,
            "continue" => Kind::Continue,
            "true" => Kind::True,
            "false" => Kind::False,
            "none" => Kind::None,
            keyword @ ("match" | "mod" | "import" | "move" | "ref") => {
                Kind::Unsupported(keyword.to_owned())
            }
            text => Kind::Ident(text.to_owned()),
        }
    }

    fn number(&mut self, start: usize, first: char) -> Result<Kind, Diag> {
        let radix = if first == '0' {
            match self.peek() {
                Some('x') => 16,
                Some('b') => 2,
                _ => 10,
            }
        } else {
            10
        };
        let mut float = false;
        if radix != 10 {
            self.bump();
            self.digits(start, radix, false)?;
        } else {
            self.digits(start, radix, true)?;
            if self.src[self.pos..]
                .strip_prefix('.')
                .and_then(|rest| rest.chars().next())
                .is_some_and(|ch| ch.is_ascii_digit())
            {
                self.bump();
                self.digits(start, 10, false)?;
                float = true;
            }
            if matches!(self.peek(), Some('e' | 'E')) {
                self.bump();
                if !self.eat('+') {
                    self.eat('-');
                }
                self.digits(start, 10, false)?;
                float = true;
            }
        }
        if self.peek().is_some_and(is_ident_continue) {
            while self.peek().is_some_and(is_ident_continue) {
                self.bump();
            }
            return Err(self.error(start, "invalid digit or suffix in numeric literal"));
        }
        let text = self.src[start..self.pos].to_owned();
        Ok(if float {
            Kind::Float(text)
        } else {
            Kind::Int(text)
        })
    }

    fn digits(&mut self, start: usize, radix: u32, mut saw_digit: bool) -> Result<(), Diag> {
        while let Some(ch) = self.peek() {
            if ch.is_digit(radix) {
                self.bump();
                saw_digit = true;
            } else if ch == '_' && saw_digit {
                self.bump();
                saw_digit = false;
            } else {
                break;
            }
        }
        if !saw_digit {
            return Err(self.error(start, "expected a digit in numeric literal"));
        }
        Ok(())
    }

    fn text(&mut self, start: usize) -> Result<Kind, Diag> {
        let mut text = String::new();
        while let Some(ch) = self.bump() {
            match ch {
                '"' => return Ok(Kind::Text(text)),
                '\n' | '\r' => break,
                '\\' => {
                    let escape_start = self.pos - 1;
                    let escaped = match self.bump() {
                        Some('n') => '\n',
                        Some('r') => '\r',
                        Some('t') => '\t',
                        Some('0') => '\0',
                        Some('\\') => '\\',
                        Some('"') => '"',
                        _ => return Err(self.error(escape_start, "invalid text escape")),
                    };
                    text.push(escaped);
                }
                '@' => {
                    let tail = &self.src[self.pos..];
                    let escape = if tail.starts_with('@') {
                        Some((1, '@'))
                    } else if tail.starts_with("line@") {
                        Some((5, '\n'))
                    } else if tail.starts_with("tab@") {
                        Some((4, '\t'))
                    } else {
                        None
                    };
                    if let Some((length, decoded)) = escape {
                        self.pos += length;
                        text.push(decoded);
                    } else {
                        text.push(ch);
                    }
                }
                _ => text.push(ch),
            }
        }
        Err(self.error(start, "unterminated text literal"))
    }
}

fn is_ident_continue(ch: char) -> bool {
    ch == '_' || ch.is_alphanumeric()
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

struct ParsedExpr {
    expr: Expr,
    depth: usize,
}

impl ParsedExpr {
    fn new(kind: ExprKind, span: Span, child_depth: usize) -> Result<Self, Diag> {
        check_depth(child_depth + 1, &span)?;
        Ok(Self {
            expr: Expr { kind, span },
            depth: child_depth + 1,
        })
    }
}

fn check_depth(depth: usize, span: &Span) -> Result<(), Diag> {
    if depth > MAX_DEPTH {
        return Err(Diag::new(
            LIMIT,
            span.clone(),
            "syntax is nested too deeply",
        ));
    }
    Ok(())
}

impl Parser {
    fn current(&self) -> &Token {
        &self.tokens[self.pos]
    }

    fn at(&self, kind: &Kind) -> bool {
        self.current().kind == *kind
    }

    fn bump(&mut self) -> Span {
        let span = self.current().span.clone();
        self.pos += 1;
        span
    }

    fn eat(&mut self, kind: &Kind) -> Option<Span> {
        self.at(kind).then(|| self.bump())
    }

    fn expect(&mut self, kind: &Kind, expected: &str) -> Result<Span, Diag> {
        self.eat(kind).ok_or_else(|| self.expected(expected))
    }

    fn expected(&self, expected: &str) -> Diag {
        if let Kind::Unsupported(keyword) = &self.current().kind {
            return Diag::new(
                SYNTAX,
                self.current().span.clone(),
                format!("'{keyword}' syntax is not supported in Tick yet"),
            );
        }
        Diag::new(
            SYNTAX,
            self.current().span.clone(),
            format!("expected {expected}"),
        )
    }

    fn newlines(&mut self) {
        while self.eat(&Kind::Newline).is_some() {}
    }

    fn eat_else(&mut self) -> bool {
        let checkpoint = self.pos;
        self.newlines();
        if self.eat(&Kind::Else).is_some() {
            return true;
        }
        self.pos = checkpoint;
        false
    }

    fn at_statement_end(&self) -> bool {
        matches!(
            self.current().kind,
            Kind::Newline | Kind::RightBrace | Kind::Eof
        )
    }

    fn finish_statement(&mut self) -> Result<(), Diag> {
        if !self.at_statement_end() {
            return Err(self.expected("a newline or end of block"));
        }
        self.newlines();
        Ok(())
    }

    fn ident(&mut self) -> Result<(String, Span), Diag> {
        let Kind::Ident(name) = &self.current().kind else {
            return Err(self.expected("an identifier"));
        };
        Ok((name.clone(), self.bump()))
    }

    fn program(&mut self) -> Result<Program, Diag> {
        let mut program = Program {
            imports: Vec::new(),
            records: Vec::new(),
            functions: Vec::new(),
            body: Vec::new(),
            heap_text: self
                .tokens
                .iter()
                .any(|token| matches!(&token.kind, Kind::Ident(name) if matches!(name.as_str(), "text_from_utf8" | "arg_at"))),
            process_args: self.tokens.iter().any(|token| {
                matches!(&token.kind, Kind::Ident(name) if matches!(name.as_str(), "arg_count" | "arg_at"))
            }),
        };
        self.newlines();
        while !self.at(&Kind::Eof) {
            if self.at(&Kind::Use)
                || self.at(&Kind::Pub) && matches!(self.tokens[self.pos + 1].kind, Kind::Use)
            {
                program.imports.push(self.module_import()?);
            } else if self.at_record() {
                program.records.push(self.record()?);
            } else if matches!(self.current().kind, Kind::Fn | Kind::Pub) {
                program.functions.push(self.function()?);
            } else {
                program.body.push(self.statement(0)?);
            }
            self.finish_statement()?;
        }
        Ok(program)
    }

    fn at_record(&self) -> bool {
        let pos = self.pos + usize::from(self.at(&Kind::Pub));
        matches!(self.tokens.get(pos).map(|token| &token.kind), Some(Kind::Ident(s)) if s == "struct")
            && matches!(
                self.tokens.get(pos + 1).map(|token| &token.kind),
                Some(Kind::Ident(_))
            )
    }

    fn record(&mut self) -> Result<Record, Diag> {
        let start = self.current().span.start;
        let public = self.eat(&Kind::Pub).is_some();
        self.bump(); // contextual `struct`
        let (name, _) = self.ident()?;
        self.expect(&Kind::LeftBrace, "'{' after structure name")?;
        self.newlines();
        let mut fields = Vec::new();
        while !self.at(&Kind::RightBrace) {
            let (field, span) = self.ident()?;
            self.expect(&Kind::Colon, "':' after field name")?;
            let ty = self.type_ast(false)?;
            let span = span.start..ty.span.end;
            fields.push((field, ty, span));
            self.finish_statement()?;
        }
        let end = self.bump().end;
        Ok(Record {
            name,
            public,
            fields,
            span: start..end,
        })
    }

    fn module_import(&mut self) -> Result<Import, Diag> {
        let start = self.current().span.start;
        let public = self.eat(&Kind::Pub).is_some();
        self.expect(&Kind::Use, "'use'")?;
        let sdk = if self.eat(&Kind::Module).is_some() {
            self.expect(&Kind::LeftParen, "'(' after 'module'")?;
            false
        } else {
            let (kind, span) = self.ident()?;
            if kind != "lib" {
                return Err(Diag::new(
                    SYNTAX,
                    span,
                    "expected 'module' or 'lib' after 'use'",
                ));
            }
            self.expect(&Kind::LeftParen, "'(' after 'lib'")?;
            let (name, span) = self.ident()?;
            if name != "std" {
                return Err(Diag::new(
                    SYNTAX,
                    span,
                    "the Rust bootstrap requires a source module",
                ));
            }
            self.expect(&Kind::LeftParen, "'(' after 'std'")?;
            true
        };
        let (name, _) = self.ident()?;
        let mut end = self.expect(&Kind::RightParen, "')' after module name")?.end;
        if sdk {
            end = self.expect(&Kind::RightParen, "')' after SDK import")?.end;
        }
        let qualifier = if matches!(&self.current().kind, Kind::Ident(word) if word == "as") {
            self.bump();
            let (alias, span) = self.ident()?;
            end = span.end;
            alias
        } else {
            name.clone()
        };
        Ok(Import {
            name,
            qualifier,
            public,
            sdk,
            span: start..end,
        })
    }

    fn function(&mut self) -> Result<Function, Diag> {
        let start = self.current().span.start;
        let public = self.eat(&Kind::Pub).is_some();
        self.expect(&Kind::Fn, "'fn'")?;
        let (name, _) = self.ident()?;
        self.expect(&Kind::LeftParen, "'('")?;
        self.newlines();
        let mut params = Vec::new();
        while !self.at(&Kind::RightParen) {
            let mutable = self.eat(&Kind::Mut).is_some();
            let (name, span) = self.ident()?;
            self.newlines();
            self.expect(&Kind::Colon, "':' after parameter name")?;
            self.newlines();
            let mut ty = self.type_ast(true)?;
            if let Some((_, writable)) = &mut ty.buffer {
                *writable |= mutable;
            } else if mutable {
                return Err(Diag::new(
                    SYNTAX,
                    span.start..ty.span.end,
                    "`mut` is only supported on byte-buffer parameters",
                ));
            }
            let span = span.start..ty.span.end;
            params.push((name, ty, span));
            self.newlines();
            if self.eat(&Kind::Comma).is_none() {
                break;
            }
            self.newlines();
        }
        self.expect(&Kind::RightParen, "')'")?;
        self.newlines();
        let ret = if self.eat(&Kind::Colon).is_some() {
            self.newlines();
            Some(self.type_ast(false)?)
        } else {
            None
        };
        self.newlines();
        let (body, end) = if self.at(&Kind::Assign(None)) {
            if ret.is_none() {
                return Err(self.expected("a return type before an expression body"));
            }
            self.bump();
            self.newlines();
            let value = self.expression(0, 1, false)?.expr;
            let span = value.span.clone();
            let end = span.end;
            let stmt = Stmt {
                kind: StmtKind::Return(Some(value)),
                span,
            };
            (vec![stmt], end)
        } else {
            self.block(0)?
        };
        Ok(Function {
            name,
            public,
            params,
            ret,
            body,
            span: start..end,
        })
    }

    fn type_ast(&mut self, parameter: bool) -> Result<TypeAst, Diag> {
        let mutable = if parameter {
            self.eat(&Kind::Mut)
        } else {
            None
        };
        let (mut name, mut span) = self.ident()?;
        if self.eat(&Kind::PathSeparator).is_some() {
            let (member, member_span) = self.ident()?;
            name.push_str("::");
            name.push_str(&member);
            span.end = member_span.end;
        }
        let mut buffer = None;
        let range = if self.eat(&Kind::LeftBracket).is_some() {
            self.newlines();
            if self.at(&Kind::RightBracket) {
                span.end = self.bump().end;
                buffer = Some((None, mutable.is_some()));
                None
            } else {
                let low = self.range_bound()?;
                self.newlines();
                if self.at(&Kind::RightBracket) {
                    span.end = self.bump().end;
                    buffer = Some((Some(low), mutable.is_some()));
                    None
                } else {
                    self.expect(&Kind::Range, "'..' between range bounds")?;
                    self.newlines();
                    let high = self.range_bound()?;
                    self.newlines();
                    span.end = self.expect(&Kind::RightBracket, "']'")?.end;
                    Some((low, high))
                }
            }
        } else {
            None
        };
        if let Some(mutable) = mutable {
            span.start = mutable.start;
            if buffer.is_none() {
                return Err(Diag::new(SYNTAX, span, "`mut` requires an array parameter"));
            }
        }
        if let Some(question) = self.eat(&Kind::Question) {
            name.push('?');
            span.end = question.end;
        }
        Ok(TypeAst {
            name,
            range,
            buffer,
            span,
        })
    }

    fn range_bound(&mut self) -> Result<String, Diag> {
        let minus = self.eat(&Kind::Bin(Bin::Sub)).is_some();
        let (Kind::Int(text) | Kind::Float(text)) = &self.current().kind else {
            return Err(self.expected("a numeric range bound"));
        };
        let bound = if minus {
            format!("-{text}")
        } else {
            text.clone()
        };
        self.bump();
        Ok(bound)
    }

    fn block(&mut self, depth: usize) -> Result<(Vec<Stmt>, usize), Diag> {
        self.newlines();
        self.expect(&Kind::LeftBrace, "'{'")?;
        self.newlines();
        let mut stmts = Vec::new();
        while !self.at(&Kind::RightBrace) {
            if self.at(&Kind::Eof) {
                return Err(self.expected("'}' to close the block"));
            }
            stmts.push(self.statement(depth + 1)?);
            self.finish_statement()?;
        }
        Ok((stmts, self.bump().end))
    }

    fn statement(&mut self, depth: usize) -> Result<Stmt, Diag> {
        check_depth(depth, &self.current().span)?;
        let start = self.current().span.start;
        let (kind, end) = match self.current().kind {
            Kind::Let | Kind::Const => {
                let constant = self.at(&Kind::Const);
                self.bump();
                let mutable = !constant && self.eat(&Kind::Mut).is_some();
                let (name, _) = self.ident()?;
                let ty = if self.eat(&Kind::Colon).is_some() {
                    Some(self.type_ast(false)?)
                } else {
                    None
                };
                self.expect(&Kind::Assign(None), "'=' in binding")?;
                self.newlines();
                let value = self.expression(0, depth + 1, false)?.expr;
                if constant && !is_const_literal(&value) {
                    return Err(Diag::new(
                        SYNTAX,
                        value.span,
                        "a const initializer must be a literal",
                    ));
                }
                if !constant && self.eat_else() {
                    let (otherwise, end) = self.block(depth)?;
                    (
                        StmtKind::Unwrap {
                            name,
                            mutable,
                            ty,
                            value,
                            otherwise,
                        },
                        end,
                    )
                } else {
                    let end = value.span.end;
                    (
                        StmtKind::Let {
                            name,
                            mutable,
                            ty,
                            value,
                        },
                        end,
                    )
                }
            }
            Kind::Return => {
                let end = self.bump().end;
                if self.at_statement_end() {
                    (StmtKind::Return(None), end)
                } else {
                    let value = self.expression(0, depth + 1, false)?.expr;
                    let end = value.span.end;
                    (StmtKind::Return(Some(value)), end)
                }
            }
            Kind::If => return self.if_statement(depth),
            Kind::While => {
                self.bump();
                self.newlines();
                let cond = self.expression(0, depth + 1, false)?.expr;
                let (body, end) = self.block(depth)?;
                (StmtKind::While { cond, body }, end)
            }
            Kind::For => {
                self.bump();
                let (name, _) = self.ident()?;
                self.expect(&Kind::In, "'in' after the loop variable")?;
                self.newlines();
                let start = self.expression(0, depth + 1, false)?.expr;
                let inclusive = match self.current().kind {
                    Kind::Range => false,
                    Kind::RangeInclusive => true,
                    _ => return Err(self.expected("'..' or '..=' in an integer range loop")),
                };
                self.bump();
                self.newlines();
                let end = self.expression(0, depth + 1, false)?.expr;
                let (body, block_end) = self.block(depth)?;
                (
                    StmtKind::For {
                        name,
                        start,
                        end,
                        inclusive,
                        body,
                    },
                    block_end,
                )
            }
            Kind::Loop => {
                self.bump();
                let (body, end) = self.block(depth)?;
                (StmtKind::Loop(body), end)
            }
            Kind::Break => (StmtKind::Break, self.bump().end),
            Kind::Continue => (StmtKind::Continue, self.bump().end),
            Kind::Ident(_) if matches!(self.tokens[self.pos + 1].kind, Kind::Assign(_)) => {
                let (name, _) = self.ident()?;
                let Kind::Assign(op) = self.current().kind else {
                    return Err(self.expected("an assignment operator"));
                };
                self.bump();
                self.newlines();
                let value = self.expression(0, depth + 1, false)?.expr;
                let end = value.span.end;
                (StmtKind::Assign { name, op, value }, end)
            }
            _ => {
                let expr = self.expression(0, depth + 1, false)?.expr;
                let end = expr.span.end;
                (StmtKind::Expr(expr), end)
            }
        };
        Ok(Stmt {
            kind,
            span: start..end,
        })
    }

    fn if_statement(&mut self, depth: usize) -> Result<Stmt, Diag> {
        check_depth(depth, &self.current().span)?;
        let start = self.expect(&Kind::If, "'if'")?.start;
        self.newlines();
        let cond = self.expression(0, depth + 1, false)?.expr;
        let (yes, mut end) = self.block(depth)?;
        let mut no = Vec::new();
        if self.eat_else() {
            self.newlines();
            if self.at(&Kind::If) {
                let nested = self.if_statement(depth + 1)?;
                end = nested.span.end;
                no.push(nested);
            } else {
                (no, end) = self.block(depth)?;
            }
        }
        Ok(Stmt {
            kind: StmtKind::If { cond, yes, no },
            span: start..end,
        })
    }

    fn expression(
        &mut self,
        min_bp: u8,
        depth: usize,
        soft_newlines: bool,
    ) -> Result<ParsedExpr, Diag> {
        check_depth(depth, &self.current().span)?;
        let mut left = self.prefix(depth, soft_newlines)?;
        loop {
            if soft_newlines {
                self.newlines();
            }
            if self.eat(&Kind::Dot).is_some() {
                self.newlines();
                let (field, span) = self.ident()?;
                let start = left.expr.span.start;
                left = ParsedExpr::new(
                    ExprKind::Field(Box::new(left.expr), field),
                    start..span.end,
                    left.depth,
                )?;
                continue;
            }
            if self.at(&Kind::Question) {
                return Err(Diag::new(
                    SYNTAX,
                    self.current().span.clone(),
                    "'?' expression propagation is not supported",
                ));
            }
            let Kind::Bin(op) = self.current().kind else {
                break;
            };
            let (lbp, rbp) = binding_power(op);
            if lbp < min_bp {
                break;
            }
            self.bump();
            self.newlines();
            let right = self.expression(rbp, depth + 1, soft_newlines)?;
            let span = left.expr.span.start..right.expr.span.end;
            left = ParsedExpr::new(
                ExprKind::Binary(op, Box::new(left.expr), Box::new(right.expr)),
                span,
                left.depth.max(right.depth),
            )?;
        }
        Ok(left)
    }

    fn prefix(&mut self, depth: usize, soft_newlines: bool) -> Result<ParsedExpr, Diag> {
        let span = self.current().span.clone();
        let kind = match &self.current().kind {
            Kind::Int(value) => ExprKind::Int(value.clone()),
            Kind::Float(value) => ExprKind::Float(value.clone()),
            Kind::Text(value) => ExprKind::Text(value.clone()),
            Kind::True => ExprKind::Bool(true),
            Kind::False => ExprKind::Bool(false),
            Kind::None => ExprKind::None,
            Kind::Ident(value) => {
                let name = value.clone();
                self.bump();
                if soft_newlines {
                    self.newlines();
                }
                if self.eat(&Kind::PathSeparator).is_some() {
                    if soft_newlines {
                        self.newlines();
                    }
                    let (function, _) = self.ident()?;
                    if soft_newlines {
                        self.newlines();
                    }
                    self.expect(&Kind::LeftParen, "'(' for a direct qualified call")?;
                    return self.call(format!("{name}::{function}"), span.start, depth);
                }
                if self.eat(&Kind::LeftParen).is_some() {
                    return self.call(name, span.start, depth);
                }
                if self.at(&Kind::Dot) {
                    let checkpoint = self.pos;
                    let mut path = name.clone();
                    let mut segments = 0;
                    while self.eat(&Kind::Dot).is_some() {
                        self.newlines();
                        let (member, _) = self.ident()?;
                        segments += 1;
                        check_depth(depth + segments, &self.current().span)?;
                        path.push('.');
                        path.push_str(&member);
                        if soft_newlines {
                            self.newlines();
                        }
                    }
                    if self.eat(&Kind::LeftParen).is_some() {
                        return self.call(path, span.start, depth);
                    }
                    self.pos = checkpoint;
                }
                return ParsedExpr::new(ExprKind::Name(name), span, 0);
            }
            Kind::LeftParen => {
                self.bump();
                self.newlines();
                let mut inner = self.expression(0, depth + 1, true)?;
                inner.expr.span = span.start..self.expect(&Kind::RightParen, "')'")?.end;
                return Ok(inner);
            }
            Kind::Bin(Bin::Sub) | Kind::Not | Kind::BitNot => {
                let op = match self.current().kind {
                    Kind::Not => Un::Not,
                    Kind::BitNot => Un::BitNot,
                    _ => Un::Neg,
                };
                self.bump();
                self.newlines();
                let operand = self.expression(21, depth + 1, soft_newlines)?;
                let span = span.start..operand.expr.span.end;
                return ParsedExpr::new(
                    ExprKind::Unary(op, Box::new(operand.expr)),
                    span,
                    operand.depth,
                );
            }
            Kind::If => return self.if_expression(depth),
            _ => return Err(self.expected("an expression")),
        };
        self.bump();
        ParsedExpr::new(kind, span, 0)
    }

    fn call(&mut self, name: String, start: usize, depth: usize) -> Result<ParsedExpr, Diag> {
        let mut args = Vec::new();
        let mut child_depth = 0;
        self.newlines();
        while !self.at(&Kind::RightParen) {
            let arg = self.expression(0, depth + 1, true)?;
            child_depth = child_depth.max(arg.depth);
            args.push(arg.expr);
            if self.eat(&Kind::Comma).is_none() {
                break;
            }
            self.newlines();
        }
        let end = self.expect(&Kind::RightParen, "')'")?.end;
        ParsedExpr::new(ExprKind::Call(name, args), start..end, child_depth)
    }

    fn if_expression(&mut self, depth: usize) -> Result<ParsedExpr, Diag> {
        check_depth(depth, &self.current().span)?;
        let start = self.bump().start;
        self.newlines();
        let cond = self.expression(0, depth + 1, false)?;
        let (yes, _) = self.expression_block(depth)?;
        self.newlines();
        self.expect(&Kind::Else, "'else' in conditional expression")?;
        self.newlines();
        let (no, end) = if self.at(&Kind::If) {
            let nested = self.if_expression(depth + 1)?;
            let end = nested.expr.span.end;
            (nested, end)
        } else {
            self.expression_block(depth)?
        };
        let child_depth = cond.depth.max(yes.depth).max(no.depth);
        ParsedExpr::new(
            ExprKind::If(Box::new(cond.expr), Box::new(yes.expr), Box::new(no.expr)),
            start..end,
            child_depth,
        )
    }

    fn expression_block(&mut self, depth: usize) -> Result<(ParsedExpr, usize), Diag> {
        self.newlines();
        self.expect(&Kind::LeftBrace, "'{'")?;
        self.newlines();
        let expr = self.expression(0, depth + 1, true)?;
        let end = self
            .expect(&Kind::RightBrace, "'}' after branch expression")?
            .end;
        Ok((expr, end))
    }
}

fn is_const_literal(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Int(_)
        | ExprKind::Float(_)
        | ExprKind::Bool(_)
        | ExprKind::Text(_)
        | ExprKind::None => true,
        ExprKind::Unary(Un::Neg, inner) => {
            matches!(inner.kind, ExprKind::Int(_) | ExprKind::Float(_))
        }
        _ => false,
    }
}

fn binding_power(op: Bin) -> (u8, u8) {
    let left = match op {
        Bin::Or => 1,
        Bin::And => 3,
        Bin::BitOr => 5,
        Bin::BitXor => 7,
        Bin::BitAnd => 9,
        Bin::Eq | Bin::Ne => 11,
        Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge => 13,
        Bin::Shl | Bin::Shr => 15,
        Bin::Add | Bin::Sub => 17,
        Bin::Mul | Bin::Div | Bin::Rem => 19,
        Bin::Pow => return (23, 23),
    };
    (left, left + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_top_level_local_imports_and_direct_qualified_calls() {
        let source = "use module(player)\npub fn run(): i32 = player::score(7)\nfn private() {}\n";
        let program = parse(source).unwrap();
        let import = &program.imports[0];
        assert_eq!(import.name, "player");
        assert_eq!(import.qualifier, "player");
        assert_eq!(&source[import.span.clone()], "use module(player)");
        assert!(program.functions[0].public);
        assert!(!program.functions[1].public);
        let StmtKind::Return(Some(call)) = &program.functions[0].body[0].kind else {
            panic!("expected an expression body");
        };
        assert!(
            matches!(&call.kind, ExprKind::Call(name, args) if name == "player::score" && args.len() == 1)
        );
        assert_eq!(&source[call.span.clone()], "player::score(7)");
    }

    #[test]
    fn rejects_import_paths_and_qualified_values() {
        for source in [
            "use module(\"../player\")\n",
            "use module(player::child)\n",
            "fn f() { use module(player) }\n",
            "fn f(): i32 = player::score\n",
            "fn f(): i32 = player::child::score()\n",
        ] {
            assert!(parse(source).is_err(), "{source}");
        }
    }

    #[test]
    fn bounds_in_memory_source_before_lexing() {
        let mut source = " ".repeat(MAX_SOURCE_BYTES);
        assert!(parse(&source).is_ok());
        source.push(' ');
        let error = parse(&source).unwrap_err();
        assert_eq!(error.code, LIMIT);
        assert_eq!(error.span, 0..0);
    }

    #[test]
    fn parses_functions_and_top_level_statements() {
        let source = "\
pub fn bump(
    n: i32[-10..10],
): i32 {
    return n + 1
}
let mut n: i32 = 0
while n < 4 {
    n += bump(n)
    if n == 3 { continue }
    else if n > 3 { break }
}
fn main() {}
";
        let program = parse(source).unwrap();
        assert_eq!(program.functions.len(), 2);
        let bump = &program.functions[0];
        assert_eq!(bump.name, "bump");
        assert_eq!(bump.ret.as_ref().unwrap().name, "i32");
        let (name, ty, span) = &bump.params[0];
        assert_eq!(name, "n");
        assert_eq!(ty.range, Some(("-10".into(), "10".into())));
        assert_eq!(&source[span.clone()], "n: i32[-10..10]");
        assert_eq!(&source[bump.span.clone()][..6], "pub fn");
        assert_eq!(program.functions[1].name, "main");
        assert!(matches!(
            program.body[0].kind,
            StmtKind::Let { mutable: true, .. }
        ));
        let StmtKind::While { body, .. } = &program.body[1].kind else {
            panic!("expected a while statement");
        };
        assert!(matches!(
            body[0].kind,
            StmtKind::Assign {
                op: Some(Bin::Add),
                ..
            }
        ));
        let StmtKind::If { no, .. } = &body[1].kind else {
            panic!("expected an if statement");
        };
        assert!(matches!(no[0].kind, StmtKind::If { .. }));
    }

    #[test]
    fn keeps_newlines_at_statement_boundaries() {
        let source = "// first\r\nlet greeting = /* nested /* test */ */ \"hé\\n\\\"!\"\r\nreturn // done\r\n\
             f(\r\n  0xA_B,\r\n  1.5e-2,\r\n)\r\n";
        let program = parse(source).unwrap();
        assert_eq!(program.body.len(), 3);
        let StmtKind::Let { value, .. } = &program.body[0].kind else {
            panic!("expected a binding");
        };
        assert!(matches!(&value.kind, ExprKind::Text(value) if value == "hé\n\"!"));
        assert_eq!(&source[value.span.clone()], "\"hé\\n\\\"!\"");
        assert!(matches!(program.body[1].kind, StmtKind::Return(None)));
        let StmtKind::Expr(Expr {
            kind: ExprKind::Call(_, args),
            ..
        }) = &program.body[2].kind
        else {
            panic!("expected a call");
        };
        assert!(matches!(&args[0].kind, ExprKind::Int(value) if value == "0xA_B"));
        assert!(matches!(&args[1].kind, ExprKind::Float(value) if value == "1.5e-2"));
        for source in ["let x = 1 let y = 2", "let x = 1; let y = 2", "# comment"] {
            assert!(parse(source).is_err());
        }
    }

    #[test]
    fn parses_colon_return_types_and_expression_bodies() {
        let program =
            parse("fn f(x: i32[0..1]): i32 = x + 1\nfn main(): i32 { return f(0) }").unwrap();
        assert_eq!(program.functions[0].ret.as_ref().unwrap().name, "i32");
        assert!(matches!(
            program.functions[0].body[0].kind,
            StmtKind::Return(Some(_))
        ));
        crate::range::verify(&crate::semantic::lower(program, 64).unwrap()).unwrap();
        assert!(parse("fn f() -> i32 { return 1 }").is_err());
    }

    #[test]
    fn parses_conditional_expressions_and_operator_precedence() {
        let program = parse("return if true { -2 ** 3 ** 4 } else { 1 + 2 * 3 }").unwrap();
        let StmtKind::Return(Some(Expr {
            kind: ExprKind::If(_, yes, no),
            ..
        })) = &program.body[0].kind
        else {
            panic!("expected a conditional expression");
        };
        let ExprKind::Unary(Un::Neg, operand) = &yes.kind else {
            panic!("expected exponentiation beneath negation");
        };
        let ExprKind::Binary(Bin::Pow, _, exponent) = &operand.kind else {
            panic!("expected exponentiation");
        };
        assert!(matches!(exponent.kind, ExprKind::Binary(Bin::Pow, _, _)));
        let ExprKind::Binary(Bin::Add, _, right) = &no.kind else {
            panic!("expected addition");
        };
        assert!(matches!(right.kind, ExprKind::Binary(Bin::Mul, _, _)));
    }

    #[test]
    fn reports_invalid_and_unsupported_syntax_with_byte_spans() {
        for (source, invalid) in [
            ("let é = 0b102", "0b102"),
            ("é\nmatch n {}", "match"),
            ("let x = \"\\q\"", "\\q"),
            ("while true { /* open", "/* open"),
            ("a @ b", "@"),
        ] {
            let error = parse(source).unwrap_err();
            assert_eq!(error.code, SYNTAX);
            assert_eq!(&source[error.span], invalid);
        }
    }

    #[test]
    fn parses_range_loops_and_rejects_iterator_syntax() {
        let program = parse("for i in -2..3 {\ncontinue\n}\nfor j in 3..=\n4 { break }").unwrap();
        assert!(matches!(
            &program.body[0].kind,
            StmtKind::For { name, inclusive: false, start, body, .. }
                if name == "i" && matches!(start.kind, ExprKind::Unary(Un::Neg, _))
                    && matches!(body[0].kind, StmtKind::Continue)
        ));
        assert!(matches!(
            &program.body[1].kind,
            StmtKind::For { name, inclusive: true, body, .. }
                if name == "j" && matches!(body[0].kind, StmtKind::Break)
        ));
        let error = parse("for element in collection {}").unwrap_err();
        assert!(error.message.contains("integer range loop"));
    }

    #[test]
    fn const_bindings_require_literals_and_are_immutable() {
        let program =
            parse("const n: i8 = -128\nconst x = -1.25\nconst t = true\nconst s = \"ok\"").unwrap();
        assert!(
            program
                .body
                .iter()
                .all(|stmt| matches!(stmt.kind, StmtKind::Let { mutable: false, .. }))
        );
        crate::range::verify(&crate::semantic::lower(program, 64).unwrap()).unwrap();
        for initializer in [
            "n",
            "1 + 2",
            "f()",
            "!true",
            "--1",
            "if true { 1 } else { 0 }",
        ] {
            let source = format!("const n = {initializer}");
            let error = parse(&source).unwrap_err();
            assert_eq!(&source[error.span], initializer);
            assert!(error.message.contains("must be a literal"));
        }
        assert!(parse("const mut n = 1").is_err());
        assert_eq!(
            crate::semantic::lower(parse("const n = 1\nn = 2").unwrap(), 64)
                .err()
                .unwrap()
                .code,
            "E210"
        );
    }

    #[test]
    fn parses_options_and_let_else_without_eating_statement_newlines() {
        let source = "\
fn unwrap(o: u8?): text? {
    let mut x: u8 = o
    else { return none }
    let y = checked_div(x, 2)
    let z = checked_rem(x, 2)
    return some(\"yes\")
}";
        let program = parse(source).unwrap();
        let f = &program.functions[0];
        assert_eq!(f.params[0].1.name, "u8?");
        assert_eq!(f.ret.as_ref().unwrap().name, "text?");
        assert_eq!(f.body.len(), 4);
        let StmtKind::Unwrap {
            name,
            mutable,
            ty,
            otherwise,
            ..
        } = &f.body[0].kind
        else {
            panic!("expected a let-else binding");
        };
        assert_eq!(name, "x");
        assert!(mutable);
        assert_eq!(ty.as_ref().unwrap().name, "u8");
        assert!(matches!(
            otherwise[0].kind,
            StmtKind::Return(Some(Expr {
                kind: ExprKind::None,
                ..
            }))
        ));
        for (stmt, callee) in f.body[1..3].iter().zip(["checked_div", "checked_rem"]) {
            assert!(matches!(
                &stmt.kind,
                StmtKind::Let { value: Expr { kind: ExprKind::Call(name, _), .. }, .. }
                    if name == callee
            ));
        }
        assert!(matches!(
            &f.body[3].kind,
            StmtKind::Return(Some(Expr { kind: ExprKind::Call(name, _), .. })) if name == "some"
        ));
        for source in [
            "let x = o?",
            "let x = o else err { return }",
            "let none = 1",
        ] {
            assert!(parse(source).is_err());
        }
    }

    #[test]
    fn range_bounds_use_one_type_and_are_captured_in_order() {
        use crate::ir::{Kind, Op, Ty};

        let source = "\
fn first(): u8 { return 0 }
fn last(): u8 { return 255 }
for i in first()..=last() { continue }
for i in 0..last() { print(i) }";
        let ir = crate::semantic::lower(parse(source).unwrap(), 64).unwrap();
        crate::range::verify(&ir).unwrap();
        let function = &ir.functions[ir.entry];
        let [Op::Set(_, start), Op::Set(_, end)] = &function.blocks[0].ops[..] else {
            panic!("expected bounds captured in the preheader");
        };
        assert!(matches!(start.kind, Kind::Call(0, _)));
        assert!(matches!(end.kind, Kind::Call(1, _)));
        assert!(function.locals.iter().all(|&ty| ty
            == Ty::Int {
                signed: false,
                bits: 8
            }));

        for (source, code) in [
            ("for i in 0..1 { i = 3 }", "E210"),
            ("for i in 0..1 {}\nprint(i)", "E218"),
            ("let a: i8 = 0\nlet b: u8 = 1\nfor i in a..b {}", "E215"),
            ("for i in 0.0..1.0 {}", "E219"),
            ("for i in 0..1 { continue\nprint(i) }", "E208"),
        ] {
            assert_eq!(
                crate::semantic::lower(parse(source).unwrap(), 64)
                    .err()
                    .unwrap()
                    .code,
                code
            );
        }
    }

    #[test]
    fn range_loops_verify_at_integer_maximum_and_check_reachable_body() {
        for source in [
            "let a: i8 = 0\nfor i in a..=127 { continue }",
            "let a: u64 = 0\nfor i in a..=18446744073709551615 { if i == 0 { continue } }",
            "let a: i64 = 9223372036854775807\nfor i in a..=a { print(i) }",
            "for i in 3..1 { print(1 / 0) }",
        ] {
            let ir = crate::semantic::lower(parse(source).unwrap(), 64).unwrap();
            crate::range::verify(&ir).unwrap_or_else(|error| panic!("{source}: {error:?}"));
        }
        let ir =
            crate::semantic::lower(parse("for i in 3..=3 { print(1 / 0) }").unwrap(), 64).unwrap();
        assert_eq!(crate::range::verify(&ir).unwrap_err().code, "E303");
    }

    #[test]
    fn bounds_recursion_and_ast_depth() {
        let parens = format!("{}1{}", "(".repeat(512), ")".repeat(512));
        let blocks = format!("{}{}", "loop {".repeat(512), "}".repeat(512));
        let chain = format!("{}1", "1 + ".repeat(512));
        let powers = format!("{}1", "1 ** ".repeat(512));
        let tokens = "\n".repeat(MAX_TOKENS + 1);
        for source in [parens, blocks, chain, powers, tokens] {
            assert_eq!(parse(&source).unwrap_err().code, LIMIT);
        }
    }
}
