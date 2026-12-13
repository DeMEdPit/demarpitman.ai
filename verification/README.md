<!-- SPDX-License-Identifier: Apache-2.0 -->

# An independent check of the approval rules

This folder holds a second program that checks this package against the approval rules
(`../APPROVAL-RULES.md`, version 2), written apart from the site's build tool; the test cases both
programs were judged by; and how the two compared.

| Path | What it is |
|---|---|
| `check.py` | The independent checker. Python 3, standard library only, no network. It reads a package and changes nothing |
| `NOTES-check-and-suite-b.md` | Its author's notes on the first version of the checker and on suite B, written for draft 2.2 of the rules |
| `run-suite.py` | Runs any checker on every case of a suite and compares each whole report with the expected one |
| `tests/suite-a/`, `suite-b/`, `suite-c/`, `regressions-1/` | Each suite's generator, the inventory of every file it writes (`CASES-SHA256SUMS`), and its notes where there are any |
| `comparison.json` | The order of events; both programs' results on every case, first and final, on the two early probes and on the Release 006 package, where the experiment was run; and each question found, and how it was settled. It is kept as it was: later packages were not part of it |
| `LICENSE-Apache-2.0.txt` | The licence of `check.py`, this README and the notes on it |
| `SHA256SUMS` | The SHA-256 of every other file in this folder |

## Check this package

From the package's top folder, with the edition it claims in place of `N` (the highest number in `releases/`; for `releases/0007.json`, 7):

```
python3 -I verification/check.py --package . --edition N
```

It writes one JSON report to standard output and a short summary to standard error, and ends with
status 0 if every check passes, 1 if any fails, and 2 if it could not run. Add
`--trusted-manifests FILE` to name the SHA-256 of approval lists obtained elsewhere; the file's exact
form is in the rules (§12).

The build tool gives the same report, as a JSON value; only the layout of its text differs: `cargo run --release --manifest-path tool/Cargo.toml -- approvals --package . --edition N`.

To check that this folder's files match its supplied checksum list, before running any of them:

```
cd verification && sha256sum -c SHA256SUMS
```

This shows that the files match the list, not that the list is authentic. Establish trust in that list
independently when authenticity matters.

## Run the test suites

Each generator writes its cases, with every expected report, into an empty folder, the same bytes on
every run. For suite A, from the package's top folder:

```
python3 -I verification/tests/suite-a/suite-a.py /tmp/suite-a
cmp /tmp/suite-a/SHA256SUMS verification/tests/suite-a/CASES-SHA256SUMS
(cd /tmp/suite-a && sha256sum -c --quiet SHA256SUMS)
python3 -I verification/run-suite.py /tmp/suite-a -- python3 -I verification/check.py
```

The second line shows that the generator wrote exactly the published cases; the third, that every file
matches. The last prints `130 of 130 cases conform`. Suites B, C and regressions 1 run the same way
(69, 9 and 21 cases). To run the build tool instead, give its command after `--`.

**Why the cases themselves are not here.** Some cases need entries that Git, which holds this
repository, cannot keep: one case of suite B has an empty folder
(`b-code-s1-extra-entries/package/releases/extra-dir`), and regressions 1 makes symbolic links and
named pipes, listed in its `SPECIAL-ENTRIES`. Copies kept here would quietly lose them, and those cases
would then test something else. The generators make every case exactly, and the inventories pin them.
Regressions 1 needs a system with symbolic links and named pipes, such as Linux or macOS.

## Who wrote what

The rules, and this process, are directed by DeMar Pitman, the site's owner. Each part was written by
an AI session under his direction:

- **`check.py` and suite B:** a Gemini session (Antigravity, Google DeepMind; model build unconfirmed),
  from draft 2.2 of the rules alone, without the build tool's code or suite A. The same session later
  corrected `check.py` for clarification 1.
- **The build tool's evaluator (`tool/src/rules.rs`), suite A, `run-suite.py` and regressions 1:**
  SITE-BUILD, the session that builds the site (Anthropic Claude Code).
- **Suite C, the review of suites A's and B's expected answers, and the adjudication of every
  question found:** SITE-COORD/03, the architecture and assurance reviewer (OpenAI).

## How the two programs were tested, in order

1. **The rules came first.** Draft 2.2 was fixed before either program or any suite was written.
2. **Written apart, then frozen.** The build tool's evaluator and suite A on one side; `check.py` and
   suite B on the other. Neither author saw the other's work. Each side fingerprinted and froze its
   files before anything was exchanged. Both authors noted, separately, that the rules asked the
   suites for a test no valid package can contain: a cycle of references.
3. **Reviewed before the first run.** SITE-COORD/03 verified both freezes, checked suite B's 69
   expected reports against the rules, and disclosed a probe for each of two questions draft 2.2 left
   open: how deep JSON may nest, and what to do with an entry that is neither a file nor a folder.
4. **The first run.** Each program ran suites A and B and the two probes. On all 199 cases both
   programs agreed with each other and with the expected reports. On each probe they differed.
5. **The adjudication.** SITE-COORD/03 then checked suite A's 130 expected reports against the rules,
   and found none wrong in either suite. It classed the three questions. It wrote suite C, a set of
   challenges, and froze it before either program ran it: both programs conformed on its 9 cases.
6. **Settled by the rules.** Clarification 1 settled the three questions. It removed the cycle
   requirement, set the nesting limit, and said that such entries are never opened or followed.
   `comparison.json` gives each, with its probe.
7. **Corrected and run again.** SITE-BUILD corrected the build tool's evaluator and wrote
   regressions 1 to test the clarification, frozen together. The Gemini session corrected `check.py`
   from a brief that held the clarification and none of SITE-BUILD's code or tests; it was not shown
   regressions 1. Each corrected program conforms on all 229 cases. On the Release 006 package, all four programs,
   first and corrected, pass, with reports equal as JSON values. SITE-COORD/03 reproduced all 458
   corrected runs independently. The four programs were not run again for later releases: each later
   package is checked by the build tool and by `check.py`, as above.

## Limits

- **The original programs are not here.** This folder lets anyone reproduce the final comparison:
  `check.py` and the build tool are the corrected programs. The first versions of both, as frozen, are
  preserved privately; `comparison.json` records their fingerprints and every result they gave.
- **Two programs agreeing is evidence, not proof.** They can share a mistake. The rules decide, not the
  programs.
- **Written apart is a procedure, not a guarantee.** It cannot show that neither author already knew
  similar techniques. The corrected `check.py` was written after the adjudication, knowing its findings:
  it is a revision, not a second blind test.
- **What a pass means** is set out in the rules (§14): consistency, not authorship; the current records,
  not their earlier versions; trust relative to the fingerprints you supply, not who wrote a list nor
  whether this package is the newest.
- **A package that changes while it is being read** is not detected.
- **The programs' fingerprints** in `comparison.json` are of the source files; the fingerprints of the
  compiled build tool are of the builds used for those runs, and a build elsewhere may differ.

## Licences

- `check.py`, this README and `NOTES-check-and-suite-b.md`: the Apache License, version 2.0
  (`LICENSE-Apache-2.0.txt`).
- The generators, the cases they write, `run-suite.py`, the inventories, suite A's notes and
  `comparison.json`: CC0 1.0, with no rights reserved.
- `APPROVAL-RULES.md`: CC BY 4.0.

These cover only these files.
