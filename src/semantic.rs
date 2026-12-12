use crate::diagnostic::{Diag, Span};
use crate::ir::{self, ArrayAccess, Block, Contract, Interval, Kind, Op, Term, Ty};
use crate::syntax::{self, Bin, ExprKind, StmtKind, Un};
use std::collections::HashMap;

struct Signature {
    params: Vec<Contract>,
    ret: Contract,
}

#[derive(Clone, Copy)]
struct RuntimeNeeds {
    heap_text: bool,
    process_args: bool,
}

struct RecordLayout<'a> {
    ty: Ty,
    fields: Vec<(&'a str, Ty, u16)>,
    text: Vec<u16>,
}

struct Records<'a> {
    names: HashMap<&'a str, usize>,
    layouts: Vec<RecordLayout<'a>>,
}

fn record_layout<'a>(
    id: usize,
    declarations: &'a [syntax::Record],
    names: &HashMap<&str, usize>,
    layouts: &mut [Option<RecordLayout<'a>>],
    active: &mut Vec<usize>,
    pointer_bits: u8,
) -> Result<Ty, Diag> {
    if let Some(layout) = &layouts[id] {
        return Ok(layout.ty);
    }
    let declaration = &declarations[id];
    let invalid = |message| Diag::new("E225", declaration.span.clone(), message);
    if active.contains(&id) {
        return Err(invalid("structure contains itself by value"));
    }
    if active.len() == 64 || declaration.fields.len() > usize::from(ir::MAX_RECORD_WORDS) {
        return Err(invalid("structure layout exceeds the bootstrap size limit"));
    }
    active.push(id);
    let mut fields: Vec<(&str, Ty, u16)> = Vec::new();
    let mut words = 0;
    let mut text = Vec::new();
    for (name, field, span) in &declaration.fields {
        if fields
            .iter()
            .any(|(previous, ..)| *previous == name.as_str())
        {
            return Err(Diag::new(
                "E225",
                span.clone(),
                format!("duplicate structure field `{name}`"),
            ));
        }
        if field.range.is_some() {
            return Err(Diag::new(
                "E225",
                field.span.clone(),
                "structure fields do not support range contracts yet",
            ));
        }
        let ty = if let Some(&other) = names.get(field.name.trim_end_matches('?')) {
            let ty = record_layout(other, declarations, names, layouts, active, pointer_bits)?;
            if field.name.ends_with('?') {
                ty.optional().unwrap()
            } else {
                ty
            }
        } else {
            contract(field, false, pointer_bits)?.ty
        };
        if pointer_bits == 32
            && matches!(
                ty,
                Ty::F64
                    | Ty::Int { bits: 64, .. }
                    | Ty::Optional(ir::OptionalTy::Int { bits: 64, .. } | ir::OptionalTy::F64)
            )
        {
            return Err(Diag::new(
                "E_TARGET_TYPE",
                field.span.clone(),
                format!("structure field type {ty} is not implemented on i686"),
            ));
        }
        fields.push((name.as_str(), ty, words));
        let inner = ty.inner().unwrap_or(ty);
        let offset = words + u16::from(inner != ty);
        match inner {
            Ty::Text => text.push(offset),
            Ty::Record { id, .. } => text.extend(
                layouts[id]
                    .as_ref()
                    .expect("resolved structure")
                    .text
                    .iter()
                    .map(|slot| offset + slot),
            ),
            _ => {}
        }
        words += ty.words();
        if words > ir::MAX_RECORD_WORDS {
            return Err(invalid("structure layout exceeds the bootstrap size limit"));
        }
    }
    if words == 0 {
        return Err(invalid("structure must have at least one field"));
    }
    active.pop();
    let ty = Ty::Record { id, words };
    layouts[id] = Some(RecordLayout { ty, fields, text });
    Ok(ty)
}

impl<'a> Records<'a> {
    fn new(declarations: &'a [syntax::Record], pointer_bits: u8) -> Result<Self, Diag> {
        let mut names = HashMap::new();
        for (id, record) in declarations.iter().enumerate() {
            if reserved_record_name(&record.name)
                || names.insert(record.name.as_str(), id).is_some()
            {
                return Err(Diag::new(
                    "E225",
                    record.span.clone(),
                    format!("duplicate or reserved structure `{}`", record.name),
                ));
            }
        }
        let mut layouts: Vec<_> = (0..declarations.len()).map(|_| None).collect();
        let mut active = Vec::new();
        for id in 0..declarations.len() {
            record_layout(
                id,
                declarations,
                &names,
                &mut layouts,
                &mut active,
                pointer_bits,
            )?;
        }
        Ok(Self {
            names,
            layouts: layouts.into_iter().map(Option::unwrap).collect(),
        })
    }

    fn contract(
        &self,
        ast: &syntax::TypeAst,
        void: bool,
        pointer_bits: u8,
    ) -> Result<Contract, Diag> {
        if ast.buffer.is_some() && !void {
            return self.array_contract(ast, None, pointer_bits);
        }
        if ast.range.is_none()
            && ast.buffer.is_none()
            && let Some(&id) = self.names.get(ast.name.trim_end_matches('?'))
        {
            let ty = self.layouts[id].ty;
            return Ok(if ast.name.ends_with('?') {
                ty.optional().unwrap()
            } else {
                ty
            }
            .into());
        }
        contract(ast, void, pointer_bits)
    }

    fn array_contract(
        &self,
        ast: &syntax::TypeAst,
        parameter: Option<bool>,
        pointer_bits: u8,
    ) -> Result<Contract, Diag> {
        let (len, _) = ast.buffer.as_ref().expect("array type");
        let mut element = ast.clone();
        element.buffer = None;
        let element = self.contract(&element, false, pointer_bits)?.ty;
        let len = len
            .as_ref()
            .map(|len| integer(len, &ast.span))
            .transpose()?;
        array_type(element, len, parameter, pointer_bits, &ast.span).map(Contract::from)
    }

    fn field(&self, ty: Ty, name: &str) -> Option<(Ty, u16)> {
        let Ty::Record { id, .. } = ty else {
            return None;
        };
        self.layouts[id]
            .fields
            .iter()
            .find_map(|&(field, ty, offset)| (field == name).then_some((ty, offset)))
    }
}

pub fn lower(mut ast: syntax::Program, pointer_bits: u8) -> Result<ir::Program, Diag> {
    let records = Records::new(&ast.records, pointer_bits)?;
    let entry = if let Some(i) = ast.functions.iter().position(|f| f.name == "main") {
        if let Some(stmt) = ast.body.first() {
            return Err(Diag::new(
                "E201",
                stmt.span.clone(),
                "top-level code cannot coexist with explicit main",
            ));
        }
        i
    } else {
        let i = ast.functions.len();
        let span = ast.body.first().map_or(0..0, |s| s.span.clone());
        ast.functions.push(syntax::Function {
            name: "$entry".into(),
            public: false,
            params: vec![],
            ret: None,
            body: ast.body,
            span,
        });
        i
    };
    let mut names = HashMap::new();
    if ast.heap_text {
        let mut runtime = syntax::parse(include_str!("../bootstrap/source_utf8.tk"))?;
        runtime.functions[0].name = "$valid_utf8".into();
        ast.functions.append(&mut runtime.functions);
    }
    let mut signatures = Vec::new();
    for (i, f) in ast.functions.iter().enumerate() {
        if builtin(&f.name)
            || records.names.contains_key(f.name.as_str())
            || names.insert(f.name.as_str(), i).is_some()
        {
            return Err(Diag::new(
                "E202",
                f.span.clone(),
                format!("duplicate or reserved function `{}`", f.name),
            ));
        }
        let params = f
            .params
            .iter()
            .map(|(_, t, _)| {
                if let Some((_, writable)) = &t.buffer {
                    return records.array_contract(t, Some(*writable), pointer_bits);
                }
                records.contract(t, false, pointer_bits)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let ret = f.ret.as_ref().map_or(Ok(Ty::Void.into()), |t| {
            records.contract(t, true, pointer_bits)
        })?;
        if i == entry && (!params.is_empty() || !matches!(ret.ty, Ty::Void | ir::I32)) {
            return Err(Diag::new(
                "E203",
                f.span.clone(),
                "main must have no parameters and return void or i32",
            ));
        }
        signatures.push(Signature { params, ret });
    }
    let functions = ast
        .functions
        .iter()
        .zip(&signatures)
        .map(|(f, sig)| {
            Lower::function(
                f,
                sig,
                &names,
                &signatures,
                &records,
                pointer_bits,
                RuntimeNeeds {
                    heap_text: ast.heap_text,
                    process_args: ast.process_args,
                },
            )
        })
        .collect::<Result<_, _>>()?;
    Ok(ir::Program {
        functions,
        entry,
        heap_text: ast.heap_text,
        process_args: ast.process_args,
        record_text: records
            .layouts
            .into_iter()
            .map(|layout| layout.text)
            .collect(),
    })
}

fn contract(t: &syntax::TypeAst, void_allowed: bool, pointer_bits: u8) -> Result<Contract, Diag> {
    if t.buffer.is_some() {
        return Err(Diag::new(
            "E223",
            t.span.clone(),
            "arrays cannot be structure fields or function results",
        ));
    }
    let (name, optional) = t
        .name
        .strip_suffix('?')
        .map_or((t.name.as_str(), false), |name| (name, true));
    let ty = match name {
        "bool" => Ty::Bool,
        "f32" => Ty::F32,
        "f64" => Ty::F64,
        "text" => Ty::Text,
        "void" if void_allowed => Ty::Void,
        n if integer_type(n, pointer_bits).is_some() => {
            integer_type(n, pointer_bits).expect("recognized integer type")
        }
        _ => {
            return Err(Diag::new(
                "E204",
                t.span.clone(),
                format!("type `{}` is not supported here", t.name),
            ));
        }
    };
    if optional {
        return ty
            .optional()
            .filter(|_| t.range.is_none())
            .map(Contract::from)
            .ok_or_else(|| {
                Diag::new(
                    "E204",
                    t.span.clone(),
                    "optional types require an unconstrained value type",
                )
            });
    }
    let mut c = Contract::from(ty);
    if let Some((lo, hi)) = &t.range {
        let range = Interval {
            lo: integer(lo, &t.span)?,
            hi: integer(hi, &t.span)?,
        };
        if range.lo > range.hi || !c.range.is_some_and(|bounds| bounds.covers(range)) {
            return Err(Diag::new(
                "E205",
                t.span.clone(),
                format!("invalid inclusive range {range} for `{ty}`"),
            ));
        }
        c.range = Some(range);
    }
    Ok(c)
}

fn integer_type(name: &str, pointer_bits: u8) -> Option<Ty> {
    let bits = match name {
        "i8" | "u8" => 8,
        "i16" | "u16" => 16,
        "i32" | "u32" => 32,
        "i64" | "u64" => 64,
        "isize" | "usize" => pointer_bits,
        _ => return None,
    };
    Some(Ty::Int {
        signed: name.starts_with('i'),
        bits,
    })
}

pub(crate) fn builtin(name: &str) -> bool {
    integer_type(name, 64).is_some()
        || checked_operator(name).is_some()
        || matches!(name, "print" | "some")
}

pub(crate) fn reserved_record_name(name: &str) -> bool {
    builtin(name)
        || local_intrinsic(name).is_some()
        || matches!(name, "main" | "bool" | "void" | "f32" | "f64" | "text")
}

pub(crate) fn local_intrinsic(name: &str) -> Option<&str> {
    let name = name.strip_prefix('@').unwrap_or(name);
    matches!(
        name,
        "text_len"
            | "text_byte"
            | "text_from_utf8"
            | "arg_count"
            | "arg_at"
            | "zero_bytes"
            | "array_fill"
            | "array_new"
            | "array_len"
            | "array_push"
            | "array_get"
            | "array_set"
            | "buffer_len"
            | "buffer_byte"
            | "buffer_set"
            | "write_bytes"
            | "read_bytes"
            | "file_open"
            | "__tick_open_module"
            | "__tick_host_win64"
            | "__tick_regular_open_supported"
            | "__tick_clock"
            | "__tick_sdk_clock"
            | "__tick_random"
            | "__tick_win_attributes"
            | "__tick_win_mkdir"
            | "__tick_win_rmdir"
            | "__tick_win_unlink"
            | "__tick_win_link"
            | "__tick_win_move"
            | "__tick_win_env"
            | "__tick_win_info"
            | "__tick_win_find_first"
            | "__tick_win_find_next"
            | "__tick_win_find_close"
            | "file_read"
            | "file_write"
            | "file_close"
            | "process_run"
    )
    .then_some(name)
}

const U8: Ty = Ty::Int {
    signed: false,
    bits: 8,
};
const BUFFER_BUDGET: u32 = 4096;

fn array_type(
    element: Ty,
    len: Option<i128>,
    parameter: Option<bool>,
    pointer_bits: u8,
    span: &Span,
) -> Result<Ty, Diag> {
    let invalid = |message| Diag::new("E223", span.clone(), message);
    let element_type = element
        .element()
        .ok_or_else(|| invalid("array needs a scalar or structure element type"))?;
    let stride = if element == U8 {
        1
    } else {
        u32::from(element.words()) * u32::from(pointer_bits / 8)
    };
    let len = if let Some(len) = len {
        if !(1..=i128::from(BUFFER_BUDGET / stride)).contains(&len) {
            return Err(invalid(
                "array length must be positive and fit the 4096-byte storage limit",
            ));
        }
        len as u32
    } else {
        0
    };
    Ok(if element == U8 && len != 0 {
        parameter.map_or(Ty::Bytes(len), |writable| Ty::ByteRef { len, writable })
    } else {
        Ty::Array {
            element: element_type,
            len,
            access: match parameter {
                Some(true) => ArrayAccess::Write,
                Some(false) => ArrayAccess::Read,
                None => ArrayAccess::Local,
            },
        }
    })
}

fn checked_operator(name: &str) -> Option<Bin> {
    Some(match name {
        "checked_add" => Bin::Add,
        "checked_sub" => Bin::Sub,
        "checked_mul" => Bin::Mul,
        "checked_div" => Bin::Div,
        "checked_rem" => Bin::Rem,
        _ => return None,
    })
}

fn integer(s: &str, span: &Span) -> Result<i128, Diag> {
    let s = s.replace('_', "");
    let (negative, body) = s
        .strip_prefix('-')
        .map_or((false, s.as_str()), |b| (true, b));
    let (radix, digits) = if let Some(d) = body.strip_prefix("0x") {
        (16, d)
    } else if let Some(d) = body.strip_prefix("0b") {
        (2, d)
    } else {
        (10, body)
    };
    u128::from_str_radix(digits, radix)
        .ok()
        .and_then(|n| {
            if negative && n == 1 << 127 {
                Some(i128::MIN)
            } else {
                i128::try_from(n)
                    .ok()
                    .map(|n| if negative { -n } else { n })
            }
        })
        .ok_or_else(|| {
            Diag::new(
                "E206",
                span.clone(),
                "invalid integer literal or magnitude exceeds the compiler's supported range",
            )
        })
}

struct Binding {
    local: usize,
    mutable: bool,
}

#[derive(Default)]
struct Scope<'a> {
    bindings: HashMap<&'a str, Binding>,
    owned: Vec<usize>,
}

struct Lower<'a> {
    names: &'a HashMap<&'a str, usize>,
    signatures: &'a [Signature],
    records: &'a Records<'a>,
    heap_text: bool,
    runtime_utf8: bool,
    arguments: Option<(usize, usize)>,
    blocks: Vec<Block>,
    contracts: Vec<Contract>,
    scope: Vec<Scope<'a>>,
    loop_targets: Vec<(usize, usize, usize)>,
    current: Option<usize>,
    ret: Contract,
    pointer_bits: u8,
}

impl<'a> Lower<'a> {
    fn function(
        f: &'a syntax::Function,
        sig: &Signature,
        names: &'a HashMap<&'a str, usize>,
        signatures: &'a [Signature],
        records: &'a Records<'a>,
        pointer_bits: u8,
        runtime: RuntimeNeeds,
    ) -> Result<ir::Function, Diag> {
        let mut this = Self {
            names,
            signatures,
            records,
            heap_text: runtime.heap_text,
            runtime_utf8: f.name == "$valid_utf8",
            arguments: None,
            blocks: Vec::new(),
            contracts: Vec::new(),
            scope: vec![Scope::default()],
            loop_targets: vec![],
            current: Some(0),
            ret: sig.ret,
            pointer_bits,
        };
        this.block();
        for ((name, _, span), &c) in f.params.iter().zip(&sig.params) {
            this.bind(
                name,
                matches!(
                    c.ty,
                    Ty::ByteRef { writable: true, .. }
                        | Ty::Array {
                            access: ArrayAccess::Write,
                            ..
                        }
                ),
                c,
                span,
            )?;
        }
        let mut params: Vec<Ty> = sig.params.iter().map(|c| c.ty).collect();
        // Use the existing private call ABI to thread the entry's immutable
        // argv through user functions. These locals cannot be named in Tick.
        if runtime.process_args && !this.runtime_utf8 {
            let ty = integer_type("usize", pointer_bits).expect("pointer integer");
            let count = this.contracts.len();
            this.contracts.extend([Contract::from(ty); 2]);
            params.extend([ty, ty]);
            this.arguments = Some((count, count + 1));
        }
        this.stmts(&f.body)?;
        let storage: u64 = this
            .contracts
            .iter()
            .filter_map(|c| {
                match c.ty {
                    Ty::Bytes(_) => c.ty.storage_bytes(8),
                    ty => ty.storage_bytes(u32::from(pointer_bits / 8)),
                }
                .map(u64::from)
            })
            .sum();
        if storage > u64::from(BUFFER_BUDGET) {
            return Err(Diag::new(
                "E223",
                f.span.clone(),
                "arrays and byte buffers exceed the 4096-byte per-function storage budget",
            ));
        }
        let missing_return = if sig.ret.ty == Ty::Void {
            if let Some(b) = this.current {
                this.drop_owned_from(0, &f.span);
                this.blocks[b].end = Term::Return(None);
            }
            None
        } else {
            this.current
        };
        Ok(ir::Function {
            name: f.name.clone(),
            params,
            ret: sig.ret.ty,
            locals: this.contracts.iter().map(|c| c.ty).collect(),
            contracts: this.contracts,
            blocks: this.blocks,
            missing_return,
            return_contract: sig.ret,
            span: f.span.clone(),
        })
    }

    fn block(&mut self) -> usize {
        let i = self.blocks.len();
        self.blocks.push(Block {
            ops: Vec::new(),
            end: Term::Unreachable,
            widen: false,
        });
        i
    }

    fn end(&mut self, term: Term) {
        if let Some(b) = self.current.take() {
            self.blocks[b].end = term;
        }
    }

    fn bind(
        &mut self,
        name: &'a str,
        mutable: bool,
        c: Contract,
        span: &Span,
    ) -> Result<usize, Diag> {
        let owns = self.owns(c.ty);
        let scope = self.scope.last_mut().expect("function scope");
        if scope.bindings.contains_key(name) {
            return Err(Diag::new(
                "E207",
                span.clone(),
                format!("duplicate local `{name}` in the same scope"),
            ));
        }
        let local = self.contracts.len();
        self.contracts.push(c);
        scope.bindings.insert(name, Binding { local, mutable });
        if owns {
            scope.owned.push(local);
        }
        Ok(local)
    }

    fn lookup(&self, name: &str) -> Option<&Binding> {
        self.scope
            .iter()
            .rev()
            .find_map(|scope| scope.bindings.get(name))
    }

    fn scoped(&mut self, body: &'a [syntax::Stmt]) -> Result<(), Diag> {
        let depth = self.scope.len();
        self.scope.push(Scope::default());
        let result = self.stmts(body);
        if result.is_ok()
            && let Some(last) = body.last()
        {
            self.drop_owned_from(depth, &last.span);
        }
        self.scope.pop();
        result
    }

    fn managed(&self, ty: Ty) -> bool {
        self.heap_text
            && match ty.inner().unwrap_or(ty) {
                Ty::Text => true,
                Ty::Record { id, .. } => !self.records.layouts[id].text.is_empty(),
                _ => false,
            }
    }

    fn owns(&self, ty: Ty) -> bool {
        match ty {
            Ty::Array {
                element,
                len,
                access: ArrayAccess::Local,
            } => len == 0 || self.managed(element.value()),
            _ => self.managed(ty),
        }
    }

    fn drop_owned_from(&mut self, depth: usize, span: &Span) {
        let Some(block) = self.current else { return };
        for scope in self.scope[depth..].iter().rev() {
            for &local in scope.owned.iter().rev() {
                let ty = self.contracts[local].ty;
                let kind = if let Ty::Array { element, len, .. } = ty {
                    Kind::ArrayDrop(
                        ir::Buffer {
                            local,
                            len,
                            indirect: false,
                        },
                        element.value(),
                    )
                } else {
                    Kind::DropLocal(local, ty)
                };
                self.blocks[block]
                    .ops
                    .push(Op::Eval(node(Ty::Void, kind, span)));
            }
        }
    }

    fn stmts(&mut self, body: &'a [syntax::Stmt]) -> Result<(), Diag> {
        for stmt in body {
            let span = &stmt.span;
            let b = self.current.ok_or_else(|| {
                Diag::new(
                    "E208",
                    span.clone(),
                    "unreachable statement after control transfer",
                )
            })?;
            match &stmt.kind {
                StmtKind::Let {
                    name,
                    mutable,
                    ty,
                    value,
                } => {
                    let annotation = ty
                        .as_ref()
                        .map(|t| self.records.contract(t, false, self.pointer_bits))
                        .transpose()?;
                    let value = if let ExprKind::Call(callee, args) = &value.kind
                        && self.intrinsic(callee) == Some("zero_bytes")
                    {
                        let [arg] = args.as_slice() else {
                            return Err(arity("zero_bytes", 1, args.len(), &value.span));
                        };
                        let ExprKind::Int(n) = &arg.kind else {
                            return Err(Diag::new(
                                "E223",
                                arg.span.clone(),
                                "buffer length must be an integer literal",
                            ));
                        };
                        let len = integer(n, &arg.span)?;
                        if !(1..=i128::from(BUFFER_BUDGET)).contains(&len) || annotation.is_some() {
                            return Err(Diag::new(
                                "E223",
                                value.span.clone(),
                                "`zero_bytes` requires an unannotated binding and a length in 1..4096",
                            ));
                        }
                        node(Ty::Bytes(len as u32), Kind::ZeroBytes, &value.span)
                    } else if let ExprKind::Call(callee, args) = &value.kind
                        && self.intrinsic(callee) == Some("array_fill")
                    {
                        let [element, len] = args.as_slice() else {
                            return Err(arity("array_fill", 2, args.len(), &value.span));
                        };
                        let ExprKind::Int(n) = &len.kind else {
                            return Err(Diag::new(
                                "E223",
                                len.span.clone(),
                                "array length must be an integer literal",
                            ));
                        };
                        let expected = annotation.and_then(|annotated| match annotated.ty {
                            Ty::Bytes(_) => Some(U8),
                            Ty::Array { element, .. } => Some(element.value()),
                            _ => None,
                        });
                        let element = self.expr(element, expected)?;
                        let len = integer(n, &len.span)?;
                        let ty = array_type(
                            element.ty,
                            Some(len),
                            None,
                            self.pointer_bits,
                            &value.span,
                        )?;
                        if let Some(c) = annotation
                            && c.ty != ty
                        {
                            return Err(mismatch(c.ty, ty, &value.span));
                        }
                        node(
                            ty,
                            Kind::ArrayFill(Box::new(element), len as u32),
                            &value.span,
                        )
                    } else if let ExprKind::Call(callee, args) = &value.kind
                        && self.intrinsic(callee) == Some("array_new")
                    {
                        if !args.is_empty() {
                            return Err(arity("array_new", 0, args.len(), &value.span));
                        }
                        let Some(Contract {
                            ty:
                                ty @ Ty::Array {
                                    len: 0,
                                    access: ArrayAccess::Local,
                                    ..
                                },
                            ..
                        }) = annotation
                        else {
                            return Err(Diag::new(
                                "E223",
                                value.span.clone(),
                                "`array_new` needs an explicit `T[]` binding type",
                            ));
                        };
                        node(ty, Kind::ArrayNew, &value.span)
                    } else {
                        self.expr(value, annotation.map(|c| c.ty))?
                    };
                    if value.ty == Ty::Void {
                        return Err(Diag::new("E209", value.span, "cannot bind a void value"));
                    }
                    let i = self.bind(
                        name,
                        *mutable,
                        annotation.unwrap_or_else(|| value.ty.into()),
                        span,
                    )?;
                    self.blocks[b].ops.push(Op::Set(i, value));
                }
                StmtKind::Assign { name, op, value } => {
                    let binding = self.lookup(name).ok_or_else(|| unknown(name, span))?;
                    if !binding.mutable {
                        return Err(Diag::new(
                            "E210",
                            span.clone(),
                            format!(
                                "`{name}` is immutable; declare it with `let mut` to reassign it"
                            ),
                        ));
                    }
                    let i = binding.local;
                    let ty = self.contracts[i].ty;
                    if ty.is_region() {
                        return Err(Diag::new(
                            "E223",
                            span.clone(),
                            "arrays cannot be reassigned; use `array_set` or `buffer_set`",
                        ));
                    }
                    let rhs = self.expr(value, Some(ty))?;
                    let rhs = if let Some(op) = op {
                        binary(*op, node(ty, Kind::Local(i), span), rhs, span)?
                    } else {
                        rhs
                    };
                    if rhs.ty != ty {
                        return Err(mismatch(ty, rhs.ty, span));
                    }
                    self.blocks[b].ops.push(Op::Set(i, rhs));
                }
                StmtKind::Expr(e) => {
                    let e = self.expr(e, None)?;
                    if e.ty.inner().is_some() {
                        return Err(Diag::new(
                            "E221",
                            e.span,
                            "unused optional value; bind it or handle absence with `let ... else`",
                        ));
                    }
                    self.blocks[b].ops.push(Op::Eval(e));
                }
                StmtKind::Unwrap {
                    name,
                    mutable,
                    ty,
                    value,
                    otherwise,
                } => {
                    let annotation = ty
                        .as_ref()
                        .map(|t| self.records.contract(t, false, self.pointer_bits))
                        .transpose()?;
                    let expected = annotation
                        .map(|c| {
                            c.ty.optional().ok_or_else(|| {
                                Diag::new(
                                    "E221",
                                    span.clone(),
                                    "this binding must have an integer or text payload type",
                                )
                            })
                        })
                        .transpose()?;
                    let value = self.expr(value, expected)?;
                    let ty = value.ty.inner().ok_or_else(|| {
                        Diag::new(
                            "E221",
                            value.span.clone(),
                            "`let ... else` requires an optional initializer",
                        )
                    })?;
                    let temporary = self.contracts.len();
                    let optional = value.ty;
                    self.contracts.push(optional.into());
                    self.blocks[b].ops.push(Op::Set(temporary, value));
                    let yes = self.block();
                    let no = self.block();
                    let local = || node(optional, Kind::Local(temporary), span);
                    self.end(Term::Branch(
                        node(Ty::Bool, Kind::IsSome(Box::new(local())), span),
                        yes,
                        no,
                    ));
                    self.current = Some(no);
                    if self.managed(optional) {
                        self.blocks[no].ops.push(Op::Eval(node(
                            Ty::Void,
                            Kind::DropLocal(temporary, optional),
                            span,
                        )));
                    }
                    self.scoped(otherwise)?;
                    if self.current.is_some() {
                        return Err(Diag::new(
                            "E222",
                            span.clone(),
                            "`let ... else` must exit with return, break, or continue",
                        ));
                    }
                    self.current = Some(yes);
                    let binding = self.bind(
                        name,
                        *mutable,
                        annotation.unwrap_or_else(|| ty.into()),
                        span,
                    )?;
                    self.blocks[yes].ops.push(Op::Set(
                        binding,
                        node(ty, Kind::Payload(Box::new(local())), span),
                    ));
                    if self.managed(optional) {
                        self.blocks[yes].ops.push(Op::Eval(node(
                            Ty::Void,
                            Kind::DropLocal(temporary, optional),
                            span,
                        )));
                    }
                }
                StmtKind::Return(value) => {
                    let result = value
                        .as_ref()
                        .map(|e| self.expr(e, Some(self.ret.ty)))
                        .transpose()?;
                    if result.is_none() && self.ret.ty != Ty::Void {
                        return Err(mismatch(self.ret.ty, Ty::Void, span));
                    }
                    if self.ret.ty == Ty::Void {
                        if let Some(e) = result {
                            self.blocks[b].ops.push(Op::Eval(e));
                        }
                        self.drop_owned_from(0, span);
                        self.end(Term::Return(None));
                    } else {
                        let result = if self.scope.iter().any(|scope| !scope.owned.is_empty()) {
                            let value = result.expect("checked return");
                            let ty = value.ty;
                            let local = self.contracts.len();
                            self.contracts.push(ty.into());
                            self.blocks[b].ops.push(Op::Set(local, value));
                            self.drop_owned_from(0, span);
                            Some(node(ty, Kind::MoveLocal(local), span))
                        } else {
                            result
                        };
                        self.end(Term::Return(result));
                    }
                }
                StmtKind::If { cond, yes, no } => {
                    let cond = self.expr(cond, Some(Ty::Bool))?;
                    let y = self.block();
                    let n = self.block();
                    self.end(Term::Branch(cond, y, n));
                    self.current = Some(y);
                    self.scoped(yes)?;
                    let y_exit = self.current;
                    self.current = Some(n);
                    self.scoped(no)?;
                    let n_exit = self.current;
                    if y_exit.is_some() || n_exit.is_some() {
                        let join = self.block();
                        for exit in [y_exit, n_exit].into_iter().flatten() {
                            self.blocks[exit].end = Term::Jump(join);
                        }
                        self.current = Some(join);
                    }
                }
                StmtKind::While { .. } | StmtKind::Loop(_) => {
                    let (cond, body) = match &stmt.kind {
                        StmtKind::While { cond, body } => {
                            (Some(self.expr(cond, Some(Ty::Bool))?), body)
                        }
                        StmtKind::Loop(body) => (None, body),
                        _ => unreachable!(),
                    };
                    let header = self.block();
                    self.blocks[header].widen = true;
                    let inside = self.block();
                    let exit = self.block();
                    self.end(Term::Jump(header));
                    self.blocks[header].end =
                        cond.map_or(Term::Jump(inside), |c| Term::Branch(c, inside, exit));
                    self.loop_targets.push((exit, header, self.scope.len()));
                    self.current = Some(inside);
                    self.scoped(body)?;
                    self.end(Term::Jump(header));
                    self.loop_targets.pop();
                    self.current = Some(exit);
                }
                StmtKind::For {
                    name,
                    start,
                    end,
                    inclusive,
                    body,
                } => {
                    let test = if *inclusive { Bin::Le } else { Bin::Lt };
                    self.for_range(b, name, start, end, test, body)?;
                }
                StmtKind::Break | StmtKind::Continue => {
                    let &(exit, continue_at, depth) =
                        self.loop_targets.last().ok_or_else(|| {
                            Diag::new("E212", span.clone(), "loop control used outside a loop")
                        })?;
                    self.drop_owned_from(depth, span);
                    self.end(Term::Jump(if matches!(stmt.kind, StmtKind::Break) {
                        exit
                    } else {
                        continue_at
                    }));
                }
            }
        }
        Ok(())
    }

    fn for_range(
        &mut self,
        preheader: usize,
        name: &'a str,
        start: &syntax::Expr,
        end: &syntax::Expr,
        test: Bin,
        body: &'a [syntax::Stmt],
    ) -> Result<(), Diag> {
        let span = start.span.start..end.span.end;
        let hint = self.hint(start).or_else(|| self.hint(end));
        let start = self.expr(start, hint)?;
        let ty = start.ty;
        if ty.bounds().is_none() {
            return Err(Diag::new(
                "E219",
                start.span,
                "range loop bounds must be integers",
            ));
        }
        let end = self.expr(end, Some(ty))?;

        let depth = self.scope.len();
        self.scope.push(Scope::default());
        let index = self.bind(name, false, ty.into(), &span)?;
        let limit = self.contracts.len();
        self.contracts.push(ty.into());
        self.blocks[preheader].ops.push(Op::Set(index, start));
        self.blocks[preheader].ops.push(Op::Set(limit, end));

        let header = self.block();
        self.blocks[header].widen = true;
        let inside = self.block();
        let latch = self.block();
        let increment = self.block();
        let exit = self.block();
        let index_value = || node(ty, Kind::Local(index), &span);
        let limit_value = || node(ty, Kind::Local(limit), &span);

        self.end(Term::Jump(header));
        let condition = binary(test, index_value(), limit_value(), &span)?;
        self.blocks[header].end = Term::Branch(condition, inside, exit);
        let can_advance = binary(Bin::Lt, index_value(), limit_value(), &span)?;
        self.blocks[latch].end = Term::Branch(can_advance, increment, exit);
        let next = binary(
            Bin::Add,
            index_value(),
            node(ty, Kind::Int(1), &span),
            &span,
        )?;
        self.blocks[increment].ops.push(Op::Set(index, next));
        self.blocks[increment].end = Term::Jump(header);

        self.loop_targets.push((exit, latch, depth));
        self.current = Some(inside);
        self.stmts(body)?;
        self.drop_owned_from(depth, &span);
        self.end(Term::Jump(latch));
        self.loop_targets.pop();
        self.scope.pop();
        self.current = Some(exit);
        Ok(())
    }

    fn intrinsic<'b>(&self, name: &'b str) -> Option<&'b str> {
        if !self.runtime_utf8 && self.names.contains_key(name) {
            None
        } else {
            local_intrinsic(name)
        }
    }

    fn buffer_operand(&self, e: &syntax::Expr, write: bool) -> Result<ir::Buffer, Diag> {
        if let ExprKind::Name(name) = &e.kind
            && let Some(binding) = self.lookup(name)
        {
            let (len, indirect) = match self.contracts[binding.local].ty {
                Ty::Bytes(len) => (len, false),
                Ty::ByteRef { len, .. } => (len, true),
                _ => {
                    return Err(Diag::new(
                        "E223",
                        e.span.clone(),
                        "expected a local byte buffer",
                    ));
                }
            };
            if write && !binding.mutable {
                return Err(Diag::new(
                    "E210",
                    e.span.clone(),
                    format!("`{name}` is immutable; declare it with `let mut` to write to it"),
                ));
            }
            return Ok(ir::Buffer {
                local: binding.local,
                len,
                indirect,
            });
        }
        Err(Diag::new(
            "E223",
            e.span.clone(),
            "expected a local byte buffer",
        ))
    }

    fn array_operand(&self, e: &syntax::Expr, write: bool) -> Result<(ir::Buffer, Ty), Diag> {
        if let ExprKind::Name(name) = &e.kind
            && let Some(binding) = self.lookup(name)
            && let Ty::Array {
                element,
                len,
                access,
            } = self.contracts[binding.local].ty
        {
            if write && !binding.mutable {
                return Err(Diag::new("E210", e.span.clone(), "array is not writable"));
            }
            return Ok((
                ir::Buffer {
                    local: binding.local,
                    len,
                    indirect: access != ArrayAccess::Local,
                },
                element.value(),
            ));
        }
        self.buffer_operand(e, write).map(|buffer| (buffer, U8))
    }

    // Numeric literals inherit an expected numeric type. Otherwise an explicitly
    // typed peer takes precedence over literal defaults.
    fn hint(&self, e: &syntax::Expr) -> Option<Ty> {
        match &e.kind {
            ExprKind::Name(name) => self.lookup(name).map(|b| self.contracts[b.local].ty),
            ExprKind::Field(base, name) => self.records.field(self.hint(base)?, name).map(|f| f.0),
            ExprKind::Call(name, args) => {
                if name == "some" {
                    args.first()
                        .and_then(|a| self.hint(a).unwrap_or(ir::I32).optional())
                } else if checked_operator(name).is_some() {
                    args.iter()
                        .find_map(|a| self.hint(a))
                        .unwrap_or(ir::I32)
                        .optional()
                } else {
                    integer_type(name, self.pointer_bits)
                        .or_else(|| {
                            self.records
                                .names
                                .get(name.as_str())
                                .map(|&i| self.records.layouts[i].ty)
                        })
                        .or_else(|| {
                            self.names
                                .get(name.as_str())
                                .map(|&i| self.signatures[i].ret.ty)
                        })
                        .or_else(|| match self.intrinsic(name) {
                            Some("text_len" | "buffer_len" | "array_len" | "arg_count") => {
                                integer_type("usize", self.pointer_bits)
                            }
                            Some("text_byte" | "buffer_byte") => U8.optional(),
                            Some("text_from_utf8" | "arg_at") => Ty::Text.optional(),
                            Some("read_bytes") => {
                                integer_type("usize", self.pointer_bits).and_then(Ty::optional)
                            }
                            Some(
                                "buffer_set" | "write_bytes" | "array_set" | "array_push"
                                | "__tick_host_win64",
                            ) => Some(Ty::Bool),
                            Some("process_run") => crate::ir::I32.optional(),
                            Some("__tick_clock" | "__tick_sdk_clock") => {
                                integer_type("u64", self.pointer_bits).and_then(Ty::optional)
                            }
                            Some("array_get") => args
                                .first()
                                .and_then(|array| self.array_operand(array, false).ok())
                                .and_then(|(_, element)| element.optional()),
                            _ => None,
                        })
                }
            }
            ExprKind::Text(_) => Some(Ty::Text),
            ExprKind::Bool(_) | ExprKind::Unary(Un::Not, _) => Some(Ty::Bool),
            ExprKind::Unary(_, x) => self.hint(x),
            ExprKind::Binary(op, a, b) => {
                if comparison(*op) || matches!(op, Bin::And | Bin::Or) {
                    Some(Ty::Bool)
                } else {
                    self.hint(a).or_else(|| self.hint(b))
                }
            }
            ExprKind::If(_, a, b) => self.hint(a).or_else(|| self.hint(b)),
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::None => None,
        }
    }

    fn expr(&self, e: &syntax::Expr, expected: Option<Ty>) -> Result<ir::Expr, Diag> {
        let span = &e.span;
        let result = match &e.kind {
            ExprKind::Int(s) => literal(int_context(expected), integer(s, span)?, span)?,
            ExprKind::Float(s) => {
                let ty = if expected == Some(Ty::F32) {
                    Ty::F32
                } else {
                    Ty::F64
                };
                let s = s.replace('_', "");
                let x = if ty == Ty::F32 {
                    s.parse::<f32>().map(f64::from)
                } else {
                    s.parse()
                }
                .ok()
                .filter(|x| x.is_finite())
                .ok_or_else(|| {
                    Diag::new(
                        "E213",
                        span.clone(),
                        format!("non-finite or malformed `{ty}` literal"),
                    )
                })?;
                node(ty, Kind::Float(x), span)
            }
            ExprKind::Bool(b) => node(Ty::Bool, Kind::Bool(*b), span),
            ExprKind::Text(s) => node(Ty::Text, Kind::Text(text(s, span)?), span),
            ExprKind::None => {
                let ty = expected.filter(|ty| ty.inner().is_some()).ok_or_else(|| {
                    Diag::new(
                        "E221",
                        span.clone(),
                        "`none` needs an expected optional type, such as `text?`",
                    )
                })?;
                node(ty, Kind::None, span)
            }
            ExprKind::Name(name) => {
                let i = self.lookup(name).ok_or_else(|| unknown(name, span))?.local;
                if self.contracts[i].ty.is_region() {
                    return Err(Diag::new(
                        "E223",
                        span.clone(),
                        "byte buffers cannot be copied or returned; pass them to a buffer parameter",
                    ));
                }
                node(self.contracts[i].ty, Kind::Local(i), span)
            }
            ExprKind::Field(base, name) => {
                let base = self.expr(base, None)?;
                let (ty, offset) = self.records.field(base.ty, name).ok_or_else(|| {
                    Diag::new(
                        "E225",
                        span.clone(),
                        format!("no field `{name}` on `{}`", base.ty),
                    )
                })?;
                node(ty, Kind::Field(Box::new(base), offset), span)
            }
            ExprKind::Call(name, args) if self.records.names.contains_key(name.as_str()) => {
                let layout = &self.records.layouts[self.records.names[name.as_str()]];
                if args.len() != layout.fields.len() {
                    return Err(arity(name, layout.fields.len(), args.len(), span));
                }
                let fields = args
                    .iter()
                    .zip(&layout.fields)
                    .map(|(arg, &(_, ty, _))| self.expr(arg, Some(ty)))
                    .collect::<Result<_, _>>()?;
                node(layout.ty, Kind::Record(fields), span)
            }
            ExprKind::Call(name, args) if name == "print" => {
                if args.len() != 1 {
                    return Err(arity(name, 1, args.len(), span));
                }
                let arg = &args[0];
                let parts = if let ExprKind::Text(raw) = &arg.kind {
                    template(raw, &arg.span)?
                        .into_iter()
                        .map(|p| match p {
                            Part::Text(s) => Ok(node(Ty::Text, Kind::Text(s), &arg.span)),
                            Part::Name(name) => {
                                let i = self
                                    .lookup(&name)
                                    .ok_or_else(|| unknown(&name, &arg.span))?
                                    .local;
                                Ok(node(self.contracts[i].ty, Kind::Local(i), &arg.span))
                            }
                        })
                        .collect::<Result<Vec<_>, Diag>>()?
                } else {
                    vec![self.expr(arg, None)?]
                };
                for part in &parts {
                    if part.ty.is_region()
                        || matches!(
                            part.ty,
                            Ty::Void | Ty::Bytes(_) | Ty::ByteRef { .. } | Ty::Record { .. }
                        )
                        || part.ty.inner().is_some()
                    {
                        return Err(Diag::new(
                            "E209",
                            part.span.clone(),
                            format!("cannot print `{}` directly", part.ty),
                        ));
                    }
                }
                node(Ty::Void, Kind::Print(parts), span)
            }
            ExprKind::Call(name, args) if name == "some" => {
                if args.len() != 1 {
                    return Err(arity(name, 1, args.len(), span));
                }
                let arg = self.expr(&args[0], expected.and_then(Ty::inner))?;
                let ty = arg.ty.optional().ok_or_else(|| {
                    Diag::new(
                        "E221",
                        arg.span.clone(),
                        format!("`{}` cannot be wrapped in an option", arg.ty),
                    )
                })?;
                node(ty, Kind::Some(Box::new(arg)), span)
            }
            ExprKind::Call(name, args) if self.intrinsic(name).is_some() => {
                let index_ty = Ty::Int {
                    signed: false,
                    bits: self.pointer_bits,
                };
                let name = self.intrinsic(name).expect("local intrinsic");
                match (name, args.as_slice()) {
                    ("arg_count", []) => {
                        let (count, _) = self.arguments.expect("process argument slots");
                        node(index_ty, Kind::Local(count), span)
                    }
                    ("arg_at", [index]) => {
                        let (count, argv) = self.arguments.expect("process argument slots");
                        let index = Box::new(self.expr(index, Some(index_ty))?);
                        node(
                            Ty::Text.optional().unwrap(),
                            Kind::ArgAt {
                                index,
                                count,
                                argv,
                                validate: self.names["$valid_utf8"],
                            },
                            span,
                        )
                    }
                    ("arg_count" | "arg_at", _) => {
                        return Err(arity(name, usize::from(name == "arg_at"), args.len(), span));
                    }
                    ("array_fill" | "array_new", _) => {
                        return Err(Diag::new(
                            "E223",
                            span.clone(),
                            format!("`{name}` is only allowed as a direct let initializer"),
                        ));
                    }
                    ("array_len", [array]) => {
                        let (array, _) = self.array_operand(array, false)?;
                        let kind = if array.len == 0 {
                            Kind::ArrayLen(array)
                        } else {
                            Kind::Int(array.len.into())
                        };
                        node(index_ty, kind, span)
                    }
                    ("array_push", [array, value]) => {
                        let (array, element) = self.array_operand(array, true)?;
                        if array.len != 0 {
                            return Err(Diag::new(
                                "E223",
                                span.clone(),
                                "`array_push` requires a growable array",
                            ));
                        }
                        let value = Box::new(self.expr(value, Some(element))?);
                        node(Ty::Bool, Kind::ArrayPush(array, value), span)
                    }
                    ("array_get", [array, index]) => {
                        let (array, element) = self.array_operand(array, false)?;
                        let index = Box::new(self.expr(index, Some(index_ty))?);
                        let kind = if element == U8 && array.len != 0 {
                            Kind::BufferByte(array, index)
                        } else {
                            Kind::ArrayGet(array, index)
                        };
                        node(element.optional().unwrap(), kind, span)
                    }
                    ("array_set", [array, index, value]) => {
                        let (array, element) = self.array_operand(array, true)?;
                        let index = Box::new(self.expr(index, Some(index_ty))?);
                        let value = Box::new(self.expr(value, Some(element))?);
                        let kind = if element == U8 && array.len != 0 {
                            Kind::BufferSet(array, index, value)
                        } else {
                            Kind::ArraySet(array, index, value)
                        };
                        node(Ty::Bool, kind, span)
                    }
                    ("array_get" | "array_set" | "array_len" | "array_push", _) => {
                        return Err(arity(
                            name,
                            match name {
                                "array_len" => 1,
                                "array_set" => 3,
                                _ => 2,
                            },
                            args.len(),
                            span,
                        ));
                    }
                    ("text_len", [text]) => node(
                        index_ty,
                        Kind::TextLen(Box::new(self.expr(text, Some(Ty::Text))?)),
                        span,
                    ),
                    ("text_from_utf8", [bytes]) => {
                        let (array, element) = self.array_operand(bytes, false)?;
                        if element != U8 {
                            return Err(Diag::new(
                                "E223",
                                span.clone(),
                                "`text_from_utf8` requires a byte array",
                            ));
                        }
                        node(
                            Ty::Text.optional().unwrap(),
                            Kind::TextFromUtf8(array, self.names["$valid_utf8"]),
                            span,
                        )
                    }
                    ("text_from_utf8", _) => return Err(arity(name, 1, args.len(), span)),
                    ("text_byte", [text, index]) => node(
                        U8.optional().expect("u8 is optional"),
                        Kind::TextByte(
                            Box::new(self.expr(text, Some(Ty::Text))?),
                            Box::new(self.expr(index, Some(index_ty))?),
                        ),
                        span,
                    ),
                    ("buffer_len", [buffer]) => node(
                        index_ty,
                        Kind::Int(self.buffer_operand(buffer, false)?.len.into()),
                        span,
                    ),
                    ("buffer_byte", [buffer, index]) => node(
                        U8.optional().expect("u8 is optional"),
                        Kind::BufferByte(
                            self.buffer_operand(buffer, false)?,
                            Box::new(self.expr(index, Some(index_ty))?),
                        ),
                        span,
                    ),
                    ("buffer_set", [buffer, index, value]) => node(
                        Ty::Bool,
                        Kind::BufferSet(
                            self.buffer_operand(buffer, true)?,
                            Box::new(self.expr(index, Some(index_ty))?),
                            Box::new(self.expr(value, Some(U8))?),
                        ),
                        span,
                    ),
                    ("write_bytes", [buffer]) => node(
                        Ty::Bool,
                        Kind::WriteBytes(self.buffer_operand(buffer, false)?),
                        span,
                    ),
                    (
                        "__tick_win_attributes"
                        | "__tick_win_mkdir"
                        | "__tick_win_rmdir"
                        | "__tick_win_unlink"
                        | "__tick_win_link"
                        | "__tick_win_move",
                        [path],
                    ) => {
                        self.buffer_operand(path, false)?;
                        node(
                            index_ty.optional().expect("usize is optional"),
                            Kind::None,
                            span,
                        )
                    }
                    (
                        "__tick_win_env"
                        | "__tick_win_info"
                        | "__tick_win_find_first"
                        | "__tick_win_find_next"
                        | "__tick_win_find_close",
                        [name],
                    ) => {
                        self.buffer_operand(name, true)?;
                        node(
                            index_ty.optional().expect("usize is optional"),
                            Kind::None,
                            span,
                        )
                    }
                    ("__tick_clock" | "__tick_sdk_clock", []) => node(
                        integer_type("u64", self.pointer_bits)
                            .expect("known type")
                            .optional()
                            .expect("u64 is optional"),
                        Kind::None,
                        span,
                    ),
                    ("__tick_random", [buffer]) => {
                        self.buffer_operand(buffer, true)?;
                        node(
                            index_ty.optional().expect("usize is optional"),
                            Kind::None,
                            span,
                        )
                    }
                    ("__tick_host_win64" | "__tick_regular_open_supported", []) => {
                        node(Ty::Bool, Kind::Bool(false), span)
                    }
                    ("__tick_open_module", [path]) => node(
                        index_ty.optional().expect("usize is optional"),
                        Kind::FileOpen(
                            self.buffer_operand(path, false)?,
                            Box::new(node(Ty::Bool, Kind::Bool(false), span)),
                        ),
                        span,
                    ),
                    ("file_open", [path, create]) => node(
                        index_ty.optional().expect("usize is optional"),
                        Kind::FileOpen(
                            self.buffer_operand(path, false)?,
                            Box::new(self.expr(create, Some(Ty::Bool))?),
                        ),
                        span,
                    ),
                    ("file_read" | "file_write", [fd, buffer, extent @ ..])
                        if matches!(extent.len(), 0 | 2) =>
                    {
                        let write = name == "file_write";
                        let fd = Box::new(self.expr(fd, Some(index_ty))?);
                        let buffer = self.buffer_operand(buffer, !write)?;
                        let (offset, count) = if let [offset, count] = extent {
                            (
                                self.expr(offset, Some(index_ty))?,
                                self.expr(count, Some(index_ty))?,
                            )
                        } else {
                            (
                                node(index_ty, Kind::Int(0), span),
                                node(index_ty, Kind::Int(buffer.len.into()), span),
                            )
                        };
                        node(
                            index_ty.optional().expect("usize is optional"),
                            Kind::FileTransfer {
                                write,
                                fd,
                                buffer,
                                offset: Box::new(offset),
                                count: Box::new(count),
                            },
                            span,
                        )
                    }
                    ("file_read" | "file_write", _) => {
                        return Err(Diag::new(
                            "E223",
                            span.clone(),
                            format!("`{name}` expects 2 or 4 arguments, found {}", args.len()),
                        ));
                    }
                    ("file_close", [fd]) => node(
                        Ty::Bool,
                        Kind::FileClose(Box::new(self.expr(fd, Some(index_ty))?)),
                        span,
                    ),
                    ("process_run", [executable, args_expr]) => {
                        let executable = Box::new(self.expr(executable, Some(Ty::Text))?);
                        let (args_buf, element_ty) = self.array_operand(args_expr, false)?;
                        if element_ty != Ty::Text {
                            return Err(Diag::new(
                                "E223",
                                args_expr.span.clone(),
                                "`process_run` expects a `text` array for arguments",
                            ));
                        }
                        node(
                            crate::ir::I32.optional().expect("i32 is optional"),
                            Kind::ProcessRun {
                                executable,
                                args: args_buf,
                            },
                            span,
                        )
                    }
                    ("read_bytes", [buffer]) => node(
                        index_ty.optional().expect("usize is optional"),
                        Kind::ReadBytes(self.buffer_operand(buffer, true)?),
                        span,
                    ),
                    ("zero_bytes", _) => {
                        return Err(Diag::new(
                            "E223",
                            span.clone(),
                            "`zero_bytes` is only allowed as a direct let initializer",
                        ));
                    }
                    _ => {
                        return Err(arity(
                            name,
                            match name {
                                "text_len" | "buffer_len" | "write_bytes" | "read_bytes" => 1,
                                "file_close"
                                | "__tick_open_module"
                                | "__tick_win_attributes"
                                | "__tick_win_mkdir"
                                | "__tick_win_rmdir"
                                | "__tick_win_unlink"
                                | "__tick_win_link"
                                | "__tick_win_move"
                                | "__tick_win_env"
                                | "__tick_win_info"
                                | "__tick_win_find_first"
                                | "__tick_win_find_next"
                                | "__tick_win_find_close"
                                | "__tick_random" => 1,
                                "__tick_host_win64"
                                | "__tick_regular_open_supported"
                                | "__tick_clock"
                                | "__tick_sdk_clock" => 0,
                                "file_open" | "process_run" => 2,
                                "buffer_set" => 3,
                                _ => 2,
                            },
                            args.len(),
                            span,
                        ));
                    }
                }
            }
            ExprKind::Call(name, args) if checked_operator(name).is_some() => {
                if args.len() != 2 {
                    return Err(arity(name, 2, args.len(), span));
                }
                let hint = expected
                    .and_then(Ty::inner)
                    .or_else(|| self.hint(&args[0]))
                    .or_else(|| self.hint(&args[1]));
                let a = self.expr(&args[0], hint)?;
                if a.ty.bounds().is_none() {
                    return Err(Diag::new(
                        "E223",
                        a.span,
                        format!("`{name}` requires integer operands"),
                    ));
                }
                let b = self.expr(&args[1], Some(a.ty))?;
                let op = checked_operator(name).expect("checked operator");
                node(
                    a.ty.optional().expect("integer option"),
                    Kind::Checked(op, Box::new(a), Box::new(b)),
                    span,
                )
            }
            ExprKind::Call(name, args) if integer_type(name, self.pointer_bits).is_some() => {
                if args.len() != 1 {
                    return Err(arity(name, 1, args.len(), span));
                }
                let ty = integer_type(name, self.pointer_bits).expect("integer conversion");
                let arg = self.expr(&args[0], None)?;
                if arg.ty.bounds().is_none() {
                    return Err(Diag::new(
                        "E224",
                        arg.span,
                        "integer conversions require an integer operand",
                    ));
                }
                node(ty, Kind::Convert(Box::new(arg)), span)
            }
            ExprKind::Call(name, args) => {
                let &i = self
                    .names
                    .get(name.as_str())
                    .ok_or_else(|| unknown(name, span))?;
                let sig = &self.signatures[i];
                if sig.params.len() != args.len() {
                    return Err(arity(name, sig.params.len(), args.len(), span));
                }
                let mut borrowed = HashMap::new();
                let mut lowered = Vec::with_capacity(args.len());
                for (arg, c) in args.iter().zip(&sig.params) {
                    let region = match c.ty {
                        Ty::ByteRef { len, writable } => Some((len, writable, U8)),
                        Ty::Array {
                            element,
                            len,
                            access,
                        } => Some((len, access == ArrayAccess::Write, element.value())),
                        _ => None,
                    };
                    if let Some((len, writable, expected)) = region {
                        let (buffer, element) = if expected == U8 && len != 0 {
                            (self.buffer_operand(arg, writable)?, U8)
                        } else {
                            self.array_operand(arg, writable)?
                        };
                        if expected != element {
                            return Err(mismatch(expected, element, &arg.span));
                        }
                        if buffer.len != len {
                            return Err(Diag::new(
                                "E223",
                                arg.span.clone(),
                                format!("expected buffer length {len}, got {}", buffer.len),
                            ));
                        }
                        if let Some(existing) = borrowed.insert(buffer.local, writable)
                            && (existing || writable)
                        {
                            return Err(Diag::new(
                                "E223",
                                arg.span.clone(),
                                "exclusive buffer parameter overlaps another argument in this call",
                            ));
                        }
                        lowered.push(node(c.ty, Kind::BorrowBytes(buffer), &arg.span));
                    } else {
                        lowered.push(self.expr(arg, Some(c.ty))?);
                    }
                }
                if let Some((argc, argv)) = self.arguments {
                    let ty = integer_type("usize", self.pointer_bits).expect("pointer integer");
                    lowered.push(node(ty, Kind::Local(argc), span));
                    lowered.push(node(ty, Kind::Local(argv), span));
                }
                node(sig.ret.ty, Kind::Call(i, lowered), span)
            }
            ExprKind::Unary(Un::Neg, x) if matches!(x.kind, ExprKind::Int(_)) => {
                let ExprKind::Int(s) = &x.kind else {
                    unreachable!()
                };
                literal(
                    int_context(expected),
                    integer(&format!("-{s}"), span)?,
                    span,
                )?
            }
            ExprKind::Unary(op, x) => {
                let context = if *op == Un::Not {
                    Some(Ty::Bool)
                } else {
                    expected
                };
                let x = self.expr(x, context)?;
                let valid = match op {
                    Un::Not => x.ty == Ty::Bool,
                    Un::Neg => matches!(x.ty, Ty::Int { .. } | Ty::F32 | Ty::F64),
                    Un::BitNot => matches!(x.ty, Ty::Int { .. }),
                };
                if !valid {
                    return Err(operator(format!("{op:?}"), x.ty, span));
                }
                node(x.ty, Kind::Unary(*op, Box::new(x)), span)
            }
            ExprKind::Binary(op, a, b) => {
                let context = if matches!(op, Bin::And | Bin::Or) {
                    Some(Ty::Bool)
                } else if comparison(*op) {
                    self.hint(a).or_else(|| self.hint(b))
                } else {
                    expected.or_else(|| self.hint(a)).or_else(|| self.hint(b))
                };
                let a = self.expr(a, context)?;
                let b = self.expr(b, Some(a.ty))?;
                binary(*op, a, b, span)?
            }
            ExprKind::If(c, a, b) => {
                let c = self.expr(c, Some(Ty::Bool))?;
                let a = self.expr(
                    a,
                    expected.or_else(|| self.hint(a)).or_else(|| self.hint(b)),
                )?;
                if a.ty == Ty::Void {
                    return Err(Diag::new(
                        "E209",
                        a.span,
                        "if expression must produce a value",
                    ));
                }
                let b = self.expr(b, Some(a.ty))?;
                node(
                    a.ty,
                    Kind::Select(Box::new(c), Box::new(a), Box::new(b)),
                    span,
                )
            }
        };
        if let Some(ty) = expected
            && result.ty != ty
        {
            return Err(mismatch(ty, result.ty, span));
        }
        Ok(result)
    }
}

fn node(ty: Ty, kind: Kind, span: &Span) -> ir::Expr {
    ir::Expr {
        ty,
        kind,
        span: span.clone(),
    }
}

fn literal(ty: Ty, n: i128, span: &Span) -> Result<ir::Expr, Diag> {
    crate::range::require(
        ty,
        ty.bounds().expect("integer literal"),
        Interval::one(n),
        span,
    )?;
    Ok(node(ty, Kind::Int(n as u128), span))
}

fn text(raw: &str, span: &Span) -> Result<String, Diag> {
    let mut result = String::new();
    for part in template(raw, span)? {
        match part {
            Part::Text(s) => result.push_str(&s),
            Part::Name(_) => {
                return Err(Diag::new(
                    "E220",
                    span.clone(),
                    "interpolation is only supported in a literal directly passed to `print`",
                ));
            }
        }
    }
    Ok(result)
}

enum Part {
    Text(String),
    Name(String),
}

fn template(raw: &str, span: &Span) -> Result<Vec<Part>, Diag> {
    const MAX_PARTS: usize = 256;
    let mut chars = raw.chars().peekable();
    let mut text = String::new();
    let mut parts = Vec::new();
    let bad = || {
        Diag::new(
            "E220",
            span.clone(),
            "expected `{name}` or doubled literal braces `{{` and `}}`",
        )
    };
    while let Some(c) = chars.next() {
        match c {
            '{' | '}' if chars.next_if_eq(&c).is_some() => text.push(c),
            '}' => return Err(bad()),
            '{' => {
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text)));
                }
                let first = chars
                    .next()
                    .filter(|c| *c == '_' || c.is_alphabetic())
                    .ok_or_else(bad)?;
                let mut name = String::from(first);
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(c) if c == '_' || c.is_alphanumeric() => name.push(c),
                        _ => return Err(bad()),
                    }
                }
                parts.push(Part::Name(name));
                if parts.len() > MAX_PARTS {
                    return Err(Diag::new(
                        "E220",
                        span.clone(),
                        "print interpolation contains too many parts",
                    ));
                }
            }
            _ => text.push(c),
        }
    }
    if !text.is_empty() {
        parts.push(Part::Text(text));
    }
    Ok(parts)
}

fn int_context(expected: Option<Ty>) -> Ty {
    expected
        .filter(|t| matches!(t, Ty::Int { .. }))
        .unwrap_or(ir::I32)
}

fn comparison(op: Bin) -> bool {
    matches!(
        op,
        Bin::Eq | Bin::Ne | Bin::Lt | Bin::Le | Bin::Gt | Bin::Ge
    )
}

fn binary(op: Bin, a: ir::Expr, b: ir::Expr, span: &Span) -> Result<ir::Expr, Diag> {
    use Bin::*;
    let ty = a.ty;
    let valid = match op {
        And | Or => ty == Ty::Bool,
        Eq | Ne => ty == Ty::Bool || ty.bounds().is_some() || matches!(ty, Ty::F32 | Ty::F64),
        Add | Sub | Mul | Div | Lt | Le | Gt | Ge => {
            ty.bounds().is_some() || matches!(ty, Ty::F32 | Ty::F64)
        }
        Rem | BitAnd | BitOr | BitXor | Shl | Shr | Pow => ty.bounds().is_some(),
    };
    if !valid {
        return Err(operator(format!("{op:?}"), ty, span));
    }
    if op == Pow {
        if let (Kind::Int(x), Kind::Int(y)) = (&a.kind, &b.kind) {
            crate::range::require(
                ty,
                ty.bounds().expect("integer"),
                Interval::one(*x as i128),
                &a.span,
            )?;
            crate::range::require(
                ty,
                ty.bounds().expect("integer"),
                Interval::one(*y as i128),
                &b.span,
            )?;
            let exponent = u32::try_from(*y).map_err(|_| {
                Diag::new(
                    "E217",
                    b.span.clone(),
                    "exponent must be a nonnegative integer literal fitting u32",
                )
            })?;
            let n = (*x as i128).checked_pow(exponent).ok_or_else(|| {
                Diag::new(
                    "E217",
                    span.clone(),
                    "exponentiation result exceeds supported integer ranges",
                )
            })?;
            return literal(ty, n, span);
        }
        return Err(Diag::new(
            "E217",
            span.clone(),
            "only literal integer exponentiation is supported",
        ));
    }
    Ok(node(
        if comparison(op) { Ty::Bool } else { ty },
        Kind::Binary(op, Box::new(a), Box::new(b)),
        span,
    ))
}

fn arity(name: &str, expected: usize, actual: usize, span: &Span) -> Diag {
    Diag::new(
        "E214",
        span.clone(),
        format!("`{name}` expects {expected} argument(s), found {actual}"),
    )
}

fn mismatch(expected: Ty, actual: Ty, span: &Span) -> Diag {
    Diag::new(
        "E215",
        span.clone(),
        format!(
            "expected `{expected}`, found `{actual}`; implicit numeric conversions are not supported"
        ),
    )
}

fn operator(op: String, ty: Ty, span: &Span) -> Diag {
    Diag::new(
        "E216",
        span.clone(),
        format!("operator `{op}` is not supported for `{ty}`"),
    )
}

fn unknown(name: &str, span: &Span) -> Diag {
    Diag::new("E218", span.clone(), format!("unknown name `{name}`"))
}
