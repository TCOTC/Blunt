from dataclasses import dataclass
from itertools import product


@dataclass(frozen=True)
class Transfer:
    shift: int
    floor: int
    ceiling: int

    def apply(self, x):
        return min(self.ceiling, max(self.floor, x + self.shift))

    def then(self, after):
        low = after.apply(self.floor)
        high = after.apply(self.ceiling)
        return Transfer(0 if low == high else self.shift + after.shift, low, high)


@dataclass(frozen=True)
class Profile:
    lower: int
    upper: int
    transfer: Transfer

    def accepts(self, entry):
        return self.lower <= entry <= self.upper

    def then(self, after):
        f = self.transfer
        if after.lower > f.ceiling or after.upper < f.floor:
            return None
        low = self.lower
        high = self.upper
        if after.lower > f.floor:
            low = max(low, after.lower - f.shift)
        if after.upper < f.ceiling:
            high = min(high, after.upper - f.shift)
        if low > high:
            return None
        return Profile(low, high, f.then(after.transfer))


def identity(limit):
    return Profile(0, limit, Transfer(0, 0, limit))


def execute(ops, value, limit):
    trace = []
    for op, arg in ops:
        if op == "credit":
            value = min(limit, value + arg)
        elif op == "write":
            trace.append(value >= arg)
            if value >= arg:
                value -= arg
        elif op == "fetch":
            trace.append(value != 0)
            if value:
                value = max(value - arg, 0)
        elif op == "charge":
            value = max(value - arg, 0)
            trace.append(value != 0)
        elif op == "rewind":
            subtrace, _ = execute(arg, value, limit)
            trace.extend(subtrace)
        else:
            raise ValueError(op)
    return tuple(trace), value


def summarize(ops, trace, limit):
    current = identity(limit)
    for op, arg in ops:
        low, high = 0, limit
        if op == "rewind":
            inner = summarize(arg, trace, limit)
            step = Profile(inner.lower, inner.upper, identity(limit).transfer)
        else:
            if op == "credit":
                shift = arg
            else:
                threshold = {"write": arg, "fetch": 1, "charge": arg + 1}[op]
                passed = next(trace)
                if passed:
                    low = threshold
                else:
                    high = threshold - 1
                shift = 0 if op == "write" and not passed else -arg
            step = Profile(low, high, Transfer(shift, 0, limit))
        current = current.then(step)
        if current is None:
            raise ValueError("unreachable observation")
    return current


def record(ops, value, limit):
    observed, _ = execute(ops, value, limit)
    events = iter(observed)
    summary = summarize(ops, events, limit)
    assert next(events, None) is None
    assert summary.accepts(value)
    return summary


def verify(ops, limit):
    outcomes = [execute(ops, x, limit) for x in range(limit + 1)]
    for initial, (old, _) in enumerate(outcomes):
        whole = record(ops, initial, limit)
        for x, (observed, final) in enumerate(outcomes):
            assert whole.accepts(x) == (old == observed), (ops, initial, x, whole)
            if whole.accepts(x):
                assert whole.transfer.apply(x) == final, (ops, initial, x, whole)
        for i in range(len(ops) + 1):
            for j in range(i, len(ops) + 1):
                first = record(ops[:i], initial, limit)
                _, middle_in = execute(ops[:i], initial, limit)
                mid = record(ops[i:j], middle_in, limit)
                _, last_in = execute(ops[i:j], middle_in, limit)
                last = record(ops[j:], last_in, limit)
                assert first.then(mid).then(last) == whole == first.then(mid.then(last))


def boundary_checks():
    limit = (1 << 64) - 1
    for op in ("fetch", "charge"):
        operations = [(op, 50_000), (op, 50_000)]
        if op == "fetch":
            operations.append(("fetch", 3))
        before = record(operations, 100_000, limit)
        after = record(operations, 100_001, limit)
        assert (before.lower, before.upper) == (50_001, 100_000)
        assert (after.lower, after.upper) == (100_001, limit)
    assert record([("write", 5)], 5, limit).accepts(5)
    assert not record([("charge", 5)], 6, limit).accepts(5)
    probe = record([("rewind", [("write", 5)])], 4, limit)
    assert not probe.accepts(5) and probe.transfer.apply(4) == 4
    reject = Profile(0, 1, Transfer(0, 0, limit))
    requires_credit = Profile(2, limit, Transfer(0, 0, limit))
    assert reject.then(requires_credit) is None


def main():
    if not __debug__:
        raise RuntimeError("assertions must be enabled")
    boundary_checks()
    atoms = (
        ("write", 0), ("write", 2), ("write", 5),
        ("credit", 1), ("credit", 4),
        ("fetch", 0), ("fetch", 3),
        ("charge", 0), ("charge", 2),
        ("rewind", (("write", 3), ("credit", 1), ("write", 2))),
    )
    count = 0
    for size in range(4):
        for ops in product(atoms, repeat=size):
            verify(ops, 5)
            count += 1
    print(f"verified_sequences={count}")


if __name__ == "__main__":
    main()
