#!/usr/bin/env python3
# SPDX-License-Identifier: CC0-1.0
"""Runs a checker on every case of a generated suite (rules §13).

Usage:  python3 -I run-suite.py SUITE_DIR -- COMMAND [WORDS...]

COMMAND is the checker, for example `python3 check.py` or `site approvals`.
Each case's `args` are appended, with "{package}" and "{trusted}" replaced
by the case's paths. A case conforms when the exit status equals
`expect.exit`, standard output is one strict JSON value followed by a line
feed, and that value equals `expect.report` as a JSON value. With exit
status 2, the `error` member must be a string and its words are not
compared. Prints one line per case that does not conform, then a count;
exits 0 only if every case conforms.

Strict JSON here means: no duplicate members, no NaN or Infinity; numbers
that are integers stay integers, and `true` never equals 1.
"""

import json
import os
import subprocess
import sys


def strict_loads(text):
    def pairs(items):
        d = {}
        for k, v in items:
            if k in d:
                raise ValueError(f"duplicate member {k!r}")
            d[k] = v
        return d

    def bad_constant(name):
        raise ValueError(f"not JSON: {name}")

    return json.loads(text, object_pairs_hook=pairs, parse_constant=bad_constant)


def same(a, b):
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return a.keys() == b.keys() and all(same(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(same(x, y) for x, y in zip(a, b))
    return a == b


def differences(a, b, path="report"):
    """A few readable differences, for diagnosis."""
    if type(a) is not type(b):
        return [f"{path}: expected {a!r}, got {b!r}"]
    if isinstance(a, dict):
        out = []
        for k in sorted(set(a) | set(b)):
            if k not in b:
                out.append(f"{path}.{k}: missing")
            elif k not in a:
                out.append(f"{path}.{k}: not expected")
            else:
                out += differences(a[k], b[k], f"{path}.{k}")
        return out
    if isinstance(a, list):
        if len(a) != len(b):
            return [f"{path}: expected {len(a)} entries, got {len(b)}"]
        out = []
        for i, (x, y) in enumerate(zip(a, b)):
            out += differences(x, y, f"{path}[{i}]")
        return out
    return [] if a == b else [f"{path}: expected {a!r}, got {b!r}"]


def main():
    argv = sys.argv[1:]
    if len(argv) < 3 or argv[1] != "--":
        sys.exit("usage: python3 -I run-suite.py SUITE_DIR -- COMMAND [WORDS...]")
    suite, command = argv[0], argv[2:]
    cases = sorted(d for d in os.listdir(suite) if os.path.isfile(os.path.join(suite, d, "case.json")))
    failed = 0
    for cid in cases:
        folder = os.path.join(suite, cid)
        with open(os.path.join(folder, "case.json"), encoding="utf-8") as f:
            case = strict_loads(f.read())
        subst = {"{package}": os.path.join(folder, "package"), "{trusted}": os.path.join(folder, "trusted.txt")}
        args = [subst.get(a, a) for a in case["args"]]
        run = subprocess.run(command + args, capture_output=True)
        problems = []
        expect = case["expect"]
        if run.returncode != expect["exit"]:
            problems.append(f"exit status {run.returncode}, expected {expect['exit']}")
        try:
            out = run.stdout.decode("utf-8")
            if not out.endswith("\n"):
                problems.append("standard output does not end with a line feed")
            report = strict_loads(out)
        except (UnicodeDecodeError, ValueError) as e:
            problems.append(f"standard output is not one strict JSON value: {e}")
            report = None
        if report is not None:
            wanted = expect["report"]
            if expect["exit"] == 2 and isinstance(report, dict) and isinstance(report.get("error"), str):
                report = dict(report, error=wanted.get("error"))
            if not same(wanted, report):
                problems += differences(wanted, report)[:8] or ["the report differs"]
        if problems:
            failed += 1
            print(f"{cid}:")
            for p in problems:
                print(f"    {p}")
    print(f"{len(cases) - failed} of {len(cases)} cases conform")
    sys.exit(0 if failed == 0 else 1)


if __name__ == "__main__":
    main()
