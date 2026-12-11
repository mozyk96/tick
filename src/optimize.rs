//! Tick-level, post-verification optimizations. Floating-point expressions and
//! calls are deliberately not evaluated by the optimizer.
use crate::ir::{Block, Expr, Function, Interval, Kind, Op, Program, Term, Ty};
use crate::syntax::{Bin, Un};
use crate::technology::{Report, Technologies, Technology};
use std::collections::HashMap;

const LIVENESS_WORK_LIMIT: usize = 1_000_000;

#[derive(Clone, Copy, PartialEq, Eq)]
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

pub fn run(program: &mut Program, selected: Technologies, report: &mut Report) {
    let mut folder = Folder {
        constants: selected.contains(Technology::Fold),
        constant_pass: Technology::Fold,
        math: selected.contains(Technology::Math),
        report,
    };
    let rewrite = folder.constants || folder.math;
    for f in &mut program.functions {
        if selected.contains(Technology::Sccp) {
            if let Some(incoming) = conditional_constants(f) {
                let mut sccp = Folder {
                    constants: true,
                    constant_pass: Technology::Sccp,
                    math: false,
                    report: folder.report,
                };
                for (block, facts) in f.blocks.iter_mut().zip(incoming) {
                    if let Some(facts) = facts {
                        sccp.block(block, facts);
                    }
                }
            } else {
                folder
                    .report
                    .skip(Technology::Sccp, "dataflow budget exceeded");
            }
        }
        if rewrite {
            for block in &mut f.blocks {
                folder.block(block, HashMap::new());
            }
        }
        if !selected.contains(Technology::Dce) {
            continue;
        }
        let before = f.blocks.iter().map(|b| b.ops.len()).sum::<usize>();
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
            if !live && (!block.ops.is_empty() || !matches!(block.end, Term::Unreachable)) {
                block.ops.clear();
                block.end = Term::Unreachable;
                folder.report.add(Technology::Dce, 1);
            }
        }
        // Count liveness eliminations separately from dead blocks.
        if !eliminate_dead_ops(&mut f.blocks, &reachable, f.locals.len()) {
            folder
                .report
                .skip(Technology::Dce, "liveness budget exceeded");
        }
        folder.report.add(
            Technology::Dce,
            before - f.blocks.iter().map(|b| b.ops.len()).sum::<usize>(),
        );
    }
    if selected.contains(Technology::PruneFunctions) {
        let before = program.functions.len();
        retain_called_functions(program);
        folder
            .report
            .add(Technology::PruneFunctions, before - program.functions.len());
    }
}

type Facts = HashMap<usize, Constant>;

// Executability plus a sparse local -> constant map. Unlike SSA SCCP, mutable
// locals can be overwritten inside each block; at joins only agreement survives.
// Inputs lose facts monotonically, and an edge is never made non-executable
// once considered. Rewrite only after the worklist reaches its fixed point.
fn conditional_constants(f: &Function) -> Option<Vec<Option<Facts>>> {
    if f.blocks.len().saturating_mul(f.locals.len() + 1) > LIVENESS_WORK_LIMIT {
        return None;
    }
    let mut in_facts = vec![None; f.blocks.len()];
    in_facts[0] = Some(Facts::new());
    let mut work = vec![0];
    let mut queued = vec![false; f.blocks.len()];
    let mut fuel = LIVENESS_WORK_LIMIT;
    while let Some(i) = work.pop() {
        queued[i] = false;
        let block = &f.blocks[i];
        fuel = fuel.checked_sub(1 + f.locals.len() + block.ops.len())?;
        let mut known = in_facts[i].clone()?;
        for op in &block.ops {
            if let Op::Set(local, e) = op {
                let value = evaluate(e, &known, &mut fuel)?;
                set_fact(&mut known, *local, value);
            }
        }
        let successors = match &block.end {
            Term::Jump(target) => [Some(*target), None],
            Term::Branch(e, yes, no) => match evaluate(e, &known, &mut fuel)? {
                Some(Constant::Bool(true)) => [Some(*yes), None],
                Some(Constant::Bool(false)) => [Some(*no), None],
                _ => [Some(*yes), Some(*no)],
            },
            _ => [None, None],
        };
        for target in successors.into_iter().flatten() {
            let changed = if let Some(previous) = &mut in_facts[target] {
                let count = previous.len();
                previous.retain(|key, value| known.get(key) == Some(value));
                previous.len() != count
            } else {
                in_facts[target] = Some(known.clone());
                true
            };
            if changed && !std::mem::replace(&mut queued[target], true) {
                work.push(target);
            }
        }
    }
    Some(in_facts)
}

fn set_fact(known: &mut Facts, local: usize, value: Option<Constant>) {
    if let Some(value) = value {
        known.insert(local, value);
    } else {
        known.remove(&local);
    }
}

// Outer None means budget exhaustion. The inner None is a nonconstant value.
fn evaluate(e: &Expr, known: &Facts, fuel: &mut usize) -> Option<Option<Constant>> {
    *fuel = fuel.checked_sub(1)?;
    Some(match &e.kind {
        Kind::Local(i) => known.get(i).copied(),
        Kind::Unary(op, a) => match (op, evaluate(a, known, fuel)?) {
            (Un::Not, Some(Constant::Bool(v))) => Some(Constant::Bool(!v)),
            (Un::Neg, Some(Constant::Int(v))) => (v as i128).checked_neg()
                .filter(|&n| e.ty.bounds().is_some_and(|b| b.contains(n)))
                .map(|n| Constant::Int(n as u128)),
            _ => None,
        },
        Kind::Convert(a) => evaluate(a, known, fuel)?.filter(|c| {
            matches!(*c, Constant::Int(v) if e.ty.bounds().is_some_and(|b| b.contains(v as i128)))
        }),
        Kind::Binary(op, a, b) => {
            let left = evaluate(a, known, fuel)?;
            if matches!((op, left), (Bin::And, Some(Constant::Bool(false))) | (Bin::Or, Some(Constant::Bool(true)))) {
                left
            } else if let (Some(left), Some(right)) = (left, evaluate(b, known, fuel)?) {
                match binary(*op, left, right, a.ty) {
                    Some(Kind::Int(n)) => Some(Constant::Int(n)),
                    Some(Kind::Bool(b)) => Some(Constant::Bool(b)),
                    _ => None,
                }
            } else { None }
        }
        Kind::Select(c, a, b) => match evaluate(c, known, fuel)? {
            Some(Constant::Bool(flag)) => evaluate(if flag { a } else { b }, known, fuel)?,
            _ => None,
        },
        _ => Constant::of(e),
    })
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
            Kind::TextFromUtf8(_, validator) => visit(validator),
            Kind::ArgAt {
                index, validate, ..
            } => {
                visit(validate);
                expr(index, visit);
            }
            Kind::Print(parts) | Kind::Record(parts) => {
                for part in parts {
                    expr(part, visit);
                }
            }
            Kind::TextLen(a)
            | Kind::Convert(a)
            | Kind::Some(a)
            | Kind::IsSome(a)
            | Kind::Payload(a)
            | Kind::BufferByte(_, a)
            | Kind::ArrayGet(_, a)
            | Kind::ArrayFill(a, _)
            | Kind::ArrayPush(_, a)
            | Kind::Field(a, _)
            | Kind::Unary(_, a) => expr(a, visit),
            Kind::Checked(_, a, b)
            | Kind::Binary(_, a, b)
            | Kind::TextByte(a, b)
            | Kind::BufferSet(_, a, b)
            | Kind::ArraySet(_, a, b) => {
                expr(a, visit);
                expr(b, visit);
            }
            Kind::FileOpen(_, a) | Kind::FileClose(a) | Kind::ProcessRun { executable: a, .. } => {
                expr(a, visit)
            }
            Kind::FileTransfer {
                fd, offset, count, ..
            } => {
                expr(fd, visit);
                expr(offset, visit);
                expr(count, visit);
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
            | Kind::MoveLocal(_)
            | Kind::DropLocal(..)
            | Kind::None
            | Kind::ZeroBytes
            | Kind::ArrayNew
            | Kind::ArrayLen(_)
            | Kind::ArrayDrop(..)
            | Kind::WriteBytes(_)
            | Kind::BorrowBytes(_)
            | Kind::ReadBytes(_) => {}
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

fn eliminate_dead_ops(blocks: &mut [Block], reachable: &[bool], locals: usize) -> bool {
    if blocks.len().saturating_mul(locals + 1) > LIVENESS_WORK_LIMIT {
        return false;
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
            return false;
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
    true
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
        Kind::Call(..)
        | Kind::Print(_)
        | Kind::BufferSet(..)
        | Kind::ArraySet(..)
        | Kind::ArrayPush(..)
        | Kind::ArrayDrop(..)
        | Kind::DropLocal(..)
        | Kind::TextFromUtf8(..)
        | Kind::ArgAt { .. }
        | Kind::WriteBytes(_)
        | Kind::ReadBytes(_)
        | Kind::FileOpen(..)
        | Kind::FileTransfer { .. }
        | Kind::FileClose(_)
        | Kind::ProcessRun { .. } => true,
        Kind::Record(fields) => fields.iter().any(has_effect),
        Kind::TextLen(arg)
        | Kind::Convert(arg)
        | Kind::Some(arg)
        | Kind::IsSome(arg)
        | Kind::Payload(arg)
        | Kind::BufferByte(_, arg)
        | Kind::ArrayGet(_, arg)
        | Kind::ArrayFill(arg, _)
        | Kind::Unary(_, arg)
        | Kind::Field(arg, _) => has_effect(arg),
        Kind::Checked(_, lhs, rhs) | Kind::Binary(_, lhs, rhs) | Kind::TextByte(lhs, rhs) => {
            has_effect(lhs) || has_effect(rhs)
        }
        Kind::Select(cond, yes, no) => has_effect(cond) || has_effect(yes) || has_effect(no),
        Kind::Int(_)
        | Kind::Float(_)
        | Kind::Bool(_)
        | Kind::Text(_)
        | Kind::Local(_)
        | Kind::MoveLocal(_)
        | Kind::None
        | Kind::ZeroBytes
        | Kind::ArrayNew
        | Kind::ArrayLen(_)
        | Kind::BorrowBytes(_) => false,
    }
}

fn mark_reads(expr: &Expr, live: &mut [bool]) {
    match &expr.kind {
        Kind::WriteBytes(buffer)
        | Kind::ReadBytes(buffer)
        | Kind::BorrowBytes(buffer)
        | Kind::ArrayLen(buffer)
        | Kind::ArrayDrop(buffer, _)
        | Kind::TextFromUtf8(buffer, _) => live[buffer.local] = true,
        Kind::FileOpen(buffer, create) => {
            live[buffer.local] = true;
            mark_reads(create, live);
        }
        Kind::FileTransfer {
            fd,
            buffer,
            offset,
            count,
            ..
        } => {
            live[buffer.local] = true;
            mark_reads(fd, live);
            mark_reads(offset, live);
            mark_reads(count, live);
        }
        Kind::FileClose(fd) => mark_reads(fd, live),
        Kind::ProcessRun { executable, args } => {
            live[args.local] = true;
            mark_reads(executable, live);
        }
        Kind::ArgAt {
            index, count, argv, ..
        } => {
            live[*count] = true;
            live[*argv] = true;
            mark_reads(index, live);
        }
        Kind::ArrayPush(buffer, value) => {
            live[buffer.local] = true;
            mark_reads(value, live);
        }
        Kind::BufferByte(buffer, index)
        | Kind::BufferSet(buffer, index, _)
        | Kind::ArrayGet(buffer, index)
        | Kind::ArraySet(buffer, index, _) => {
            live[buffer.local] = true;
            mark_reads(index, live);
            if let Kind::BufferSet(_, _, value) | Kind::ArraySet(_, _, value) = &expr.kind {
                mark_reads(value, live);
            }
        }
        Kind::Local(local) | Kind::MoveLocal(local) | Kind::DropLocal(local, _) => {
            live[*local] = true
        }
        Kind::Call(_, args) | Kind::Print(args) | Kind::Record(args) => {
            for arg in args {
                mark_reads(arg, live);
            }
        }
        Kind::TextLen(arg)
        | Kind::Convert(arg)
        | Kind::Some(arg)
        | Kind::IsSome(arg)
        | Kind::Payload(arg)
        | Kind::ArrayFill(arg, _)
        | Kind::Unary(_, arg)
        | Kind::Field(arg, _) => mark_reads(arg, live),
        Kind::Checked(_, lhs, rhs) | Kind::Binary(_, lhs, rhs) | Kind::TextByte(lhs, rhs) => {
            mark_reads(lhs, live);
            mark_reads(rhs, live);
        }
        Kind::Select(cond, yes, no) => {
            mark_reads(cond, live);
            mark_reads(yes, live);
            mark_reads(no, live);
        }
        Kind::Int(_)
        | Kind::Float(_)
        | Kind::Bool(_)
        | Kind::Text(_)
        | Kind::None
        | Kind::ZeroBytes
        | Kind::ArrayNew => {}
    }
}

struct Folder<'a> {
    constants: bool,
    constant_pass: Technology,
    math: bool,
    report: &'a mut Report,
}

impl Folder<'_> {
    fn block(&mut self, block: &mut Block, mut known: Facts) {
        for op in &mut block.ops {
            match op {
                Op::Set(local, e) => {
                    self.fold(e, &known);
                    set_fact(&mut known, *local, Constant::of(e));
                }
                Op::Eval(e) => self.fold(e, &known),
            }
        }
        match &mut block.end {
            Term::Branch(e, yes, no) => {
                self.fold(e, &known);
                if self.constants
                    && let Kind::Bool(c) = e.kind
                {
                    block.end = Term::Jump(if c { *yes } else { *no });
                    self.report.add(self.constant_pass, 1);
                }
            }
            Term::Return(Some(e)) => self.fold(e, &known),
            _ => {}
        }
    }

    fn fold(&mut self, e: &mut Expr, known: &HashMap<usize, Constant>) {
        let replace = match &mut e.kind {
            Kind::Local(i) if self.constants => known.get(i).copied().map(Constant::kind),
            Kind::Call(_, args) => {
                for a in args {
                    self.fold(a, known);
                }
                None
            }
            Kind::Print(parts) | Kind::Record(parts) => {
                for part in parts {
                    self.fold(part, known);
                }
                None
            }
            Kind::Some(a)
            | Kind::IsSome(a)
            | Kind::Payload(a)
            | Kind::TextLen(a)
            | Kind::Field(a, _)
            | Kind::BufferByte(_, a)
            | Kind::ArrayGet(_, a)
            | Kind::ArrayFill(a, _) => {
                self.fold(a, known);
                None
            }
            Kind::Checked(_, a, b)
            | Kind::TextByte(a, b)
            | Kind::BufferSet(_, a, b)
            | Kind::ArraySet(_, a, b) => {
                self.fold(a, known);
                self.fold(b, known);
                None
            }
            Kind::Convert(a) => {
                self.fold(a, known);
                match Constant::of(a) {
                    Some(Constant::Int(n))
                        if self.constants
                            && e.ty.bounds().is_some_and(|b| b.contains(n as i128)) =>
                    {
                        Some(Kind::Int(n))
                    }
                    _ => None,
                }
            }
            Kind::Unary(op, a) => {
                self.fold(a, known);
                if !self.constants {
                    return;
                }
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
                self.fold(c, known);
                if self.constants
                    && let Kind::Bool(t) = c.kind
                {
                    let live = if t { a } else { b };
                    self.fold(live, known);
                    Some(std::mem::replace(&mut live.kind, Kind::Bool(false)))
                } else {
                    self.fold(a, known);
                    self.fold(b, known);
                    None
                }
            }
            Kind::Binary(op, a, b) => {
                self.fold(a, known);
                if self.constants
                    && matches!(
                        (*op, &a.kind),
                        (Bin::And, Kind::Bool(false)) | (Bin::Or, Kind::Bool(true))
                    )
                {
                    Constant::of(a).map(Constant::kind)
                } else {
                    self.fold(b, known);
                    let folded = if self.constants
                        && let (Some(x), Some(y)) = (Constant::of(a), Constant::of(b))
                    {
                        binary(*op, x, y, a.ty)
                    } else {
                        None
                    };
                    if let Some(kind) = folded {
                        Some(kind)
                    } else if self.math {
                        let original = *op;
                        let kind = simplify_integer(op, a, b);
                        if kind.is_some() || *op != original {
                            self.report.add(Technology::Math, 1);
                        }
                        if let Some(kind) = kind {
                            e.kind = kind;
                        }
                        return;
                    } else {
                        None
                    }
                }
            }
            _ => None,
        };
        if let Some(kind) = replace {
            e.kind = kind;
            self.report.add(self.constant_pass, 1);
        }
    }
}

fn simplify_integer(op: &mut Bin, a: &mut Expr, b: &mut Expr) -> Option<Kind> {
    let Ty::Int { bits, signed } = a.ty else {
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
        (Bin::Div | Bin::Rem, n)
            if !signed && n.is_power_of_two() && n.trailing_zeros() < u32::from(bits) =>
        {
            if *op == Bin::Div {
                *op = Bin::Shr;
                b.kind = Kind::Int(u128::from(n.trailing_zeros()));
            } else {
                *op = Bin::BitAnd;
                b.kind = Kind::Int(n - 1);
            }
            None
        }
        _ => None,
    }
}

fn binary(op: Bin, a: Constant, b: Constant, ty: Ty) -> Option<Kind> {
    use Bin::*;
    match (a, b) {
        (Constant::Int(x), Constant::Int(y)) => {
            let (x, y) = (x as i128, y as i128);
            let bounds = ty.bounds()?;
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
                    let r = crate::range::integer_op(op, Interval::one(x), Interval::one(y), ty)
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
        run(
            &mut program,
            Technologies::legacy(true),
            &mut Report::default(),
        );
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
