import unittest
from dataclasses import replace

from model import State, Task, fault, states, tasks
from run import mutate
from search import examine, solve


class PilotTests(unittest.TestCase):
    def test_reference_rejects_invalid_accesses(self):
        state = State(4, 2, 0, 2, 2, 3, True, True, True)
        self.assertIsNone(fault(state, False, 16))
        self.assertEqual(fault(replace(state, size=1), False, 16), "bounds")
        self.assertEqual(fault(replace(state, base=15, alignment=1), False, 16), "address")
        self.assertEqual(fault(replace(state, base=5), False, 16), "alignment")
        self.assertEqual(fault(replace(state, live=False), False, 16), "dead")
        self.assertEqual(fault(replace(state, provenance=False), False, 16), "provenance")
        self.assertEqual(fault(replace(state, permission=False), False, 16), "permission")
        self.assertEqual(fault(replace(state, initialized=1), False, 16), "uninitialized")
        self.assertIsNone(fault(replace(state, initialized=0), True, 16))

    def test_certifies_only_exact_rules(self):
        task = Task("test", False, 1, 3, 2, 2)
        domain = tuple(states(task))
        _, errors = examine((), task.write, task.limit, domain)
        self.assertGreater(errors["false_accept"], 0)
        for method in ("enumerate", "cegis", "heuristic", "learned"):
            with self.subTest(method=method):
                result = solve(task, method, 1 << 11, 4)
                self.assertEqual(result["status"], "bounded-exact")
                self.assertEqual(examine(result["guard"], task.write, task.limit, domain),
                                 (None, {}))

    def test_mutations_are_labeled_by_reference(self):
        matrix = list(tasks())
        self.assertEqual(len(matrix), 100)
        self.assertEqual(len({task.name for task in matrix}), 100)
        for task in matrix:
            for pair in mutate(task):
                self.assertIsNone(fault(State(**pair["original"]), task.write, task.limit))
                self.assertEqual(fault(State(**pair["mutation"]), task.write, task.limit),
                                 pair["fault"])


if __name__ == "__main__":
    unittest.main()
