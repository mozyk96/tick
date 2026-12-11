//! Tick-level, post-verification optimizations. Floating-point expressions and
//! calls are deliberately not evaluated by the optimizer.
use crate::ir::{Expr, Interval, Kind, Op, Program, Term};
use crate::syntax::{Bin, Un};
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Constant {
    Int(u128),
    Bool(bool),
}

impl Constant {
    fn of(e: &Expr) -> Option<Self> {
        match e.kind {
            Kind::Int(n) => Some(Self::Int(n)),
            Kind::Bool(b) => Some(Self::Bool(b)),
            _ => None,
        }
    }

    fn kind(self) -> Kind {
        match self {
            Self::Int(n) => Kind::Int(n),
            Self::Bool(b) => Kind::Bool(b),
        }
    }
}

pub fn run(program: &mut Program) {
    for f in &mut program.functions {
        for block in &mut f.blocks {
            let mut known = HashMap::new();
            for op in &mut block.ops {
                match op {
                    Op::Set(i, e) => {
                        fold(e, &known);
                        if let Some(c) = Constant::of(e) {
                            known.insert(*i, c);
                        } else {
                            known.remove(i);
                        }
                    }
                    Op::Eval(e) => fold(e, &known),
                }
            }
            block
                .ops
                .retain(|op| !matches!(op, Op::Eval(e) if Constant::of(e).is_some()));
            match &mut block.end {
                Term::Branch(e, yes, no) => {
                    fold(e, &known);
                    if let Kind::Bool(c) = e.kind {
                        block.end = Term::Jump(if c { *yes } else { *no });
                    }
                }
                Term::Return(Some(e)) => fold(e, &known),
                _ => {}
            }
        }
        let mut reachable = vec![false; f.blocks.len()];
        let mut work = vec![0];
        while let Some(i) = work.pop() {
            if std::mem::replace(&mut reachable[i], true) {
                continue;
            }
            match f.blocks[i].end {
                Term::Jump(n) => work.push(n),
                Term::Branch(_, y, n) => work.extend([y, n]),
                _ => {}
            }
        }
        // Keep stable block identifiers; only empty dead blocks survive.
        for (block, live) in f.blocks.iter_mut().zip(reachable) {
            if !live {
                block.ops.clear();
                block.end = Term::Unreachable;
            }
        }
    }
}

fn fold(e: &mut Expr, known: &HashMap<usize, Constant>) {
    let replace = match &mut e.kind {
        Kind::Local(i) => known.get(i).copied().map(Constant::kind),
        Kind::Call(_, args) => {
            for a in args {
                fold(a, known);
            }
            None
        }
        Kind::Print(parts) => {
            for part in parts {
                fold(part, known);
            }
            None
        }
        Kind::Some(a) | Kind::IsSome(a) | Kind::Payload(a) => {
            fold(a, known);
            None
        }
        Kind::Checked(_, a, b) => {
            fold(a, known);
            fold(b, known);
            None
        }
        Kind::Convert(a) => {
            fold(a, known);
            match Constant::of(a) {
                Some(Constant::Int(n)) if e.ty.bounds().is_some_and(|b| b.contains(n as i128)) => {
                    Some(Kind::Int(n))
                }
                _ => None,
            }
        }
        Kind::Unary(op, a) => {
            fold(a, known);
            match (*op, Constant::of(a)) {
                (Un::Not, Some(Constant::Bool(b))) => Some(Kind::Bool(!b)),
                (Un::Neg, Some(Constant::Int(n))) => (n as i128)
                    .checked_neg()
                    .filter(|&x| e.ty.bounds().is_some_and(|b| b.contains(x)))
                    .map(|x| Kind::Int(x as u128)),
                _ => None,
            }
        }
        Kind::Select(c, a, b) => {
            fold(c, known);
            if let Kind::Bool(t) = c.kind {
                let live = if t { a } else { b };
                fold(live, known);
                Some(std::mem::replace(&mut live.kind, Kind::Bool(false)))
            } else {
                fold(a, known);
                fold(b, known);
                None
            }
        }
        Kind::Binary(op, a, b) => {
            fold(a, known);
            if matches!(
                (*op, &a.kind),
                (Bin::And, Kind::Bool(false)) | (Bin::Or, Kind::Bool(true))
            ) {
                Constant::of(a).map(Constant::kind)
            } else {
                fold(b, known);
                binary(*op, a, b)
            }
        }
        _ => None,
    };
    if let Some(kind) = replace {
        e.kind = kind;
    }
}

fn binary(op: Bin, a: &Expr, b: &Expr) -> Option<Kind> {
    use Bin::*;
    match (Constant::of(a)?, Constant::of(b)?) {
        (Constant::Int(x), Constant::Int(y)) => {
            let (x, y) = (x as i128, y as i128);
            let bounds = a.ty.bounds()?;
            if !bounds.contains(x) || !bounds.contains(y) {
                return None;
            }
            match op {
                Eq => Some(Kind::Bool(x == y)),
                Ne => Some(Kind::Bool(x != y)),
                Lt => Some(Kind::Bool(x < y)),
                Le => Some(Kind::Bool(x <= y)),
                Gt => Some(Kind::Bool(x > y)),
                Ge => Some(Kind::Bool(x >= y)),
                _ => {
                    let r = crate::range::integer_op(op, Interval::one(x), Interval::one(y), a.ty)
                        .ok()?;
                    (r.lo == r.hi && bounds.covers(r)).then_some(Kind::Int(r.lo as u128))
                }
            }
        }
        (Constant::Bool(x), Constant::Bool(y)) => match op {
            Eq => Some(Kind::Bool(x == y)),
            Ne => Some(Kind::Bool(x != y)),
            And => Some(Kind::Bool(x && y)),
            Or => Some(Kind::Bool(x || y)),
            _ => None,
        },
        _ => None,
    }
}
