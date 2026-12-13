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

# A product is a partition of its word slots. Each text field consumes
# both pointer and length. The optional tag precedes the whole partition.
word, words, tag, prior, width = Ints("word words tag prior width")
partition = And(words > 0, words <= 65535, prior >= 0, word >= prior,
                width >= 0, word + width <= words, tag >= 0, tag <= 1)
check("aggregate projection", And(partition, index >= 0, index + 2 <= width),
      And(tag + word + index >= tag + prior, tag + word + index + 2 <= tag + words),
      And(partition, index >= 0, index < width))
# Equal total widths do not imply compatible argument and result layouts.
ptr_src, ptr_dst = Ints("ptr_src ptr_dst")
slots = And(ptr_src >= 0, ptr_src + 2 <= words, ptr_dst >= 0, ptr_dst + 2 <= words)
check("text slot identity", And(slots, ptr_src == ptr_dst, index == ptr_dst),
      index == ptr_src, And(slots, index == ptr_dst))
# A zero service argument count never requires a non-null argv. Otherwise
# the pair is inherited from the same activation and indexes full pointers.
argc, allocated = Ints("argc allocated")
vector = And(argc >= 0, argc <= 2**31 - 1, allocated >= 0, index >= 0, index < argc)
check("forwarded argv", And(vector, allocated >= 8 * argc),
      And(8 * (index + 1) <= allocated, 8 * (index + 1) <= limit), vector)
# The native stack grows down. Outgoing arguments occupy the low end
# of the rounded frame, disjoint from permanent locals and scratch space.
high, outgoing, frame = Ints("high outgoing frame")
stack = And(high >= 0, outgoing >= 0, frame >= 0, frame % 16 == 0, frame <= 2**31-1)
check("outgoing separation", And(stack, frame >= high + outgoing),
      -frame + outgoing <= -high, And(stack, frame >= high, frame >= outgoing))
