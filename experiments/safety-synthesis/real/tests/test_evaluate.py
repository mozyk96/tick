from dataclasses import replace
import unittest

from ctok import Binary, Num, tokenize
from evaluate import FACTS, check, synthesize, variants
from extract import expr_to_dict
from semantics import GENERIC_RULE, Task, generic_theorem_smt2, run_smt2


def example():
    return Task.from_dict({
        "id": "sample", "project": "fixture", "file": "a.c", "line": 1,
        "write": True, "source_group": "fixture/a.c", "split": "discovery",
        "facts": dict.fromkeys(FACTS, True), "provenance": {},
        **{f"{name}_{bound}": value for name, value in (
            ("size", 5), ("offset", 4), ("width", 1),
        ) for bound in ("lo", "hi", "const")},
    })


class RealEvaluationTests(unittest.TestCase):
    def test_independent_implications(self):
        proof = generic_theorem_smt2()
        self.assertEqual(run_smt2(proof)[1].splitlines(), ["unsat", "unsat"])
        # A satisfiable second obligation must not inherit the first contradiction.
        control = proof.replace("(and (not guard) (not fault))", "guard")
        self.assertEqual(run_smt2(control)[1].splitlines(), ["unsat", "sat"])

    def test_source_integer_and_line_continuation(self):
        tokens, _ = tokenize("#define EMPTY \\\n1\nint a = 0xffUL;\n")
        self.assertEqual([(t.text, t.line) for t in tokens if t.kind == "num"], [("0xff", 3)])

    def test_combined_mutation_and_missing_facts(self):
        base, index, span, combined, missing = variants(example(), 0)
        self.assertEqual(check(base, GENERIC_RULE)["label"], "safe")
        self.assertEqual(check(index, GENERIC_RULE)["label"], "unsafe")
        self.assertEqual(check(span, GENERIC_RULE)["label"], "unsafe")
        bad = check(combined, GENERIC_RULE)
        self.assertEqual(bad["label"], "unsafe")
        self.assertEqual(bad["all_violations"], ["bounds", "dead", "permission"])
        self.assertEqual(check(missing, GENERIC_RULE)["label"], "unknown")
        self.assertTrue(all(t.source_group == base.source_group and t.split == base.split
                            for t in (index, span, combined, missing)))

    def test_empty_context_is_unknown(self):
        empty = replace(example(), conditions=((expr_to_dict(Binary("==", Num(0), Num(1))), True),))
        result = check(empty, GENERIC_RULE)
        self.assertEqual(result["smt_context"]["status"], "empty")
        self.assertEqual(result["label"], "unknown")

    def test_cegis_refines_to_certified_grammar_rule(self):
        rule, log = synthesize(example())
        self.assertEqual(set(rule), set(GENERIC_RULE))
        self.assertTrue(any("false_accept_witness" in event for event in log))


if __name__ == "__main__":
    unittest.main()
