import re
from itertools import combinations
from pathlib import Path


SOURCE = Path(__file__).resolve().parents[3] / "experiments/convert/src/inline.rs"
SPACE = b" \t\n\r\f"
TICK = b"`"
IDLE, BEFORE, AFTER, HIT = b"", b"before", b"after", b"hit"


def element_names():
    declaration = re.search(rb"(?ms)^elements!\((.*?)^\);", SOURCE.read_bytes())
    assert declaration, SOURCE
    names = re.findall(rb'"([^"]*)"', declaration[1])
    assert len(set(names)) == len(names)
    assert all(name.isalpha() and name.islower() for name in names)
    return names


def transition(mode, stems, paths, state, ch):
    if state == HIT:
        return HIT
    if state == BEFORE:
        return IDLE if ch == TICK else BEFORE
    if state == AFTER:
        return HIT if ch == TICK else AFTER
    if ch == b"<":
        return b"<"
    if state in stems:
        if ch == b">":
            return AFTER if mode == "R" else HIT
        if ch in SPACE:
            return HIT if mode == "P" else state
    nxt = state + ch
    return nxt if nxt in paths else IDLE


def reachable(mode, names):
    stems = {left + name for left in (b"<", b"</") for name in names}
    paths = {tag[:i] for tag in stems for i in range(1, len(tag) + 1)}
    states = [BEFORE if mode == "R" else IDLE]
    index = {states[0]: 0}
    rows = []
    for state in states:
        row = []
        for byte in range(256):
            nxt = transition(mode, stems, paths, state, bytes([byte]).lower())
            if nxt not in index:
                index[nxt] = len(states)
                states.append(nxt)
            row.append(index[nxt])
        rows.append(row)
    return rows, index[IDLE], index[HIT]


def minimize(rows, final):
    groups = [int(i == final) for i in range(len(rows))]
    while True:
        ids = {}
        refined = []
        for group, row in zip(groups, rows):
            key = group, tuple(groups[i] for i in row)
            refined.append(ids.setdefault(key, len(ids)))
        if refined == groups:
            break
        groups = refined
    representatives = [rows[groups.index(i)] for i in range(len(ids))]
    letters = {}
    for byte in range(256):
        col = bytes(groups[row[byte]] for row in representatives)
        assert all(col[groups[i]] == groups[row[byte]] for i, row in enumerate(rows))
        letters.setdefault(col, byte)
    assert max(letters.values()) < 128
    return groups, letters


def distinguishing_suffixes(n, final, letters):
    pairs = set(combinations(range(n), 2))
    known = {pair: b"" for pair in pairs if final in pair}
    while len(known) < len(pairs):
        found = {}
        for i, j in pairs - known.keys():
            for col, byte in letters.items():
                dst = tuple(sorted((col[i], col[j])))
                if dst in known:
                    found[i, j] = bytes([byte]) + known[dst]
                    break
        if not found:
            raise AssertionError(pairs - known.keys())
        known.update(found)
    return known


def append_byte(prior, letters):
    for step in letters:
        yield bytes(step[state] for state in prior)


def transformations(n, letters):
    queue = [bytes(range(n))]
    seen = set(queue)
    for prior in queue:
        for nxt in append_byte(prior, letters):
            if nxt not in seen:
                seen.add(nxt)
                queue.append(nxt)
    return seen


def exact_lengths(n, letters, maps, bits, expected):
    layer = {bytes(range(n))}
    covered, counts, strict = set(), [], []
    full_at, nested_at, stable_at, stable_size, six, seven = expected
    for length in range(stable_at + 1):
        covered.update(layer)
        counts.append(len(layer))
        following = {f for prior in layer for f in append_byte(prior, letters)}
        if layer == following:
            break
        strict.append(layer < following)
        layer = following
    else:
        raise AssertionError("exact-length sets did not stabilize")
    assert covered == maps and layer < maps
    widths = [(size - 1).bit_length() for size in counts]
    first, nested = widths.index(bits), strict.index(True)
    assert all(width == bits for width in widths[first:]) and all(strict[nested:])
    print("  counts_from_zero", *counts)
    print("  full_bits_from", first, "strict_until_fixed_from", nested, "fixed_from", length)
    assert (first, nested, length, len(layer)) == (full_at, nested_at, stable_at, stable_size)
    assert counts[6:8] == [six, seven]


def verify(mode, names, expected, lengths):
    rows, idle, final = reachable(mode, names)
    groups, letters = minimize(rows, final)
    idle, final = groups[idle], groups[final]
    n = len(set(groups))
    suffixes = distinguishing_suffixes(n, final, letters)
    depth = max(map(len, suffixes.values()))
    maps = transformations(n, letters)
    bits = (len(maps) - 1).bit_length()
    print(
        mode, "trie", len(rows), "minimal", n, "classes", len(letters),
        "pairs", len(suffixes), "max_suffix", depth, "maps", len(maps), "bits", bits,
    )
    assert (n, len(maps), bits) == expected
    if mode != "R":
        reset = [f for f in maps if set(f) <= {f[idle], final}]
        accepting = {
            tuple(i for i, x in enumerate(f) if x == final and i != final)
            for f in reset if f[idle] != final
        }
        print(
            "  reset", len(reset), "accepting_sets", len(accepting),
            "residual", len(maps) - len(reset),
        )
        assert (len(reset), len(accepting)) == (577, 24)
    exact_lengths(n, letters, maps, bits, lengths)
    return len(maps)


def main():
    if not __debug__:
        raise SystemExit("run without -O or PYTHONOPTIMIZE to enable all checks")
    names = element_names()
    prefixes = {name[:i] for name in names for i in range(1, len(name))}
    overlap = set(names) & prefixes
    if overlap:
        raise ValueError(f"complete names cannot be proper prefixes: {sorted(overlap)!r}")
    print("elements", len(names), "proper_prefixes", len(prefixes))
    print(" ".join(x.decode() for x in sorted(prefixes)))
    assert len(prefixes) == 20
    verify("P", names, (25, 649, 10), (7, 8, 11, 577, 465, 527))
    q = verify("Q", names, (25, 657, 10), (7, 7, 11, 600, 487, 549))
    r = verify("R", names, (27, 1283, 11), (7, 7, 12, 1226, 850, 1053))
    assert r == q + 626


if __name__ == "__main__":
    main()
