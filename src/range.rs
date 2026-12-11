//! Forward abstract interpretation of Tick CFG. A silent fixed point is followed
//! by a diagnostic replay at the converged block entries. Only the replay can
//! authorize code generation.
use crate::diagnostic::{Diag, Span};
use crate::ir::{Buffer, Contract, Expr, Function, Interval, Kind, Op, Program, Term, Ty};
use crate::syntax::{Bin, Un};
use std::collections::VecDeque;

const FALSE: u8 = 1;
const TRUE: u8 = 2;
const BOTH: u8 = FALSE | TRUE;
const WIDEN_AFTER: u8 = 8;
const STATE_LIMIT: usize = 250_000;
// The self-hosting frontend exceeds one million aggregate work units; keep
// a finite fail-closed budget while allowing the bootstrap to be analyzed.
const WORK_LIMIT: usize = 4_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Value {
    Uninit,
    Int(Interval),
    Bool(u8),
    Optional {
        presence: u8,
        payload: Option<Interval>,
    },
    Other,
}

impl Value {
    fn from_contract(c: Contract) -> Self {
        match c.range {
            Some(i) => Self::Int(i),
            None if c.ty == Ty::Bool => Self::Bool(BOTH),
            None if let Some(inner) = c.ty.inner() => Self::Optional {
                presence: BOTH,
                payload: inner.bounds(),
            },
            None => Self::Other,
        }
    }

    fn from_ty(ty: Ty) -> Self {
        Self::from_contract(ty.into())
    }

    fn join(self, other: Self) -> Self {
        match (self, other) {
            (Self::Uninit, _) | (_, Self::Uninit) => Self::Uninit,
            (Self::Int(a), Self::Int(b)) => Self::Int(a.hull(b)),
            (Self::Bool(a), Self::Bool(b)) => Self::Bool(a | b),
            (
                Self::Optional {
                    presence: a,
                    payload: x,
                },
                Self::Optional {
                    presence: b,
                    payload: y,
                },
            ) => Self::Optional {
                presence: a | b,
                payload: match (x, y) {
                    (Some(x), Some(y)) => Some(x.hull(y)),
                    (x, y) => x.or(y),
                },
            },
            _ => Self::Other,
        }
    }

    fn truth(self) -> u8 {
        if let Self::Bool(b) = self { b } else { BOTH }
    }
}

type State = Vec<Value>;

pub fn verify(p: &Program) -> Result<(), Diag> {
    let mut fuel = WORK_LIMIT;
    for f in &p.functions {
        verify_function(p, f, &mut fuel)?;
    }
    Ok(())
}

fn verify_function(p: &Program, f: &Function, fuel: &mut usize) -> Result<(), Diag> {
    if f.blocks.len().saturating_mul(f.locals.len().max(1)) > STATE_LIMIT {
        return Err(budget(&f.span));
    }
    let mut states = vec![None; f.blocks.len()];
    let mut updates = vec![0u8; f.blocks.len()];
    let mut queued = vec![false; f.blocks.len()];
    let mut entry = vec![Value::Uninit; f.locals.len()];
    for (v, &c) in entry.iter_mut().zip(&f.contracts[..f.params.len()]) {
        *v = Value::from_contract(c);
    }
    states[0] = Some(entry);
    let mut queue = VecDeque::from([0]);
    queued[0] = true;
    while let Some(b) = queue.pop_front() {
        queued[b] = false;
        spend(fuel, 1 + f.locals.len(), &f.span)?;
        let mut state = states[b].clone().expect("queued reachable block");
        let mut eval = Eval {
            program: p,
            strict: false,
            fuel,
        };
        let edges = eval.block(f, b, &mut state)?;
        for (target, next) in edges {
            let changed = match &mut states[target] {
                None => {
                    states[target] = Some(next);
                    true
                }
                Some(old) => merge(
                    old,
                    &next,
                    &f.contracts,
                    f.blocks[target].widen && updates[target] >= WIDEN_AFTER,
                ),
            };
            if changed {
                updates[target] = updates[target].saturating_add(1);
                if !queued[target] {
                    queue.push_back(target);
                    queued[target] = true;
                }
            }
        }
    }
    for (b, state) in states.into_iter().enumerate() {
        if let Some(mut state) = state {
            spend(fuel, 1 + f.locals.len(), &f.span)?;
            Eval {
                program: p,
                strict: true,
                fuel,
            }
            .block(f, b, &mut state)?;
        }
    }
    Ok(())
}

fn merge(old: &mut State, next: &State, contracts: &[Contract], widen: bool) -> bool {
    let mut changed = false;
    for ((a, &b), c) in old.iter_mut().zip(next).zip(contracts) {
        let mut joined = a.join(b);
        if widen {
            let (before, after, bounds) = match (*a, &mut joined) {
                (Value::Int(x), Value::Int(y)) => (Some(x), Some(y), c.range),
                (Value::Optional { payload: x, .. }, Value::Optional { payload: y, .. }) => {
                    (x, y.as_mut(), c.ty.inner().and_then(Ty::bounds))
                }
                _ => (None, None, None),
            };
            if let (Some(before), Some(after), Some(allowed)) = (before, after, bounds) {
                if after.lo < before.lo {
                    after.lo = allowed.lo;
                }
                if after.hi > before.hi {
                    after.hi = allowed.hi;
                }
            }
        }
        changed |= *a != joined;
        *a = joined;
    }
    changed
}

struct Eval<'a> {
    program: &'a Program,
    strict: bool,
    fuel: &'a mut usize,
}

impl Eval<'_> {
    fn block(
        &mut self,
        f: &Function,
        b: usize,
        state: &mut State,
    ) -> Result<Vec<(usize, State)>, Diag> {
        for op in &f.blocks[b].ops {
            match op {
                Op::Set(i, expr) => {
                    let v = self.expr(expr, state)?;
                    state[*i] = self.fit(v, f.contracts[*i], &expr.span)?;
                }
                Op::Eval(expr) => {
                    self.expr(expr, state)?;
                }
            }
        }
        let edges = match &f.blocks[b].end {
            Term::Jump(target) if !self.strict => vec![(*target, state.clone())],
            Term::Branch(cond, y, n) => {
                let possible = self.expr(cond, state)?.truth();
                let mut edges = Vec::new();
                if !self.strict {
                    for (truth, flag, target) in [(true, TRUE, y), (false, FALSE, n)] {
                        if possible & flag != 0
                            && let Some(next) = refine(cond, state, truth)
                        {
                            edges.push((*target, next));
                        }
                    }
                }
                edges
            }
            Term::Return(Some(expr)) => {
                let v = self.expr(expr, state)?;
                self.fit(v, f.return_contract, &expr.span)?;
                Vec::new()
            }
            Term::Unreachable if self.strict && f.missing_return == Some(b) => {
                return Err(Diag::new(
                    "E301",
                    f.span.clone(),
                    format!("a reachable path does not return `{}`", f.ret),
                ));
            }
            _ => Vec::new(),
        };
        Ok(edges)
    }

    fn fit(&self, value: Value, c: Contract, span: &Span) -> Result<Value, Diag> {
        match (value, c.range) {
            (Value::Int(got), Some(expected)) if !expected.covers(got) => {
                if self.strict {
                    require(c.ty, expected, got, span)?;
                }
                // Invalid predecessors will fail replay. Using the contract
                // here keeps speculative states finite without proving them safe.
                Ok(Value::Int(expected))
            }
            _ => Ok(value),
        }
    }

    fn check_buffer(&self, state: &State, buffer: Buffer, span: &Span) -> Result<(), Diag> {
        if self.strict && matches!(state[buffer.local], Value::Uninit) {
            return Err(Diag::new(
                "E302",
                span.clone(),
                "buffer is not definitely initialized",
            ));
        }
        Ok(())
    }

    fn expr(&mut self, e: &Expr, state: &State) -> Result<Value, Diag> {
        spend(self.fuel, 1, &e.span)?;
        let result = match &e.kind {
            Kind::Int(n) => Value::Int(Interval::one(*n as i128)),
            Kind::Bool(b) => Value::Bool(if *b { TRUE } else { FALSE }),
            Kind::Float(_) | Kind::Text(_) => Value::Other,
            Kind::ZeroBytes | Kind::ArrayNew => Value::Other,
            Kind::ArrayLen(array) | Kind::ArrayDrop(array, _) | Kind::TextFromUtf8(array, _) => {
                self.check_buffer(state, *array, &e.span)?;
                Value::from_ty(e.ty)
            }
            Kind::ArgAt { index, .. } => {
                self.expr(index, state)?;
                Value::from_ty(e.ty)
            }
            Kind::ArrayPush(array, value) => {
                self.check_buffer(state, *array, &e.span)?;
                self.expr(value, state)?;
                Value::Bool(BOTH)
            }
            Kind::ArrayFill(element, _) => {
                self.expr(element, state)?;
                Value::Other
            }
            Kind::ArrayGet(array, index) | Kind::ArraySet(array, index, _) => {
                self.check_buffer(state, *array, &e.span)?;
                self.expr(index, state)?;
                if let Kind::ArraySet(_, _, value) = &e.kind {
                    self.expr(value, state)?;
                }
                Value::from_ty(e.ty)
            }
            Kind::WriteBytes(buffer) | Kind::BorrowBytes(buffer) => {
                self.check_buffer(state, *buffer, &e.span)?;
                Value::from_ty(e.ty)
            }
            Kind::FileOpen(path, create) => {
                self.check_buffer(state, *path, &e.span)?;
                self.expr(create, state)?;
                Value::Optional {
                    presence: BOTH,
                    payload: Some(Interval {
                        lo: 0,
                        hi: i128::from(u64::from(u32::MAX)),
                    }),
                }
            }
            Kind::ProcessRun { executable, args } => {
                self.expr(executable, state)?;
                self.check_buffer(state, *args, &e.span)?;
                Value::from_ty(e.ty)
            }
            Kind::FileTransfer {
                fd,
                buffer,
                offset,
                count,
                ..
            } => {
                self.expr(fd, state)?;
                self.check_buffer(state, *buffer, &e.span)?;
                self.expr(offset, state)?;
                let hi = match self.expr(count, state)? {
                    Value::Int(count) => count.hi.min(i128::from(buffer.len)),
                    _ => i128::from(buffer.len),
                };
                Value::Optional {
                    presence: BOTH,
                    payload: Some(Interval { lo: 0, hi }),
                }
            }
            Kind::FileClose(fd) => {
                self.expr(fd, state)?;
                Value::Bool(BOTH)
            }
            Kind::ReadBytes(buffer) => {
                self.check_buffer(state, *buffer, &e.span)?;
                Value::Optional {
                    presence: BOTH,
                    payload: Some(Interval {
                        lo: 0,
                        hi: i128::from(buffer.len),
                    }),
                }
            }
            Kind::BufferByte(buffer, index) | Kind::BufferSet(buffer, index, _) => {
                self.check_buffer(state, *buffer, &e.span)?;
                self.expr(index, state)?;
                if let Kind::BufferSet(_, _, value) = &e.kind {
                    self.expr(value, state)?;
                }
                Value::from_ty(e.ty)
            }
            Kind::TextLen(text) => {
                self.expr(text, state)?;
                Value::from_ty(e.ty)
            }
            Kind::TextByte(text, index) => {
                self.expr(text, state)?;
                self.expr(index, state)?;
                Value::from_ty(e.ty)
            }
            Kind::Local(i) | Kind::MoveLocal(i) | Kind::DropLocal(i, _) => match state[*i] {
                Value::Uninit if self.strict => {
                    return Err(Diag::new(
                        "E302",
                        e.span.clone(),
                        "local is not definitely initialized",
                    ));
                }
                Value::Uninit => Value::from_ty(e.ty),
                v => v,
            },
            Kind::Call(i, args) => {
                let callee = &self.program.functions[*i];
                for (arg, &c) in args.iter().zip(&callee.contracts) {
                    let value = self.expr(arg, state)?;
                    self.fit(value, c, &arg.span)?;
                }
                Value::from_contract(callee.return_contract)
            }
            Kind::Record(fields) => {
                for field in fields {
                    self.expr(field, state)?;
                }
                Value::Other
            }
            Kind::Field(record, _) => {
                self.expr(record, state)?;
                Value::from_ty(e.ty)
            }
            Kind::Print(parts) => {
                for part in parts {
                    self.expr(part, state)?;
                }
                Value::Other
            }
            Kind::Convert(arg) => self.expr(arg, state)?,
            Kind::None => Value::Optional {
                presence: FALSE,
                payload: None,
            },
            Kind::Some(arg) => {
                let payload = match self.expr(arg, state)? {
                    Value::Int(i) => Some(i),
                    _ => None,
                };
                Value::Optional {
                    presence: TRUE,
                    payload,
                }
            }
            Kind::IsSome(arg) => match self.expr(arg, state)? {
                Value::Optional { presence, .. } => Value::Bool(presence),
                _ => Value::Bool(BOTH),
            },
            Kind::Payload(arg) => match self.expr(arg, state)? {
                Value::Optional {
                    presence: TRUE,
                    payload,
                } => payload.map_or(Value::Other, Value::Int),
                _ if self.strict => {
                    return Err(Diag::new(
                        "E306",
                        e.span.clone(),
                        "could not prove the optional value is present",
                    ));
                }
                _ => Value::from_ty(e.ty),
            },
            Kind::Checked(op, a, b) => match (self.expr(a, state)?, self.expr(b, state)?) {
                (Value::Int(x), Value::Int(y)) => {
                    let repr = a.ty.bounds().expect("checked integer operand");
                    let absent = matches!(op, Bin::Div | Bin::Rem)
                        && (y == Interval::one(0)
                            || (repr.lo < 0
                                && x == Interval::one(repr.lo)
                                && y == Interval::one(-1)));
                    if absent {
                        Value::Optional {
                            presence: FALSE,
                            payload: None,
                        }
                    } else if let Ok(result) = integer_op(*op, x, y, a.ty) {
                        if repr.covers(result) {
                            Value::Optional {
                                presence: TRUE,
                                payload: Some(result),
                            }
                        } else {
                            let payload = Interval {
                                lo: repr.lo.max(result.lo),
                                hi: repr.hi.min(result.hi),
                            };
                            if payload.lo > payload.hi {
                                Value::Optional {
                                    presence: FALSE,
                                    payload: None,
                                }
                            } else {
                                Value::Optional {
                                    presence: BOTH,
                                    payload: Some(payload),
                                }
                            }
                        }
                    } else {
                        Value::Optional {
                            presence: BOTH,
                            payload: Some(repr),
                        }
                    }
                }
                _ => Value::from_ty(e.ty),
            },
            Kind::Unary(op, x) => match (op, self.expr(x, state)?) {
                (Un::Not, Value::Bool(v)) => Value::Bool(((v & TRUE) >> 1) | ((v & FALSE) << 1)),
                (Un::Neg, Value::Int(i)) => Value::Int(Interval {
                    lo: -i.hi,
                    hi: -i.lo,
                }),
                (Un::BitNot, Value::Int(i)) => {
                    let tb = e.ty.bounds().expect("integer");
                    let f = |x: i128| if tb.lo < 0 { !x } else { tb.hi ^ x };
                    Value::Int(Interval {
                        lo: f(i.hi),
                        hi: f(i.lo),
                    })
                }
                _ => Value::Other,
            },
            Kind::Binary(op @ (Bin::And | Bin::Or), a, b) => {
                let lhs = self.expr(a, state)?.truth();
                let on = if *op == Bin::And { TRUE } else { FALSE };
                let mut result = lhs & (BOTH ^ on);
                if lhs & on != 0 {
                    spend(self.fuel, 1 + state.len(), &e.span)?;
                    if let Some(guard) = refine(a, state, on == TRUE) {
                        result |= self.expr(b, &guard)?.truth();
                    }
                }
                Value::Bool(result)
            }
            Kind::Binary(op, a, b) => {
                let l = self.expr(a, state)?;
                let r = self.expr(b, state)?;
                match (l, r) {
                    (Value::Int(l), Value::Int(r)) if compare(*op, l, r).is_some() => {
                        Value::Bool(compare(*op, l, r).expect("comparison"))
                    }
                    (Value::Int(l), Value::Int(r)) => match integer_op(*op, l, r, e.ty) {
                        Ok(i) => Value::Int(i),
                        Err(message) if self.strict => {
                            return Err(Diag::new("E303", e.span.clone(), message));
                        }
                        Err(_) => Value::from_ty(e.ty),
                    },
                    (Value::Bool(l), Value::Bool(r)) => {
                        let eq = (if l & r != 0 { TRUE } else { 0 })
                            | (if (l & TRUE != 0 && r & FALSE != 0)
                                || (l & FALSE != 0 && r & TRUE != 0)
                            {
                                FALSE
                            } else {
                                0
                            });
                        Value::Bool(if *op == Bin::Eq {
                            eq
                        } else {
                            ((eq & TRUE) >> 1) | ((eq & FALSE) << 1)
                        })
                    }
                    _ => Value::from_ty(e.ty),
                }
            }
            Kind::Select(c, a, b) => {
                let flags = self.expr(c, state)?.truth();
                let mut merged = None;
                for (flag, expr) in [(TRUE, a), (FALSE, b)] {
                    if flags & flag != 0 {
                        spend(self.fuel, 1 + state.len(), &e.span)?;
                        if let Some(guard) = refine(c, state, flag == TRUE) {
                            let v = self.expr(expr, &guard)?;
                            merged = Some(merged.map_or(v, |current: Value| current.join(v)));
                        }
                    }
                }
                merged.unwrap_or_else(|| Value::from_ty(e.ty))
            }
        };
        self.fit(result, e.ty.into(), &e.span)
    }
}

fn budget(span: &Span) -> Diag {
    Diag::new(
        "E304",
        span.clone(),
        "safety could not be proven within the analysis budget; split the function or simplify control flow",
    )
}

fn spend(fuel: &mut usize, n: usize, span: &Span) -> Result<(), Diag> {
    *fuel = fuel.checked_sub(n).ok_or_else(|| budget(span))?;
    Ok(())
}

pub fn require(ty: Ty, expected: Interval, got: Interval, span: &Span) -> Result<(), Diag> {
    if expected.covers(got) {
        return Ok(());
    }
    let signed = matches!(ty, Ty::Int { signed: true, .. }) || got.lo < 0;
    let suggestion = [8, 16, 32, 64]
        .into_iter()
        .map(|bits| Ty::Int { signed, bits })
        .find(|t| *t != ty && t.bounds().is_some_and(|i| i.covers(got)));
    let help = if ty.bounds().is_some_and(|i| i.covers(got)) {
        "; tighten the guard or widen the declared constraint".into()
    } else if let Some(t) = suggestion {
        format!("; suggested type: {t}")
    } else {
        "; constrain the operands or split the calculation; no supported integer type fits".into()
    };
    Err(Diag::new(
        "E305",
        span.clone(),
        format!(
            "`{ty}` expected range: {}..{}; calculated result: {got}{help}",
            expected.lo, expected.hi
        ),
    ))
}

pub fn integer_op(op: Bin, a: Interval, b: Interval, ty: Ty) -> Result<Interval, String> {
    use Bin::*;
    let bounds = ty.bounds().expect("integer arithmetic");
    let pair = |f: fn(i128, i128) -> i128| {
        let values = [f(a.lo, b.lo), f(a.lo, b.hi), f(a.hi, b.lo), f(a.hi, b.hi)];
        // Only a nonnegative u64 product can exceed i128 for supported operands.
        if values.contains(&i128::MAX) {
            return Err(
                "calculated result exceeds the supported integer range; constrain the operands"
                    .into(),
            );
        }
        Ok(Interval {
            lo: *values.iter().min().expect("four corners"),
            hi: *values.iter().max().expect("four corners"),
        })
    };
    match op {
        Add => Ok(Interval {
            lo: a.lo + b.lo,
            hi: a.hi + b.hi,
        }),
        Sub => Ok(Interval {
            lo: a.lo - b.hi,
            hi: a.hi - b.lo,
        }),
        Mul => pair(i128::saturating_mul),
        Div | Rem => {
            if b.contains(0) {
                return Err(format!(
                    "divisor may be zero (calculated range: {b}); guard against zero"
                ));
            }
            if bounds.lo < 0 && a.contains(bounds.lo) && b.contains(-1) {
                return Err(format!(
                    "signed minimum {} with divisor -1 is not supported; guard against that pair",
                    bounds.lo
                ));
            }
            if op == Div {
                pair(|x, y| x / y)
            } else if a.lo == a.hi && b.lo == b.hi {
                Ok(Interval::one(a.lo % b.lo))
            } else {
                let m = b.lo.abs().max(b.hi.abs()) - 1;
                Ok(Interval {
                    lo: a.lo.min(0).max(-m),
                    hi: a.hi.max(0).min(m),
                })
            }
        }
        Shl | Shr => {
            let Ty::Int { bits, .. } = ty else {
                unreachable!()
            };
            if b.lo < 0 || b.hi >= i128::from(bits) {
                return Err(format!(
                    "shift count must be 0..{}; calculated range: {b}",
                    bits - 1
                ));
            }
            if op == Shl {
                pair(|x, y| x << y)
            } else {
                pair(|x, y| x >> y)
            }
        }
        BitAnd | BitOr | BitXor if a.lo == a.hi && b.lo == b.hi => Ok(Interval::one(match op {
            BitAnd => a.lo & b.lo,
            BitOr => a.lo | b.lo,
            _ => a.lo ^ b.lo,
        })),
        BitAnd if a.lo >= 0 || b.lo >= 0 => Ok(Interval {
            lo: 0,
            hi: [a, b]
                .into_iter()
                .filter(|i| i.lo >= 0)
                .map(|i| i.hi)
                .min()
                .expect("nonnegative operand"),
        }),
        BitOr | BitXor if a == Interval::one(0) => Ok(b),
        BitOr | BitXor if b == Interval::one(0) => Ok(a),
        BitOr | BitXor if a.lo >= 0 && b.lo >= 0 => {
            // Neither operation can introduce a bit above the highest bit
            // either operand can set; neither changes a clear sign bit.
            let top = a.hi.max(b.hi) as u64;
            let hi = (1i128 << (u64::BITS - top.leading_zeros())) - 1;
            Ok(Interval {
                lo: if op == BitOr { a.lo.max(b.lo) } else { 0 },
                hi,
            })
        }
        BitAnd | BitOr | BitXor => Ok(bounds),
        _ => Err("unsupported integer operation".into()),
    }
}

fn compare(op: Bin, a: Interval, b: Interval) -> Option<u8> {
    use Bin::*;
    let (yes, no) = match op {
        Lt => (a.hi < b.lo, a.lo >= b.hi),
        Le => (a.hi <= b.lo, a.lo > b.hi),
        Gt => return compare(Lt, b, a),
        Ge => return compare(Le, b, a),
        Eq => (a == b && a.lo == a.hi, a.hi < b.lo || a.lo > b.hi),
        Ne => return compare(Eq, a, b).map(|x| ((x & TRUE) >> 1) | ((x & FALSE) << 1)),
        _ => return None,
    };
    Some(if yes {
        TRUE
    } else if no {
        FALSE
    } else {
        BOTH
    })
}

fn refine(expr: &Expr, state: &State, truth: bool) -> Option<State> {
    let mut next = state.clone();
    assume(expr, &mut next, truth).then_some(next)
}

fn assume(expr: &Expr, state: &mut State, truth: bool) -> bool {
    use Bin::*;
    match &expr.kind {
        Kind::Bool(b) => *b == truth,
        Kind::Local(i) if expr.ty == Ty::Bool => {
            let flag = if truth { TRUE } else { FALSE };
            if let Value::Bool(b) = state[*i] {
                state[*i] = Value::Bool(b & flag);
                b & flag != 0
            } else {
                true
            }
        }
        Kind::Unary(Un::Not, a) => assume(a, state, !truth),
        Kind::IsSome(a) => {
            let Kind::Local(i) = a.kind else { return true };
            let Value::Optional { presence, payload } = state[i] else {
                return true;
            };
            let known = presence & if truth { TRUE } else { FALSE };
            state[i] = Value::Optional {
                presence: known,
                payload: if truth { payload } else { None },
            };
            known != 0
        }
        Kind::Binary(And, a, b) if truth => assume(a, state, true) && assume(b, state, true),
        Kind::Binary(Or, a, b) if !truth => assume(a, state, false) && assume(b, state, false),
        Kind::Binary(op @ (Lt | Le | Gt | Ge | Eq | Ne), a, b) => {
            let relation = if truth {
                *op
            } else {
                match op {
                    Lt => Ge,
                    Le => Gt,
                    Gt => Le,
                    Ge => Lt,
                    Eq => Ne,
                    _ => Eq,
                }
            };
            let reverse = match relation {
                Lt => Gt,
                Le => Ge,
                Gt => Lt,
                Ge => Le,
                r => r,
            };
            constrain(a, b, relation, state) && constrain(b, a, reverse, state)
        }
        _ => true,
    }
}

fn constrain(target: &Expr, against: &Expr, relation: Bin, state: &mut State) -> bool {
    let Kind::Local(i) = target.kind else {
        return true;
    };
    let Value::Int(old) = state[i] else {
        return true;
    };
    let rhs = match &against.kind {
        Kind::Int(n)
            if against
                .ty
                .bounds()
                .is_some_and(|bounds| bounds.contains(*n as i128)) =>
        {
            Interval::one(*n as i128)
        }
        Kind::Local(j) => match state[*j] {
            Value::Int(i) => i,
            _ => return true,
        },
        _ => return true,
    };
    use Bin::*;
    let (mut lo, mut hi) = (old.lo, old.hi);
    match relation {
        Lt => hi = hi.min(rhs.hi - 1),
        Le => hi = hi.min(rhs.hi),
        Gt => lo = lo.max(rhs.lo + 1),
        Ge => lo = lo.max(rhs.lo),
        Eq => {
            lo = lo.max(rhs.lo);
            hi = hi.min(rhs.hi);
        }
        Ne if rhs.lo == rhs.hi => {
            if lo == rhs.lo {
                lo += 1;
            } else if hi == rhs.hi {
                hi -= 1;
            }
        }
        _ => {}
    }
    state[i] = Value::Int(Interval { lo, hi });
    lo <= hi
}
