use crate::{
    ir::{Expr, Kind, Op, Ty},
    syntax::Bin,
};

pub(super) struct Products<'a> {
    pub destinations: [usize; 2],
    pub results: [Ty; 2],
    pub lanes: [[&'a Expr; 2]; 2],
    pub bits: u8,
}

// Adjacent independent, already verified integer products. Only local or
// literal reads are permitted. Moving the second pair of reads before the
// first store therefore cannot move an observable effect or trap.
pub(super) fn products<'a>(first: &'a Op, second: &'a Op) -> Option<Products<'a>> {
    let (Op::Set(d0, x), Op::Set(d1, y)) = (first, second) else {
        return None;
    };
    let (Kind::Binary(Bin::Mul, a, b), Kind::Binary(Bin::Mul, c, d)) = (&x.kind, &y.kind) else {
        return None;
    };
    let (Ty::Int { bits, .. }, Ty::Int { bits: other, .. }) = (x.ty, y.ty) else {
        return None;
    };
    if d0 == d1
        || bits != other
        || ![a, b, c, d]
            .iter()
            .all(|e| matches!(e.kind, Kind::Int(_) | Kind::Local(_)))
        || [c, d]
            .iter()
            .any(|e| matches!(e.kind, Kind::Local(i) if i == *d0))
    {
        return None;
    }
    Some(Products {
        destinations: [*d0, *d1],
        results: [x.ty, y.ty],
        lanes: [[a, c], [b, d]],
        bits,
    })
}
