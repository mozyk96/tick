#!/usr/bin/env python3
"""Run the native compiler integration suite.

Usage: python3 tests/run_tests.py [name-filter...]

Set TICK to the compiler executable to exercise (default: build/tick).
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import test_beta2  # noqa: E402
import test_compiler
import test_native  # noqa: E402
from harness import Suite  # noqa: E402


def main():
    suite = Suite()
    suite.tests = test_native.suite.tests + test_beta2.suite.tests + test_compiler.suite.tests
    return suite.main(sys.argv)


if __name__ == "__main__":
    sys.exit(main())
