"""Check JSONTestSuite and toml-test against fresh Tick conformance binaries."""
import argparse
from tempfile import TemporaryDirectory
from collections import Counter
from datetime import datetime, time
from pathlib import Path
import json
import math
import tomllib
import subprocess

def match(actual, expected):
    if type(actual) is not type(expected):
        return False
    if isinstance(expected, list):
        return len(actual) == len(expected) and all(match(a, e) for a,e in zip(actual, expected))
    if isinstance(expected, dict):
        if (isinstance(expected.get('type'), str) and expected['type'] == actual.get('type')
                and isinstance(actual.get('value'), str)):
            a, e = actual['value'], expected['value']
            if expected['type'] == 'float':
                a, e = float(a), float(e)
                return (math.isnan(a) and math.isnan(e)) or a == e
            if expected['type'] in ('datetime', 'datetime-local', 'time-local'):
                parse = time.fromisoformat if expected['type'] == 'time-local' else datetime.fromisoformat
                return parse(a) == parse(e)
            return a == e
        return actual.keys() == expected.keys() and all(match(actual[k], expected[k]) for k in expected)
    return actual == expected


def run(probe, path, *args):
    result = subprocess.run([probe, path, *args], capture_output=True, timeout=10)
    if result.returncode not in (0, 1):
        raise RuntimeError(path, result.returncode, result.stderr)
    return result.stdout if not result.returncode else None


def check_json(probe, suite):
    counts = Counter()
    for path in sorted((suite / 'test_parsing').glob('*.json')):
        data = run(probe, path)
        expected = path.name[0]
        if expected == 'i':
            counts['optional accepted' if data is not None else 'optional rejected'] += 1
        elif (expected == 'y') != (data is not None):
            raise AssertionError(path)
        elif data is not None:
            if json.loads(path.read_bytes()) != json.loads(data):
                raise AssertionError(path)
            counts['valid round trips'] += 1
        else:
            counts['invalid'] += 1
    print('JSON', dict(counts), flush=True)
    if counts['valid round trips'] != 95 or counts['invalid'] != 188 or sum(counts.values()) != 318:
        raise RuntimeError('missing JSON corpus')


def check_toml(probe, corpus, output):
    counts = Counter()
    for relative in (corpus / 'files-toml-1.0.0').read_text().splitlines():
        if not relative.endswith('.toml'):
            continue
        path = corpus / relative
        data = run(probe, path)
        if relative.startswith('valid/'):
            reference = path.with_suffix('.json')
            expected = json.loads(reference.read_bytes())
            if data is None or not match(json.loads(data), expected):
                raise AssertionError(path, data)
            encoded = run(probe, reference, 'encode')
            if encoded is None:
                raise AssertionError(reference)
            tomllib.loads(encoded.decode())
            output.write_bytes(encoded)
            repeated = run(probe, output)
            if repeated is None or not match(json.loads(repeated), expected):
                raise AssertionError(path, encoded)
            counts['valid round trips'] += 1
        elif data is not None:
            raise AssertionError(path)
        else:
            counts['invalid'] += 1
    print('TOML', dict(counts))
    if counts['valid round trips'] != 208 or counts['invalid'] != 509:
        raise RuntimeError('missing TOML corpus')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('binaries', type=Path)
    parser.add_argument('corpora', type=Path)
    args = parser.parse_args()
    check_json(args.binaries / 'json', args.corpora / 'JSONTestSuite')
    with TemporaryDirectory() as directory:
        check_toml(args.binaries / 'toml', args.corpora / 'toml-test' / 'tests',
                   Path(directory) / 'encoded.toml')
