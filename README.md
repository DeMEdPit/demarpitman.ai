# demarpitman.ai

The published files of [demarpitman.ai](https://demarpitman.ai), and everything needed to rebuild them.
This repository holds only approved, published material. It is made by a build tool from a private
working repository; nothing here is edited by hand.

| Path | What it is |
|---|---|
| `docs/` | The site, exactly as served |
| `data/public.json` | The approved records the site is built from |
| `data/release.json` | Which release approved each record, with each record's fingerprints: a summary, derived from `releases/` and checked |
| `releases/` | The owner's approval lists, one per release, exactly as he approved them by merging each |
| `APPROVAL-RULES.md` | The approval rules, version 2: how a record is approved and published, written to be checked independently |
| `verification/` | An independent checker of those rules, written apart from the tool, in Python; the test suites both programs were judged by; and how they compared (`verification/README.md`) |
| `tool/` | The build tool: Rust, standard library only, no outside libraries. Here it rebuilds and verifies; its own tests stay with the private working repository |
| `SHA256SUMS` | The SHA-256 fingerprint of every file in `docs/` |
| `SHA3-512SUMS` | The SHA3-512 fingerprint of every file in `docs/`: a second fingerprint, from a different construction |

Git's own identifiers here are SHA-1; the site's checks use SHA-256 and SHA3-512 and do not depend on them.

Every published record, and every file of the site in `docs/`, has two fingerprints: SHA-256 (from the
SHA-2 family, a chain of compressed blocks) and SHA3-512 (from the SHA-3 family, a sponge over the Keccak
permutation). The two checksum lists cover exactly the files in `docs/`. They do not list themselves, or
the rest of this repository: the tool, the data and this README. The release's complete file inventory,
the SHA-256 of every file here, is a separate record, checked before each publication.

Different constructions reduce the risk of a weakness shared by design. Neither removes shared risks in
how the tool is written, in how a record is written out before it is fingerprinted, in knowing who
published it, or in trusting the approval. From release 6, the owner's approval of each record covers
both its SHA-256 and its SHA3-512, under the approval rules, version 2 (`APPROVAL-RULES.md`). Releases
1 to 5 approved the SHA-256 alone; their approval lists are kept unchanged in `releases/`.

## Rebuild it yourself

You need Rust; `rust-toolchain.toml` names the exact version. From this folder:

```
cargo run --release --manifest-path tool/Cargo.toml -- rebuild .
cd rebuilt && sha256sum -c ../SHA256SUMS
```

The first command builds the site again from `data/` into `rebuilt/`, says whether it matches `docs/`,
and checks that `SHA256SUMS` and `SHA3-512SUMS` each list every rebuilt file exactly once, with its
fingerprint. It ends with an error if anything differs, or if either list is missing or wrong.
The second checks every file against the SHA-256 list with a separate tool. Every line should end in `OK`.

Then, still in `rebuilt/`, check the SHA3-512 list with Python's own SHA3-512 (or `openssl dgst -sha3-512`
on each file):

```
python3 -c "import hashlib,sys; bad=[p for h,p in (l.rstrip('\n').split('  ',1) for l in open('../SHA3-512SUMS')) if hashlib.sha3_512(open(p,'rb').read()).hexdigest()!=h]; print('\n'.join(bad) or 'All OK'); sys.exit(1 if bad else 0)"
```

It prints `All OK`, or the files that differ and then ends with an error status. It checks each line of
the list against its file; it is a cross-check, not the complete check. That both lists name exactly the
same files, and every file of the site, is checked by the rebuild above and by `verify` below.

## Check the live site

```
cargo run --release --manifest-path tool/Cargo.toml -- verify https://demarpitman.ai
```

This downloads every file listed in `SHA256SUMS` from the live site and compares each with both of
its fingerprints, from `SHA256SUMS` and `SHA3-512SUMS`. Both lists are required, and must name the same
files. It needs `curl`. Every file should match. It checks the files the lists name; it cannot find
other files a host may also serve. Use the lists in this repository, never ones downloaded from the
site being checked. A release from before the second fingerprint has only `SHA256SUMS`: check it with
that release's own tool, or add `--legacy-sha256-only`, which checks SHA-256 alone and says so.

## Check a single record

Every approved record is in `docs/works.json` with an `approval` field: each work, event,
relationship, collection and term, and the four sections (the header, the interface words,
How I build and About). To recompute a record's fingerprint:

1. Take the record from the `sections`, `vocabulary`, `collections`, `works`, `events` or
   `relations` list in `docs/works.json`.
2. Remove its `approval` field. Keep every other field exactly as it is, including `key`
   (for example `"key": "work:an-example-work"`) and, for a term, `facet`.
3. Write it as JSON with no spaces or line breaks, object keys sorted by their UTF-8 bytes,
   and only quotation marks, backslashes and control characters escaped; every other
   character is written as itself, in UTF-8.
4. Take the SHA-256 of those bytes. It should equal the record's `approval.sha256`, and its
   `sha256` in `data/release.json`.
5. Take the SHA3-512 of the same bytes. It should equal the record's `approval.sha3_512`, and its
   `sha3_512` in `data/release.json`.

Each work's record is also served in exactly that form beside its page, as `w/<id>/record.json`.
Its SHA-256 and SHA3-512 are the two fingerprints shown on the page:

```
sha256sum docs/w/an-example-work/record.json
openssl dgst -sha3-512 docs/w/an-example-work/record.json
```

This shows that the published records agree with the fingerprints published with them. It does
not show that the publisher, or what a record says, can be trusted.

## What the records claim

Every record was approved by the owner, in the release named in `data/release.json`. An on-chain
address appears only with a note saying how it was checked on chain. Links between works are
shown only where the relationship itself was approved; works that merely share a tag are not
claimed to be related.

## Check the approvals

`APPROVAL-RULES.md` says exactly how the lists in `releases/` approve the records in `docs/works.json`.
To check this package against them, with the edition it claims (here, the highest number in `releases/`):

```
cargo run --release --manifest-path tool/Cargo.toml -- approvals --package . --edition N
```

It prints a JSON report, and ends with status 0 only if every check passes. Give it, with
`--trusted-manifests FILE`, the SHA-256 of any list obtained from elsewhere, so that a changed list is caught.

The same check, by a program written separately, in Python (standard library only, no network):

```
python3 -I verification/check.py --package . --edition N
```

It takes the same arguments and gives the same report, as a JSON value; only the layout of its text
differs. `verification/README.md` says who wrote it, how the two programs were tested against each
other, in order, and its limits.

What it shows, and what it does not: it checks each current record against the latest list naming it,
with both fingerprints; that release 6 carried forward exactly the SHA-256 values releases 1 to 5 last
gave; and that the summary in `data/release.json` is the one the lists and records give. Earlier versions
of a record are not in this package, so their approvals cannot be checked from it; their lists are kept
byte for byte. A trusted fingerprint shows that a list is the one you trust, not who wrote it, nor that
this package is the newest.
