#!/usr/bin/env python3
# SPDX-License-Identifier: CC0-1.0
"""Suite A for the approval rules of demarpitman.ai, version 2.

Written by SITE-BUILD, the site's build session (an Anthropic Claude Code
session), under the owner's direction, from the rules alone, before seeing
any other implementation or test suite.

Usage:  python3 -I suite-a.py OUTDIR

OUTDIR must be absent or empty. The generator writes one folder per case,
each with `package/`, any `trusted.txt` and `case.json` (rules §13), and an
inventory, OUTDIR/SHA256SUMS. It uses the standard library only, reads no
file, needs no network, clock or randomness, and writes the same bytes on
every run.

How the expected reports are made (rules §13, "Writing an expected report"):
the generator computes only mechanical values: each manifest file's SHA-256,
each record's group, index and key, and the fingerprints it must put into
the manifests it builds. Every judgment (codes, approval, release, rule,
publication, result, exit status) is written by hand in the case below,
with its reason. The generator checks each case for internal consistency
(for example, that `result` is "pass" exactly when no code is listed) and
stops if a case contradicts itself; it never runs a checker.
"""

import hashlib
import json
import os
import sys

AUTHOR = "SITE-BUILD: the site's build session, an Anthropic Claude Code session (model recorded outside the repository)"
WORKS_V4 = "demarpitman.ai works.json, version 4"
RELEASE_V3 = "demarpitman.ai public release manifest, version 3"
MARKER = "sha256 and sha3-512"
GROUPS = ["sections", "vocabulary", "collections", "works", "events", "relations"]
DIR = object()  # a folder in releases/, instead of a file


# --------------------------------------------------------------------------
# Mechanical helpers: canonical bytes (§4), fingerprints, serialization
# --------------------------------------------------------------------------

ESCAPES = {'"': '\\"', "\\": "\\\\", "\b": "\\b", "\t": "\\t", "\n": "\\n", "\f": "\\f", "\r": "\\r"}


def cstr(s):
    out = []
    for ch in s:
        if ch in ESCAPES:
            out.append(ESCAPES[ch])
        elif ord(ch) < 0x20:
            out.append("\\u%04x" % ord(ch))
        else:
            out.append(ch)
    return '"' + "".join(out) + '"'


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
    if isinstance(v, dict):
        keys = sorted(v, key=lambda k: k.encode("utf-8"))
        return "{" + ",".join(cstr(k) + ":" + canon(v[k]) for k in keys) + "}"
    raise TypeError(type(v))


def form(record):
    return {k: v for k, v in record.items() if k != "approval"}


def fps(record):
    b = canon(form(record)).encode("utf-8")
    return hashlib.sha256(b).hexdigest(), hashlib.sha3_512(b).hexdigest()


def dump(obj):
    return (json.dumps(obj, indent=1, ensure_ascii=False) + "\n").encode("utf-8")


def sha(b):
    return hashlib.sha256(b).hexdigest()


def number_of(name):
    if len(name) == 9 and name.endswith(".json") and name[:4].isdigit() and name[:4].isascii():
        n = int(name[:4])
        return n if n >= 1 else None
    return None


# --------------------------------------------------------------------------
# The base catalogue: 14 records, published in four rounds
# --------------------------------------------------------------------------
#   round 1: the section and the eight terms
#   round 2: collection:lab (domain:computing), work:beta (work_kind:software)
#   round 3: work:alpha (collection:lab and three terms)
#   round 4: event:alpha-launch (work:alpha, target work:beta, three terms),
#            relation:beta-extends-alpha (both works, relation:extends)

def base_records():
    return {
        "sections": [
            {"key": "section:header", "name": "Test site", "statement": "A small catalogue for testing."},
        ],
        "vocabulary": [
            {"key": "term:work_kind:software", "facet": "work_kind", "id": "software", "label": "Software"},
            {"key": "term:lifecycle:active", "facet": "lifecycle", "id": "active", "label": "Active"},
            {"key": "term:event_kind:release", "facet": "event_kind", "id": "release", "label": "Release"},
            {"key": "term:evidence_kind:source", "facet": "evidence_kind", "id": "source", "label": "Source"},
            {"key": "term:check_method:ran", "facet": "check_method", "id": "ran", "label": "Ran it"},
            {"key": "term:relation:extends", "facet": "relation", "id": "extends", "label": "Extends"},
            {"key": "term:domain:computing", "facet": "domain", "id": "computing", "label": "Computing"},
            {"key": "term:concept:verification", "facet": "concept", "id": "verification", "label": "Verification"},
        ],
        "collections": [
            {"key": "collection:lab", "id": "lab", "name": "Lab", "classes": {"domain": ["computing"]}},
        ],
        "works": [
            {"key": "work:alpha", "id": "alpha", "kind": "software", "lifecycle": "active",
             "collections": ["lab"], "classes": {"concept": ["verification"]},
             "title": "Alpha", "year": 2024, "featured": True, "archived": None},
            {"key": "work:beta", "id": "beta", "kind": "software", "collections": [], "title": "Beta"},
        ],
        "events": [
            {"key": "event:alpha-launch", "id": "alpha-launch", "work": "alpha", "kind": "release",
             "date": "2024-05-01",
             "evidence": [{"kind": "source", "check": {"method": "ran"}, "target": "beta", "label": "Launch notes"}]},
        ],
        "relations": [
            {"key": "relation:beta-extends-alpha", "id": "beta-extends-alpha", "source": "beta",
             "target": "alpha", "type": "extends"},
        ],
    }


DATES = {1: "2026-01-10", 2: "2026-02-10", 3: "2026-03-10", 4: "2026-04-10", 5: "2026-05-10",
         6: "2026-06-10", 7: "2026-07-10"}


class Pkg:
    """A package under construction (rules §1)."""

    def __init__(self, records):
        self.records = records              # group -> list of records (with "approval")
        self.works_top = {"format": WORKS_V4, "note": "A test catalogue."}
        self.works_raw = None               # bytes, to override works.json
        self.manifests = {}                 # file name -> dict, bytes, or DIR
        self.release = None                 # dict
        self.release_raw = None             # bytes, to override release.json
        self.omit = set()                   # paths left out: "docs/works.json", ...
        self.trusted = None                 # bytes of trusted.txt

    def all_records(self):
        return [r for g in GROUPS for r in self.records.get(g, [])]

    def find(self, key):
        for r in self.all_records():
            if r.get("key") == key:
                return r
        raise KeyError(key)

    def manifest_bytes(self, name):
        m = self.manifests[name]
        return m if isinstance(m, bytes) else dump(m)

    def works_bytes(self):
        if self.works_raw is not None:
            return self.works_raw
        top = dict(self.works_top)
        for g in GROUPS:
            if g in self.records:
                top[g] = self.records[g]
        return dump(top)

    def release_bytes(self):
        return self.release_raw if self.release_raw is not None else dump(self.release)

    def set_approval(self, key, release):
        r = self.find(key)
        h2, h3 = fps(r)
        r["approval"] = {"release": release, "date": DATES[release], "rule": 1 if release < 6 else 2,
                         "sha256": h2, "sha3_512": h3}

    def derive_summary(self):
        """data/release.json from the manifests and the approval members:
        construction of the input, the way a correct publisher writes it."""
        releases = []
        for name in sorted(self.manifests, key=lambda n: n.encode()):
            n = number_of(name)
            m = self.manifests[name]
            if n is None or m is DIR:
                continue
            d = m if isinstance(m, dict) else json.loads(m)
            releases.append({"release": n, "date": d["date"], "rule": 1 if n < 6 else 2,
                             "manifest_sha256": sha(self.manifest_bytes(name))})
        items = []
        for r in self.all_records():
            a = r["approval"]
            items.append({"key": r["key"], "sha256": a["sha256"], "sha3_512": a["sha3_512"],
                          "release": a["release"], "date": a["date"], "rule": a["rule"]})
        items.sort(key=lambda i: i["key"].encode())
        self.release = {"format": RELEASE_V3, "fingerprints": "SHA-256 and SHA3-512 of each record's canonical bytes.",
                        "releases": releases, "items": items}

    def write(self, folder):
        files = {}
        if "docs/works.json" not in self.omit:
            files["package/docs/works.json"] = self.works_bytes()
        if "data/release.json" not in self.omit:
            files["package/data/release.json"] = self.release_bytes()
        dirs = []
        if "releases" not in self.omit:
            dirs.append("package/releases")
            for name, m in self.manifests.items():
                if m is DIR:
                    # a file inside, so that the folder survives in Git
                    files["package/releases/" + name + "/placeholder.txt"] = b"A folder, not a manifest.\n"
                else:
                    files["package/releases/" + name] = self.manifest_bytes(name)
        if self.trusted is not None:
            files["trusted.txt"] = self.trusted
        return files, dirs


def history(records, old_beta_title="Beta (draft)"):
    """Manifests 1 to 6 for a catalogue: 1 to 5 under rule 1, 6 under rule 2.

    0001 approves everything but the relation, with work:beta at an older
    version; 0002 the relation; 0003 work:beta's current version; 0004 and
    0005 renew a term and the event unchanged; 0006 re-approves every key
    under both fingerprints (the migration, §8)."""
    cat = [r for g in GROUPS for r in records[g]]
    keys = [r["key"] for r in cat]
    by = {r["key"]: r for r in cat}

    def it1(key, rec=None):
        return {"key": key, "sha256": fps(rec or by[key])[0]}

    old_beta = dict(form(by["work:beta"]), title=old_beta_title)
    m = {}
    m["0001.json"] = {"release": 1, "date": DATES[1], "note": "Test manifest 1.",
                      "items": [it1(k, old_beta if k == "work:beta" else None)
                                for k in keys if k != "relation:beta-extends-alpha"]}
    m["0002.json"] = {"release": 2, "date": DATES[2], "items": [it1("relation:beta-extends-alpha")]}
    m["0003.json"] = {"release": 3, "date": DATES[3], "items": [it1("work:beta")]}
    m["0004.json"] = {"release": 4, "date": DATES[4], "items": [it1("term:concept:verification")]}
    m["0005.json"] = {"release": 5, "date": DATES[5], "items": [it1("event:alpha-launch")]}
    m["0006.json"] = {"release": 6, "date": DATES[6], "rule": MARKER, "note": "Test manifest 6.",
                      "items": [dict(zip(("key", "sha256", "sha3_512"), (k,) + fps(by[k]))) for k in keys]}
    return m


def base(records=None):
    """A valid edition-6 package (the positive control a-001)."""
    p = Pkg(records or base_records())
    p.manifests = history(p.records)
    for r in p.all_records():
        p.set_approval(r["key"], 6)
    p.derive_summary()
    return p


def edition7(p, approve, date=DATES[7]):
    """Adds 0007.json approving the given records under rule 2, and their
    approval members; derives the summary again."""
    items = []
    for key in approve:
        h2, h3 = fps(p.find(key))
        items.append({"key": key, "sha256": h2, "sha3_512": h3})
    p.manifests["0007.json"] = {"release": 7, "date": date, "rule": MARKER, "items": items}
    for key in approve:
        p.set_approval(key, 7)
    p.derive_summary()
    return p


# --------------------------------------------------------------------------
# Expected reports (§12): judgments are given per case; the rest is mechanical
# --------------------------------------------------------------------------

def rec(approved, release, rule, published, *codes):
    return {"approved": approved, "release": release, "rule": rule, "published": published,
            "codes": sorted(codes)}


AT6 = rec(True, 6, 2, True)                          # approved in release 6, published
NE = rec(False, None, None, False, "U1")             # not evaluated
INVALID = rec(False, None, None, False, "R1")        # not a valid record
NOT_NAMED = rec(False, None, None, False, "R2")
MISMATCH = rec(False, None, None, False, "R3")
UNPUBLISHED6 = rec(True, 6, 2, False, "R4")          # approved in 6, not published


def expected(p, default, records=None, manifests=None, set_codes=(), summary=(), result=None,
             catalogue_read=True):
    """The complete expected report. `default` is the judgment for every
    record not named in `records` ({"group/index": judgment})."""
    records = records or {}
    manifests = manifests or {}
    lines = []
    if "releases" not in p.omit:
        for name in sorted(p.manifests, key=lambda n: n.encode()):
            m = p.manifests[name]
            n = number_of(name)
            read = m is not DIR and n is not None
            codes = sorted(manifests.get(name, []))
            if not read and codes:
                raise ValueError(f"{name} is not read as a manifest, so it has no codes of its own")
            lines.append({"file": name, "release": n if read else None,
                          "rule": (1 if n < 6 else 2) if read else None,
                          "sha256": None if m is DIR else sha(p.manifest_bytes(name)),
                          "valid": read and not codes, "codes": codes})
    unknown = set(manifests) - set(p.manifests)
    if unknown:
        raise ValueError(f"codes for manifests the package lacks: {unknown}")
    recs = []
    named = set()
    if catalogue_read:
        for g in GROUPS:
            for i, r in enumerate(p.records.get(g, [])):
                gi = f"{g}/{i}"
                named.add(gi)
                j = records.get(gi, default)
                key = r.get("key") if isinstance(r, dict) else None
                recs.append({"group": g, "index": i, "key": key if isinstance(key, str) else None,
                             "approved": j["approved"], "release": j["release"], "rule": j["rule"],
                             "published": j["published"], "codes": j["codes"]})
    if set(records) - named:
        raise ValueError(f"judgments for records the catalogue lacks: {set(records) - named}")
    set_codes = sorted(set_codes)
    summary = sorted(summary)
    any_code = (any(l["codes"] for l in lines) or set_codes or summary or any(r["codes"] for r in recs))
    if result is None:
        raise ValueError("each case states its result")
    if (result == "pass") == bool(any_code):
        raise ValueError(f"result {result!r} contradicts the codes listed")
    for r in recs:
        if not r["codes"] and not (r["approved"] and r["published"]):
            raise ValueError("a record with no codes must be approved and published")
        if r["approved"] != (r["release"] is not None) or r["approved"] != (r["rule"] is not None):
            raise ValueError("release and rule are given exactly when approved")
    report = {
        "rules": 2,
        "expected_edition": None,  # filled from the case's args
        "result": result,
        "manifests": lines,
        "set": {"valid": all(l["valid"] for l in lines) and not set_codes, "codes": set_codes},
        "records": recs,
        "summary": {"valid": not summary, "codes": summary},
    }
    return report


CASES = []


def case(cid, description):
    def deco(fn):
        CASES.append((cid, description, fn))
        return fn
    return deco


ARGS6 = ["--package", "{package}", "--edition", "6"]
ARGS7 = ["--package", "{package}", "--edition", "7"]


def result_of(report):
    return 0 if report["result"] == "pass" else 1


# --------------------------------------------------------------------------
# Positive controls
# --------------------------------------------------------------------------

@case("a-001-valid-edition-6", "Positive control: a valid package at edition 6. Releases 1 to 5 under rule 1 "
      "(work:beta first approved at an older version in 0001, renewed in 0003), the migration at 6 under rule 2. "
      "Every record approved in release 6 and published, in four rounds.")
def _():
    p = base()
    return p, ARGS6, expected(p, AT6, result="pass")


@case("a-002-valid-edition-7-changes-record", "Positive control: edition 7 changes work:beta (its title) and "
      "approves the new version under rule 2. work:beta's approval is release 7; the rest stay at 6.")
def _():
    p = base()
    p.find("work:beta")["title"] = "Beta, second edition"
    edition7(p, ["work:beta"])
    return p, ARGS7, expected(p, AT6, records={"works/1": rec(True, 7, 2, True)}, result="pass")


@case("a-003-valid-edition-7-adds-record", "Positive control: edition 7 adds work:gamma, a key no earlier "
      "manifest named, first approved under rule 2. The migration at 6 is untouched.")
def _():
    p = base()
    p.records["works"].append({"key": "work:gamma", "id": "gamma", "kind": "software", "collections": ["lab"],
                               "title": "Gamma"})
    edition7(p, ["work:gamma"])
    return p, ARGS7, expected(p, AT6, records={"works/2": rec(True, 7, 2, True)}, result="pass")


@case("a-004-valid-trusted-fingerprints", "Positive control: trusted fingerprints given for 0001.json and "
      "0006.json, both matching the files.")
def _():
    p = base()
    p.trusted = ("%s  0001.json\n%s  0006.json\n" % (sha(p.manifest_bytes("0001.json")),
                                                      sha(p.manifest_bytes("0006.json")))).encode()
    return p, ARGS6 + ["--trusted-manifests", "{trusted}"], expected(p, AT6, result="pass")


@case("a-005-valid-equal-dates", "Positive control: two neighbouring manifests with the same date "
      "(0003 dated like 0002). Rules §7.4 allow the same date or a later one.")
def _():
    p = base()
    p.manifests["0003.json"]["date"] = DATES[2]
    p.derive_summary()
    return p, ARGS6, expected(p, AT6, result="pass")


@case("a-006-valid-optional-members-absent", "Positive control: optional members absent contribute no "
      "reference (§10): work:alpha without lifecycle or classes, the event's evidence without check or "
      "target, collection:lab without classes. Terms nobody refers to are still approved and published.")
def _():
    r = base_records()
    w = r["works"][0]
    del w["lifecycle"], w["classes"]
    e = r["events"][0]["evidence"][0]
    del e["check"], e["target"]
    del r["collections"][0]["classes"]
    p = base(r)
    return p, ARGS6, expected(p, AT6, result="pass")


# --------------------------------------------------------------------------
# Canonical bytes (§4), with hand-written vectors
# --------------------------------------------------------------------------

# Each vector is written out by hand from §4, not computed; the generator
# stops if its own canonicalizer disagrees.

ESC_TEXT = 'q"b\\' + "\b\t\n\f\r\x00\x1f\x7f  é"
ESC_CANON = ('{"key":"section:header","name":"Test site","statement":"A small catalogue for testing.",'
             '"text":"q\\"b\\\\\\b\\t\\n\\f\\r\\u0000\\u001f' + "\x7f  é" + '"}')


@case("a-010-canonical-every-escape", "Canonical bytes: a string holding every escaped character "
      "(quote, backslash, U+0008, U+0009, U+000A, U+000C, U+000D, U+0000, U+001F) and characters written "
      "as themselves (U+007F, U+2028, U+2029, é). The manifests carry the fingerprints of the bytes in the "
      "case's `canonical` vector; a conforming checker approves the record.")
def _():
    r = base_records()
    r["sections"][0]["text"] = ESC_TEXT
    p = base(r)
    return p, ARGS6, expected(p, AT6, result="pass"), {"sections/0": ESC_CANON}


@case("a-011-canonical-escapes-in-the-file", "Canonical bytes: works.json writes é as \\u00e9, A as \\u0041 "
      "and / as \\/; the escapes are undone on reading, so the fingerprints are those of the plain "
      "characters, which the manifests carry.")
def _():
    r = base_records()
    r["works"][1]["title"] = "Béta A/B"
    p = base(r)
    raw = p.works_bytes().decode("utf-8")
    assert raw.count('"Béta A/B"') == 1
    raw = raw.replace('"Béta A/B"', '"B\\u00e9ta \\u0041\\/B"')
    p.works_raw = raw.encode("utf-8")
    return p, ARGS6, expected(p, AT6, result="pass")


ORDER_CANON = ('{"B":1,"_":2,"a":3,"aa":4,"collections":[],"id":"beta","key":"work:beta","kind":"software",'
               '"title":"Beta","z":5,"é":6}')


@case("a-012-canonical-member-order", "Canonical bytes: members sorted by UTF-8 bytes (B < _ < a < aa < z < é), "
      "though the file writes them in another order.")
def _():
    r = base_records()
    b = r["works"][1]
    r["works"][1] = {"é": 6, "z": 5, "title": "Beta", "aa": 4, "a": 3, "_": 2, "B": 1, "key": b["key"],
                     "kind": "software", "id": "beta", "collections": []}
    p = base(r)
    return p, ARGS6, expected(p, AT6, result="pass"), {"works/1": ORDER_CANON}


INT_CANON = ('{"key":"section:header","n":[0,-1,9223372036854775807,-9223372036854775808],'
             '"name":"Test site","statement":"A small catalogue for testing."}')


@case("a-013-canonical-integers", "Canonical bytes: integers at the edges of signed 64-bit, zero and a "
      "negative, written as their decimal digits.")
def _():
    r = base_records()
    r["sections"][0]["n"] = [0, -1, 9223372036854775807, -9223372036854775808]
    p = base(r)
    return p, ARGS6, expected(p, AT6, result="pass"), {"sections/0": INT_CANON}


@case("a-014-canonical-no-normalization", "Canonical bytes: no Unicode normalization. The catalogue writes "
      "term:concept:verification's label with a precomposed é (U+00E9); every manifest approved it with an "
      "e and a combining accent (U+0065 U+0301). The term is not approved (R3); work:alpha refers to it, so "
      "it is approved but never published (R4), and so are the event and the relation that refer to "
      "work:alpha. Not every record is approved, so the summary is not evaluated (U1).")
def _():
    r = base_records()
    r["vocabulary"][7]["label"] = "Vérification"
    p = base(r)  # the history approves the decomposed form
    p.find("term:concept:verification")["label"] = "Vérification"
    p.set_approval("term:concept:verification", 6)
    p.derive_summary()
    return p, ARGS6, expected(p, AT6, records={"vocabulary/7": MISMATCH, "works/0": UNPUBLISHED6,
                                               "events/0": UNPUBLISHED6, "relations/0": UNPUBLISHED6},
                              summary=["U1"], result="fail")


@case("a-015-canonical-array-order", "Canonical bytes: array order is kept. Every manifest approved "
      "work:beta with \"tags\": [\"b\", \"a\"]; the catalogue has [\"a\", \"b\"]. work:beta is not approved "
      "(R3); the event (evidence target) and the relation refer to it, so they are approved but not "
      "published (R4). The summary is not evaluated (U1).")
def _():
    r = base_records()
    r["works"][1]["tags"] = ["b", "a"]
    p = base(r)
    p.find("work:beta")["tags"] = ["a", "b"]
    p.set_approval("work:beta", 6)
    p.derive_summary()
    return p, ARGS6, expected(p, AT6, records={"works/1": MISMATCH, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, summary=["U1"], result="fail")


def number_case(lexeme):
    """work:beta carries "year": LEXEME in works.json (an invalid record).
    The manifests carry a valid history for work:beta without "year"."""
    p = base()
    raw = p.works_bytes().decode("utf-8")
    anchor = '"title": "Beta"'
    assert raw.count(anchor) == 1
    p.works_raw = raw.replace(anchor, anchor + ', "year": ' + lexeme).encode("utf-8")
    return p


INVALID_BETA = {"works/1": INVALID, "events/0": UNPUBLISHED6, "relations/0": UNPUBLISHED6}
WHY_INVALID_BETA = ("work:beta is not a valid record (R1), so it is never approved; the event (its evidence "
                    "target) and the relation refer to it, so they are approved but never published (R4). Not "
                    "every record is valid, so the summary is not evaluated (U1). No manifest is affected.")


@case("a-016-number-fraction-refused", "A number with a fraction (2024.0) in work:beta. " + WHY_INVALID_BETA)
def _():
    p = number_case("2024.0")
    return p, ARGS6, expected(p, AT6, records=INVALID_BETA, summary=["U1"], result="fail")


@case("a-017-number-exponent-refused", "A number with an exponent (2e3) in work:beta. " + WHY_INVALID_BETA)
def _():
    p = number_case("2e3")
    return p, ARGS6, expected(p, AT6, records=INVALID_BETA, summary=["U1"], result="fail")


@case("a-018-number-minus-zero-refused", "The number -0 in work:beta. " + WHY_INVALID_BETA)
def _():
    p = number_case("-0")
    return p, ARGS6, expected(p, AT6, records=INVALID_BETA, summary=["U1"], result="fail")


@case("a-019-number-too-large-refused", "9223372036854775808, one past signed 64-bit, in work:beta. "
      + WHY_INVALID_BETA)
def _():
    p = number_case("9223372036854775808")
    return p, ARGS6, expected(p, AT6, records=INVALID_BETA, summary=["U1"], result="fail")


# --------------------------------------------------------------------------
# Strict JSON (§2): works.json and release.json
# --------------------------------------------------------------------------

def broken_works(transform):
    p = base()
    p.works_raw = transform(p.works_bytes())
    return p


WHY_WORKS_J1 = ("works.json is not strict JSON (J1 under summary), so the catalogue is not read and `records` "
                "is empty. The manifest set is valid; K1 is not judged without a catalogue; approval does not "
                "run, so the summary is also not evaluated (U1).")


def works_j1(cid, what, transform):
    @case(cid, what + " " + WHY_WORKS_J1)
    def _():
        p = broken_works(transform)
        return p, ARGS6, expected(p, AT6, summary=["J1", "U1"], result="fail", catalogue_read=False)


works_j1("a-020-works-duplicate-member", "works.json has a record with the member \"title\" twice.",
         lambda b: b.replace(b'"title": "Beta"', b'"title": "Beta", "title": "Beta"', 1))
works_j1("a-021-works-byte-order-mark", "works.json starts with a UTF-8 byte-order mark.",
         lambda b: b"\xef\xbb\xbf" + b)
works_j1("a-022-works-lone-surrogate", "works.json holds a lone high surrogate escape (\\ud800).",
         lambda b: b.replace(b'"title": "Beta"', b'"title": "Beta\\ud800"', 1))
works_j1("a-023-works-invalid-utf8", "works.json holds the byte 0xFF, which is not UTF-8.",
         lambda b: b.replace(b'"title": "Beta"', b'"title": "Beta\xff"', 1))
works_j1("a-024-works-trailing-comma", "works.json has a trailing comma after its last member.",
         lambda b: b.rstrip(b"\n")[:-1].rstrip() + b",\n}\n")
works_j1("a-025-works-leading-zero", "works.json holds the number 01.",
         lambda b: b.replace(b'"title": "Beta"', b'"title": "Beta", "n": 01', 1))
works_j1("a-026-works-comment", "works.json holds a // comment.",
         lambda b: b.replace(b'{\n', b'{\n // comment\n', 1))


@case("a-027-release-not-json", "data/release.json is cut short (not strict JSON): J1 under summary. "
      "Everything else is valid, so every record is approved and published. The summary is not compared "
      "and, because data/release.json is not strict JSON, it is not marked U1 either (§12).")
def _():
    p = base()
    p.release_raw = p.release_bytes()[:40]
    return p, ARGS6, expected(p, AT6, summary=["J1"], result="fail")


# --------------------------------------------------------------------------
# Manifests (§5, §6): codes J1, M1 to M8
# --------------------------------------------------------------------------

WHY_SET_INVALID = ("A manifest is invalid, so the set is invalid: the migration, approval and summary are not "
                   "evaluated; every valid record is U1, and so is the summary.")


def manifest_case(cid, what, mutate, codes, extra_set=(), args=None):
    @case(cid, what + " " + WHY_SET_INVALID)
    def _():
        p = base()
        name = mutate(p)
        return p, args or ARGS6, expected(p, NE, manifests={name: codes}, set_codes=extra_set, summary=["U1"],
                                          result="fail")


def raw(p, name, transform):
    p.manifests[name] = transform(p.manifest_bytes(name))
    return name


def setm(name, member, value):
    def f(p):
        p.manifests[name][member] = value
        return name
    return f


def delm(name, member):
    def f(p):
        del p.manifests[name][member]
        return name
    return f


manifest_case("a-030-manifest-not-json", "0003.json has a trailing comma (J1). It has no valid date, so no "
              "order is inferred for it (no S2).", lambda p: raw(p, "0003.json", lambda b: b.replace(b'"items"', b'"x": 1,, "items"', 1)), ["J1"])
manifest_case("a-031-manifest-duplicate-member", "0006.json has the member \"date\" twice (J1).",
              lambda p: raw(p, "0006.json", lambda b: b.replace(b'"date": "2026-06-10"', b'"date": "2026-06-10", "date": "2026-06-10"', 1)), ["J1"])
manifest_case("a-032-release-wrong-number", "0004.json says \"release\": 5 (M1).", setm("0004.json", "release", 5), ["M1"])
manifest_case("a-033-release-true", "0001.json says \"release\": true; true is never an integer (M1).",
              setm("0001.json", "release", True), ["M1"])
manifest_case("a-034-release-string", "0001.json says \"release\": \"1\" (M1).", setm("0001.json", "release", "1"), ["M1"])
manifest_case("a-035-release-fraction", "0002.json says \"release\": 2.0 (M1).",
              lambda p: raw(p, "0002.json", lambda b: b.replace(b'"release": 2', b'"release": 2.0', 1)), ["M1"])
manifest_case("a-036-date-impossible", "0002.json is dated 2026-02-30 (M2). No order is inferred for it.",
              setm("0002.json", "date", "2026-02-30"), ["M2"])
manifest_case("a-037-date-year-zero", "0001.json is dated 0000-01-10; years run from 0001 (M2).",
              setm("0001.json", "date", "0000-01-10"), ["M2"])
manifest_case("a-038-date-not-leap", "0005.json is dated 2100-02-29; 2100 is not a leap year (M2). 0005 has "
              "no valid date, so no order is inferred between it and 0004 or 0006.", setm("0005.json", "date", "2100-02-29"), ["M2"])
manifest_case("a-039-date-missing", "0003.json has no \"date\" (M3, not M2). With no date, no order is "
              "inferred for it (the readiness review's counterexample).", delm("0003.json", "date"), ["M3"])
manifest_case("a-040-rule-in-rule-1", "0005.json carries \"rule\": \"sha256 and sha3-512\"; a rule-1 manifest "
              "may not (M3).", setm("0005.json", "rule", MARKER), ["M3"])
manifest_case("a-041-rule-missing", "0006.json has no \"rule\" (M3 only).", delm("0006.json", "rule"), ["M3"])
manifest_case("a-042-member-not-allowed", "0002.json has a member \"approved_by\" (M3).",
              setm("0002.json", "approved_by", "someone"), ["M3"])
manifest_case("a-043-note-not-string", "0001.json has \"note\": 5 (M3).", setm("0001.json", "note", 5), ["M3"])
manifest_case("a-044-not-an-object", "0002.json holds an array (M3 alone).",
              lambda p: raw(p, "0002.json", lambda b: b"[]\n"), ["M3"])
manifest_case("a-045-rule-wrong-text", "0006.json says \"rule\": \"sha256\" (M4).", setm("0006.json", "rule", "sha256"), ["M4"])
manifest_case("a-046-rule-wrong-type", "0006.json says \"rule\": 2 (M4).", setm("0006.json", "rule", 2), ["M4"])


def item_mutation(name, fn):
    def f(p):
        fn(p.manifests[name]["items"])
        return name
    return f


manifest_case("a-047-rule-1-item-with-sha3", "An item of 0001.json has a sha3_512 member (M5).",
              item_mutation("0001.json", lambda items: items[0].update(sha3_512="0" * 128)), ["M5"])
manifest_case("a-048-rule-2-item-without-sha3", "An item of 0006.json lacks sha3_512 (M5).",
              item_mutation("0006.json", lambda items: items[3].pop("sha3_512")), ["M5"])
manifest_case("a-049-uppercase-hex", "An item of 0003.json has its sha256 in capitals (M5).",
              item_mutation("0003.json", lambda items: items[0].update(sha256=items[0]["sha256"].upper())), ["M5"])
manifest_case("a-050-key-not-catalogue-key", "An item of 0004.json has the key \"term:concept:Verification\"; "
              "ids are lowercase (M5).", item_mutation("0004.json", lambda items: items[0].update(key="term:concept:Verification")), ["M5"])
manifest_case("a-051-item-not-object", "0002.json's items hold a string (M5).",
              item_mutation("0002.json", lambda items: items.append("relation:beta-extends-alpha")), ["M5"])
manifest_case("a-052-duplicate-key", "0006.json names work:beta twice, both items well formed (M6).",
              item_mutation("0006.json", lambda items: items.append(dict(next(i for i in items if i["key"] == "work:beta")))), ["M6"])
manifest_case("a-053-keyless-items-not-m6", "0002.json's two items both lack a key: M5, and never M6 "
              "by that alone.", item_mutation("0002.json", lambda items: items.extend([{"sha256": "0" * 64}, {"sha256": "1" * 64}])), ["M5"])
manifest_case("a-054-items-empty", "0004.json has \"items\": [] (M7).", setm("0004.json", "items", []), ["M7"])
manifest_case("a-055-items-not-array", "0004.json's items is an object holding a malformed item; M7 only, "
              "no item is inspected.", setm("0004.json", "items", {"key": 5}), ["M7"])


@case("a-056-trusted-mismatch", "A trusted fingerprint for 0002.json differs from the file (M8). " + WHY_SET_INVALID)
def _():
    p = base()
    p.trusted = ("%s  0002.json\n" % ("0" * 64)).encode()
    return p, ARGS6 + ["--trusted-manifests", "{trusted}"], expected(
        p, NE, manifests={"0002.json": ["M8"]}, summary=["U1"], result="fail")


@case("a-057-trusted-malformed-manifest-mismatch", "0003.json is not strict JSON, and a trusted fingerprint "
      "for it differs: both J1 and M8. The file is present, so never T1. " + WHY_SET_INVALID)
def _():
    p = base()
    raw(p, "0003.json", lambda b: b + b"x")
    p.trusted = ("%s  0003.json\n" % ("f" * 64)).encode()
    return p, ARGS6 + ["--trusted-manifests", "{trusted}"], expected(
        p, NE, manifests={"0003.json": ["J1", "M8"]}, summary=["U1"], result="fail")


@case("a-058-trusted-malformed-manifest-match", "0003.json is not strict JSON, and a trusted fingerprint "
      "for it matches its bytes: J1 only, no M8, no T1. " + WHY_SET_INVALID)
def _():
    p = base()
    raw(p, "0003.json", lambda b: b + b"x")
    p.trusted = ("%s  0003.json\n" % sha(p.manifest_bytes("0003.json"))).encode()
    return p, ARGS6 + ["--trusted-manifests", "{trusted}"], expected(
        p, NE, manifests={"0003.json": ["J1"]}, summary=["U1"], result="fail")


# --------------------------------------------------------------------------
# The set (§7): S1, S2, S3, T1
# --------------------------------------------------------------------------

WHY_SET_CODE = "The set is invalid, so the migration, approval and summary are not evaluated (U1)."


def set_case(cid, what, mutate, set_codes, args=None, manifests=None):
    @case(cid, what + " " + WHY_SET_CODE)
    def _():
        p = base()
        mutate(p)
        return p, args or ARGS6, expected(p, NE, manifests=manifests, set_codes=set_codes, summary=["U1"],
                                          result="fail")


set_case("a-060-extra-file", "releases/ holds README.txt (S1). Its line in the report has no release or "
         "rule, its fingerprint, no codes of its own and valid false.",
         lambda p: p.manifests.__setitem__("README.txt", b"notes\n"), ["S1"])
set_case("a-061-folder", "releases/ holds a folder, old/ (S1). Its fingerprint is null.",
         lambda p: p.manifests.__setitem__("old", DIR), ["S1"])
set_case("a-062-gap", "0004.json is missing: the releases are 1, 2, 3, 5, 6 (S1). N is 6, so no S3. "
         "Each remaining manifest is valid.", lambda p: p.manifests.pop("0004.json"), ["S1"])
set_case("a-063-file-0000", "releases/ holds 0000.json, which is not a manifest's name (S1).",
         lambda p: p.manifests.__setitem__("0000.json", b"{}\n"), ["S1"])
set_case("a-064-file-short-name", "releases/ holds 1.json, which is not a manifest's name (S1).",
         lambda p: p.manifests.__setitem__("1.json", b"{}\n"), ["S1"])
set_case("a-065-no-manifests", "releases/ holds no manifest, only README.txt: S1 (a file of another name, "
         "and no manifest), and N is 0 (S3). (An empty folder would not survive in Git.)",
         lambda p: (p.manifests.clear(), p.manifests.__setitem__("README.txt", b"notes\n")), ["S1", "S3"])


@case("a-066-date-earlier", "0003.json is dated before 0002.json (S2). " + WHY_SET_CODE)
def _():
    p = base()
    p.manifests["0003.json"]["date"] = "2026-02-01"
    return p, ARGS6, expected(p, NE, set_codes=["S2"], summary=["U1"], result="fail")


@case("a-067-edition-mismatch", "A valid edition-6 package checked as edition 7 (S3). " + WHY_SET_CODE)
def _():
    p = base()
    return p, ARGS7, expected(p, NE, set_codes=["S3"], summary=["U1"], result="fail")


@case("a-068-history-ends-at-5", "A history ending at 5, checked as edition 5: below the cutover (S3). "
      "Version 2 does not judge it. " + WHY_SET_CODE)
def _():
    p = base()
    p.manifests.pop("0006.json")
    return p, ["--package", "{package}", "--edition", "5"], expected(p, NE, set_codes=["S3"], summary=["U1"],
                                                                   result="fail")


@case("a-069-history-ends-at-5-expected-6", "A history ending at 5 when 6 is expected (S3). " + WHY_SET_CODE)
def _():
    p = base()
    p.manifests.pop("0006.json")
    return p, ARGS6, expected(p, NE, set_codes=["S3"], summary=["U1"], result="fail")


@case("a-070-trusted-missing-file", "A trusted fingerprint names 0009.json, which releases/ does not hold "
      "(T1). " + WHY_SET_CODE)
def _():
    p = base()
    p.trusted = ("%s  0009.json\n" % ("a" * 64)).encode()
    return p, ARGS6 + ["--trusted-manifests", "{trusted}"], expected(p, NE, set_codes=["T1"], summary=["U1"],
                                                                     result="fail")


# --------------------------------------------------------------------------
# The migration (§8) and continuity (§11.3): G1, G2, K1
# --------------------------------------------------------------------------

WHY_STAGE4 = "Stage 4 found a code, so approval and the summary are not evaluated (U1)."


@case("a-080-migration-leaves-one-out", "Manifest 6 leaves out work:beta, named in 0001 and 0003 (G1). "
      + WHY_STAGE4)
def _():
    p = base()
    p.manifests["0006.json"]["items"] = [i for i in p.manifests["0006.json"]["items"] if i["key"] != "work:beta"]
    return p, ARGS6, expected(p, NE, set_codes=["G1"], summary=["U1"], result="fail")


@case("a-081-migration-swaps-one", "Manifest 6 leaves out work:beta and names work:gamma instead, so its "
      "count is unchanged (G1). work:gamma is in no catalogue (K1). " + WHY_STAGE4)
def _():
    p = base()
    items = p.manifests["0006.json"]["items"]
    i = next(k for k, it in enumerate(items) if it["key"] == "work:beta")
    items[i] = {"key": "work:gamma", "sha256": "1" * 64, "sha3_512": "2" * 128}
    return p, ARGS6, expected(p, NE, set_codes=["G1", "K1"], summary=["U1"], result="fail")


@case("a-082-migration-changes-record", "work:beta is changed in the catalogue, and manifest 6 carries the "
      "new version's fingerprints: its SHA-256 differs from 0003's (G2). " + WHY_STAGE4)
def _():
    p = base()
    p.find("work:beta")["title"] = "Beta, changed at the cutover"
    h2, h3 = fps(p.find("work:beta"))
    for it in p.manifests["0006.json"]["items"]:
        if it["key"] == "work:beta":
            it["sha256"], it["sha3_512"] = h2, h3
    p.set_approval("work:beta", 6)
    p.derive_summary()
    return p, ARGS6, expected(p, NE, set_codes=["G2"], summary=["U1"], result="fail")


@case("a-083-migration-removes-one-from-both", "work:beta is removed from both the catalogue and manifest 6 "
      "(G1), and 0001 and 0003 still name it (K1). " + WHY_STAGE4)
def _():
    p = base()
    p.records["works"].pop(1)
    p.manifests["0006.json"]["items"] = [i for i in p.manifests["0006.json"]["items"] if i["key"] != "work:beta"]
    p.derive_summary()
    return p, ARGS6, expected(p, NE, set_codes=["G1", "K1"], summary=["U1"], result="fail")


@case("a-084-migration-stale-hash", "Manifest 6 gives work:beta the SHA-256 of 0001 (its older version), "
      "not of 0003, the latest before the cutover (G2). " + WHY_STAGE4)
def _():
    p = base()
    old = p.manifests["0001.json"]["items"]
    stale = next(i["sha256"] for i in old if i["key"] == "work:beta")
    for it in p.manifests["0006.json"]["items"]:
        if it["key"] == "work:beta":
            it["sha256"] = stale
    return p, ARGS6, expected(p, NE, set_codes=["G2"], summary=["U1"], result="fail")


@case("a-085-key-missing-from-catalogue", "relation:beta-extends-alpha is approved in 0002 and 0006, but is "
      "not in the catalogue (K1): version 2 cannot withdraw a record. " + WHY_STAGE4)
def _():
    p = base()
    p.records["relations"].pop(0)
    p.derive_summary()
    return p, ARGS6, expected(p, NE, set_codes=["K1"], summary=["U1"], result="fail")


# --------------------------------------------------------------------------
# Approval (§9): R2, R3, no fallback
# --------------------------------------------------------------------------

@case("a-090-no-fallback", "Edition 7 approves a changed work:beta; the catalogue holds the release-6 "
      "version, which 0006 approved. The highest-numbered manifest naming work:beta (0007) does not match, "
      "and there is no fallback to 0006: work:beta is not approved (R3). The event and the relation refer to "
      "it (R4). The summary is not evaluated (U1).")
def _():
    p = base()
    six = dict(p.find("work:beta"))
    p.find("work:beta")["title"] = "Beta, second edition"
    edition7(p, ["work:beta"])
    p.records["works"][1] = six
    return p, ARGS7, expected(p, AT6, records={"works/1": MISMATCH, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, summary=["U1"], result="fail")


@case("a-091-invalid-latest-manifest", "Edition 7's 0007.json, which would approve a changed work:beta, has "
      "an impossible date (M2); the catalogue holds the release-6 version, which 0006 approved. The invalid "
      "latest manifest is not skipped in favour of 0006: the set is invalid and nothing is approved. "
      + WHY_SET_INVALID)
def _():
    p = base()
    six = dict(p.find("work:beta"))
    p.find("work:beta")["title"] = "Beta, second edition"
    edition7(p, ["work:beta"])
    p.manifests["0007.json"]["date"] = "2026-07-32"
    p.records["works"][1] = six
    return p, ARGS7, expected(p, NE, manifests={"0007.json": ["M2"]}, summary=["U1"], result="fail")


@case("a-092-record-never-approved", "The catalogue holds work:gamma, which no manifest names (R2). Nothing "
      "refers to it. Not every record is approved, so the summary is not evaluated (U1).")
def _():
    p = base()
    p.records["works"].append({"key": "work:gamma", "id": "gamma", "kind": "software", "collections": [],
                               "title": "Gamma", "approval": {"release": 6, "date": DATES[6], "rule": 2,
                                                              "sha256": "0" * 64, "sha3_512": "0" * 128}})
    return p, ARGS6, expected(p, AT6, records={"works/2": NOT_NAMED}, summary=["U1"], result="fail")


@case("a-093-record-changed", "work:alpha's title is changed in the catalogue after approval: it is not "
      "approved (R3). The event and the relation refer to it (R4). The summary is not evaluated (U1).")
def _():
    p = base()
    p.find("work:alpha")["title"] = "Alpha, edited"
    return p, ARGS6, expected(p, AT6, records={"works/0": MISMATCH, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, summary=["U1"], result="fail")


@case("a-094-sha3-only-changed", "Mutation: manifest 6 gives work:beta a different SHA3-512, its SHA-256 "
      "unchanged. The migration compares SHA-256 only and passes; approval needs both, so work:beta is not "
      "approved (R3). The event and the relation refer to it (R4). The summary is not evaluated (U1).")
def _():
    p = base()
    for it in p.manifests["0006.json"]["items"]:
        if it["key"] == "work:beta":
            it["sha3_512"] = "0" * 128
    p.derive_summary()
    return p, ARGS6, expected(p, AT6, records={"works/1": MISMATCH, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, summary=["U1"], result="fail")


# --------------------------------------------------------------------------
# References and publication (§10): R4, missing, unapproved, transitive
# --------------------------------------------------------------------------

@case("a-100-reference-missing", "work:beta, approved throughout its history, belongs to collection:nowhere, "
      "which is not in the catalogue: it is approved but never published (R4), and so are the event and the "
      "relation that refer to it. Every record is approved, so the summary is evaluated, and it matches.")
def _():
    r = base_records()
    r["works"][1]["collections"] = ["nowhere"]
    p = base(r)
    return p, ARGS6, expected(p, AT6, records={"works/1": UNPUBLISHED6, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, result="fail")


@case("a-101-reference-unapproved", "work:beta is classed under term:domain:art, which is in the catalogue "
      "but in no manifest (R2). work:beta is approved but not published (R4), and so are the event and the "
      "relation. Not every record is approved, so the summary is not evaluated (U1).")
def _():
    r = base_records()
    r["works"][1]["classes"] = {"domain": ["art"]}
    p = base(r)
    p.records["vocabulary"].append({"key": "term:domain:art", "facet": "domain", "id": "art", "label": "Art",
                                    "approval": {"release": 6, "date": DATES[6], "rule": 2,
                                                 "sha256": "0" * 64, "sha3_512": "0" * 128}})
    p.derive_summary()
    return p, ARGS6, expected(p, AT6, records={"vocabulary/8": NOT_NAMED, "works/1": UNPUBLISHED6,
                                               "events/0": UNPUBLISHED6, "relations/0": UNPUBLISHED6},
                              summary=["U1"], result="fail")


@case("a-102-reference-transitive", "term:domain:computing is changed after approval (R3). collection:lab "
      "refers to it, work:alpha to the collection, and the event and the relation to work:alpha: all four "
      "approved, none published (R4). work:beta does not depend on it and is published. The summary is not "
      "evaluated (U1).")
def _():
    p = base()
    p.find("term:domain:computing")["label"] = "Computers"
    return p, ARGS6, expected(p, AT6, records={"vocabulary/6": MISMATCH, "collections/0": UNPUBLISHED6,
                                               "works/0": UNPUBLISHED6, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, summary=["U1"], result="fail")


@case("a-103-reference-check-method", "The event's evidence names check method term:check_method:read, "
      "which is not in the catalogue; the event was approved with it. The event is approved but not "
      "published (R4). Every record is approved, so the summary is evaluated, and it matches.")
def _():
    r = base_records()
    r["events"][0]["evidence"][0]["check"]["method"] = "read"
    p = base(r)
    return p, ARGS6, expected(p, AT6, records={"events/0": UNPUBLISHED6}, result="fail")


# --------------------------------------------------------------------------
# Record validity (§3): R1
# --------------------------------------------------------------------------

def invalid_record_case(cid, what, mutate, judgments):
    @case(cid, what)
    def _():
        p = base()
        mutate(p)
        return p, ARGS6, expected(p, AT6, records=judgments, summary=["U1"], result="fail")


def on(key, fn):
    return lambda p: fn(p.find(key))


invalid_record_case("a-110-collections-string", "work:beta's collections is the string \"lab\", not an "
                    "array: not a valid record (R1). " + WHY_INVALID_BETA,
                    on("work:beta", lambda r: r.update(collections="lab")), INVALID_BETA)


@case("a-111-key-wrong-group", "work:beta is re-keyed term:work_kind:beta in the works array: not a valid work "
      "(R1). And the key work:beta, which manifests name, is no longer in the catalogue (K1), so stage 4 found "
      "a code: approval and the summary are not evaluated (U1).")
def _():
    p = base()
    p.find("work:beta")["key"] = "term:work_kind:beta"
    return p, ARGS6, expected(p, NE, records={"works/1": INVALID}, set_codes=["K1"], summary=["U1"],
                              result="fail")

invalid_record_case("a-112-id-disagrees", "work:beta's id is \"bet\" (R1). " + WHY_INVALID_BETA,
                    on("work:beta", lambda r: r.update(id="bet")), INVALID_BETA)
invalid_record_case("a-113-id-double-hyphen", "work:beta's kind is \"soft--ware\", not an id (R1). "
                    + WHY_INVALID_BETA, on("work:beta", lambda r: r.update(kind="soft--ware")), INVALID_BETA)
invalid_record_case("a-114-event-two-owners", "The event names both a work and a collection (R1). Nothing "
                    "refers to it. Not every record is valid, so the summary is not evaluated (U1).",
                    on("event:alpha-launch", lambda r: r.update(collection="lab")), {"events/0": INVALID})
invalid_record_case("a-115-event-no-owner", "The event names neither a work nor a collection (R1). The "
                    "summary is not evaluated (U1).", on("event:alpha-launch", lambda r: r.pop("work")),
                    {"events/0": INVALID})
invalid_record_case("a-116-term-facet-disagrees", "term:relation:extends says \"facet\": \"domain\" (R1). The "
                    "relation refers to it (R4). The summary is not evaluated (U1).",
                    on("term:relation:extends", lambda r: r.update(facet="domain")),
                    {"vocabulary/5": INVALID, "relations/0": UNPUBLISHED6})
invalid_record_case("a-117-classes-unknown-facet", "collection:lab is classed under the facet \"topic\", "
                    "which is not one of the eleven (R1). work:alpha refers to it (R4), and so do the event and "
                    "the relation through work:alpha. The summary is not evaluated (U1).",
                    on("collection:lab", lambda r: r.update(classes={"topic": ["computing"]})),
                    {"collections/0": INVALID, "works/0": UNPUBLISHED6, "events/0": UNPUBLISHED6,
                     "relations/0": UNPUBLISHED6})


@case("a-118-duplicate-key", "Two records carry the key work:beta, the second a copy of the first: both "
      "invalid (R1). The event and the relation refer to work:beta, which is never approved (R4). The "
      "summary is not evaluated (U1).")
def _():
    p = base()
    p.records["works"].append(dict(p.find("work:beta")))
    return p, ARGS6, expected(p, AT6, records={"works/1": INVALID, "works/2": INVALID, "events/0": UNPUBLISHED6,
                                               "relations/0": UNPUBLISHED6}, summary=["U1"], result="fail")


@case("a-119-not-an-object", "The sections array holds the string \"header\" after the section: not a "
      "record (R1), reported with key null. The summary is not evaluated (U1).")
def _():
    p = base()
    p.records["sections"].append("header")
    return p, ARGS6, expected(p, AT6, records={"sections/1": INVALID}, summary=["U1"], result="fail")


# --------------------------------------------------------------------------
# What a package must show (§11): A1, A2, A3
# --------------------------------------------------------------------------

def approval_case(cid, what, fn):
    @case(cid, what + " Only work:beta's approval member is wrong (A1); the summary is derived from the "
          "manifests, and matches.")
    def _():
        p = base()
        fn(p.find("work:beta")["approval"])
        return p, ARGS6, expected(p, AT6, records={"works/1": rec(True, 6, 2, True, "A1")}, result="fail")


approval_case("a-120-approval-release-wrong", "work:beta's approval says release 5.", lambda a: a.update(release=5))
approval_case("a-121-approval-rule-string", "work:beta's approval says \"rule\": \"2\".", lambda a: a.update(rule="2"))
approval_case("a-122-approval-extra-member", "work:beta's approval has a member \"by\".", lambda a: a.update(by="owner"))
approval_case("a-123-approval-date-wrong", "work:beta's approval gives 0003's date.", lambda a: a.update(date=DATES[3]))
approval_case("a-124-approval-sha3-wrong", "work:beta's approval gives a wrong SHA3-512.",
              lambda a: a.update(sha3_512="0" * 128))


@case("a-125-approval-missing", "work:beta has no approval member (A1). Its published form is unchanged, so "
      "it is approved and published.")
def _():
    p = base()
    del p.find("work:beta")["approval"]
    return p, ARGS6, expected(p, AT6, records={"works/1": rec(True, 6, 2, True, "A1")}, result="fail")


@case("a-126-works-format-old", "works.json says it is version 3 (A2). The catalogue is still read, every "
      "record is approved and published, and data/release.json matches.")
def _():
    p = base()
    p.works_top["format"] = "demarpitman.ai works.json, version 3"
    return p, ARGS6, expected(p, AT6, summary=["A2"], result="fail")


@case("a-127-works-missing-array", "works.json has no \"relations\" (A2): the catalogue is not read and "
      "`records` is empty. The set is valid; K1 is not judged; the summary is not evaluated (U1).")
def _():
    p = base()
    del p.records["relations"]
    return p, ARGS6, expected(p, AT6, summary=["A2", "U1"], result="fail", catalogue_read=False)


def summary_case(cid, what, fn):
    @case(cid, what + " Every record is approved and published; data/release.json differs from the summary the "
          "manifests and records give (A3).")
    def _():
        p = base()
        fn(p)
        return p, ARGS6, expected(p, AT6, summary=["A3"], result="fail")


summary_case("a-130-summary-item-altered", "One item's sha256 is altered.",
             lambda p: p.release["items"][0].update(sha256="0" * 64))
summary_case("a-131-summary-item-missing", "One item is missing.", lambda p: p.release["items"].pop(3))
summary_case("a-132-summary-item-repeated", "One item is repeated.",
             lambda p: p.release["items"].insert(4, dict(p.release["items"][4])))
summary_case("a-133-summary-release-rule-wrong", "The entry for release 5 gives rule 2.",
             lambda p: p.release["releases"][4].update(rule=2))
summary_case("a-134-summary-unsorted", "The items are in catalogue order, not sorted by key.",
             lambda p: p.release["items"].sort(key=lambda i: [r["key"] for r in p.all_records()].index(i["key"])))
summary_case("a-135-summary-integer-as-string", "The entry for release 6 gives \"release\": \"6\".",
             lambda p: p.release["releases"][5].update(release="6"))
summary_case("a-136-summary-extra-member", "data/release.json has an extra member \"edition\".",
             lambda p: p.release.update(edition=6))
summary_case("a-137-summary-format-wrong", "data/release.json says it is version 2.",
             lambda p: p.release.update(format="demarpitman.ai public release manifest, version 2"))
summary_case("a-138-summary-release-missing", "The entry for release 3 is missing.",
             lambda p: p.release["releases"].pop(2))


@case("a-139-changed-manifest-unchanged-summary", "Mutation: 0005.json's bytes change (its items' members "
      "reordered and re-indented), with the same meaning; data/release.json still gives the old file's "
      "fingerprint. Approval is unaffected; the summary is not (A3).")
def _():
    p = base()
    m = p.manifests["0005.json"]
    p.manifests["0005.json"] = (json.dumps({"items": [{"sha256": i["sha256"], "key": i["key"]} for i in m["items"]],
                                            "date": m["date"], "release": m["release"]}, indent=3,
                                           ensure_ascii=False) + "\n").encode()
    return p, ARGS6, expected(p, AT6, summary=["A3"], result="fail")


# --------------------------------------------------------------------------
# Mutations that keep the canonical bytes: all pass
# --------------------------------------------------------------------------

@case("a-140-mutation-member-order", "Mutation: every record's members written in reverse order in "
      "works.json. The canonical bytes are unchanged: pass.")
def _():
    p = base()
    for g in GROUPS:
        p.records[g] = [dict(reversed(list(r.items()))) for r in p.records[g]]
    return p, ARGS6, expected(p, AT6, result="pass")


@case("a-141-mutation-whitespace", "Mutation: works.json and data/release.json written on one line with no "
      "spaces. Pass.")
def _():
    p = base()
    p.works_raw = json.dumps(json.loads(p.works_bytes()), ensure_ascii=False, separators=(",", ":")).encode()
    p.release_raw = json.dumps(p.release, ensure_ascii=False, separators=(",", ":")).encode()
    return p, ARGS6, expected(p, AT6, result="pass")


@case("a-142-mutation-ascii-escapes", "Mutation: works.json written with every non-ASCII character escaped "
      "(\\uXXXX). The base catalogue has none, so this adds an é to work:beta's title throughout its history "
      "first. Pass.")
def _():
    r = base_records()
    r["works"][1]["title"] = "Bêta"
    p = base(r)
    p.works_raw = (json.dumps(json.loads(p.works_bytes()), ensure_ascii=True, indent=1) + "\n").encode()
    return p, ARGS6, expected(p, AT6, result="pass")


@case("a-143-mutation-manifest-reordered-with-summary", "Mutation: manifest 6's items in reverse order and "
      "its members reordered; data/release.json gives the new file's fingerprint. Pass.")
def _():
    p = base()
    m = p.manifests["0006.json"]
    p.manifests["0006.json"] = {"items": list(reversed(m["items"])), "note": m["note"], "rule": m["rule"],
                                "date": m["date"], "release": m["release"]}
    p.derive_summary()
    return p, ARGS6, expected(p, AT6, result="pass")


# --------------------------------------------------------------------------
# Usage errors: exit status 2
# --------------------------------------------------------------------------

def usage_case(cid, what, args, mutate=None):
    @case(cid, "Usage error, exit status 2: " + what)
    def _():
        p = base()
        if mutate:
            mutate(p)
        return p, args, "error"


usage_case("a-150-edition-missing", "no --edition.", ["--package", "{package}"])
usage_case("a-151-edition-leading-zero", "--edition 06.", ["--package", "{package}", "--edition", "06"])
usage_case("a-152-edition-zero", "--edition 0.", ["--package", "{package}", "--edition", "0"])
usage_case("a-153-edition-too-large", "--edition 10000.", ["--package", "{package}", "--edition", "10000"])
usage_case("a-154-edition-signed", "--edition +6.", ["--package", "{package}", "--edition", "+6"])
usage_case("a-155-unknown-argument", "an unknown argument --verbose.", ARGS6 + ["--verbose", "yes"])
usage_case("a-156-package-twice", "--package given twice.", ARGS6 + ["--package", "{package}"])
usage_case("a-157-package-missing", "--package names a folder that does not exist.",
           ["--package", "no-such-package-folder-a157", "--edition", "6"])
usage_case("a-158-works-missing", "docs/works.json is missing.", ARGS6, lambda p: p.omit.add("docs/works.json"))
usage_case("a-159-release-missing", "data/release.json is missing.", ARGS6, lambda p: p.omit.add("data/release.json"))
usage_case("a-160-releases-missing", "releases/ is missing.", ARGS6, lambda p: p.omit.add("releases"))
usage_case("a-161-trusted-uppercase", "a trusted line in capitals.", ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s  0001.json\n" % ("A" * 64)).encode()))
usage_case("a-162-trusted-twice", "a file named twice in the trusted file.", ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s  0001.json\n%s  0001.json\n" % ("a" * 64, "a" * 64)).encode()))
usage_case("a-163-trusted-no-final-line-feed", "the trusted file does not end with a line feed.",
           ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s  0001.json" % ("a" * 64)).encode()))
usage_case("a-164-trusted-blank-line", "the trusted file has a blank line.", ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s  0001.json\n\n" % ("a" * 64)).encode()))
usage_case("a-165-trusted-one-space", "a trusted line with one space before the name.",
           ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s 0001.json\n" % ("a" * 64)).encode()))
usage_case("a-166-trusted-bad-name", "a trusted line naming 1.json.", ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s  1.json\n" % ("a" * 64)).encode()))
usage_case("a-167-trusted-file-missing", "--trusted-manifests names a file that does not exist.",
           ARGS6 + ["--trusted-manifests", "no-such-trusted-file-a167.txt"])
usage_case("a-168-trusted-crlf", "a trusted line ending in a carriage return and a line feed.",
           ARGS6 + ["--trusted-manifests", "{trusted}"],
           lambda p: setattr(p, "trusted", ("%s  0001.json\r\n" % ("a" * 64)).encode()))


# --------------------------------------------------------------------------
# Writing the suite
# --------------------------------------------------------------------------

def edition_of(args):
    if "--edition" in args:
        i = args.index("--edition")
        if i + 1 < len(args):
            return int(args[i + 1])
    raise ValueError("no edition")


def main():
    if len(sys.argv) != 2:
        sys.exit("usage: python3 -I suite-a.py OUTDIR")
    out = sys.argv[1]
    if os.path.exists(out) and os.listdir(out):
        sys.exit(f"{out} is not empty")
    ids = [c[0] for c in CASES]
    if len(ids) != len(set(ids)) or ids != sorted(ids):
        sys.exit("case ids must be unique and in order")
    written = {}
    folders = [""]
    for cid, description, fn in CASES:
        got = fn()
        canonical = {}
        if len(got) == 4:
            p, args, report, vectors = got
            for gi, text in vectors.items():
                g, i = gi.split("/")
                r = p.records[g][int(i)]
                mine = canon(form(r))
                if mine != text:
                    sys.exit(f"{cid}: the hand-written vector for {gi} disagrees with the canonicalizer:\n{text}\n{mine}")
                b = text.encode("utf-8")
                h2, h3 = hashlib.sha256(b).hexdigest(), hashlib.sha3_512(b).hexdigest()
                latest = max((n for n, m in p.manifests.items() if isinstance(m, dict) and number_of(n)
                              and any(it.get("key") == r["key"] for it in m["items"])), key=number_of)
                given = next(it for it in p.manifests[latest]["items"] if it["key"] == r["key"])
                if (given.get("sha256"), given.get("sha3_512")) != (h2, h3):
                    sys.exit(f"{cid}: the vector for {gi} is not what {latest} approves")
                canonical[gi] = {"hex": b.hex(), "sha256": h2, "sha3_512": h3}
        else:
            p, args, report = got
        if report == "error":
            expect = {"exit": 2, "report": {"rules": 2, "result": "error", "error": "not compared"}}
        else:
            report["expected_edition"] = edition_of(args)
            expect = {"exit": result_of(report), "report": report}
        files, dirs = p.write(cid)
        cj = {"id": cid, "suite": "A", "author": AUTHOR, "description": description, "args": args,
              "expect": expect}
        if canonical:
            cj["canonical"] = canonical
        for path, data in files.items():
            written[f"{cid}/{path}"] = data
        written[f"{cid}/case.json"] = dump(cj)
        folders.append(cid)
        folders.extend(f"{cid}/{d}" for d in dirs)
    os.makedirs(out, exist_ok=True)
    for d in sorted(set(folders)):
        os.makedirs(os.path.join(out, d), exist_ok=True)
    for path in sorted(written):
        full = os.path.join(out, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "wb") as f:
            f.write(written[path])
    inventory = "".join(f"{sha(written[p])}  {p}\n" for p in sorted(written, key=lambda s: s.encode()))
    with open(os.path.join(out, "SHA256SUMS"), "wb") as f:
        f.write(inventory.encode())
    print(f"suite A: {len(CASES)} cases, {len(written)} files; inventory SHA-256 {sha(inventory.encode())}")


if __name__ == "__main__":
    main()
