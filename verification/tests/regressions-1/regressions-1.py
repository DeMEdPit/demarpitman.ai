#!/usr/bin/env python3
# SPDX-License-Identifier: CC0-1.0
"""Boundary regressions for clarification 1 of the approval rules, version 2
(draft 2.3): JSON nesting (I1) and the kinds of entry a checker may read (I2).

Written by SITE-BUILD, the site's build session (an Anthropic Claude Code
session), under the owner's direction, on 13 December 2026, after the
initial cross-test, from clarification 1 alone.

Usage:  python3 -I regressions-1.py OUTDIR

As rules §13 asks of a generator: standard library only; no network, clock
or randomness; reads no file; writes only inside OUTDIR, which must be
absent or empty; the same bytes every run. It also makes symbolic links and
named pipes, which it lists in OUTDIR/SPECIAL-ENTRIES (clarification 1).
Mechanical values (fingerprints, keys, positions) are computed; every
judgment is written by hand in the case, with its reason.
"""

import hashlib
import json
import os
import sys

AUTHOR = "SITE-BUILD: the site's build session, an Anthropic Claude Code session (model recorded outside the repository)"
MARKER = "sha256 and sha3-512"
GROUPS = ["sections", "vocabulary", "collections", "works", "events", "relations"]
DATES = {1: "2026-01-10", 2: "2026-02-10", 3: "2026-03-10", 4: "2026-04-10", 5: "2026-05-10", 6: "2026-06-10"}

ESC = {'"': '\\"', "\\": "\\\\", "\b": "\\b", "\t": "\\t", "\n": "\\n", "\f": "\\f", "\r": "\\r"}


def cstr(s):
    return '"' + "".join(ESC.get(c) or ("\\u%04x" % ord(c) if ord(c) < 0x20 else c) for c in s) + '"'


def canon(v):
    if v is None:
        return "null"
    if v is True:
        return "true"
    if v is False:
        return "false"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, str):
        return cstr(v)
    if isinstance(v, list):
        return "[" + ",".join(canon(x) for x in v) + "]"
    return "{" + ",".join(cstr(k) + ":" + canon(v[k]) for k in sorted(v, key=lambda k: k.encode())) + "}"


def fps(rec):
    b = canon({k: v for k, v in rec.items() if k != "approval"}).encode()
    return hashlib.sha256(b).hexdigest(), hashlib.sha3_512(b).hexdigest()


def sha(b):
    return hashlib.sha256(b).hexdigest()


def dump(o):
    return (json.dumps(o, indent=1, ensure_ascii=False) + "\n").encode()


def nest(k):
    """k arrays, one inside the other, around 0."""
    v = 0
    for _ in range(k):
        v = [v]
    return v


def nest_text(k):
    return "[" * k + "0" + "]" * k


# A small valid edition 6: a section, a term and a work, approved in
# releases 1 to 5 under rule 1 and carried into 6 under rule 2.
def records(section_extra=None):
    s = {"key": "section:header", "name": "Regression site"}
    if section_extra:
        s.update(section_extra)
    return [
        ("sections", s),
        ("vocabulary", {"key": "term:work_kind:software", "facet": "work_kind", "id": "software", "label": "Software"}),
        ("works", {"key": "work:alpha", "id": "alpha", "kind": "software", "collections": [], "title": "Alpha"}),
    ]


def package(section_extra=None):
    recs = records(section_extra)
    m = {}
    m["0001.json"] = {"release": 1, "date": DATES[1], "items": [{"key": r["key"], "sha256": fps(r)[0]} for _, r in recs]}
    for n in (2, 3, 4, 5):
        g, r = recs[(n - 2) % len(recs)]
        m[f"{n:04d}.json"] = {"release": n, "date": DATES[n], "items": [{"key": r["key"], "sha256": fps(r)[0]}]}
    m["0006.json"] = {"release": 6, "date": DATES[6], "rule": MARKER,
                      "items": [dict(zip(("key", "sha256", "sha3_512"), (r["key"],) + fps(r))) for _, r in recs]}
    files = {f"releases/{k}": dump(v) for k, v in m.items()}
    works = {"format": "demarpitman.ai works.json, version 4", "sections": [], "vocabulary": [], "collections": [],
             "works": [], "events": [], "relations": []}
    items = []
    for g, r in recs:
        h2, h3 = fps(r)
        works[g].append(dict(r, approval={"release": 6, "date": DATES[6], "rule": 2, "sha256": h2, "sha3_512": h3}))
        items.append({"key": r["key"], "sha256": h2, "sha3_512": h3, "release": 6, "date": DATES[6], "rule": 2})
    items.sort(key=lambda i: i["key"].encode())
    releases = [{"release": n, "date": DATES[n], "rule": 1 if n < 6 else 2,
                 "manifest_sha256": sha(files[f"releases/{n:04d}.json"])} for n in range(1, 7)]
    files["docs/works.json"] = (json.dumps(works, ensure_ascii=False, separators=(",", ":")) + "\n").encode()
    files["data/release.json"] = dump({"format": "demarpitman.ai public release manifest, version 3",
                                       "fingerprints": "SHA-256 and SHA3-512 of each record's canonical bytes.",
                                       "releases": releases, "items": items})
    return {"files": files, "dirs": [], "links": {}, "fifos": [], "recs": recs}


# --------------------------------------------------------------------------
# Expected reports: judgments by hand; mechanical values computed
# --------------------------------------------------------------------------

def manifest_lines(pkg, codes=None, extra=None):
    """The `manifests` member: the six manifests, valid unless `codes` says
    otherwise, and any `extra` lines for entries that are not manifests."""
    codes = codes or {}
    lines = []
    extra_names = [e["file"] for e in (extra or [])]
    names = sorted([p[len("releases/"):] for p in pkg["files"] if p.startswith("releases/") and p.count("/") == 1
                    and p[len("releases/"):] not in extra_names] + extra_names, key=lambda n: n.encode())
    for name in names:
        e = next((x for x in (extra or []) if x["file"] == name), None)
        if e:
            lines.append(e)
            continue
        n = int(name[:4])
        c = sorted(codes.get(name, []))
        lines.append({"file": name, "release": n, "rule": 1 if n < 6 else 2,
                      "sha256": sha(pkg["files"]["releases/" + name]), "valid": not c, "codes": c})
    return lines


def record_lines(pkg, judgment):
    out = []
    idx = {}
    for g, r in pkg["recs"]:
        i = idx.get(g, 0)
        idx[g] = i + 1
        out.append(dict({"group": g, "index": i, "key": r["key"]}, **judgment))
    return out


PUBLISHED = {"approved": True, "release": 6, "rule": 2, "published": True, "codes": []}
NOT_EVALUATED = {"approved": False, "release": None, "rule": None, "published": False, "codes": ["U1"]}


def report(pkg, edition, result, manifests, set_codes, records, summary):
    return {"rules": 2, "expected_edition": edition, "result": result, "manifests": manifests,
            "set": {"valid": all(m["valid"] for m in manifests) and not set_codes, "codes": sorted(set_codes)},
            "records": records, "summary": {"valid": not summary, "codes": sorted(summary)}}


ERROR = {"rules": 2, "result": "error", "error": "not compared"}
ARGS = ["--package", "{package}", "--edition", "6"]
CASES = []


def case(cid, description, pkg, expect_exit, expect_report, args=ARGS, trusted=None, package_dir="package"):
    CASES.append({"id": cid, "description": description, "pkg": pkg, "exit": expect_exit, "report": expect_report,
                  "args": args, "trusted": trusted, "package_dir": package_dir})


def passes(pkg):
    return report(pkg, 6, "pass", manifest_lines(pkg), [], record_lines(pkg, PUBLISHED), [])


# --------------------------------------------------------------------------
# I1: nesting. works.json's top-level object is depth 1, "sections" 2, the
# section record 3; k arrays inside it reach depth 3 + k.
# --------------------------------------------------------------------------

p = package({"nested": nest(124)})
case("r1-01-depth-127", "works.json nests 127 containers deep (the section holds 124 arrays). Within the "
     "limit: read, approved, published. Pass.", p, 0, passes(p))
p = package({"nested": nest(125)})
case("r1-02-depth-128", "works.json nests 128 containers deep, exactly the limit. Pass.", p, 0, passes(p))
p = package({"nested": nest(126)})
case("r1-03-depth-129", "works.json nests 129 containers deep, no defect before it: the checks cannot run "
     "(clarification 1). Exit 2.", p, 2, ERROR)
p = package({"nested": nest(157)})
case("r1-04-depth-160", "works.json nests 160 containers deep, otherwise valid, like the coordinator's original "
     "probe: exit 2.", p, 2, ERROR)

p = package()
p["files"]["releases/0003.json"] = p["files"]["releases/0003.json"].replace(
    b'"release": 3,', b'"release": 3, "note": ' + nest_text(128).encode() + b",", 1)
case("r1-05-depth-129-in-a-manifest", "0003.json holds a note of 128 arrays: 129 containers deep, reached before "
     "any defect (the note's wrong type is never judged). Exit 2.", p, 2, ERROR)

p = package()
p["files"]["data/release.json"] = p["files"]["data/release.json"].replace(
    b'"fingerprints":', b'"deep": ' + nest_text(128).encode() + b',\n "fingerprints":', 1)
case("r1-06-depth-129-in-release-json", "data/release.json holds 128 arrays in a member: 129 deep. Exit 2.",
     p, 2, ERROR)

p = package({"nested": nest(126)})
w = p["files"]["docs/works.json"]
assert w.startswith(b'{"format":')
p["files"]["docs/works.json"] = b'{"format" ' + w[len(b'{"format":'):]
case("r1-07-defect-before-depth", "works.json lacks the colon after its first member name, then nests 129 deep: "
     "the defect is reached first, so it is not strict JSON (J1 under summary); the catalogue is not read; the "
     "summary is not evaluated (U1). The manifests and the set are valid.", p, 1,
     report(p, 6, "fail", manifest_lines(p), [], [], ["J1", "U1"]))

p = package({"nested": nest(126)})
w = p["files"]["docs/works.json"].rstrip(b"\n")
assert w.endswith(b"]}")
p["files"]["docs/works.json"] = w[:-1] + b",}\n"
case("r1-08-depth-before-defect", "works.json nests 129 deep in its first record, and has a trailing comma at its "
     "very end: the depth is reached first. Exit 2.", p, 2, ERROR)

p = package()
w = p["files"]["docs/works.json"]
anchor = b'"name":"Regression site"'
assert w.count(anchor) == 1
p["files"]["docs/works.json"] = w.replace(anchor, anchor + b',"x":1,"x":' + nest_text(126).encode(), 1)
case("r1-09-repeated-name-before-depth", "The section repeats the member name \"x\", whose second value nests 129 "
     "deep: the repeated name is reached at its closing quote, before its value, so the file is not strict JSON "
     "(J1); the catalogue is not read (U1).", p, 1, report(p, 6, "fail", manifest_lines(p), [], [], ["J1", "U1"]))

p = package({"text": "[" * 500 + "{" * 500})
case("r1-10-brackets-in-a-string", "A string holding 500 '[' and 500 '{': brackets in a string are not "
     "containers. Pass.", p, 0, passes(p))


# --------------------------------------------------------------------------
# I2: the kinds of entry. Links and other special entries: exit 2, never
# followed or opened. Regular files and folders: as before.
# --------------------------------------------------------------------------

p = package()
p["fifos"].append("releases/extra-pipe")
case("r1-20-fifo-in-releases", "releases/ holds a named pipe: neither a regular file nor a folder. Exit 2; it is "
     "not opened.", p, 2, ERROR)

p = package()
p["links"]["releases/extra.json"] = "0001.json"
case("r1-21-link-in-releases", "releases/extra.json is a symbolic link to 0001.json beside it. Exit 2; it is "
     "not followed.", p, 2, ERROR)

p = package()
real = p["files"].pop("releases/0006.json")
p["files"]["elsewhere/0006.json"] = real
p["links"]["releases/0006.json"] = "../elsewhere/0006.json"
case("r1-22-link-named-like-a-manifest", "releases/0006.json is a symbolic link to the real manifest, kept in "
     "elsewhere/. Exit 2.", p, 2, ERROR)

p = package()
p["files"]["docs/works-real.json"] = p["files"].pop("docs/works.json")
p["links"]["docs/works.json"] = "works-real.json"
case("r1-23-link-works-json", "docs/works.json is a symbolic link to works-real.json beside it. Exit 2.", p, 2, ERROR)

p = package()
for k in [k for k in p["files"] if k.startswith("releases/")]:
    p["files"]["releases-real/" + k[len("releases/"):]] = p["files"].pop(k)
p["links"]["releases"] = "releases-real"
case("r1-24-link-releases-folder", "releases/ is a symbolic link to releases-real/. Exit 2.", p, 2, ERROR)

p = package()
p["files"]["data-real/release.json"] = p["files"].pop("data/release.json")
p["links"]["data"] = "data-real"
case("r1-25-link-data-folder", "data/ is a symbolic link to data-real/. Exit 2.", p, 2, ERROR)

p = package()
p["links"]["releases/0007.json"] = "nowhere.json"
case("r1-26-broken-link-in-releases", "releases/0007.json is a symbolic link to nothing. Exit 2.", p, 2, ERROR)

p = package()
p["files"]["releases/notes.txt"] = b"notes\n"
extra = [{"file": "notes.txt", "release": None, "rule": None, "sha256": sha(b"notes\n"), "valid": False, "codes": []}]
case("r1-30-control-regular-file", "Control: releases/ holds a regular file of another name, as before: S1, its "
     "fingerprint reported. The set is invalid: everything else not evaluated (U1).", p, 1,
     report(p, 6, "fail", manifest_lines(p, extra=extra), ["S1"], record_lines(p, NOT_EVALUATED), ["U1"]))

p = package()
p["dirs"].append("releases/old")
p["files"]["releases/old/notes.txt"] = b"an old note\n"
extra = [{"file": "old", "release": None, "rule": None, "sha256": None, "valid": False, "codes": []}]
case("r1-31-control-folder", "Control: releases/ holds a folder, old/: S1, fingerprint null, as before.", p, 1,
     report(p, 6, "fail", manifest_lines(p, extra=extra), ["S1"], record_lines(p, NOT_EVALUATED), ["U1"]))

p = package()
p["dirs"].append("releases/0007.json")
p["files"]["releases/0007.json/notes.txt"] = b"not a manifest\n"
extra = [{"file": "0007.json", "release": None, "rule": None, "sha256": None, "valid": False, "codes": []}]
case("r1-32-control-folder-named-like-a-manifest-pinned", "Control: releases/0007.json is a folder, and a trusted "
     "fingerprint names 0007.json: S1 (not read as a manifest) and T1 (no such file). N is 6.", p, 1,
     report(p, 6, "fail", manifest_lines(p, extra=extra), ["S1", "T1"], record_lines(p, NOT_EVALUATED), ["U1"]),
     args=ARGS + ["--trusted-manifests", "{trusted}"], trusted=("%s  0007.json\n" % ("0" * 64)).encode())

p = package()
case("r1-33-package-reached-through-a-link", "The case's package/ is a symbolic link to package-real/. DIR is named "
     "by whoever runs the checker and may be a link; the paths inside it are not links. Pass.", p, 0, passes(p),
     package_dir="package-real")


# --------------------------------------------------------------------------
# Writing the suite
# --------------------------------------------------------------------------

def main():
    if len(sys.argv) != 2:
        sys.exit("usage: python3 -I regressions-1.py OUTDIR")
    out = sys.argv[1]
    if os.path.lexists(out) and (not os.path.isdir(out) or os.listdir(out)):
        sys.exit(f"{out} is not an empty folder")
    ids = [c["id"] for c in CASES]
    if len(ids) != len(set(ids)) or ids != sorted(ids):
        sys.exit("case ids must be unique and in order")
    written, special = {}, []
    for c in CASES:
        r = c["report"]
        if r is not ERROR and (r["result"] == "pass") != (c["exit"] == 0):
            sys.exit(f"{c['id']}: result and exit status disagree")
        base = f"{c['id']}/{c['package_dir']}"
        for path, data in c["pkg"]["files"].items():
            written[f"{base}/{path}"] = data
        for d in c["pkg"]["dirs"]:
            written.setdefault(f"{base}/{d}/.keep", b"")
        for path, target in c["pkg"]["links"].items():
            special.append(("symlink", f"{base}/{path}", target))
        for path in c["pkg"]["fifos"]:
            special.append(("fifo", f"{base}/{path}", None))
        if c["package_dir"] != "package":
            special.append(("symlink", f"{c['id']}/package", c["package_dir"]))
        if c["trusted"] is not None:
            written[f"{c['id']}/trusted.txt"] = c["trusted"]
        written[f"{c['id']}/case.json"] = dump({"id": c["id"], "suite": "R", "author": AUTHOR,
                                                "description": c["description"], "args": c["args"],
                                                "expect": {"exit": c["exit"], "report": r}})
    special.sort(key=lambda s: s[1].encode())
    listing = "".join(f"{k}  {p} -> {t}\n" if k == "symlink" else f"{k}  {p}\n" for k, p, t in special)
    written["SPECIAL-ENTRIES"] = listing.encode()
    os.makedirs(out, exist_ok=True)
    for path in sorted(written, key=lambda s: s.encode()):
        full = os.path.join(out, *path.split("/"))
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "wb") as f:
            f.write(written[path])
    for kind, path, target in special:
        full = os.path.join(out, *path.split("/"))
        os.makedirs(os.path.dirname(full), exist_ok=True)
        if kind == "symlink":
            os.symlink(target, full)
        else:
            os.mkfifo(full)
    inv = "".join(f"{sha(written[p])}  {p}\n" for p in sorted(written, key=lambda s: s.encode()))
    with open(os.path.join(out, "SHA256SUMS"), "wb") as f:
        f.write(inv.encode())
    print(f"regressions 1: {len(CASES)} cases, {len(written)} files, {len(special)} special entries; "
          f"inventory SHA-256 {sha(inv.encode())}")


if __name__ == "__main__":
    main()
