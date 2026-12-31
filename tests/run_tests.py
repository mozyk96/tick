#!/usr/bin/env python3
"""Run the native compiler integration suite.

Usage: python3 tests/run_tests.py [name-filter...]

Set TICK to the compiler executable to exercise (default: build/tick).
"""

import sys

import test_beta2
import test_android
import test_compiler
import test_native
from harness import Suite


def main():
    suite = Suite()
    suite.tests = test_native.suite.tests + test_beta2.suite.tests + test_compiler.suite.tests + test_android.suite.tests
    return suite.main(sys.argv)


if __name__ == "__main__":
    sys.exit(main())
