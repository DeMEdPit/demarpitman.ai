# SPDX-License-Identifier: CC0-1.0
"""Deterministic generator for Suite B (demarpitman.ai approval rules v2).

Run as:
    python3 -I suite-b.py OUTDIR

Writes Suite B test case folders and OUTDIR/SHA256SUMS.
Uses the Python standard library only; reads no external files; no clock or randomness.
"""

import hashlib
import json
import os
import sys

AUTHOR = "Antigravity (Google DeepMind, model build unconfirmed)"
WORKS_FORMAT = "demarpitman.ai works.json, version 4"
RELEASE_FORMAT = "demarpitman.ai public release manifest, version 3"
RULE2_STRING = "sha256 and sha3-512"
GROUPS = ("sections", "vocabulary", "collections", "works", "events", "relations")

CANONICAL_ESCAPES = {
    '"': '\\"',
    "\\": "\\\\",
    "\b": "\\b",
    "\t": "\\t",
    "\n": "\\n",
    "\f": "\\f",
    "\r": "\\r",
}


def encode_canonical_str(s):
    out = ['"']
    for ch in s:
        esc = CANONICAL_ESCAPES.get(ch)
        if esc is not None:
            out.append(esc)
        else:
            cp = ord(ch)
            if cp < 0x20:
                out.append(f"\\u{cp:04x}")
            else:
                out.append(ch)
    out.append('"')
    return "".join(out)


def canonical_bytes(value):
    """Compute canonical UTF-8 bytes per section 4 (published form)."""
    t = type(value)
    if t is dict:
        parts = []
        for k, v in sorted(value.items(), key=lambda kv: kv[0].encode("utf-8")):
            parts.append(encode_canonical_str(k) + ":" + canonical_bytes(v).decode("utf-8"))
        return ("{" + ",".join(parts) + "}").encode("utf-8")
    if t is list:
        parts = [canonical_bytes(v).decode("utf-8") for v in value]
        return ("[" + ",".join(parts) + "]").encode("utf-8")
    if t is str:
        return encode_canonical_str(value).encode("utf-8")
    if t is int:
        return str(value).encode("utf-8")
    if value is True:
        return b"true"
    if value is False:
        return b"false"
    if value is None:
        return b"null"
    raise TypeError(f"Unsupported canonical value type: {t}")


def record_fingerprints(rec):
    pub = {k: v for k, v in rec.items() if k != "approval"}
    cb = canonical_bytes(pub)
    return cb, hashlib.sha256(cb).hexdigest(), hashlib.sha3_512(cb).hexdigest()


def json_bytes(obj):
    return (json.dumps(obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def deep_copy(obj):
    return json.loads(json.dumps(obj, ensure_ascii=False))


def make_base_records():
    """Return a rich set of records across all 6 catalogue groups."""
    return {
        "sections": [
            {
                "key": "section:intro",
                "title": "Introduction",
                "order": 1,
                "active": True,
                "subtitle": None,
            },
        ],
        "vocabulary": [
            {"key": "term:domain:arch", "facet": "domain", "id": "arch", "label": "Architecture"},
            {"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay", "label": "Essay"},
            {"key": "term:lifecycle:live", "facet": "lifecycle", "id": "live", "label": "Live"},
            {"key": "term:event_kind:audit", "facet": "event_kind", "id": "audit", "label": "Audit"},
            {"key": "term:evidence_kind:log", "facet": "evidence_kind", "id": "log", "label": "Log"},
            {"key": "term:check_method:manual", "facet": "check_method", "id": "manual", "label": "Manual"},
            {"key": "term:relation:cites", "facet": "relation", "id": "cites", "label": "Cites"},
        ],
        "collections": [
            {
                "key": "collection:core",
                "id": "core",
                "title": "Core Works",
                "classes": {"domain": ["arch"]},
            },
            {
                "key": "collection:plain",
                "id": "plain",
                "title": "Plain Collection",
                "classes": {},
            },
        ],
        "works": [
            {
                "key": "work:alpha",
                "id": "alpha",
                "title": "Alpha Café / Entry",
                "collections": ["core"],
                "kind": "essay",
                "lifecycle": "live",
                "classes": {"domain": ["arch"]},
                "tags": ["first", "second"],
            },
            {
                "key": "work:beta",
                "id": "beta",
                "title": "Beta",
                "collections": [],
                "kind": "essay",
            },
        ],
        "events": [
            {
                "key": "event:ev-work",
                "id": "ev-work",
                "work": "alpha",
                "kind": "audit",
                "evidence": [
                    {
                        "kind": "log",
                        "check": {"method": "manual", "reviewer": "team"},
                        "target": "beta",
                        "note": "verified",
                    },
                    {
                        "kind": "log",
                    },
                ],
            },
            {
                "key": "event:ev-coll",
                "id": "ev-coll",
                "collection": "plain",
                "kind": "audit",
            },
        ],
        "relations": [
            {
                "key": "relation:rel-1",
                "id": "rel-1",
                "source": "alpha",
                "target": "beta",
                "type": "cites",
            },
        ],
    }


def make_small_records():
    """Return a minimal 2-record catalogue for focused single-code tests."""
    return {
        "sections": [
            {"key": "section:s1", "title": "First"},
            {"key": "section:s2", "title": "Second"},
        ],
        "vocabulary": [],
        "collections": [],
        "works": [],
        "events": [],
        "relations": [],
    }


def build_valid_package(
    records_by_group,
    edition=6,
    dates=None,
    r1_override_sha256=None,
    r7_changed_keys=None,
    r7_added_keys=None,
    manifest_notes=None,
    works_extra=None,
):
    """Build a valid package dict: {rel_path: bytes} plus per-record approval metadata.

    records_by_group: dict group -> list of record dicts (without 'approval').
    r1_override_sha256: optional dict key -> old sha256 placed in manifest 1, then
        superseded by current sha256 in manifest 4 (tests latest-wins in 1..5).
    r7_changed_keys: set of keys updated in edition 7 (manifest 1..6 get a distinct
        prior sha256/sha3_512, manifest 7 gets the current fingerprints).
    r7_added_keys: set of keys introduced for the first time in edition 7 (omitted
        from manifests 1..6, present in manifest 7).
    """
    r1_override_sha256 = r1_override_sha256 or {}
    r7_changed_keys = set(r7_changed_keys or ())
    r7_added_keys = set(r7_added_keys or ())
    manifest_notes = manifest_notes or {}
    works_extra = works_extra or {}

    if dates is None:
        dates = {
            1: "2026-01-10",
            2: "2026-02-10",
            3: "2026-03-10",
            4: "2026-03-10",  # equal date to release 3 is allowed
            5: "2026-05-10",
            6: "2026-06-10",
            7: "2026-07-10",
        }

    # Compute fingerprints of every current record.
    flat = []  # (group, index, rec_copy, cb, sha256, sha3_512)
    for group in GROUPS:
        for idx, rec in enumerate(records_by_group[group]):
            rec_copy = deep_copy(rec)
            cb, h256, h512 = record_fingerprints(rec_copy)
            flat.append((group, idx, rec_copy, cb, h256, h512))

    # Pre-edition-7 historical fingerprints for r7_changed_keys.
    prior_hashes = {}
    for _, _, rec, _, _, _ in flat:
        k = rec["key"]
        if k in r7_changed_keys:
            old_bytes = ("old-version-of-" + k).encode("utf-8")
            prior_hashes[k] = (
                hashlib.sha256(old_bytes).hexdigest(),
                hashlib.sha3_512(old_bytes).hexdigest(),
            )

    # Keys present in releases 1..6 (everything not in r7_added_keys).
    base_flat = [entry for entry in flat if entry[2]["key"] not in r7_added_keys]

    # Build manifests 1..edition.
    # Spread keys cleanly across 1..5 so every manifest 1..5 is non-empty,
    # and every base key appears in at least one of 1..5.
    manifests_dict = {}
    for r in range(1, min(edition, 5) + 1):
        items = []
        for idx, (_, _, rec, _, h256, _) in enumerate(base_flat):
            k = rec["key"]
            target_h256 = prior_hashes[k][0] if k in prior_hashes else h256
            if r == 1 and k in r1_override_sha256:
                items.append({"key": k, "sha256": r1_override_sha256[k]})
            elif r == 1 or (r == 4 and k in r1_override_sha256) or (idx % 5 == (r - 1)):
                items.append({"key": k, "sha256": target_h256})
        if not items:
            first_k = base_flat[0][2]["key"]
            first_h = prior_hashes[first_k][0] if first_k in prior_hashes else base_flat[0][4]
            items.append({"key": first_k, "sha256": first_h})
        mobj = {
            "release": r,
            "date": dates[r],
            "items": items,
        }
        if r in manifest_notes:
            for nk, nv in manifest_notes[r].items():
                mobj[nk] = nv
        manifests_dict[r] = mobj

    if edition >= 6:
        m6_items = []
        for _, _, rec, _, h256, h512 in base_flat:
            k = rec["key"]
            if k in prior_hashes:
                p256, p512 = prior_hashes[k]
                m6_items.append({"key": k, "sha256": p256, "sha3_512": p512})
            else:
                m6_items.append({"key": k, "sha256": h256, "sha3_512": h512})
        m6 = {
            "release": 6,
            "date": dates[6],
            "rule": RULE2_STRING,
            "items": m6_items,
        }
        if 6 in manifest_notes:
            for nk, nv in manifest_notes[6].items():
                m6[nk] = nv
        manifests_dict[6] = m6

    if edition >= 7:
        m7_items = []
        for _, _, rec, _, h256, h512 in flat:
            k = rec["key"]
            if k in r7_changed_keys or k in r7_added_keys:
                m7_items.append({"key": k, "sha256": h256, "sha3_512": h512})
        m7 = {
            "release": 7,
            "date": dates[7],
            "rule": RULE2_STRING,
            "items": m7_items,
        }
        if 7 in manifest_notes:
            for nk, nv in manifest_notes[7].items():
                m7[nk] = nv
        manifests_dict[7] = m7

    # Serialize manifests and record their file SHA-256s.
    files = {}
    manifest_file_hashes = {}
    for r in range(1, edition + 1):
        fname = f"{r:04d}.json"
        raw = json_bytes(manifests_dict[r])
        files[f"releases/{fname}"] = raw
        manifest_file_hashes[r] = sha256_bytes(raw)

    # Determine each record's approval release/date/rule and attach approval block.
    works_obj = {"format": WORKS_FORMAT}
    for ek, ev in works_extra.items():
        works_obj[ek] = ev
    for g in GROUPS:
        works_obj[g] = []

    rec_meta = []
    release_items = []
    for group, idx, rec_copy, cb, h256, h512 in flat:
        k = rec_copy["key"]
        if edition >= 7 and (k in r7_changed_keys or k in r7_added_keys):
            appr_rel = 7
        else:
            appr_rel = min(edition, 6)
        appr_date = dates[appr_rel]
        appr_rule = 1 if appr_rel <= 5 else 2
        rec_copy["approval"] = {
            "release": appr_rel,
            "date": appr_date,
            "rule": appr_rule,
            "sha256": h256,
            "sha3_512": h512,
        }
        works_obj[group].append(rec_copy)
        rec_meta.append({
            "group": group,
            "index": idx,
            "key": k,
            "release": appr_rel,
            "rule": appr_rule,
            "date": appr_date,
            "cb": cb,
            "sha256": h256,
            "sha3_512": h512,
        })
        release_items.append({
            "key": k,
            "sha256": h256,
            "sha3_512": h512,
            "release": appr_rel,
            "date": appr_date,
            "rule": appr_rule,
        })

    release_items.sort(key=lambda it: it["key"].encode("utf-8"))

    release_summary = {
        "format": RELEASE_FORMAT,
        "fingerprints": RULE2_STRING,
        "releases": [
            {
                "release": r,
                "date": dates[r],
                "rule": 1 if r <= 5 else 2,
                "manifest_sha256": manifest_file_hashes[r],
            }
            for r in range(1, edition + 1)
        ],
        "items": release_items,
    }

    files["docs/works.json"] = json_bytes(works_obj)
    files["data/release.json"] = json_bytes(release_summary)

    return {
        "files": files,
        "manifests": manifests_dict,
        "manifest_hashes": manifest_file_hashes,
        "works": works_obj,
        "release_summary": release_summary,
        "rec_meta": rec_meta,
    }


def make_manifests_report(files, dirs=None, overrides=None):
    """Build expected manifests report array from explicit author judgments.

    Mechanically computes only each file's sha256; validity and codes are stated
    explicitly via overrides (defaulting to valid=True, codes=[] for NNNN.json).
    """
    dirs = set(dirs or ())
    overrides = overrides or {}
    entries = []

    rel_entries = {}
    for path, data in files.items():
        if path.startswith("releases/"):
            name = path[len("releases/"):]
            rel_entries[name] = ("file", sha256_bytes(data))
    for d in dirs:
        if d.startswith("releases/"):
            name = d[len("releases/"):]
            rel_entries[name] = ("dir", None)

    for name in sorted(rel_entries.keys(), key=lambda s: s.encode("utf-8")):
        kind, digest = rel_entries[name]
        if name in overrides:
            ov = overrides[name]
            entries.append({
                "file": name,
                "release": ov["release"],
                "rule": ov["rule"],
                "sha256": None if kind == "dir" else digest,
                "valid": ov["valid"],
                "codes": sorted(ov["codes"]),
            })
        else:
            num = int(name[:4])
            entries.append({
                "file": name,
                "release": num,
                "rule": 1 if num <= 5 else 2,
                "sha256": digest,
                "valid": True,
                "codes": [],
            })
    return entries


def make_records_report(rec_meta, default_mode="pass", overrides=None):
    """Build expected records report array from explicit author judgments.

    default_mode:
      - "pass": approved=True, published=True, codes=[]
      - "u1":   approved=False, release=None, rule=None, published=False, codes=["U1"]
    overrides: dict of (group, index) -> partial dict overriding fields.
    """
    overrides = overrides or {}
    out = []
    for rm in rec_meta:
        gid = (rm["group"], rm["index"])
        if default_mode == "pass":
            entry = {
                "group": rm["group"],
                "index": rm["index"],
                "key": rm["key"],
                "approved": True,
                "release": rm["release"],
                "rule": rm["rule"],
                "published": True,
                "codes": [],
            }
        elif default_mode == "u1":
            entry = {
                "group": rm["group"],
                "index": rm["index"],
                "key": rm["key"],
                "approved": False,
                "release": None,
                "rule": None,
                "published": False,
                "codes": ["U1"],
            }
        else:
            raise ValueError(f"Unknown default_mode: {default_mode}")
        if gid in overrides:
            entry.update(overrides[gid])
            entry["codes"] = sorted(entry["codes"])
        out.append(entry)
    return out


def make_report(edition, result, manifests, set_valid, set_codes, records, summary_valid, summary_codes):
    return {
        "rules": 2,
        "expected_edition": edition,
        "result": result,
        "manifests": manifests,
        "set": {"valid": set_valid, "codes": sorted(set_codes)},
        "records": records,
        "summary": {"valid": summary_valid, "codes": sorted(summary_codes)},
    }


def make_canonical_vectors(rec_meta, wanted_positions):
    """Build canonical vectors dict for specified (group, index) pairs."""
    out = {}
    for rm in rec_meta:
        pos = (rm["group"], rm["index"])
        if pos in wanted_positions:
            out[f"{rm['group']}/{rm['index']}"] = {
                "hex": rm["cb"].hex(),
                "sha256": rm["sha256"],
                "sha3_512": rm["sha3_512"],
            }
    return out


def build_all_cases():
    cases = []

    def add_case(
        cid,
        description,
        args,
        expect_exit,
        expect_report,
        files=None,
        dirs=None,
        trusted_bytes=None,
        canonical=None,
        include_package_dir=True,
    ):
        case_obj = {
            "id": cid,
            "suite": "B",
            "author": AUTHOR,
            "description": description,
            "args": args,
            "expect": {
                "exit": expect_exit,
                "report": expect_report,
            },
        }
        if canonical is not None:
            case_obj["canonical"] = canonical
        cases.append({
            "id": cid,
            "case_json": case_obj,
            "files": files or {},
            "dirs": dirs or [],
            "trusted_bytes": trusted_bytes,
            "include_package_dir": include_package_dir,
        })

    std_args_6 = ["--package", "{package}", "--edition", "6"]
    std_args_7 = ["--package", "{package}", "--edition", "7"]
    trusted_args_6 = ["--package", "{package}", "--edition", "6", "--trusted-manifests", "{trusted}"]

    # =========================================================================
    # A. POSITIVE CONTROLS
    # =========================================================================

    # 1. Valid package at edition 6 (all 6 groups, notes, extra works.json fields,
    #    release 1->4 override carried into release 6, matching trusted.txt)
    old_intro_h256 = sha256_bytes(b'{"key":"section:intro","title":"Old"}')
    pkg = build_valid_package(
        make_base_records(),
        edition=6,
        r1_override_sha256={"section:intro": old_intro_h256},
        manifest_notes={
            1: {"note": "initial release"},
            6: {"release_note": "rule 2 cutover", "note": "verified"},
        },
        works_extra={"generated_by": "suite-b", "meta_float": 1.5},
    )
    trusted_lines = (
        f"{pkg['manifest_hashes'][1]}  0001.json\n"
        f"{pkg['manifest_hashes'][6]}  0006.json\n"
    ).encode("utf-8")
    add_case(
        "b-pos-edition-6",
        "Valid edition 6 package covering all six groups, optional fields, manifest notes, release 1-to-4 supersede before cutover, and matching trusted manifests.",
        trusted_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        trusted_bytes=trusted_lines,
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 0), ("works", 0), ("events", 0)}),
    )

    # 2. Valid edition 7 that changes an existing record
    pkg = build_valid_package(
        make_small_records(),
        edition=7,
        r7_changed_keys={"section:s2"},
    )
    add_case(
        "b-pos-edition-7-change",
        "Valid edition 7 package where section:s2 is changed and re-approved under rule 2 in manifest 7 while section:s1 remains approved at release 6.",
        std_args_7,
        0,
        make_report(
            7, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 1)}),
    )

    # 3. Valid edition 7 that adds a brand-new record first approved under rule 2
    recs = make_small_records()
    recs["sections"].append({"key": "section:s3", "title": "Added in Release 7"})
    pkg = build_valid_package(
        recs,
        edition=7,
        r7_added_keys={"section:s3"},
    )
    add_case(
        "b-pos-edition-7-add",
        "Valid edition 7 package adding section:s3 for the first time under rule 2 in manifest 7.",
        std_args_7,
        0,
        make_report(
            7, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 2)}),
    )

    # 4. Valid edition 6 with a relation whose source and target are the same work
    recs = {
        "sections": [],
        "vocabulary": [
            {"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay"},
            {"key": "term:relation:revises", "facet": "relation", "id": "revises"},
        ],
        "collections": [],
        "works": [
            {"key": "work:solo", "id": "solo", "collections": [], "kind": "essay"},
        ],
        "events": [],
        "relations": [
            {"key": "relation:self-loop", "id": "self-loop", "source": "solo", "target": "solo", "type": "revises"},
        ],
    }
    pkg = build_valid_package(recs, edition=6)
    add_case(
        "b-pos-relation-same-work",
        "Valid edition 6 package containing a relation whose source and target are the same work (not a record-reference cycle).",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
    )

    # =========================================================================
    # B. CANONICAL BYTES VECTORS AND REFUSED NUMBERS
    # =========================================================================

    # 5. Every canonical escape + unescaped characters (/, DEL, U+2028, U+2029, non-ASCII, emoji)
    esc_text = (
        'quote:" slash:\\ bs:\b tab:\t lf:\n ff:\f cr:\r '
        'nul:\x00 soh:\x01 bel:\x07 vt:\x0b us:\x1f '
        'solidus:/ del:\x7f ls:\u2028 ps:\u2029 eacute:é cjk:字 emoji:😀'
    )
    recs = {
        "sections": [
            {"key": "section:escapes", "sample": esc_text},
        ],
        "vocabulary": [],
        "collections": [],
        "works": [],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    # Rewrite the emoji inside docs/works.json as a JSON surrogate pair \uD83D\uDE00
    # and the solidus as \/ to confirm unescaping before canonicalization.
    works_text = pkg["files"]["docs/works.json"].decode("utf-8")
    works_text = works_text.replace("😀", "\\uD83D\\uDE00").replace("solidus:/", "solidus:\\/")
    pkg["files"]["docs/works.json"] = works_text.encode("utf-8")
    add_case(
        "b-canon-escapes",
        "Canonical bytes test covering every section-4 escape, unescaped /, U+007F, U+2028, U+2029, non-ASCII, and a surrogate pair \\uD83D\\uDE00.",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 0)}),
    )

    # 6. "é" vs "\u00e9", and precomposed U+00E9 vs combining U+0065 U+0301 (no normalization)
    recs = {
        "sections": [
            {"key": "section:esc-eq", "word": "café"},
            {
                "key": "section:nfc-nfd",
                "é": "precomposed",
                "e\u0301": "decomposed",
                "pair": ["é", "e\u0301"],
            },
        ],
        "vocabulary": [],
        "collections": [],
        "works": [],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    # Write "café" in record 0 as "caf\u00e9" in works.json
    works_text = pkg["files"]["docs/works.json"].decode("utf-8").replace('"café"', '"caf\\u00e9"')
    pkg["files"]["docs/works.json"] = works_text.encode("utf-8")
    add_case(
        "b-canon-unicode-equiv",
        "Canonical bytes test: \\u00e9 equals literal é, while precomposed é (U+00E9) and combining e+U+0301 remain distinct without Unicode normalization.",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 0), ("sections", 1)}),
    )

    # 7. Member order by UTF-8 bytes, array order, and boundary integers
    recs = {
        "sections": [
            {
                "key": "section:order-ints",
                "😀": 1,
                "é": 2,
                "z": 3,
                "aa": 4,
                "a": 5,
                "Z": 6,
                "\x80": 7,
                "\x7f": 8,
                "arr": [3, 1, 2, "b", "a", None, True, False, {"b": 1, "a": 2}],
                "ints": [0, -1, 1, -9223372036854775808, 9223372036854775807],
            },
        ],
        "vocabulary": [],
        "collections": [],
        "works": [],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    add_case(
        "b-canon-ordering-and-ints",
        "Canonical bytes test: UTF-8 byte sorting of object keys (prefix, case, ASCII, BMP, astral), preserved array order, and int64 boundary integers.",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 0)}),
    )

    # 8. Refused numbers in records: 1.5, 1.0, 1e2, -0, INT64_MAX+1, INT64_MIN-1 -> R1 each (not J1)
    recs = {
        "sections": [
            {"key": "section:n-frac", "v": 0},
            {"key": "section:n-dotzero", "v": 0},
            {"key": "section:n-exp", "v": 0},
            {"key": "section:n-negzero", "v": 0},
            {"key": "section:n-overflow-pos", "v": 0},
            {"key": "section:n-overflow-neg", "v": 0},
        ],
        "vocabulary": [],
        "collections": [],
        "works": [],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    # Inject exact JSON number lexemes into each record in docs/works.json
    raw_works = pkg["files"]["docs/works.json"].decode("utf-8")
    replacements = [
        ('"key": "section:n-frac",\n      "v": 0', '"key": "section:n-frac",\n      "v": 1.5'),
        ('"key": "section:n-dotzero",\n      "v": 0', '"key": "section:n-dotzero",\n      "v": 1.0'),
        ('"key": "section:n-exp",\n      "v": 0', '"key": "section:n-exp",\n      "v": 1e2'),
        ('"key": "section:n-negzero",\n      "v": 0', '"key": "section:n-negzero",\n      "v": -0'),
        ('"key": "section:n-overflow-pos",\n      "v": 0', '"key": "section:n-overflow-pos",\n      "v": 9223372036854775808'),
        ('"key": "section:n-overflow-neg",\n      "v": 0', '"key": "section:n-overflow-neg",\n      "v": -9223372036854775809'),
    ]
    for old, new in replacements:
        assert old in raw_works
        raw_works = raw_works.replace(old, new, 1)
    pkg["files"]["docs/works.json"] = raw_works.encode("utf-8")
    r1_overrides = {
        ("sections", i): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R1"]}
        for i in range(6)
    }
    add_case(
        "b-canon-refused-numbers",
        "Valid RFC 8259 non-integer numbers (1.5, 1.0, 1e2, -0, int64 overflow/underflow) make each record invalid (R1), not J1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", r1_overrides),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # =========================================================================
    # C. EACH CODE PRODUCED ON PURPOSE (ALONE WHERE POSSIBLE)
    # =========================================================================

    # 9. J1 on a manifest (trailing comma)
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["releases/0006.json"] = b'{"release": 6,}\n'
    add_case(
        "b-code-j1-manifest",
        "Manifest 0006.json has a trailing comma (not strict JSON), producing J1 on 0006.json.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["J1"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 10. J1 on works.json (duplicate object key via \u0061 escape)
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["docs/works.json"] = b'{"a": 1, "\\u0061": 2}\n'
    add_case(
        "b-code-j1-dup-key",
        "docs/works.json has duplicate member names (a and \\u0061), producing J1 and U1 on summary with empty records.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            [],
            False, ["J1", "U1"],
        ),
        files=pkg["files"],
    )

    # 11. J1 ALONE on summary (lone high surrogate in data/release.json)
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["data/release.json"] = b'{"bad": "\\uD800"}\n'
    add_case(
        "b-code-j1-lone-surrogate",
        "data/release.json contains a lone high surrogate \\uD800, producing J1 alone on summary (no U1).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["J1"],
        ),
        files=pkg["files"],
    )

    # 12. J1 ALONE on summary (UTF-8 BOM in data/release.json)
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["data/release.json"] = b"\xef\xbb\xbf" + pkg["files"]["data/release.json"]
    add_case(
        "b-code-j1-bom",
        "data/release.json begins with a UTF-8 BOM, producing J1 alone on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["J1"],
        ),
        files=pkg["files"],
    )

    # 13. M1 on a manifest (release number mismatch)
    pkg = build_valid_package(make_small_records(), edition=6)
    m3 = deep_copy(pkg["manifests"][3])
    m3["release"] = 4
    pkg["files"]["releases/0003.json"] = json_bytes(m3)
    add_case(
        "b-code-m1",
        "Manifest 0003.json declares release 4 instead of 3, producing M1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0003.json": {"release": 3, "rule": 1, "valid": False, "codes": ["M1"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 14. M1 on a manifest with -0 (valid RFC 8259 JSON, not a section-2 integer)
    pkg = build_valid_package(make_small_records(), edition=6)
    m3_text = pkg["files"]["releases/0003.json"].decode("utf-8").replace('"release": 3', '"release": -0', 1)
    pkg["files"]["releases/0003.json"] = m3_text.encode("utf-8")
    add_case(
        "b-code-m1-negzero",
        "Manifest 0003.json has release -0 (strict JSON but not a section-2 integer), producing M1 rather than J1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0003.json": {"release": 3, "rule": 1, "valid": False, "codes": ["M1"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 15. M2 on a manifest (non-leap-year Feb 29)
    pkg = build_valid_package(make_small_records(), edition=6)
    m4 = deep_copy(pkg["manifests"][4])
    m4["date"] = "2026-02-29"
    pkg["files"]["releases/0004.json"] = json_bytes(m4)
    add_case(
        "b-code-m2",
        "Manifest 0004.json has invalid calendar date 2026-02-29, producing M2 (and no S2).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0004.json": {"release": 4, "rule": 1, "valid": False, "codes": ["M2"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 16. M3 on a rule-1 manifest with 'rule' member (M3, not M4)
    pkg = build_valid_package(make_small_records(), edition=6)
    m5 = deep_copy(pkg["manifests"][5])
    m5["rule"] = RULE2_STRING
    pkg["files"]["releases/0005.json"] = json_bytes(m5)
    add_case(
        "b-code-m3-rule1-has-rule",
        "Rule-1 manifest 0005.json contains a rule member, producing M3 and not M4.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0005.json": {"release": 5, "rule": 1, "valid": False, "codes": ["M3"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 17. M3 on a non-object strict JSON manifest
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["releases/0002.json"] = b"[]\n"
    add_case(
        "b-code-m3-not-object",
        "Manifest 0002.json is a strict JSON array rather than an object, producing M3 alone on 0002.json.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0002.json": {"release": 2, "rule": 1, "valid": False, "codes": ["M3"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 18. M3 on a manifest with non-string *note member
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["editor_note"] = 42
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-m3-bad-note",
        "Manifest 0006.json has a non-string member ending in note (editor_note: 42), producing M3.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M3"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 19. M4 on a rule-2 manifest with wrong rule string
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["rule"] = "sha256"
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-m4",
        "Manifest 0006.json has wrong rule string under rule 2, producing M4.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M4"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 20. M5 on a rule-2 manifest missing sha3_512 on an item
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    del m6["items"][0]["sha3_512"]
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-m5-missing-sha3",
        "Manifest 0006.json has an item lacking sha3_512 under rule 2, producing M5.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M5"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 21. M5 on a manifest item with uppercase hex
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["items"][0]["sha256"] = m6["items"][0]["sha256"].upper()
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-m5-upper-hex",
        "Manifest 0006.json has uppercase hex in sha256, producing M5.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M5"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 22. M6 on a manifest with duplicate item key
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["items"].append(deep_copy(m6["items"][0]))
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-m6",
        "Manifest 0006.json lists section:s1 twice in items, producing M6.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M6"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 23. M7 on a manifest with empty items array
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["items"] = []
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-m7",
        "Manifest 0006.json has an empty items array, producing M7.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M7"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 24. M8 on a manifest whose sha256 differs from trusted.txt
    pkg = build_valid_package(make_small_records(), edition=6)
    wrong_hash = "0" * 64
    add_case(
        "b-code-m8",
        "Trusted fingerprint for 0006.json does not match its bytes, producing M8.",
        trusted_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["M8"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
        trusted_bytes=f"{wrong_hash}  0006.json\n".encode("utf-8"),
    )

    # 25. M8 together with J1 on a malformed manifest (and never T1)
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["releases/0006.json"] = b"{not json\n"
    add_case(
        "b-code-m8-with-j1",
        "Manifest 0006.json is malformed JSON and mismatches trusted.txt, producing both J1 and M8 on 0006.json and never T1.",
        trusted_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0006.json": {"release": 6, "rule": 2, "valid": False, "codes": ["J1", "M8"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
        trusted_bytes=f"{'a' * 64}  0006.json\n".encode("utf-8"),
    )

    # 26. S1 gap (0003.json missing; also 0004 date < 0002 date does NOT trigger S2 across gap)
    pkg = build_valid_package(
        make_small_records(),
        edition=6,
        dates={
            1: "2026-01-10",
            2: "2026-04-10",
            3: "2026-04-10",
            4: "2026-03-01",
            5: "2026-05-10",
            6: "2026-06-10",
        },
    )
    del pkg["files"]["releases/0003.json"]
    add_case(
        "b-code-s1-gap",
        "Manifest 0003.json is missing (gap), producing S1; S2 is not inferred across the gap between 0002.json and 0004.json.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["S1"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 27. S1 extra file and extra subfolder in releases/
    pkg = build_valid_package(make_small_records(), edition=6)
    pkg["files"]["releases/notes.txt"] = b"extra file\n"
    extra_dirs = ["releases/extra-dir"]
    add_case(
        "b-code-s1-extra-entries",
        "releases/ holds a non-manifest file (notes.txt) and a subfolder (extra-dir), producing S1 with sha256 for the file and null for the folder.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"], dirs=extra_dirs, overrides={
                "notes.txt": {"release": None, "rule": None, "valid": False, "codes": []},
                "extra-dir": {"release": None, "rule": None, "valid": False, "codes": []},
            }),
            False, ["S1"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
        dirs=extra_dirs,
    )

    # 28. S2 date regression (0004.json earlier than 0003.json)
    pkg = build_valid_package(
        make_small_records(),
        edition=6,
        dates={
            1: "2026-01-10",
            2: "2026-02-10",
            3: "2026-04-10",
            4: "2026-03-10",
            5: "2026-05-10",
            6: "2026-06-10",
        },
    )
    add_case(
        "b-code-s2",
        "Manifest 0004.json has an earlier date than 0003.json, producing S2.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["S2"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 29. S3 expected edition mismatch (6 manifests, --edition 7)
    pkg = build_valid_package(make_small_records(), edition=6)
    add_case(
        "b-code-s3-mismatch",
        "Package has manifests 1..6 but expected edition is 7, producing S3.",
        std_args_7,
        1,
        make_report(
            7, "fail",
            make_manifests_report(pkg["files"]),
            False, ["S3"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 30. S3 edition below 6 (5 manifests, --edition 5) -> fail with S3, NOT exit 2
    pkg = build_valid_package(make_small_records(), edition=5)
    add_case(
        "b-code-s3-below-6",
        "Package has manifests 1..5 with expected edition 5 (below cutover 6), producing S3 with exit status 1.",
        ["--package", "{package}", "--edition", "5"],
        1,
        make_report(
            5, "fail",
            make_manifests_report(pkg["files"]),
            False, ["S3"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 31. T1 trusted fingerprint names a missing manifest file
    pkg = build_valid_package(make_small_records(), edition=6)
    add_case(
        "b-code-t1",
        "trusted.txt names 0007.json which is absent from releases/, producing T1.",
        trusted_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["T1"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
        trusted_bytes=f"{'b' * 64}  0007.json\n".encode("utf-8"),
    )

    # =========================================================================
    # D. MIGRATION (§8) AND CONTINUITY (K1)
    # =========================================================================

    # 32. G1: one record from 1..5 left out of manifest 6 (record stays in catalogue)
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["items"] = [it for it in m6["items"] if it["key"] != "section:s2"]
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-mig-g1-omit",
        "Migration failure: section:s2 from releases 1..5 is omitted from manifest 6, producing G1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["G1"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 33. G1: one key swapped for another in manifest 6 (count unchanged, both in catalogue)
    recs = make_small_records()
    recs["sections"].append({"key": "section:s3", "title": "Third"})
    pkg = build_valid_package(recs, edition=6)
    # Remove section:s3 from manifests 1..5 so 1..5 have {s1, s2},
    # and make manifest 6 have {s1, s3} (same count 2, swapped key).
    for r in range(1, 6):
        mr = deep_copy(pkg["manifests"][r])
        mr["items"] = [it for it in mr["items"] if it["key"] != "section:s3"]
        if not mr["items"]:
            mr["items"] = [deep_copy(pkg["manifests"][1]["items"][0])]
        pkg["files"][f"releases/{r:04d}.json"] = json_bytes(mr)
    m6 = deep_copy(pkg["manifests"][6])
    m6["items"] = [it for it in m6["items"] if it["key"] != "section:s2"]
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-mig-g1-swap",
        "Migration failure: manifest 6 swaps section:s2 for section:s3 (item count unchanged), producing G1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["G1"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 34. G2: a record changed together with matching new fingerprints in manifest 6
    pkg = build_valid_package(make_small_records(), edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["sections"][1]["title"] = "Tampered at Cutover"
    _, new_h256, new_h512 = record_fingerprints(works_mod["sections"][1])
    works_mod["sections"][1]["approval"]["sha256"] = new_h256
    works_mod["sections"][1]["approval"]["sha3_512"] = new_h512
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    m6 = deep_copy(pkg["manifests"][6])
    for it in m6["items"]:
        if it["key"] == "section:s2":
            it["sha256"] = new_h256
            it["sha3_512"] = new_h512
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-mig-g2-changed-with-match",
        "Migration failure: section:s2 is changed together with matching new fingerprints in manifest 6, caught as G2.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["G2"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 35. G1 + K1: one record removed from BOTH catalogue and manifest 6
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["items"] = [it for it in m6["items"] if it["key"] != "section:s2"]
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    works_mod = deep_copy(pkg["works"])
    works_mod["sections"] = [works_mod["sections"][0]]
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-mig-g1-k1-removed-both",
        "Migration and continuity failure: section:s2 is removed from both the catalogue and manifest 6, producing both G1 and K1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["G1", "K1"],
            make_records_report([pkg["rec_meta"][0]], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 36. K1 alone: valid migration 1..6, but one historically approved record is removed from catalogue
    pkg = build_valid_package(make_small_records(), edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["sections"] = [works_mod["sections"][0]]
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-code-k1",
        "Historically approved key section:s2 is absent from docs/works.json while migration is valid, producing K1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["K1"],
            make_records_report([pkg["rec_meta"][0]], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # =========================================================================
    # E. RECORD VALIDITY (R1), APPROVAL (R2, R3), NO FALLBACK, INVALID LATEST
    # =========================================================================

    # 37. R1: duplicate key across catalogue -> both records get R1 (and no K1)
    pkg = build_valid_package(make_small_records(), edition=6)
    works_mod = deep_copy(pkg["works"])
    dup_rec = deep_copy(works_mod["sections"][0])
    works_mod["sections"].append(dup_rec)
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    rec_meta_dup = list(pkg["rec_meta"]) + [{
        "group": "sections",
        "index": 2,
        "key": "section:s1",
        "release": None,
        "rule": None,
    }]
    add_case(
        "b-code-r1-dup-key",
        "Duplicate key section:s1 in docs/works.json makes both elements invalid (R1) while section:s2 still passes.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(rec_meta_dup, "pass", {
                ("sections", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R1"]},
                ("sections", 2): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R1"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 38. R1: optional member present with null (work.lifecycle = null)
    recs = {
        "sections": [],
        "vocabulary": [{"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay"}],
        "collections": [],
        "works": [{"key": "work:w1", "id": "w1", "collections": [], "kind": "essay"}],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["works"][0]["lifecycle"] = None
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-code-r1-null-optional",
        "Optional work member lifecycle set to null (not absent, not an id) makes work:w1 invalid (R1).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("works", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R1"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 39. R1: event with BOTH work and collection
    recs = {
        "sections": [],
        "vocabulary": [
            {"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay"},
            {"key": "term:event_kind:audit", "facet": "event_kind", "id": "audit"},
        ],
        "collections": [{"key": "collection:c1", "id": "c1"}],
        "works": [{"key": "work:w1", "id": "w1", "collections": ["c1"], "kind": "essay"}],
        "events": [{"key": "event:e1", "id": "e1", "work": "w1", "kind": "audit"}],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["events"][0]["collection"] = "c1"
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-code-r1-event-both",
        "Event record has both work and collection members instead of exactly one, producing R1.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("events", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R1"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 40. R2: valid record in catalogue not named in any manifest
    pkg = build_valid_package(make_small_records(), edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["sections"].append({"key": "section:unapproved", "title": "Not In Any Manifest"})
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    rec_meta_extra = list(pkg["rec_meta"]) + [{
        "group": "sections",
        "index": 2,
        "key": "section:unapproved",
        "release": None,
        "rule": None,
    }]
    add_case(
        "b-code-r2",
        "Valid record section:unapproved is not named in any manifest, producing R2 on it and U1 on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(rec_meta_extra, "pass", {
                ("sections", 2): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R2"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 41. R3: sha256 matches, ONLY sha3_512 differs in manifest 6
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    orig_512 = m6["items"][1]["sha3_512"]
    flipped_512 = ("0" if orig_512[0] != "0" else "1") + orig_512[1:]
    m6["items"][1]["sha3_512"] = flipped_512
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-r3-sha3-mismatch",
        "Manifest 6 matches section:s2's sha256 (passing migration) but mismatches sha3_512, producing R3.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("sections", 1): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R3"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 42. Approval: NO FALLBACK after a later rule-2 approval (edition 7)
    # Build edition 6 matching current s2, then add manifest 7 with new fingerprints for s2.
    pkg = build_valid_package(make_small_records(), edition=6)
    m7 = {
        "release": 7,
        "date": "2026-07-10",
        "rule": RULE2_STRING,
        "items": [
            {
                "key": "section:s2",
                "sha256": sha256_bytes(b"newer-version-of-s2"),
                "sha3_512": hashlib.sha3_512(b"newer-version-of-s2").hexdigest(),
            }
        ],
    }
    pkg["files"]["releases/0007.json"] = json_bytes(m7)
    add_case(
        "b-appr-no-fallback",
        "Edition 7 names section:s2 with new fingerprints while works.json still matches manifest 6; no fallback is allowed, producing R3.",
        std_args_7,
        1,
        make_report(
            7, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("sections", 1): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R3"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 43. Approval: invalid latest manifest (manifest 7 invalid) beside valid 1..6
    pkg = build_valid_package(
        make_small_records(),
        edition=7,
        r7_changed_keys={"section:s2"},
    )
    m7_bad = deep_copy(pkg["manifests"][7])
    m7_bad["rule"] = "bad-rule"
    pkg["files"]["releases/0007.json"] = json_bytes(m7_bad)
    add_case(
        "b-appr-invalid-latest",
        "Manifest 7 is invalid (M4) beside valid manifests 1..6; checker must not ignore it, giving U1 to all records and summary.",
        std_args_7,
        1,
        make_report(
            7, "fail",
            make_manifests_report(pkg["files"], overrides={
                "0007.json": {"release": 7, "rule": 2, "valid": False, "codes": ["M4"]},
            }),
            False, [],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # =========================================================================
    # F. REFERENCES AND PUBLICATION (R4: MISSING, UNAPPROVED, TRANSITIVE)
    # =========================================================================

    # 44. R4 alone: approved work references a collection missing from catalogue
    #     (Stage 6 still runs because all records are valid & approved!)
    recs = {
        "sections": [],
        "vocabulary": [{"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay"}],
        "collections": [],
        "works": [{"key": "work:orphan", "id": "orphan", "collections": ["missing-coll"], "kind": "essay"}],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    add_case(
        "b-ref-r4-missing",
        "Approved work:orphan references a missing collection; gets R4 alone while summary still passes Stage 6.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("works", 0): {"approved": True, "release": 6, "rule": 2, "published": False, "codes": ["R4"]},
            }),
            True, [],
        ),
        files=pkg["files"],
    )

    # 45. R4: approved collection references an unapproved (R2) term
    recs = {
        "sections": [],
        "vocabulary": [],
        "collections": [{"key": "collection:c1", "id": "c1", "classes": {"domain": ["arch"]}}],
        "works": [],
        "events": [],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["vocabulary"].append({"key": "term:domain:arch", "facet": "domain", "id": "arch"})
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    rec_meta_ref = [
        {"group": "vocabulary", "index": 0, "key": "term:domain:arch", "release": None, "rule": None},
        pkg["rec_meta"][0],
    ]
    add_case(
        "b-ref-r4-unapproved",
        "collection:c1 references unapproved term:domain:arch (R2), so collection:c1 is approved but gets R4.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(rec_meta_ref, "pass", {
                ("vocabulary", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R2"]},
                ("collections", 0): {"approved": True, "release": 6, "rule": 2, "published": False, "codes": ["R4"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 46. R4 transitive: 4-level chain event:e1 -> work:w1 -> collection:c1 -> term:domain:arch (unapproved)
    recs = {
        "sections": [],
        "vocabulary": [
            {"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay"},
            {"key": "term:event_kind:audit", "facet": "event_kind", "id": "audit"},
        ],
        "collections": [{"key": "collection:c1", "id": "c1", "classes": {"domain": ["arch"]}}],
        "works": [{"key": "work:w1", "id": "w1", "collections": ["c1"], "kind": "essay"}],
        "events": [{"key": "event:e1", "id": "e1", "work": "w1", "kind": "audit"}],
        "relations": [],
    }
    pkg = build_valid_package(recs, edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["vocabulary"].append({"key": "term:domain:arch", "facet": "domain", "id": "arch"})
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    # Reorder rec_meta to match catalogue order (vocabulary now has index 2)
    rec_meta_chain = [
        pkg["rec_meta"][0],
        pkg["rec_meta"][1],
        {"group": "vocabulary", "index": 2, "key": "term:domain:arch", "release": None, "rule": None},
        pkg["rec_meta"][2],
        pkg["rec_meta"][3],
        pkg["rec_meta"][4],
    ]
    add_case(
        "b-ref-r4-transitive",
        "Transitive reference blocking: unapproved term:domain:arch blocks collection:c1, work:w1, and event:e1 (all three get R4).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(rec_meta_chain, "pass", {
                ("vocabulary", 2): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R2"]},
                ("collections", 0): {"approved": True, "release": 6, "rule": 2, "published": False, "codes": ["R4"]},
                ("works", 0): {"approved": True, "release": 6, "rule": 2, "published": False, "codes": ["R4"]},
                ("events", 0): {"approved": True, "release": 6, "rule": 2, "published": False, "codes": ["R4"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # =========================================================================
    # G. SUMMARY AND APPROVAL METADATA (A1, A2, A3)
    # =========================================================================

    # 47. A1 alone: tampered approval.release (non-int float 6.0 inside approval -> A1, not R1!)
    pkg = build_valid_package(make_small_records(), edition=6)
    works_text = pkg["files"]["docs/works.json"].decode("utf-8").replace('"release": 6', '"release": 6.0', 1)
    pkg["files"]["docs/works.json"] = works_text.encode("utf-8")
    add_case(
        "b-code-a1-nonint-release",
        "Record section:s1 has approval.release = 6.0 (non-integer inside approval, outside published form), producing A1 alone while remaining approved and published.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("sections", 0): {"approved": True, "release": 6, "rule": 2, "published": True, "codes": ["A1"]},
            }),
            True, [],
        ),
        files=pkg["files"],
    )

    # 48. A2 alone: wrong format in docs/works.json (six arrays present, catalogue still read, Stage 6 runs!)
    pkg = build_valid_package(make_small_records(), edition=6)
    works_mod = deep_copy(pkg["works"])
    works_mod["format"] = "demarpitman.ai works.json, version 3"
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-code-a2-bad-format",
        "docs/works.json has wrong format string while all six arrays exist; catalogue is still read and Stage 6 runs, producing A2 alone on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["A2"],
        ),
        files=pkg["files"],
    )

    # 49. A2 + U1: docs/works.json missing one of the six arrays
    pkg = build_valid_package(make_small_records(), edition=6)
    works_mod = deep_copy(pkg["works"])
    del works_mod["relations"]
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-code-a2-missing-array",
        "docs/works.json lacks the relations array; catalogue is not read (records empty), producing A2 and U1 on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            [],
            False, ["A2", "U1"],
        ),
        files=pkg["files"],
    )

    # 50. A3 alone: data/release.json missing an item
    pkg = build_valid_package(make_small_records(), edition=6)
    rel_mod = deep_copy(pkg["release_summary"])
    rel_mod["items"] = rel_mod["items"][:1]
    pkg["files"]["data/release.json"] = json_bytes(rel_mod)
    add_case(
        "b-code-a3-missing-item",
        "data/release.json omits one catalogue item, producing A3 alone on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["A3"],
        ),
        files=pkg["files"],
    )

    # 51. A3 alone: data/release.json repeats an item
    pkg = build_valid_package(make_small_records(), edition=6)
    rel_mod = deep_copy(pkg["release_summary"])
    rel_mod["items"].append(deep_copy(rel_mod["items"][0]))
    pkg["files"]["data/release.json"] = json_bytes(rel_mod)
    add_case(
        "b-code-a3-repeated-item",
        "data/release.json repeats an item, producing A3 alone on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["A3"],
        ),
        files=pkg["files"],
    )

    # 52. A3 alone: data/release.json items not sorted by UTF-8 key order
    pkg = build_valid_package(make_small_records(), edition=6)
    rel_mod = deep_copy(pkg["release_summary"])
    rel_mod["items"] = list(reversed(rel_mod["items"]))
    pkg["files"]["data/release.json"] = json_bytes(rel_mod)
    add_case(
        "b-code-a3-unsorted-items",
        "data/release.json has items in reverse key order, producing A3 alone on summary.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["A3"],
        ),
        files=pkg["files"],
    )

    # 53. A3 alone: manifest 0006.json changed (added note) beside unchanged data/release.json
    pkg = build_valid_package(make_small_records(), edition=6)
    m6 = deep_copy(pkg["manifests"][6])
    m6["note"] = "reformatted without updating release.json"
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-code-a3-stale-manifest-hash",
        "Manifest 0006.json gains a valid note member while data/release.json keeps its old manifest_sha256, producing A3 alone.",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["A3"],
        ),
        files=pkg["files"],
    )

    # =========================================================================
    # H. USAGE / EXIT STATUS 2 CASES
    # =========================================================================

    err_report = {"rules": 2, "result": "error", "error": "usage error"}

    # 54. Malformed --edition (leading zero)
    pkg = build_valid_package(make_small_records(), edition=6)
    add_case(
        "b-err-edition-leading-zero",
        "CLI usage error: --edition 06 has a leading zero (exit status 2).",
        ["--package", "{package}", "--edition", "06"],
        2,
        err_report,
        files=pkg["files"],
    )

    # 55. Repeated --edition argument
    pkg = build_valid_package(make_small_records(), edition=6)
    add_case(
        "b-err-repeated-arg",
        "CLI usage error: --edition is given twice (exit status 2).",
        ["--package", "{package}", "--edition", "6", "--edition", "6"],
        2,
        err_report,
        files=pkg["files"],
    )

    # 56. Missing package directory
    add_case(
        "b-err-missing-package",
        "Package folder does not exist (exit status 2).",
        std_args_6,
        2,
        err_report,
        files={},
        include_package_dir=False,
    )

    # 57. Malformed trusted.txt: missing trailing line feed
    pkg = build_valid_package(make_small_records(), edition=6)
    add_case(
        "b-err-trusted-no-lf",
        "Malformed trusted-manifests file: line does not end with a line feed (exit status 2).",
        trusted_args_6,
        2,
        err_report,
        files=pkg["files"],
        trusted_bytes=f"{pkg['manifest_hashes'][6]}  0006.json".encode("utf-8"),
    )

    # 58. Malformed trusted.txt: duplicate filename
    pkg = build_valid_package(make_small_records(), edition=6)
    h6 = pkg["manifest_hashes"][6]
    add_case(
        "b-err-trusted-dup",
        "Malformed trusted-manifests file: 0006.json appears twice (exit status 2).",
        trusted_args_6,
        2,
        err_report,
        files=pkg["files"],
        trusted_bytes=f"{h6}  0006.json\n{h6}  0006.json\n".encode("utf-8"),
    )

    # 59. Malformed trusted.txt: 0000.json out of range 0001..9999
    pkg = build_valid_package(make_small_records(), edition=6)
    add_case(
        "b-err-trusted-0000",
        "Malformed trusted-manifests file: 0000.json is outside 0001..9999 (exit status 2).",
        trusted_args_6,
        2,
        err_report,
        files=pkg["files"],
        trusted_bytes=f"{'c' * 64}  0000.json\n".encode("utf-8"),
    )

    # =========================================================================
    # I. SMALL MUTATION SET (1 base valid package + 9 targeted mutations)
    # =========================================================================

    def make_mut_base():
        recs = {
            "sections": [
                {
                    "key": "section:mut-intro",
                    "title": "Café / Overview",
                    "order": 1,
                    "items": ["alpha", "beta"],
                },
            ],
            "vocabulary": [
                {"key": "term:work_kind:essay", "facet": "work_kind", "id": "essay"},
            ],
            "collections": [
                {"key": "collection:mut-col", "id": "mut-col", "title": "Collection"},
            ],
            "works": [
                {
                    "key": "work:mut-work",
                    "id": "mut-work",
                    "title": "Main Work",
                    "collections": ["mut-col"],
                    "kind": "essay",
                },
            ],
            "events": [],
            "relations": [],
        }
        return build_valid_package(recs, edition=6)

    # 60. Mutation 0: Base valid package (PASS)
    pkg = make_mut_base()
    add_case(
        "b-mut-00-base",
        "Mutation set base: valid edition 6 package.",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
        canonical=make_canonical_vectors(pkg["rec_meta"], {("sections", 0)}),
    )

    # 61. Mutation 1: Reorder record members + formatting whitespace (PASS)
    pkg = make_mut_base()
    works_mod = deep_copy(pkg["works"])
    sec = works_mod["sections"][0]
    works_mod["sections"][0] = {
        "approval": sec["approval"],
        "items": sec["items"],
        "order": sec["order"],
        "title": sec["title"],
        "key": sec["key"],
    }
    pkg["files"]["docs/works.json"] = (
        json.dumps(works_mod, ensure_ascii=False, indent=4) + "\n"
    ).encode("utf-8")
    add_case(
        "b-mut-01-reorder-members",
        "Mutation: reorder a record's JSON object members and whitespace (canonical bytes unchanged -> pass).",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
    )

    # 62. Mutation 2: Write "é" as "\u00e9" and "/" as "\/" (PASS)
    pkg = make_mut_base()
    works_text = pkg["files"]["docs/works.json"].decode("utf-8")
    works_text = works_text.replace("Café / Overview", "Caf\\u00e9 \\/ Overview", 1)
    pkg["files"]["docs/works.json"] = works_text.encode("utf-8")
    add_case(
        "b-mut-02-escape-eacute",
        "Mutation: write é as \\u00e9 and / as \\/ in record text (canonical bytes unchanged -> pass).",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
    )

    # 63. Mutation 3: Replace precomposed é (U+00E9) with decomposed e + U+0301 (FAIL R3)
    pkg = make_mut_base()
    works_text = pkg["files"]["docs/works.json"].decode("utf-8")
    works_text = works_text.replace("Café / Overview", "Cafe\u0301 / Overview", 1)
    pkg["files"]["docs/works.json"] = works_text.encode("utf-8")
    add_case(
        "b-mut-03-nfd-eacute",
        "Mutation: replace precomposed é (U+00E9) with decomposed e+U+0301 (no Unicode normalization -> R3).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("sections", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R3"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 64. Mutation 4: Swap array order inside record (FAIL R3)
    pkg = make_mut_base()
    works_mod = deep_copy(pkg["works"])
    works_mod["sections"][0]["items"] = ["beta", "alpha"]
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-mut-04-swap-array",
        "Mutation: swap elements in record array ['alpha','beta'] -> ['beta','alpha'] (array order matters -> R3).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("sections", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R3"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 65. Mutation 5: Edit one character of work title (FAIL R3)
    pkg = make_mut_base()
    works_mod = deep_copy(pkg["works"])
    works_mod["works"][0]["title"] = "Main Work!"
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-mut-05-edit-work",
        "Mutation: change one character in work:mut-work title without updating manifests (R3).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("works", 0): {"approved": False, "release": None, "rule": None, "published": False, "codes": ["R3"]},
            }),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 66. Mutation 6: Edit work title AND update manifest 6 fingerprints together (FAIL G2)
    pkg = make_mut_base()
    works_mod = deep_copy(pkg["works"])
    works_mod["works"][0]["title"] = "Main Work!"
    _, new_h256, new_h512 = record_fingerprints(works_mod["works"][0])
    works_mod["works"][0]["approval"]["sha256"] = new_h256
    works_mod["works"][0]["approval"]["sha3_512"] = new_h512
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    m6 = deep_copy(pkg["manifests"][6])
    for it in m6["items"]:
        if it["key"] == "work:mut-work":
            it["sha256"] = new_h256
            it["sha3_512"] = new_h512
    pkg["files"]["releases/0006.json"] = json_bytes(m6)
    add_case(
        "b-mut-06-edit-work-and-m6",
        "Mutation (two respects): edit work:mut-work and update manifest 6 with matching fingerprints (migration catches G2).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            False, ["G2"],
            make_records_report(pkg["rec_meta"], "u1"),
            False, ["U1"],
        ),
        files=pkg["files"],
    )

    # 67. Mutation 7: Alter approval.date on one record (FAIL A1)
    pkg = make_mut_base()
    works_mod = deep_copy(pkg["works"])
    works_mod["works"][0]["approval"]["date"] = "2026-06-11"
    pkg["files"]["docs/works.json"] = json_bytes(works_mod)
    add_case(
        "b-mut-07-edit-approval-date",
        "Mutation: alter approval.date on work:mut-work by one day (A1 alone; record stays approved and published).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass", {
                ("works", 0): {"approved": True, "release": 6, "rule": 2, "published": True, "codes": ["A1"]},
            }),
            True, [],
        ),
        files=pkg["files"],
    )

    # 68. Mutation 8: Drop one item from data/release.json (FAIL A3)
    pkg = make_mut_base()
    rel_mod = deep_copy(pkg["release_summary"])
    rel_mod["items"] = [it for it in rel_mod["items"] if it["key"] != "work:mut-work"]
    pkg["files"]["data/release.json"] = json_bytes(rel_mod)
    add_case(
        "b-mut-08-drop-summary-item",
        "Mutation: omit work:mut-work from data/release.json (A3 alone).",
        std_args_6,
        1,
        make_report(
            6, "fail",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            False, ["A3"],
        ),
        files=pkg["files"],
    )

    # 69. Mutation 9: Add valid note to manifest 6 AND update data/release.json manifest_sha256 (PASS)
    pkg = make_mut_base()
    m6 = deep_copy(pkg["manifests"][6])
    m6["note"] = "harmless note"
    m6_bytes = json_bytes(m6)
    pkg["files"]["releases/0006.json"] = m6_bytes
    rel_mod = deep_copy(pkg["release_summary"])
    rel_mod["releases"][5]["manifest_sha256"] = sha256_bytes(m6_bytes)
    pkg["files"]["data/release.json"] = json_bytes(rel_mod)
    add_case(
        "b-mut-09-add-note-and-update-summary",
        "Mutation (two respects): add a valid note member to 0006.json and update its manifest_sha256 in data/release.json (pass).",
        std_args_6,
        0,
        make_report(
            6, "pass",
            make_manifests_report(pkg["files"]),
            True, [],
            make_records_report(pkg["rec_meta"], "pass"),
            True, [],
        ),
        files=pkg["files"],
    )

    return cases


def write_suite(outdir):
    if os.path.exists(outdir):
        if not os.path.isdir(outdir):
            raise SystemExit(f"error: OUTDIR exists and is not a directory: {outdir}")
        if os.listdir(outdir):
            raise SystemExit(f"error: OUTDIR is not empty: {outdir}")
    else:
        os.makedirs(outdir, exist_ok=True)

    cases = build_all_cases()
    written = {}  # rel_path (with '/') -> bytes

    def write_file(rel_parts, data):
        rel_posix = "/".join(rel_parts)
        full_path = os.path.join(outdir, *rel_parts)
        os.makedirs(os.path.dirname(full_path), exist_ok=True)
        with open(full_path, "wb") as f:
            f.write(data)
        written[rel_posix] = data

    for c in cases:
        cid = c["id"]
        if c["include_package_dir"]:
            os.makedirs(os.path.join(outdir, cid, "package"), exist_ok=True)
            for rel_path, data in sorted(c["files"].items(), key=lambda kv: kv[0].encode("utf-8")):
                parts = [cid, "package"] + rel_path.split("/")
                write_file(parts, data)
            for rel_dir in c["dirs"]:
                os.makedirs(os.path.join(outdir, cid, "package", *rel_dir.split("/")), exist_ok=True)
        if c["trusted_bytes"] is not None:
            write_file([cid, "trusted.txt"], c["trusted_bytes"])
        write_file([cid, "case.json"], json_bytes(c["case_json"]))

    # Write OUTDIR/SHA256SUMS sorted by relative path in UTF-8 byte order.
    lines = []
    for rel_posix in sorted(written.keys(), key=lambda s: s.encode("utf-8")):
        digest = sha256_bytes(written[rel_posix])
        lines.append(f"{digest}  {rel_posix}\n")
    sums_bytes = "".join(lines).encode("utf-8")
    with open(os.path.join(outdir, "SHA256SUMS"), "wb") as f:
        f.write(sums_bytes)


def main(argv=None):
    if argv is None:
        argv = sys.argv[1:]
    if len(argv) != 1:
        sys.stderr.write("usage: python3 -I suite-b.py OUTDIR\n")
        return 2
    write_suite(argv[0])
    return 0


if __name__ == "__main__":
    sys.exit(main())
