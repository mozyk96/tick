#!/usr/bin/env python3
"""Conservative preflight for compiler-generated x86-64 Tick kernel objects.

This deliberately narrow integer-only, closed-world subset is not objtool,
a proof of kernel ABI conformance, or a replacement for Kbuild/VM testing.
"""
import argparse
import os
import re
import struct
import subprocess
from pathlib import Path


class Reject(ValueError):
    pass


def command(*args):
    return subprocess.check_output(args, text=True, stderr=subprocess.STDOUT,
                                   env={**os.environ, 'LC_ALL': 'C'})


def baseline_gnu_property(note):
    """Recognize only the read-only GNU x86 baseline usage metadata."""
    if not note:
        return False
    offset = 0
    while offset < len(note):
        if len(note) - offset < 16:
            return False
        namesz, descsz, kind = struct.unpack_from('<III', note, offset)
        if (namesz, kind) != (4, 5) or note[offset + 12:offset + 16] != b'GNU\0':
            return False
        end = offset + 16 + descsz
        if descsz not in (16, 32) or end > len(note):
            return False
        seen = set()
        for pos in range(offset + 16, end, 16):
            prop, size, value, padding = struct.unpack_from('<IIII', note, pos)
            # GNU_PROPERTY_X86_FEATURE_2_USED (x86) and ISA_1_USED (baseline).
            if prop not in (0xc0010001, 0xc0010002) or prop in seen:
                return False
            if size != 4 or value != 1 or padding:
                return False
            seen.add(prop)
        offset = end
    return True


def sections(path):
    data = path.read_bytes()
    if len(data) < 64 or data[:6] != b'\x7fELF\x02\x01' or struct.unpack_from('<HH', data, 16) != (1, 62):
        raise Reject('expected little-endian AMD64 relocatable ELF')
    offset = struct.unpack_from('<Q', data, 40)[0]
    stride, count, names = struct.unpack_from('<HHH', data, 58)
    if stride != 64 or not 0 < names < count or offset + count * stride > len(data):
        raise Reject('invalid ELF section table')
    headers = [struct.unpack_from('<IIQQQQIIQQ', data, offset + i * stride) for i in range(count)]
    names_offset, names_size = headers[names][4:6]
    if names_offset + names_size > len(data):
        raise Reject('invalid ELF section names')
    strings = data[names_offset:names_offset + names_size]
    text_size = 0
    for name_at, kind, flags, _, start, size, *_ in headers:
        end = strings.find(b'\0', name_at)
        if end < 0:
            raise Reject('invalid ELF section name')
        name = strings[name_at:end].decode('ascii')
        if kind != 8 and start + size > len(data):
            raise Reject('invalid ELF section extent')
        if flags & 2:  # SHF_ALLOC
            if name == '.text' and flags == 6 and kind == 1:
                text_size = size
            elif size == 0 and name in ('.data', '.bss') and flags == 3 and kind in (1, 8):
                pass  # assemblers can emit empty default sections
            elif (name == '.note.gnu.property' and flags == 2 and kind == 7
                  and baseline_gnu_property(data[start:start + size])):
                pass  # GNU as may emit baseline ISA/feature usage notes
            elif name != '.rodata' or flags != 2 or kind != 1:
                raise Reject(f'unexpected allocatable section: {name}')
        elif name == '.note.GNU-stack' and flags & 4:
            raise Reject('executable stack requested')
    if not text_size:
        raise Reject('missing executable .text')
    return text_size


LABEL = re.compile(r'^\s*([0-9a-f]+) <([^>]+)>:$')
INSN = re.compile(r'^\s*([0-9a-f]+):\s+(\S+)(?:\s+(.*))?$')
RELOC = re.compile(r'^\s*([0-9a-f]+):\s+(R_X86_64_\w+)\s+(\S+)\s*$')
# Only the integer operations emitted by Tick's baseline, unoptimized x86-64
# library backend. Unknown instructions fail closed. No x87/SIMD, syscall,
# privileged instructions, indirect jumps or unmodeled stack operations.
INTEGER = re.compile(r'^(?:mov(?:abs|[bwlq]|z[bw][lq]|s[bwl][lq])?|lea|add|sub|and|or|xor|cmp|test|imul|mul|idiv|div|neg|not|inc|dec|shl|shr|sar|sal|rol|ror|cqto|cltd|cltq|cwtl|nop|nopl|nopw|ud2|leave|ret|push|call|jmp|j(?:a|ae|b|be|c|e|g|ge|l|le|na|nae|nb|nbe|nc|ne|ng|nge|nl|nle|no|np|ns|nz|o|p|pe|po|s|z)|set(?:a|ae|b|be|c|e|g|ge|l|le|ne|no|np|ns|nz|o|p|s|z)|cmov(?:a|ae|b|be|e|g|ge|l|le|ne|no|np|ns|o|p|s))$')
STACK = re.compile(r'(-?(?:0x[0-9a-f]+|[0-9]+))?\((%rbp|%rsp)([^)]*)\)')


def disassemble(path):
    functions = {}
    current = None
    for line in command('objdump', '-dr', '--no-show-raw-insn', '--disassemble-zeroes', '-j', '.text', str(path)).splitlines():
        label = LABEL.match(line)
        if label:
            current = int(label[1], 16)
            if current in functions:
                raise Reject('ambiguous function label')
            functions[current] = []
            continue
        reloc = RELOC.match(line)
        if reloc:
            if current is None or not functions[current] or functions[current][-1][3] is not None:
                raise Reject('unmodeled relocation')
            old = functions[current][-1]
            functions[current][-1] = (*old[:3], (int(reloc[1], 16), reloc[2], reloc[3]))
            continue
        instruction = INSN.match(line)
        if instruction:
            if current is None:
                raise Reject('instruction outside named function')
            functions[current].append((int(instruction[1], 16), instruction[2], instruction[3] or '', None))
        elif line.strip() and not ('file format' in line or line.startswith('Disassembly of section ')):
            raise Reject(f'unrecognized disassembly: {line.strip()}')
    if not functions or min(functions) != 0:
        raise Reject('missing function entry at .text start')
    return functions


def verify(path, max_frame, max_stack):
    text_size = sections(path)
    if command('nm', '-u', str(path)).strip():
        raise Reject('undefined symbol: kernel subset has no external calls or hosted runtime')
    names = {}
    for line in command('nm', '--defined-only', str(path)).splitlines():
        words = line.split(maxsplit=2)
        if len(words) == 3 and words[1] in ('T', 't'):
            names[words[2]] = int(words[0], 16)
    functions = disassemble(path)
    if set(names.values()) != set(functions):
        raise Reject('code symbols do not match function entries')
    frames, calls = {}, {}
    for start, body in functions.items():
        if len(body) < 5 or body[0][1:3] != ('push', '%rbp') or body[1][1:3] != ('mov', '%rsp,%rbp'):
            raise Reject('unmodeled function prologue')
        frame = re.fullmatch(r'\$(0x[0-9a-f]+|[0-9]+),%rsp', body[2][2])
        if body[2][1] != 'sub' or frame is None:
            raise Reject('unmodeled stack frame')
        frame = int(frame[1], 0)
        if frame > max_frame or frame % 16:
            raise Reject(f'frame exceeds limit or is misaligned: {frame} bytes at 0x{start:x}')
        frames[start] = frame + 16  # saved RBP and return address
        calls[start] = set()
        local_addresses = {item[0] for item in body}
        returns = {item[0] for item in body if item[1] == 'ret'}
        for index, (address, mnemonic, operands, reloc) in enumerate(body):
            if address >= text_size or not INTEGER.fullmatch(mnemonic) or re.search(r'%(?:[xyz]mm\d+|mm\d+|st\b|k\d+|cr\d+|dr\d+)', operands):
                raise Reject(f'non-integer instruction at 0x{address:x}: {mnemonic} {operands}')
            if index < 3:
                if reloc:
                    raise Reject('relocation in prologue')
                continue
            if mnemonic == 'push' or re.search(r'%(?:rsp|rbp)\b', STACK.sub('', operands)):
                raise Reject('red-zone or unmodeled stack access')
            for access in STACK.finditer(operands):
                disp = int(access[1] or '0', 0)
                base = access[2]
                if access[3] or (base == '%rsp' and not 0 <= disp < frame) or (base == '%rbp' and not (-frame <= disp < 0 or disp >= 16)):
                    raise Reject('red-zone or unmodeled stack access')
            if mnemonic == 'leave' and (index + 1 >= len(body) or body[index + 1][1] != 'ret'):
                raise Reject('unmodeled function epilogue')
            if mnemonic == 'ret' and (operands or body[index - 1][1] != 'leave'):
                raise Reject('unmodeled function return')
            if mnemonic == 'call' or mnemonic.startswith('j'):
                if operands.startswith('*'):
                    raise Reject('indirect control transfer')
                match = re.match(r'^([0-9a-f]+)(?:\s|$)', operands)
                if not match:
                    raise Reject('unmodeled control transfer')
                target = int(match[1], 16)
                if mnemonic == 'call':
                    if reloc:
                        symbol = re.fullmatch(r'(.+)-0x4', reloc[2])
                        if reloc[0] != address + 1 or reloc[1] != 'R_X86_64_PC32' or not symbol or symbol[1] not in names:
                            raise Reject('unmodeled call relocation')
                        target = names[symbol[1]]
                    if target not in functions:
                        raise Reject('call target is not a local function')
                    calls[start].add(target)
                elif reloc or target not in local_addresses or target in returns or target <= body[2][0]:
                    raise Reject('branch leaves function or enters prologue/return')
            elif reloc and (reloc[1] != 'R_X86_64_PC32' or not re.fullmatch(r'\.rodata(?:[+-]0x[0-9a-f]+)?', reloc[2])):
                raise Reject('unmodeled data relocation')
        if body[-1][1] not in ('ret', 'ud2', 'jmp'):
            raise Reject('function falls through into other code')

    active, memo = set(), {}
    def depth(start):
        if start in active:
            raise Reject('recursive call is not allowed in the bounded-stack profile')
        if start in memo:
            return memo[start]
        active.add(start)
        child = max((depth(callee) for callee in calls[start]), default=0)
        active.remove(start)
        memo[start] = frames[start] + child
        return memo[start]
    largest = max(depth(start) for start in functions)
    if largest > max_stack:
        raise Reject(f'combined call stack exceeds limit: {largest} bytes')
    return len(functions), largest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('object', type=Path)
    parser.add_argument('--max-frame', type=int, default=1024)
    parser.add_argument('--max-stack', type=int, default=2048)
    args = parser.parse_args()
    if args.max_frame < 0 or args.max_stack < 16:
        parser.error('invalid stack budget')
    try:
        count, peak = verify(args.object, args.max_frame, args.max_stack)
    except (Reject, OSError, ValueError, subprocess.CalledProcessError, RecursionError) as exc:
        print(f'kernel object preflight rejected: {exc}')
        return 1
    print(f'kernel object preflight passed: {count} functions, modeled stack {peak} bytes; Kbuild and VM validation still required')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
