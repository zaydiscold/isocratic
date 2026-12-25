"""Read wasm-ld's map, attributing each linked body exactly once."""
import collections, re, sys
from pathlib import Path

def functions(path):
    text = Path(path).read_text().split(' DATA\n')[0]
    for size, sym in re.findall(r'^ +- +\w+ +(\w+) +\S+:\((.*)\)$', text, re.M):
        name = sym.split('$')[1] if sym.startswith('blood$') else sym
        yield int(size, 16), name, sym

def package(name):
    if name.startswith('iso.') and '_' in name:
        return name.split('_')[0]
    if name.startswith('std.sort_core_'):
        return 'std.sort_core'
    if name.startswith(('std.', 'priv.')):
        return '.'.join(name.split('.')[:2])
    return 'runtime/web'

if __name__ == '__main__':
    a = list(functions(sys.argv[1]))
    groups = collections.Counter()
    for size, name, sym in a:
        groups[package(name)] += size
    print('bytes,functions,package')
    for key, size in groups.most_common():
        print(size, sum(package(name) == key for _, name, _ in a), key, sep=',')
    print('bytes,function')
    for size, name, symbol in sorted(a, reverse=True):
        print(size, symbol, sep=',')


def read_leb(raw, offset):
    n = 0
    for shift in range(0, 35, 7):
        b = raw[offset]
        offset += 1
        n |= (b & 127) << shift
        if b < 128:
            return n, offset
    raise ValueError("invalid section length")


def bodies(raw):
    offset = 8
    while offset < len(raw):
        kind = raw[offset]
        size, offset = read_leb(raw, offset + 1)
        if kind == 2:
            raise ValueError("expected a module without imports")
        if kind == 10:
            count, offset = read_leb(raw, offset)
            for _ in range(count):
                size, start = read_leb(raw, offset)
                yield size + start - offset
                offset = start + size
            return
        offset += size
