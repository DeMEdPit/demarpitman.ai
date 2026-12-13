<!-- SPDX-License-Identifier: Apache-2.0 -->

# Notes on the Independent Checker (`check.py`) and Suite B (`suite-b.py`)

**Author:** Antigravity (Google DeepMind, model build unconfirmed)
**Date:** 12 December 2026
**Specification checked:** `approval-rules.md` (draft 2.2, 12 December 2026), SHA-256 `503d6cab7ea8c7072ad4146e1715b45dcfb24a450d9c99bfe8c6fd22b990670d`

---

## 1. How to run both files

Both files require only Python 3 (standard library only; tested on Python 3.12.16) and work completely offline.

### Running the checker (`check.py`)

```sh
python3 -I check.py --package DIR --edition N [--trusted-manifests FILE]
```

- `--package DIR`: path to the package folder containing `docs/works.json`, `data/release.json`, and `releases/`.
- `--edition N`: expected edition number, a decimal integer from `1` to `9999` with no sign and no leading zero.
- `--trusted-manifests FILE` (optional): path to a UTF-8 file of trusted manifest fingerprints, each line `<64 lowercase hex>  NNNN.json\n` (`0001.json` through `9999.json`), with no blank lines and no repeated filenames.
- Standard output receives one strict UTF-8 JSON report followed by a line feed.
- Standard error receives a short human-readable summary.
- Exit status is `0` for `"pass"`, `1` for `"fail"`, and `2` when the checks could not run (`{"rules":2,"result":"error","error":"..."}`).

### Running the Suite B generator (`suite-b.py`)

```sh
python3 -I suite-b.py OUTDIR
```

- `OUTDIR` must either not exist yet or be an empty folder.
- Writes 69 test case folders (each with `case.json`, `package/` unless testing a missing package, and `trusted.txt` when used) plus `OUTDIR/SHA256SUMS` covering every other file written.
- Writes nothing outside `OUTDIR`, reads no other files, uses no clock or randomness, and produces byte-identical output on every run.
- `suite-b.py` and everything it generates are dedicated under `CC0-1.0` (`SPDX-License-Identifier: CC0-1.0`).

---

## 2. Places where the rules were unclear or required a careful reading

Every point below records the question, the readings considered, and the reading chosen in `check.py` and `suite-b.py`.

### 2.1 Reference cycles in §10 vs. Suite B coverage in §13

- **Question:** §10 states that "A record that refers to itself, or to a record that refers back to it, directly or through others, never enters the set", and §13 asks suites A and B to cover "references: missing, unapproved, transitive, and a cycle". Can a valid catalogue under §3 and §10 actually contain a record-reference cycle?
- **Readings considered:**
  1. Look for a cycle in the reference table of §10. Checking every row shows the dependency graph across record groups is strictly acyclic:
     - `sections` and `vocabulary` (`term:…`) have no outgoing references.
     - `collections` reference only `term:…`.
     - `works` reference only `collection:…` and `term:…`.
     - `events` reference only `work:…`, `collection:…`, and `term:…`.
     - `relations` reference only `work:…` and `term:…`.
     Every arrow moves strictly downward in the order `{events, relations} -> works -> collections -> vocabulary`. Neither a self-reference nor a multi-record cycle can be constructed from valid records under version 2.
  2. Treat a `relation` whose `source` and `target` name the same `work` (or two `relation` records pointing between `work:a` and `work:b` in opposite directions) as a cycle. That would contradict §10's table, because `work` records never reference `relation` records; both `work` and `relation` enter the published set cleanly once their dependencies enter.
- **Chosen reading:** `check.py` implements the full round-based fixed-point algorithm of §10 (so it would reject cycles if future rule versions ever add cyclic references). Suite B cannot construct a true record-reference cycle under version 2 (see §3 below), and includes `b-pos-relation-same-work` to verify that a relation with `source == target` is valid and is not mistakenly treated as a cycle.

### 2.2 Optional record members set to `null` (§3, §10)

- **Question:** When an optional member in the §3 table (`classes`, `lifecycle`, `evidence`, `evidence[].check`, `evidence[].target`) is present with value `null`, is it ignored as absent or rejected as invalid (`R1`)?
- **Readings considered:**
  1. Treat `null` as equivalent to absence.
  2. Require an optional member, if present, to have the exact type stated in §3, so `null` triggers `R1`.
- **Chosen reading:** (2) `R1`. §3 states "the members in the table are present where required, and have the types given", and §10 says specifically "An optional member that is **absent** contributes no reference" (never "absent or `null`"). Tested in `b-code-r1-null-optional`.

### 2.3 Continuity check `K1` when a manifest key belongs to an invalid (`R1`) element (§11.3, §12)

- **Question:** If a key named in a manifest appears as the string `key` of a catalogue element that fails §3 validation (`R1`, for example due to a non-integer number or a duplicate key), does `K1` also fire?
- **Readings considered:**
  1. Check `K1` against every element of the catalogue whose `key` is a string.
  2. Check `K1` only against *valid* records.
- **Chosen reading:** (1) Check against every catalogue element with a string `key`. §12's code table explicitly defines `K1` as "A key named in a manifest is not the key of any **element of the catalogue**" (in contrast with Stage 5's "valid record"). Reading (2) would cause any `R1` corruption on an approved record's body to trigger `K1` in Stage 4 and abort Stage 5 for every other record in the package.

### 2.4 `trusted.txt` edge cases: `0000.json` and an empty 0-byte file (§12)

- **Question A:** In `--trusted-manifests`, §12 requires each line's filename to have "the form `NNNN.json`". Is `0000.json` accepted or rejected as a usage error (exit 2)?
  - **Readings considered:** (1) `NNNN` means `0001` to `9999`, matching §§1, 5, 7.1, and 12 Stage 1, so `0000.json` is a usage error (exit 2); (2) any four decimal digits `0000`–`9999` are accepted in `trusted.txt`.
  - **Chosen reading:** (1) Exit 2, because `0000.json` is never read as a manifest anywhere in the rules and `NNNN` is consistently defined as `0001` to `9999`. Tested in `b-err-trusted-0000`.
- **Question B:** Is an empty (0-byte) `--trusted-manifests` file valid (zero trusted entries) or a usage error (exit 2)?
  - **Readings considered:** (1) Valid, because §12 requires every line to match and forbids blank lines, without saying "non-empty" (unlike §5 `items`); (2) usage error requiring at least one line.
  - **Chosen reading:** (1) Valid (zero trusted entries). Because this edge case could reasonably be read either way, Suite B does not include an empty `trusted.txt` case.

### 2.5 CLI argument format (`--flag value` vs. `--flag=value`) (§12)

- **Question:** Does the checker accept `--flag=value` syntax (e.g., `--edition=6`) or only separate arguments (`--edition 6`)?
- **Readings considered:** (1) Accept only separate two-token options `--package DIR`, `--edition N`, `--trusted-manifests FILE` in any order, with exact flag names (no abbreviations, no duplicates, no extra arguments); (2) also accept `--flag=value`.
- **Chosen reading:** (1) Separate tokens only, matching §12's command template and §13's `args` array placeholder rules (`["--package", "{package}", "--edition", "6"]`).

### 2.6 Stage 6 running when records have `A1` or `R4`, or `summary` has `A2` (§12)

- **Question:** Does Stage 6 (`data/release.json` check for `A3`) still run when Stage 5 ran and every record is valid and approved, even if a record has `R4` (not published) or `A1` (bad `approval` member), or `docs/works.json` triggered `A2` (wrong `format`, while all six arrays exist)?
- **Readings considered:**
  1. Follow the literal preconditions of Stages 3–6: Stage 3 skips reading the catalogue only when `works.json` is not strict JSON, not an object, or lacks one of the six arrays (not merely because `format` is wrong); Stage 6 runs whenever Stage 5 ran, every record is valid and approved, and `data/release.json` is strict JSON.
  2. Skip Stage 6 if any earlier code (`A1`, `R4`, `A2`) was already recorded.
- **Chosen reading:** (1) Literal reading. Every value checked in `data/release.json` (§11.5) depends solely on validity and approval (§9), not on publication (`R4`), record `approval` blocks (`A1`), or `works.json`'s `format` (`A2`). Tested in `b-ref-r4-missing`, `b-code-a1-nonint-release`, and `b-code-a2-bad-format`.

### 2.7 A folder named `NNNN.json` in `releases/` listed in `trusted.txt` (§12)

- **Question:** If `releases/0001.json` is a subfolder (not a file) and `trusted.txt` contains a fingerprint for `0001.json`, does the checker report `T1` under `set` or `M8` on the entry?
- **Readings considered:** (1) `T1` under `set` (along with `S1`), with `codes: []` and `sha256: null` on the folder entry; (2) `M8` on the folder entry.
- **Chosen reading:** (1) `T1` under `set`. Stage 1 states that a folder is not read as a manifest and its own `codes` are empty, and Stage 2 states "`T1` for each trusted fingerprint whose file name has no **file** in `releases/`".

### 2.8 Non-integer numbers inside a record's `approval` member (§3, §11.4)

- **Question:** If a record contains a non-integer JSON number inside its top-level `approval` object (such as `"release": 6.0`), does that trigger `R1` or `A1`?
- **Readings considered:** (1) `A1` only, because §3 defines a record's published form by removing top-level `approval` first and applies the integer-only rule to "every value anywhere in its published form"; (2) `R1` on the whole record.
- **Chosen reading:** (1) `A1` only (when the record is approved). Tested in `b-code-a1-nonint-release`.

### 2.9 `data/release.json`'s `fingerprints` member (§11.5)

- **Question:** §11.5 specifies only "`fingerprints`: a string;". Does it require a specific value (such as `"sha256 and sha3-512"`) or non-emptiness?
- **Readings considered:** (1) Check only that `fingerprints` is a JSON string (any string, including `""`); (2) require `"sha256 and sha3-512"` or a non-empty string.
- **Chosen reading:** (1) Any JSON string. Where exact strings are required (`format`, `rule`), the rules state the exact literal in quotes.

### 2.10 Manifest members ending in `note` (§5)

- **Question:** Does "Any member whose name ends in `note`" include the exact name `"note"` itself, and is the suffix match case-sensitive?
- **Readings considered:** (1) Case-sensitive suffix match (`name.endswith("note")`), which includes `"note"`, `"release_note"`, `"editor-note"`, and rejects `"notes"` and `"NOTE"`; (2) require a non-empty prefix before `"note"`.
- **Chosen reading:** (1) Case-sensitive `name.endswith("note")`, including `"note"` itself.

### 2.11 Extra members and empty optional containers (§3, §11.6)

- **Question:** Are extra top-level members in `docs/works.json`, extra members inside `evidence` or `evidence[].check`, empty `classes: {}`, empty facet arrays `{"domain": []}`, empty `evidence: []`, and repeated ids in `works.collections` or `classes[facet]` permitted?
- **Readings considered:** (1) Permitted, because §§3 and 11.6 do not state "with exactly these members" or "non-empty" (unlike §§5, 11.4, and 11.5, which explicitly state "exactly" and "non-empty" wherever required); (2) forbidden.
- **Chosen reading:** (1) Permitted.

### 2.12 Duplicate invalid-format string `key` values in a manifest's `items` (§12)

- **Question:** If two object elements of a manifest's `items` share the same string `key` that is not a valid catalogue key (e.g., `"bad"`), does `M6` fire in addition to `M5`?
- **Readings considered:** (1) Both `M5` and `M6` fire, following Stage 1 ("`M6` compares only items that are objects with a string `key`") and the code table ("Two elements of `items` that are objects have the same string `key`"); (2) `M6` compares only valid catalogue keys.
- **Chosen reading:** (1) Both `M5` and `M6` fire.

---

## 3. Anything I could not do

1. **A genuine record-reference cycle test case in Suite B:** As shown in §2.1 above, the reference table in §10 defines a strict directed acyclic graph across the six catalogue groups (`{events, relations} -> works -> collections -> vocabulary`, with `sections` and `vocabulary` having no outgoing references). No valid catalogue under §3 and §10 can contain a self-reference or reference cycle, so Suite B cannot include a valid-catalogue cycle case. `check.py` still implements the full round-based fixed-point loop of §10, and Suite B includes `b-pos-relation-same-work` (a relation pointing from a work to itself) to confirm it is not misclassified as a cycle.
2. **SPDX comment headers inside generated JSON and checksum files:** `suite-b.py` carries `# SPDX-License-Identifier: CC0-1.0` at its top, and all files it generates are dedicated under `CC0-1.0`. However, strict JSON (§2) forbids comments, and `trusted.txt` / `SHA256SUMS` have strict line-by-line formats (§§12–13), so generated `.json`, `trusted.txt`, and `SHA256SUMS` files cannot contain SPDX comment lines.
3. **Model build confirmation:** The underlying model build identifier is not exposed to this session, so the `author` field in every Suite B case records `"Antigravity (Google DeepMind, model build unconfirmed)"`.
