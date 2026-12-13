"""Independent arithmetic and ownership lemmas for native AMD64. Research only."""
from z3 import And, If, Ints, Not, Solver, sat, unsat


def check(name, pre, post, mutant):
    # Every query gets a fresh solver. Exercise both the premise and a
    # satisfiable weakened rule so an inconsistent model cannot pass.
    for query, expected in [(pre, sat), (And(pre, Not(post)), unsat),
                            (And(mutant, Not(post)), sat)]:
        s = Solver()
        s.set(timeout=5000)
        s.add(query)
        actual = s.check()
        if actual != expected:
            raise AssertionError((name, expected, actual, s))
    print(name, "sat / unsat / sat")


limit = 2**63 - 1
n, cap, stride, index, size, offset, count = Ints("n cap stride index size offset count")
layout = And(stride > 0, stride <= 65535 * 8, cap >= n, n >= 0, cap * stride <= limit)
check("initialized prefix", And(layout, index >= 0, index < n),
      And(index * stride >= 0, (index + 1) * stride <= n * stride,
          (index + 1) * stride <= limit), And(layout, index == n))
grown = If(cap == 0, 1, 2 * cap)
check("reallocation", And(layout, n == cap, cap * stride <= limit // 2),
      And(grown > n, grown * stride <= limit), And(layout, n == cap))
check("pop", And(layout, n > 0), And((n - 1) * stride >= 0, n * stride <= cap * stride),
      layout)
span = And(size >= 0, size <= limit, offset >= 0, count >= 0)
check("host slice", And(span, offset <= size, count <= size - offset),
      And(offset <= size, offset + count <= size),
      And(span, count <= size, offset <= size))
check("text header", And(n >= 0, n <= limit - 8), n + 8 <= limit,
      And(n >= 0, n <= limit))
check("argv sentinel", And(layout, stride == 16), (n + 2) * 8 <= limit, layout)
# Owned staging must outlive release even when writing back the same value.
owners, staged, copies = Ints("owners staged copies")
check("self replacement", And(owners > 0, staged == owners + 1), staged - 1 >= 1,
      And(owners > 0, staged == owners))
check("managed fill", And(owners >= 1, n >= 1, copies == n - 1),
      owners + copies - n == owners - 1, And(owners >= 1, n >= 1, copies == n))
