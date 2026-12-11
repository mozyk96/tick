//! Tick-level, post-verification optimizations. Floating-point expressions and
//! calls are deliberately not evaluated by the optimizer.
use crate::ir::{Block, Expr, Function, Interval, Kind, Op, Program, Term, Ty};
use crate::syntax::{Bin, Un};
use std::collections::HashMap;

const LIVENESS_WORK_LIMIT: usize = 1_000_000;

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
        for (block, &live) in f.blocks.iter_mut().zip(&reachable) {
            if !live {
                block.ops.clear();
                block.end = Term::Unreachable;
            }
        }
        eliminate_dead_ops(&mut f.blocks, &reachable, f.locals.len());
    }
    retain_called_functions(program);
}

fn retain_called_functions(program: &mut Program) {
    let mut live = vec![false; program.functions.len()];
    let mut work = vec![program.entry];
    while let Some(i) = work.pop() {
        if !std::mem::replace(&mut live[i], true) {
            visit_calls(&mut program.functions[i], |callee| work.push(*callee));
        }
    }
    let mut ids = vec![0; live.len()];
    let mut next = 0;
    for (id, keep) in live.iter().enumerate() {
        if *keep {
            ids[id] = next;
            next += 1;
        }
    }
    let mut index = 0;
    program.functions.retain(|_| {
        let keep = live[index];
        index += 1;
        keep
    });
    program.entry = ids[program.entry];
    for function in &mut program.functions {
        visit_calls(function, |id| *id = ids[*id]);
    }
}

fn visit_calls(function: &mut Function, mut visit: impl FnMut(&mut usize)) {
    fn expr(e: &mut Expr, visit: &mut impl FnMut(&mut usize)) {
        match &mut e.kind {
            Kind::Call(callee, args) => {
                visit(callee);
                for arg in args {
                    expr(arg, visit);
                }
            }
            Kind::Print(parts) => {
                for part in parts {
                    expr(part, visit);
                }
            }
            Kind::Convert(a)
            | Kind::Some(a)
            | Kind::IsSome(a)
            | Kind::Payload(a)
            | Kind::Unary(_, a) => expr(a, visit),
            Kind::Checked(_, a, b) | Kind::Binary(_, a, b) => {
                expr(a, visit);
                expr(b, visit);
            }
            Kind::Select(c, a, b) => {
                expr(c, visit);
                expr(a, visit);
                expr(b, visit);
            }
            Kind::Int(_)
            | Kind::Float(_)
            | Kind::Bool(_)
            | Kind::Text(_)
            | Kind::Local(_)
            | Kind::None => {}
        }
    }
    for block in &mut function.blocks {
        for op in &mut block.ops {
            match op {
                Op::Set(_, e) | Op::Eval(e) => expr(e, &mut visit),
            }
        }
        match &mut block.end {
            Term::Branch(e, _, _) | Term::Return(Some(e)) => expr(e, &mut visit),
            _ => {}
        }
    }
}

fn eliminate_dead_ops(blocks: &mut [Block], reachable: &[bool], locals: usize) {
    if blocks.len().saturating_mul(locals + 1) > LIVENESS_WORK_LIMIT {
        return;
    }
    let mut predecessors = vec![Vec::new(); blocks.len()];
    for (i, block) in blocks.iter().enumerate() {
        match block.end {
            Term::Jump(target) => predecessors[target].push(i),
            Term::Branch(_, yes, no) => {
                predecessors[yes].push(i);
                predecessors[no].push(i);
            }
            _ => {}
        }
    }

    let mut live_in = vec![vec![false; locals]; blocks.len()];
    let mut live = vec![false; locals];
    let mut queued = reachable.to_vec();
    let mut work: Vec<_> = (0..blocks.len()).filter(|&i| reachable[i]).collect();
    let mut fuel = LIVENESS_WORK_LIMIT;
    while let Some(i) = work.pop() {
        queued[i] = false;
        let block = &blocks[i];
        // Large cyclic dependencies can take many revisits. Only rewrite
        // after convergence; a budget miss leaves the folded CFG intact.
        let Some(remaining) = fuel.checked_sub(1 + locals + block.ops.len()) else {
            return;
        };
        fuel = remaining;
        live_at_terminator(&block.end, &live_in, &mut live);
        for op in block.ops.iter().rev() {
            keep_op(op, &mut live);
        }
        if live_in[i] != live {
            live_in[i].copy_from_slice(&live);
            for &pred in &predecessors[i] {
                if !std::mem::replace(&mut queued[pred], true) {
                    work.push(pred);
                }
            }
        }
    }

    for (block, &reachable) in blocks.iter_mut().zip(reachable) {
        if reachable {
            live_at_terminator(&block.end, &live_in, &mut live);
            // Retain in execution order after testing liveness backwards.
            block.ops.reverse();
            block.ops.retain(|op| keep_op(op, &mut live));
            block.ops.reverse();
        }
    }
}

fn live_at_terminator(term: &Term, live_in: &[Vec<bool>], live: &mut [bool]) {
    match term {
        Term::Jump(target) => live.copy_from_slice(&live_in[*target]),
        Term::Branch(condition, yes, no) => {
            for ((dst, y), n) in live.iter_mut().zip(&live_in[*yes]).zip(&live_in[*no]) {
                *dst = *y || *n;
            }
            mark_reads(condition, live);
        }
        Term::Return(value) => {
            live.fill(false);
            if let Some(value) = value {
                mark_reads(value, live);
            }
        }
        Term::Unreachable => live.fill(false),
    }
}

fn keep_op(op: &Op, live: &mut [bool]) -> bool {
    let (used, expr) = match op {
        Op::Set(local, expr) => (std::mem::take(&mut live[*local]), expr),
        Op::Eval(expr) => (false, expr),
    };
    // A dead, pure computation does not make its operands live. Kill the
    // destination before marking reads, since the RHS can use its old value.
    let keep = used || has_effect(expr);
    if keep {
        mark_reads(expr, live);
    }
    keep
}

fn has_effect(expr: &Expr) -> bool {
    // Integer operations and unwrapping have already been safety-checked.
    // A call can print or fail to return, even when its result is unused.
    match &expr.kind {
        Kind::Call(..) | Kind::Print(_) => true,
        Kind::Convert(arg)
        | Kind::Some(arg)
        | Kind::IsSome(arg)
        | Kind::Payload(arg)
        | Kind::Unary(_, arg) => has_effect(arg),
        Kind::Checked(_, lhs, rhs) | Kind::Binary(_, lhs, rhs) => {
            has_effect(lhs) || has_effect(rhs)
        }
        Kind::Select(cond, yes, no) => has_effect(cond) || has_effect(yes) || has_effect(no),
        Kind::Int(_)
        | Kind::Float(_)
        | Kind::Bool(_)
        | Kind::Text(_)
        | Kind::Local(_)
        | Kind::None => false,
    }
}

fn mark_reads(expr: &Expr, live: &mut [bool]) {
    match &expr.kind {
        Kind::Local(local) => live[*local] = true,
        Kind::Call(_, args) | Kind::Print(args) => {
            for arg in args {
                mark_reads(arg, live);
            }
        }
        Kind::Convert(arg)
        | Kind::Some(arg)
        | Kind::IsSome(arg)
        | Kind::Payload(arg)
        | Kind::Unary(_, arg) => mark_reads(arg, live),
        Kind::Checked(_, lhs, rhs) | Kind::Binary(_, lhs, rhs) => {
            mark_reads(lhs, live);
            mark_reads(rhs, live);
        }
        Kind::Select(cond, yes, no) => {
            mark_reads(cond, live);
            mark_reads(yes, live);
            mark_reads(no, live);
        }
        Kind::Int(_) | Kind::Float(_) | Kind::Bool(_) | Kind::Text(_) | Kind::None => {}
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
                binary(*op, a, b).or_else(|| simplify_integer(op, a, b))
            }
        }
        _ => None,
    };
    if let Some(kind) = replace {
        e.kind = kind;
    }
}

fn simplify_integer(op: &mut Bin, a: &mut Expr, b: &mut Expr) -> Option<Kind> {
    let Ty::Int { bits, .. } = a.ty else {
        return None;
    };
    let Kind::Int(n) = b.kind else { return None };
    match (*op, n) {
        // Only a literal is discarded; evaluating the left expression remains observable.
        (Bin::Add | Bin::Sub | Bin::BitOr | Bin::BitXor | Bin::Shl | Bin::Shr, 0)
        | (Bin::Mul | Bin::Div, 1) => Some(std::mem::replace(&mut a.kind, Kind::Bool(false))),
        (Bin::Mul, n) if n.is_power_of_two() && n.trailing_zeros() < u32::from(bits) => {
            // The original multiplication was proved in range. Its equivalent
            // shift has an in-range constant count and the same exact result.
            *op = Bin::Shl;
            b.kind = Kind::Int(u128::from(n.trailing_zeros()));
            None
        }
        _ => None,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn optimize(source: &str) -> Program {
        let mut program = crate::analyze(source).unwrap();
        run(&mut program);
        program
    }

    #[test]
    fn removes_overwritten_stores_and_dead_chains_across_blocks() {
        let program = optimize(
            r#"
            fn main() { print(pick(true, 1, 2)) }
            fn pick(flag: bool, a: u8, b: u8): u8 {
                let mut value: u8 = a
                let unused: u8 = a
                value = b
                if flag {
                    let also_unused: u8 = unused | 1
                    value = a
                }
                return value
            }
            "#,
        );
        let function = program.functions.iter().find(|f| f.name == "pick").unwrap();
        let stores: Vec<_> = function
            .blocks
            .iter()
            .flat_map(|block| &block.ops)
            .filter_map(|op| match op {
                Op::Set(local, expr) => Some((*local, &expr.kind)),
                _ => None,
            })
            .collect();
        assert!(matches!(
            stores.as_slice(),
            [(3, Kind::Local(2)), (3, Kind::Local(1))]
        ));
    }

    #[test]
    fn keeps_values_live_through_a_loop_backedge() {
        let program = optimize(
            r#"
            fn main() {
                let mut value: u8 = 0
                let mut unused: u8 = 0
                while value < 3 {
                    unused = unused | 1
                    value += 1
                }
                print(value)
            }
            "#,
        );
        let ops: Vec<_> = program.functions[program.entry]
            .blocks
            .iter()
            .flat_map(|block| &block.ops)
            .collect();
        assert!(matches!(
            ops.as_slice(),
            [Op::Set(0, _), Op::Set(0, _), Op::Eval(_)]
        ));
    }

    #[test]
    fn preserves_effects_in_unused_expressions_and_prunes_unreachable_effects() {
        let program = optimize(
            r#"
            fn main() { exercise(true, 1) }
            fn side(value: u8): u8 {
                print(value)
                return value
            }
            fn exercise(flag: bool, value: u8) {
                let input: u8 = value
                let unused: u8 = if flag { side(input) } else { 0 }
                value | 1
                if false {
                    print("unreachable")
                }
                print("reachable")
            }
            "#,
        );
        let function = program
            .functions
            .iter()
            .find(|f| f.name == "exercise")
            .unwrap();
        let ops: Vec<_> = function
            .blocks
            .iter()
            .flat_map(|block| &block.ops)
            .collect();
        assert!(matches!(
            ops.as_slice(),
            [Op::Set(2, _), Op::Set(3, expr), Op::Eval(print)] if
                matches!(&expr.kind, Kind::Select(_, yes, _) if matches!(yes.kind, Kind::Call(..)))
                    && matches!(print.kind, Kind::Print(_))
        ));
        assert!(
            function
                .blocks
                .iter()
                .any(|b| matches!(b.end, Term::Unreachable))
        );
    }
}
