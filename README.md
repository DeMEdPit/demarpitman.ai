# demarpitman.ai

The published files of [demarpitman.ai](https://demarpitman.ai), and everything needed to rebuild them.
This repository holds only approved, published material. It is made by a build tool from a private
working repository; nothing here is edited by hand.

| Path | What it is |
|---|---|
| `docs/` | The site, exactly as served |
| `data/public.json` | The approved records the site is built from |
| `data/release.json` | Which release approved each record, with each record's fingerprint |
| `tool/` | The build tool: Rust, standard library only, no outside libraries. Here it rebuilds and verifies; its own tests stay with the private working repository |
| `SHA256SUMS` | The SHA-256 fingerprint of every file in `docs/` |

Git's own identifiers here are SHA-1; the site's checks use SHA-256 and do not depend on them.

## Rebuild it yourself

You need Rust; `rust-toolchain.toml` names the exact version. From this folder:

```
cargo run --release --manifest-path tool/Cargo.toml -- rebuild .
cd rebuilt && sha256sum -c ../SHA256SUMS
```

The first command builds the site again from `data/` into `rebuilt/` and says whether it matches `docs/`.
The second checks every file against the published fingerprints. Every line should end in `OK`.

## Check the live site

```
cargo run --release --manifest-path tool/Cargo.toml -- verify https://demarpitman.ai
```

This downloads every file listed in `SHA256SUMS` from the live site and compares each with its
fingerprint. It needs `curl`. Every file should match. It checks the files the list names; it
cannot find other files a host may also serve. Use the `SHA256SUMS` in this repository, never
one downloaded from the site being checked.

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

Each work's record is also served in exactly that form beside its page, as `w/<id>/record.json`.
Its SHA-256 is the fingerprint shown on the page:

```
sha256sum docs/w/an-example-work/record.json
```

This shows that the published records agree with the fingerprints published with them. It does
not show that the publisher, or what a record says, can be trusted.

## What the records claim

Every record was approved by the owner, in the release named in `data/release.json`. An on-chain
address appears only with a note saying how it was checked on chain. Links between works are
shown only where the relationship itself was approved; works that merely share a tag are not
claimed to be related.
