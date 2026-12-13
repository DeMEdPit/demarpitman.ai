# The approval rules of demarpitman.ai, version 2

**What this is.** The complete rules by which a record of demarpitman.ai is approved and published, from release 6 on. It is written so that someone who has never seen the site's build tool can write a program that checks a published package against them, and get the same answers as any other such program. Words in **bold capitals** (MUST, MUST NOT) are requirements.

**What it is not.** It does not say whether a record is true, who the publisher is, or whether a package is the newest one. It says whether a package's records were approved, under these rules, by the approval lists it contains.

**Status:** published with Release 006, under CC BY 4.0. These are the rules the site's build tool and an independent checker were both tested against: draft 2.3 of 13 December 2026 (SHA-256 `0d1b71a2efe4b2ae1475012c48548d34bf60932e14dd7c58c15a3a86990a619c`), which is draft 2.2 with clarification 1. This published text differs from draft 2.3 only in this status line, its title, and one qualification in §14. Passages marked "(clarification 1)" were added after the first independent test, to settle two readings draft 2.2 left open.

---

## 1. The package

A package is a folder holding at least:

| Path | What |
|---|---|
| `docs/works.json` | The published records, each with its claimed approval |
| `data/release.json` | The published summary of approvals |
| `releases/NNNN.json` | The approval lists ("manifests"), one per release, `0001.json` upward |

A checker is also given:
- **the expected edition:** the release number the package claims to be, such as 6;
- **optionally, trusted manifest fingerprints:** SHA-256 values, obtained outside the package, that named manifests must match (§12).

**The package's own paths are not followed through links** (clarification 1). Inside `DIR`, the folders `docs/`, `data/` and `releases/`, the files `docs/works.json` and `data/release.json`, and every entry in `releases/` are taken as they are: none is followed if it is a symbolic link. Each entry in `releases/` is a regular file, a folder, or anything else (a symbolic link, a named pipe, a socket, a device); what is not a regular file or a folder is never opened. `DIR` itself, and the trusted-manifests file, are named by whoever runs the checker, and may be reached through links.

## 2. Reading JSON

Every JSON file is read strictly. A file that breaks any of these is **not strict JSON**:
- UTF-8, with no byte-order mark; invalid UTF-8 is refused.
- RFC 8259 JSON, with nothing before or after the single top-level value, apart from whitespace.
- No object has the same member name twice, at any depth.
- No `\u` escape is a lone surrogate. A high surrogate must be followed by a low one, and the pair stands for one character.
- No comments; no trailing commas.

**Nesting** (clarification 1). A checker under these rules reads JSON nested at most **128** containers deep. A container is an object or an array: the top-level one is at depth 1, and one directly inside a container at depth *d* is at depth *d* + 1. Strings are not containers, whatever they hold. A file is read in this order:
1. A file that is not UTF-8, or that starts with a byte-order mark, is not strict JSON.
2. Otherwise it is read from its first character, and **the first of these to be reached decides:**
   - **a defect** that makes it not strict JSON. A defect is reached at the first character at which what has been read can no longer begin any strict JSON text. A repeated member name is reached when that name's closing quote has been read, before its value; a lone surrogate, at the character after the escape that cannot be completed; text after the top-level value, at its first character that is not whitespace; a file that ends too soon, at its end. **The file is not strict JSON.**
   - **the opening `{` or `[` of a container at depth 129.** This is a limit of what checkers under these rules support, not a defect of the file: **the checks cannot run** (exit status 2, §12).

This limit is a deliberate, conservative bound on the resources a checker needs. It is not part of the canonical bytes, and says nothing about the records' approval.

**An integer**, wherever these rules require one, is a JSON number written as `-?(0|[1-9][0-9]*)`, with no fraction or exponent, from −9223372036854775808 to 9223372036854775807, and not `-0`. `true`, `false`, `null` and strings are never integers, even where a programming language would treat them as equal to one.

**An id** is a non-empty string of the characters `a` to `z`, `0` to `9` and `-`, neither starting nor ending with `-`, and with no two `-` together.

**The facets** are exactly these eleven names: `domain`, `concept`, `technology`, `platform`, `methodology`, `lifecycle`, `work_kind`, `event_kind`, `evidence_kind`, `relation`, `check_method`.

**A catalogue key** is a string of one of these forms, where `I` is an id and `F` a facet: `section:I`, `term:F:I`, `collection:I`, `work:I`, `event:I`, `relation:I`.

## 3. Records

**The catalogue** is the elements of `works.json`'s six arrays, in this order: `sections`, `vocabulary`, `collections`, `works`, `events`, `relations`. Each element is identified in reports by its array (its `group`) and its position in that array (its `index`, counted from 0).

**A record's published form** is the element with exactly one member removed: its top-level `approval`, if it has one. Nothing else is removed or added.

**A record is valid** when all of the following hold:
- it is an object;
- its `key` is a catalogue key of its group's form (the table below), and no other element of the catalogue has the same `key`;
- the members in the table are present where required, and have the types given;
- every value anywhere in its published form is an object, an array, a string, an integer, `true`, `false` or `null`. A number that is not an integer makes the record invalid.

| Group | `key` | Required members, and the members references are read from |
|---|---|---|
| `sections` | `section:I` | None beyond `key` |
| `vocabulary` | `term:F:I` | `facet`: the facet `F`; `id`: the id `I` |
| `collections` | `collection:I` | `id`: the id `I`. Optional `classes`: an object whose member names are facets and whose values are arrays of ids |
| `works` | `work:I` | `id`: `I`; `collections`: an array of ids, possibly empty; `kind`: an id. Optional `lifecycle`: an id. Optional `classes`: as for collections |
| `events` | `event:I` | `id`: `I`; exactly one of `work` and `collection`, an id; `kind`: an id. Optional `evidence`: an array of objects, each with `kind` (an id), and optionally `check` (an object with `method`, an id) and `target` (an id) |
| `relations` | `relation:I` | `id`: `I`; `source`, `target` and `type`: ids |

Any other member may hold any value allowed above. These rules do not interpret it, but it is part of the canonical bytes.

## 4. The canonical bytes, and the fingerprints

**A record's canonical bytes** are its published form written as follows, then encoded as UTF-8:
- **An object:** `{`, then its members sorted by name, then `}`. Members are separated by `,`, and each is written as its name (as a string), `:`, then its value. Names are sorted by their UTF-8 bytes, compared byte by byte; a name that is a prefix of another comes first. This is the same as sorting by Unicode code points.
- **An array:** `[`, its elements in their original order separated by `,`, then `]`.
- **A string:** `"`, its characters, then `"`. Only these are escaped:

  | Character | Written as |
  |---|---|
  | `"` (U+0022) | `\"` |
  | `\` (U+005C) | `\\` |
  | U+0008 | `\b` |
  | U+0009 | `\t` |
  | U+000A | `\n` |
  | U+000C | `\f` |
  | U+000D | `\r` |
  | Any other character from U+0000 to U+001F | `\u00` and two lowercase hexadecimal digits, such as `\u001f` |

  Every other character is written as itself, including U+007F, U+2028, U+2029 and all non-ASCII characters. An escape in the input (such as `\u00e9`) is undone on reading, so `"é"` and `"\u00e9"` give the same bytes. **No Unicode normalization:** a precomposed é (U+00E9) and an e followed by a combining accent (U+0065 U+0301) are different strings, with different bytes.
- **An integer:** its decimal digits, with a leading `-` if negative.
- **`true`, `false`, `null`:** as written.
- No whitespace anywhere outside strings.

**A record's fingerprints** are the SHA-256 (FIPS 180-4) and the SHA3-512 (FIPS 202) of its canonical bytes, each written as lowercase hexadecimal: 64 and 128 characters.

## 5. Manifests

**A manifest** is a file `releases/NNNN.json`, where `NNNN` is four decimal digits from `0001` to `9999`. Its number is the number those digits make. It MUST hold one object with these members:

| Member | Type and value |
|---|---|
| `release` | An integer equal to the manifest's number |
| `date` | A string `YYYY-MM-DD` that is a real calendar date: Gregorian, with leap years, the year from 0001 to 9999 |
| `rule` | Required in a rule-2 manifest (§6), and not allowed in a rule-1 one: the string `"sha256 and sha3-512"`, exactly |
| `items` | A non-empty array of item objects |
| Any member whose name ends in `note` | A string. It carries no meaning |

No other member is allowed.

**An item** is an object:
- **under rule 1,** with exactly the members `key` and `sha256`;
- **under rule 2,** with exactly `key`, `sha256` and `sha3_512`.

`key` is a catalogue key (§2). `sha256` is 64 lowercase hexadecimal characters; `sha3_512` is 128. No key appears twice in one manifest.

**A manifest's fingerprint** is the SHA-256 of its file's exact bytes.

## 6. The two rules, and the cutover

**The cutover is release 6.** It is a constant of these rules, not something read from the data:
- releases 1 to 5 follow **rule 1:** the owner approved each record's SHA-256;
- releases 6 and later follow **rule 2:** the owner approved each record's SHA-256 and SHA3-512 together.

**A manifest's rule is decided by its number alone,** never by which members it happens to have. Its members are then checked against that rule. So a release 7 with SHA-256-only items, a release 5 with a `rule` member, a missing or altered `rule`, and an item with one fingerprint too few or too many each make the manifest invalid.

## 7. The manifest set

**The manifest set** is every entry in `releases/`. It is valid only if:
1. every entry is a file named `NNNN.json`, with `NNNN` from `0001` to `9999`;
2. every manifest is valid (§§2, 5, 6);
3. the numbers are 1, 2, 3 and on to N with no gap, and there is at least one;
4. each manifest's date is the same as or later than that of the manifest numbered one less;
5. N equals the expected edition, and N is 6 or more. A package whose expected edition is below 6 is not judged by version 2;
6. every trusted manifest fingerprint given names a manifest in the set, and equals that manifest's fingerprint.

**An invalid manifest set fails the whole check.** No approval is ever worked out from an invalid set. No manifest is skipped in favour of another, and no later manifest is ignored because it is invalid.

## 8. The migration at release 6

Release 6 re-approves, under rule 2, exactly what releases 1 to 5 last approved. For every key `K` named in any of manifests 1 to 5, take the manifest with the highest number among 1 to 5 that names `K`, and its `sha256` for `K`. Then:
1. manifest 6 names **exactly** the keys named in manifests 1 to 5: no more and no fewer;
2. for every such `K`, manifest 6's `sha256` for `K` equals that latest value from manifests 1 to 5.

This shows that the SHA-256 commitments are equal. That the canonical bytes are equal too follows under the usual cryptographic assumption that no one can find two different inputs with the same SHA-256. **This applies to release 6 only.** A later release may approve new keys, and change existing ones, under rule 2.

## 9. Approval

**A valid record is approved** when both of the following hold:
1. some manifest names its key;
2. the manifest with the **highest number** naming its key gives, for that key, a `sha256` and a `sha3_512` equal to the record's two fingerprints (§4).

**There is no fallback.** If the highest-numbered manifest naming a key does not match the record, the record is not approved, even if an earlier manifest matches it.

**The record's approval** is that manifest's number, its date, and its rule. After a valid migration (§8), every key named anywhere is named in manifest 6 or later, so that rule is always 2.

An invalid record is never approved.

## 10. References, and publication

**A valid record's references** are worked out from its published form alone:

| Record | Its references |
|---|---|
| `section:…` | None |
| `term:…` | None |
| `collection:…` | For every facet `F` and id `I` in `classes`: `term:F:I` |
| `work:…` | `collection:C` for every `C` in `collections`; `term:work_kind:K` for its `kind`; `term:lifecycle:L` for its `lifecycle`, if present; for every facet `F` and id `I` in `classes`: `term:F:I` |
| `event:…` | `work:W` or `collection:C`, whichever it has; `term:event_kind:K` for its `kind`. For every element `E` of `evidence`: `term:evidence_kind:X` for `E.kind`; `term:check_method:M` for `E.check.method`, if present; `work:T` for `E.target`, if present |
| `relation:…` | `work:S` for `source`; `work:T` for `target`; `term:relation:Y` for `type` |

**An optional member that is absent contributes no reference:** a collection or work without `classes`, a work without `lifecycle`, an event without `evidence`, an evidence element without `check` or `target`.

**The published set** is worked out in rounds:
1. Start with an empty set.
2. In each round, add every approved record (§9) all of whose references are keys already in the set.
3. Stop when a round adds nothing.

A record that refers to itself, or to a record that refers back to it, directly or through others, never enters the set. A reference to a key that is not in the catalogue never enters it either.

## 11. What a package must show

For a package of expected edition N (6 or more), all of the following MUST hold:
1. **The manifest set is valid** (§7), and so is the migration (§8).
2. **Every record in the catalogue is valid** (§3), **approved** (§9) **and in the published set** (§10). The catalogue holds only what may be published.
3. **No historically approved key is missing.** Every key named in any manifest is the key of a record in the catalogue. Version 2 has no way to withdraw a record. Withdrawal will need its own rule, in a later version.
4. **Each record's `approval` member** is an object with exactly the members `release` (an integer), `date` (a string), `rule` (an integer), `sha256` and `sha3_512` (strings). Each equals what §9 gives for that record, and the fingerprints are the record's own.
5. **`data/release.json`** is an object with exactly these members:
   - `format`: the string `"demarpitman.ai public release manifest, version 3"`;
   - `fingerprints`: a string;
   - `releases`: an array with one entry for **every** manifest 1 to N, in order of number, each an object with exactly `release` (an integer), `date` (a string), `rule` (the integer 1 or 2, by §6) and `manifest_sha256` (the manifest's fingerprint);
   - `items`: an array with one entry for every catalogue record, sorted by `key` (by UTF-8 bytes), each an object with exactly `key`, `sha256`, `sha3_512`, `release` (an integer), `date` and `rule` (an integer), equal to the record's fingerprints and §9.

   Nothing missing, nothing extra, nothing repeated. The summary is **derived and checked**: the manifests are the authority, never the summary.
6. **`works.json`** is an object whose six arrays are present and are arrays, and whose `format` is the string `"demarpitman.ai works.json, version 4"`.

## 12. The checker

### The command

```
python3 verification/check.py --package DIR --edition N [--trusted-manifests FILE]
```

- **`DIR`** is the package folder.
- **`N`** is the expected edition: a decimal integer from 1 to 9999, with no sign and no leading zero.
- **The trusted-manifests file**, if given, is UTF-8 text in which every line:
  - is exactly 64 lowercase hexadecimal characters, two spaces, and a file name of the form `NNNN.json`;
  - ends in a line feed.

  No blank lines, and no file name twice. Anything else in it is a usage error, never ignored.
- **Output:** the JSON report goes to standard output, as UTF-8, followed by a line feed. A short human-readable summary goes to standard error, and is never compared.

**Exit status:**
- **0:** the result is `"pass"`.
- **1:** the checks ran, and the result is `"fail"`.
- **2:** the checks could not run. That is:
  - a missing, repeated or malformed argument;
  - a malformed trusted-manifests file;
  - `DIR` missing or not a folder; `docs/works.json` or `data/release.json` missing or not a readable file; `releases/` missing or not a folder;
  - a file in `releases/` that cannot be read, or an entry there whose name is not valid UTF-8;
  - (clarification 1) `docs/`, `data/`, `releases/`, `docs/works.json`, `data/release.json` or an entry in `releases/` that is a symbolic link; an entry in `releases/` that is neither a regular file nor a folder (§1);
  - (clarification 1) a JSON file the checker reads that nests deeper than 128 containers before any defect is reached (§2);
  - or a failure of the checker itself.

  "Cannot be read" means its bytes cannot be obtained, for example for lack of permission.

  The report is then exactly `{"rules":2,"result":"error","error":"…"}`, where the `error` string is a short reason. Content that is present but wrong is never status 2: it is a `"fail"`, with its codes.

### The stages

The checker works in these six stages, in order. Within a stage it reports **every** code whose condition holds; nothing is skipped because another code was found first. A stage that depends on an earlier one runs only when that one passed, as stated.

1. **Each manifest.** For each entry in `releases/`, in order of name (by UTF-8 bytes):
   - **A regular file whose name is `NNNN.json`, from `0001` to `9999`, is read as a manifest,** whatever its content. A folder, or a regular file of another name, is not: its own codes are empty, and `S1` is reported under `set`. (Clarification 1: any other kind of entry means the checks cannot run, §1, §12.)
   - **For each file read as a manifest:**
     - `J1` if it is not strict JSON, and nothing else about its content;
     - if it is strict JSON but not an object, `M3` alone;
     - if it is an object, each of `M1` to `M7` that holds. `M5` and `M6` are judged only when `items` is an array; when it is not, `M7` is reported and no item is inspected. `M6` compares only items that are objects with a string `key`: items lacking one are `M5`, and never `M6` by that alone;
     - whatever else holds, `M8` if a trusted fingerprint is given for its name and differs from its fingerprint. A malformed manifest is still present: its own codes and `M8` are reported, and never `T1`.

   A manifest is valid when it has no codes.
2. **The set.**
   - `S1` is judged from the entries themselves, without reading their contents. The numbers are those of the files read as manifests, and N is the highest of them, or 0 when there is none.
   - `S2` is judged for each pair of manifests numbered n − 1 and n that are both present, **and only when both have a valid date:** a `date` member that is a string `YYYY-MM-DD` and a real calendar date (§5). A manifest that is not strict JSON, is not an object, or whose `date` is missing or invalid has no valid date, and no order is inferred for it.
   - `S3`, with the same N.
   - `T1` for each trusted fingerprint whose file name has no file in `releases/`.
3. **The catalogue.** This stage runs whatever stages 1 and 2 found.
   - `J1` under `summary`, for each of `docs/works.json` and `data/release.json` that is not strict JSON.
   - `A2` if `works.json` is strict JSON but is not as §11.6 requires.
   - **The catalogue is not read,** and `records` is empty, when `works.json` is not strict JSON, is not an object, or lacks one of the six arrays or has one that is not an array.
   - When the catalogue is read: `R1` for each element that is not a valid record (§3).
4. **The migration and continuity.** Runs only when every manifest is valid and `set` has no codes after stage 2.
   - `G1` and `G2`.
   - `K1`, judged only when the catalogue was read.
5. **Approval and publication.** Runs only when stage 4 ran and found no codes, and the catalogue was read. For each valid record:
   - `R2` or `R3`, or else it is approved (§9).
   - Then the published set is worked out (§10): `R4` for each approved record not in it.
   - `A1` for each approved record whose `approval` member is not as §11.4 requires.
6. **The summary.** Runs only when stage 5 ran, every record is valid and approved, and `data/release.json` is strict JSON. `A3` if it is not as §11.5 requires.

**Not evaluated:**
- when stage 5 does not run, every valid record gets `U1`;
- when stage 6 does not run and `data/release.json` is strict JSON, `summary` gets `U1`.

`U1` is never a pass.

**A record that is not approved,** for whatever reason, including when stage 5 does not run, has `approved` and `published` set to `false`, and `release` and `rule` set to `null`. An approved record that is not in the published set has `published` set to `false`.

### The report

The JSON report is an object with exactly these members:

| Member | Contents |
|---|---|
| `rules` | The integer 2 |
| `expected_edition` | The expected edition, an integer |
| `result` | `"pass"` or `"fail"` |
| `manifests` | An array: for each entry in `releases/`, in order of name, `{"file", "release", "rule", "sha256", "valid", "codes"}`. `file` is the entry's name. `release` is the number in the name, and `rule` is 1 or 2 by that number; both are `null` for an entry not read as a manifest. `sha256` is the fingerprint of every file, including one not read as a manifest, and `null` for a folder |
| `set` | `{"valid", "codes"}`, for stages 2 and 4 |
| `records` | An array: for each element of the catalogue, in catalogue order, `{"group", "index", "key", "approved", "release", "rule", "published", "codes"}`. `key` is the element's `key` if that is a string, otherwise `null`. `release` and `rule` are the record's approval (§9), or `null` when it is not approved |
| `summary` | `{"valid", "codes"}`, for `works.json` and `data/release.json` |

**Rules for its values:**
- `codes` is always an array of codes, sorted by their characters, each at most once.
- A manifest's `valid` is `true` only when it was read as a manifest and its `codes` is empty.
- `set.valid` is `true` only when every manifest is valid and `set.codes` is empty.
- `summary.valid` is `true` only when `summary.codes` is empty.
- A record with no codes is approved and published.
- `result` is `"pass"` exactly when no code is reported anywhere.

The report is strict JSON (§2). Two reports are the same when they are equal as JSON values: member order and whitespace do not matter, array order does.

### The codes

| Code | Reported under | Meaning |
|---|---|---|
| `J1` | a manifest, or `summary` | The file is not strict JSON (§2) |
| `M1` | a manifest | `release` is present, but is not an integer equal to the manifest's number |
| `M2` | a manifest | `date` is present, but is not a string `YYYY-MM-DD` that is a real calendar date |
| `M3` | a manifest | It is not an object; or `release`, `date` or `items` is missing; or under rule 2, `rule` is missing; or it has a member not allowed, including `rule` under rule 1; or a member whose name ends in `note` is not a string |
| `M4` | a manifest | Under rule 2, `rule` is present but is not exactly the string `"sha256 and sha3-512"` |
| `M5` | a manifest | An element of `items` is not an object, does not have exactly the members of its rule, has a `key` that is not a catalogue key, or has a fingerprint not of the form required |
| `M6` | a manifest | Two elements of `items` that are objects have the same string `key` |
| `M7` | a manifest | `items` is present, but is not an array or is empty |
| `M8` | a manifest | Its fingerprint differs from the trusted one given for it |
| `S1` | `set` | An entry in `releases/` is a folder or has another name; or there is no manifest; or the numbers are not 1 to N without a gap |
| `S2` | `set` | A manifest's date is earlier than that of the manifest numbered one less, both dates being valid |
| `S3` | `set` | N differs from the expected edition, or is below 6 |
| `T1` | `set` | A trusted fingerprint names a file that `releases/` does not hold |
| `G1` | `set` | Manifest 6 does not name exactly the keys named in manifests 1 to 5 |
| `G2` | `set` | For a key named in both, manifest 6's `sha256` differs from the latest one in manifests 1 to 5 |
| `K1` | `set` | A key named in a manifest is not the key of any element of the catalogue |
| `R1` | a record | It is not a valid record (§3), including when another element has the same `key` |
| `R2` | a record | No manifest names its key |
| `R3` | a record | The highest-numbered manifest naming its key does not give both of its fingerprints |
| `R4` | a record | It is approved, but not in the published set (§10) |
| `U1` | a record, or `summary` | Not evaluated, because an earlier stage did not pass |
| `A1` | a record | Its `approval` member is not as §11.4 requires |
| `A2` | `summary` | `works.json` is not as §11.6 requires |
| `A3` | `summary` | `data/release.json` is not as §11.5 requires |

## 13. Test cases

Test cases are published beside these rules, under CC0 1.0. There are three suites, each written separately, without sight of the others:
- **suite A,** by the site's build session;
- **suite B,** by the independent checker's author;
- **suite C,** a small set of challenges by the reviewer.

### A test case

A test case is a folder, named by its id, holding:
- **`package/`:** the package, as in §1, unless the case is about a missing one;
- **`trusted.txt`,** only if the case uses one;
- **`case.json`:** an object with these members:
  - `id`, `suite` (`"A"`, `"B"` or `"C"`; (clarification 1) `"R"` for a boundary regression, written after the exchange to test a clarification), `author` and `description`: strings;
  - `args`: the command's arguments, an array of strings. An element `"{package}"` stands for the path of the case's `package/` folder, and `"{trusted}"` for the path of its `trusted.txt`. A usual case is `["--package", "{package}", "--edition", "6"]`; a usage error can be written as well;
  - `expect`: an object with exactly two members:
    - `exit`: the expected exit status;
    - `report`: **the complete expected JSON report** (§12);
  - optionally, `canonical`: an object from `"group/index"` (such as `"works/3"`) to `{"hex", "sha256", "sha3_512"}`: a record's expected canonical bytes in lowercase hexadecimal, and their fingerprints.

**A checker conforms on a case** when:
- its exit status equals `expect.exit`;
- its standard output is one strict JSON value followed by a line feed;
- that value equals `expect.report` as a JSON value (§12): every member, every manifest, every record, every flag, number and code. **The one exception:** with exit status 2, the `error` member must be a string, and its words are not compared.

The human-readable summary is never compared.

**The `canonical` vectors** are not compared with any output of the checker, which does not print canonical bytes. Before a suite is used, each `hex` value is checked to have the fingerprints given beside it, and those to be the fingerprints that the case's highest-numbered manifest naming the record gives it. A conforming report that approves the record then shows that the checker computed the same two fingerprints. That it computed the same bytes follows under the usual cryptographic assumption (§8). Nothing more is claimed for the vectors.

**Writing an expected report.** A generator (below) may compute a report's mechanical values: each manifest file's fingerprint, and each record's group, index and key. Every judgment is the author's stated expectation for that case, written for it: validity, codes, approval, release, rule, publication, the result and the exit status. The reviewer checks them against these rules before a suite is used.

### Suites delivered as generators

A suite may be delivered as one Python file, a generator, that writes its case folders. Then:
- **it is deterministic:** run as `python3 -I GENERATOR OUTDIR`, with `OUTDIR` absent or empty, it writes the same files with the same bytes every time, and nothing outside `OUTDIR`;
- **it is self-contained:** the Python standard library only; no network, no clock, no randomness unless seeded with a constant; it reads no other file, and has no access to either checker;
- **it writes an inventory:** `OUTDIR/SHA256SUMS`, one line for every other regular file it writes: 64 lowercase hexadecimal characters, two spaces, and the path relative to `OUTDIR` with `/` between folders; sorted by path, by UTF-8 bytes; each line ending in a line feed;
- (clarification 1) **special entries:** a generator may also make symbolic links and named pipes, which an inventory of file bytes cannot describe. It lists each in `OUTDIR/SPECIAL-ENTRIES`, a regular file (so in the inventory): one line per entry, sorted by path, as `symlink  PATH -> TARGET` or `fifo  PATH`. It makes them with its own calls, in its output folder only; such a suite is checked on receipt like any other, and its special entries compared with that list;
- **it is frozen with its output:** the SHA-256 of the generator and of its inventory are both recorded before the suite is exchanged;
- **it is checked on receipt:** the receiver reads it before running it; runs it twice, each time in an empty scratch folder outside any repository, with no credentials in its environment; and requires the two outputs to be identical, file for file, and to match the frozen inventory.

A received checker is read before it is run, and run in the same isolation.

### What suites A and B cover

**Suites A and B each cover at least:**
- **canonical bytes:**
  - every escape;
  - `"é"` against `"\u00e9"`;
  - precomposed against combining characters;
  - member order by UTF-8 bytes;
  - array order;
  - integers, and the numbers refused;
- **each code,** produced on purpose, alone where possible;
- **the migration:**
  - a valid cutover;
  - one record left out;
  - one swapped for another with the count unchanged;
  - a record changed together with a matching new fingerprint;
  - one removed from both the catalogue and manifest 6;
- **approval:** no fallback after a later rule-2 approval; an invalid latest manifest beside an earlier valid one;
- **references:** missing, unapproved and transitive. (Clarification 1: draft 2.2 also asked for "a cycle". The reference table of §10 admits none: every reference points from an event or relation to a work, collection or term, from a work to a collection or term, or from a collection to a term, and nothing points back. Both suites' authors found this, independently. The rounds of §10 stay as they are, and would keep a cycle out if a later version made one possible; a test of that may use a synthetic graph, not a package.)
- **the summary:** a tampered `approval`; entries missing, repeated or altered; a changed manifest beside an unchanged summary;
- **positive controls:**
  - a valid package at edition 6;
  - a valid edition 7 that changes a record;
  - a valid edition 7 that adds a new record, first approved under rule 2.

  A checker that refused everything would fail these.

**Each of suites A and B also includes a small mutation set of its own:** one valid package, and copies of it each changed in exactly one respect (or, where the case says so, in two respects together, such as a record and its matching fingerprints), each with its expected outcome. Changes that leave the canonical bytes the same, such as reordering a record's members or writing `é` as an escape, are expected to pass.

### Suite C

Suite C is small: a handful of challenges and mutations of the reviewer's choosing, aimed at assumptions both authors may share. It need not cover the list above. Its expected reports and fingerprints are frozen before it is run.

## 14. Limits of version 2

- **It shows consistency, not authorship.** Someone who controls a whole package could replace the records, the manifests and the summary together, and it would still pass. Publisher signatures are a later matter.
- **It does not detect rollback** to an older, valid edition. The expected edition helps only when the reader knows which edition to expect.
- **Package-level checks are separate:** the site's files and their two checksum lists (`SHA256SUMS`, `SHA3-512SUMS`) are a separate check, described in the README.
- **Withdrawing a record is not possible under version 2** (§11.3).
- **Two programs agreeing is evidence, not proof.** Both can share one mistake. These rules decide, not the programs.
- **What the history check shows.** A checker shows that a package's manifests agree with one another and with its records. Without trusted fingerprints, a whole history replaced consistently would still pass. With them, each named manifest is shown to be exactly the one the reader trusts. That the original manifests of releases 1 to 5 were exported unchanged is established by the site's release process, not by a checker.
- (Clarification 1) **Only the current records are checked.** A record's earlier versions are not in the package, so their approvals cannot be checked from it. What is checked: the original manifests are kept byte for byte; release 6 carries forward exactly the SHA-256 values releases 1 to 5 last gave (§8); and each current record matches the latest manifest naming it (§9). A trusted fingerprint shows that a manifest is the one the reader trusts, not who wrote it, nor that the package is the newest.
- (Clarification 1) **The nesting limit** (§2) is a bound on what a checker must support, chosen for safety and simplicity. A package that exceeds it is not judged by version 2.
