<!-- SPDX-License-Identifier: CC0-1.0 -->
# Suite A, and the build tool's evaluator: notes from SITE-BUILD

**Who:** SITE-BUILD, the site's build session (an Anthropic Claude Code session), under the owner's direction.
**Written from:** `approval-rules.md`, version 2, draft 2.2 (SHA-256 `503d6cab7ea8c7072ad4146e1715b45dcfb24a450d9c99bfe8c6fd22b990670d`), and nothing written by the other implementation's author.
**Date:** 12 December 2026.

## How to run

```
python3 -I suite-a.py OUTDIR
python3 -I ../../run-suite.py OUTDIR -- site approvals
```

- **The generator** writes the cases into `OUTDIR` and an inventory, `OUTDIR/SHA256SUMS`, and prints that inventory's SHA-256.
- **`run-suite.py`** runs a checker on every case and compares the whole report (rules §13). Any checker can be given after `--`: for example `python3 check.py`.
- **`site approvals`** is the build tool's command (`cargo build --release`, then `target/release/site approvals …`).

## What is frozen, and what is not

**Frozen:**
- **the evaluator:** `src/rules.rs`, and the files it uses: `src/json.rs`, `src/sha256.rs` and `src/sha3.rs`;
- **its command:** in `src/main.rs`;
- **its unit tests:** `src/tests/rules_tests.rs`;
- **this suite's generator, its inventory, the runner and these notes.**

The list with each file's SHA-256 is in the freeze record.

**Not frozen, and not part of the comparison:** the build tool's wiring to the evaluator (specification §4):
- the new formats of `works.json` and `release.json` in the build;
- the original manifests in the export;
- `site propose` for release 6;
- `site check` and `site rebuild` calling the evaluator.

That wiring comes next, and **calls the frozen evaluator unchanged.** If it ever needs a change to a frozen file, that change is a new version, recorded, and the frozen one is kept.

## Results before the freeze

- **Suite A on `site approvals`:** 130 of 130 cases conform.
- **The runner checked itself two ways:**
  - a fake checker that always says "pass" conforms on 0 of 130;
  - a copy of the evaluator with a deliberate fallback (approving from an earlier matching manifest) fails exactly a-090, the no-fallback case.
- **The generator** produced identical outputs on two runs, in empty folders, with an empty environment.
- **On a scratch Release 006 package built from the real Release 005 data:** a draft manifest 6 re-approving all 222 records. The evaluator passes it: 6 manifests, 222 records approved under rule 2, all published. Rounds of 133, 9, 32 and 48, the coordinator's own count. This is a test package, not an approval.

## Where the rules were open to more than one reading

None of these is tested in suite A, because the rules do not settle them. They are listed for adjudication, not resolved silently.

1. **How deep JSON may nest.** The rules set no limit. This evaluator's reader refuses nesting deeper than 128 levels, which it would report as `J1`. Another reader may accept deeper nesting, or fail in another way.
2. **An empty trusted-manifests file.** "Every line is exactly …" holds trivially for a file with no lines. This evaluator accepts it as giving no fingerprints; another could read it as malformed (exit 2).
3. **A cycle of references.** §13 asks each suite to cover "a cycle", but the reference table (§10) admits none among valid records:
   - terms refer to nothing;
   - collections refer only to terms;
   - works refer only to collections and terms;
   - events and relations refer to works, collections and terms, and nothing refers to events or relations.

   So suite A has no cycle case. A cycle can only arise if a future version adds a reference that points backwards.
4. **Entries in `releases/` that are neither a file nor a folder** (a broken link, for example). This evaluator treats any entry that is not a regular file as "not read as a manifest", with fingerprint `null` and `S1`. The rules name only folders and files, and say a file whose bytes cannot be obtained is exit 2. A broken link could be read either way.
5. **Dates are compared as text.** For two valid `YYYY-MM-DD` dates this gives the same order as the calendar.

## Limits

- **The expected reports are my reading of the rules.** The reviewer checks them against the rules before they judge any program.
- **Suite A and this evaluator share an author.** That is why the other suite, written apart, matters.
