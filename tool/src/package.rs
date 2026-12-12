//! The publication package: everything the public repository holds, made in
//! two halves. First the private data and the merged releases become the
//! approved public dataset (data/public.json and data/release.json). Then the
//! site is generated from that public dataset alone. A rebuild in the public
//! repository runs exactly the second half, so it produces the same bytes.

use crate::approval::{self, Manifest, State, Unit};
use crate::data::{self, Data, Mode};
use crate::html::{File, View};
use crate::json;
use crate::machine;
use crate::sha256;
use crate::verify::Method;
use std::fs;
use std::path::{Path, PathBuf};

pub const STYLE: &str = include_str!("../assets/style.css");
pub const THEME_JS: &str = include_str!("../assets/theme.js");
pub const SITE_JS: &str = include_str!("../assets/site.js");
/// The shimmer tuning panel: the private preview only, never exported.
pub const TUNE_JS: &str = include_str!("../assets/tune.js");

/// The build tool's own files, copied into the public repository's tool/
/// folder so the site can be rebuilt there: exactly these, and nothing else
/// (Assurance review 01, F04). A new source or asset file goes on this list
/// on purpose; until it does, the export stops. Binary files carry the
/// SHA-256 of the reviewed bytes (where they came from:
/// assets/licenses/SOURCES.md). The text checks cannot read a binary file,
/// so only these exact bytes are accepted, here and by the checker.
pub const TOOL_FILES: &[(&str, Option<&str>)] = &[
    (
        "assets/fonts/eb-garamond-latin-400-italic.woff2",
        Some("fc5851c4466e73bec048bb62d65f8abadf70d602816687e6d364214e35fa8abb"),
    ),
    (
        "assets/fonts/eb-garamond-latin-ext-400-italic.woff2",
        Some("a7aad7b598be80caf14221e4b3066676537a2010bb51c1609e6b68973adb01d7"),
    ),
    (
        "assets/fonts/ibm-plex-mono-latin-400-normal.woff2",
        Some("08949f728dc52d528e69b1667d15c89a5686a4ee9a296ff90983985f99c380f7"),
    ),
    (
        "assets/fonts/ibm-plex-mono-latin-ext-400-normal.woff2",
        Some("6bc0f226a5b7884a8170e3f62c63d7675609d4631bdc5931b5cdab81821f00eb"),
    ),
    (
        "assets/fonts/inter-latin-400-normal.woff2",
        Some("8909904ab6c872eb994093482a88a28eca2cd95912d7b6fecd72103b0dc07edc"),
    ),
    (
        "assets/fonts/inter-latin-600-normal.woff2",
        Some("f9a06e79cd3a2a20951c0f0e28f66dd0e6d3fda73911d640a2125c8fcb78f21a"),
    ),
    (
        "assets/fonts/inter-latin-ext-400-normal.woff2",
        Some("6744a7f509ebc6ab220a6cd4ea77e898adf014f03d88dcda5d45d8a9feefb4e9"),
    ),
    (
        "assets/fonts/inter-latin-ext-600-normal.woff2",
        Some("e4bdf67b0cd15ca9e184509275be95db942195d3cc2b17f6a0452f2adf75d0bf"),
    ),
    ("assets/icons/article.svg", None),
    ("assets/icons/construction.svg", None),
    ("assets/icons/folder-fill.svg", None),
    ("assets/icons/folder_open-fill.svg", None),
    ("assets/icons/history.svg", None),
    ("assets/icons/person.svg", None),
    ("assets/icons/sell.svg", None),
    (
        "assets/identity/apple-touch-icon.png",
        Some("c5d6952bbf3c206f5644eb326e5595d3e563ac9244cd1c95853f25a5adff5e7d"),
    ),
    (
        "assets/identity/favicon.ico",
        Some("3d12f96ff435ec00b8ba2b376ee998a3d4ab9d22f259985ce0f645615c68e41d"),
    ),
    ("assets/identity/favicon.svg", None),
    (
        "assets/identity/share.png",
        Some("812817d7c72ba039deb2280a20b3ed3a96c6f8e4431c48c8fb80f9b9a952d45e"),
    ),
    ("assets/licenses/SOURCES.md", None),
    ("assets/licenses/eb-garamond-OFL.txt", None),
    ("assets/licenses/ibm-plex-mono-OFL.txt", None),
    ("assets/licenses/inter-OFL.txt", None),
    ("assets/licenses/material-symbols-Apache-2.0.txt", None),
    ("assets/site.js", None),
    ("assets/style.css", None),
    ("assets/theme.js", None),
    ("assets/tune.js", None),
    ("src/approval.rs", None),
    ("src/batch.rs", None),
    ("src/check.rs", None),
    ("src/data.rs", None),
    ("src/dates.rs", None),
    ("src/html.rs", None),
    ("src/json.rs", None),
    ("src/machine.rs", None),
    ("src/main.rs", None),
    ("src/package.rs", None),
    ("src/review.rs", None),
    ("src/sha256.rs", None),
    ("src/sha3.rs", None),
    ("src/verify.rs", None),
];

/// Every file of the site, from data that has already been projected
/// (or, in a preview, from all data).
pub type Bytes = (String, Vec<u8>);

const FONTS: &[(&str, &[u8])] = &[
    (
        "eb-garamond-latin-400-italic",
        include_bytes!("../assets/fonts/eb-garamond-latin-400-italic.woff2"),
    ),
    (
        "eb-garamond-latin-ext-400-italic",
        include_bytes!("../assets/fonts/eb-garamond-latin-ext-400-italic.woff2"),
    ),
    (
        "ibm-plex-mono-latin-400-normal",
        include_bytes!("../assets/fonts/ibm-plex-mono-latin-400-normal.woff2"),
    ),
    (
        "ibm-plex-mono-latin-ext-400-normal",
        include_bytes!("../assets/fonts/ibm-plex-mono-latin-ext-400-normal.woff2"),
    ),
    (
        "inter-latin-400-normal",
        include_bytes!("../assets/fonts/inter-latin-400-normal.woff2"),
    ),
    (
        "inter-latin-600-normal",
        include_bytes!("../assets/fonts/inter-latin-600-normal.woff2"),
    ),
    (
        "inter-latin-ext-400-normal",
        include_bytes!("../assets/fonts/inter-latin-ext-400-normal.woff2"),
    ),
    (
        "inter-latin-ext-600-normal",
        include_bytes!("../assets/fonts/inter-latin-ext-600-normal.woff2"),
    ),
];
/// The site's identity files (0102): the sharing image, the favicon and the
/// home-screen icon, published at the site's root. Drawn once from the site's
/// own font, signs and footer lines (design/2026-12-10-identity-assets/), then
/// copied as these exact bytes: the binary ones are pinned on TOOL_FILES, and
/// the export's allow-list names each one (src/check.rs).
pub const IDENTITY: &[(&str, &[u8])] = &[
    (
        "apple-touch-icon.png",
        include_bytes!("../assets/identity/apple-touch-icon.png"),
    ),
    (
        "favicon.ico",
        include_bytes!("../assets/identity/favicon.ico"),
    ),
    (
        "favicon.svg",
        include_bytes!("../assets/identity/favicon.svg"),
    ),
    ("share.png", include_bytes!("../assets/identity/share.png")),
];

/// The name the sharing image shows, drawn into its pixels. The release check
/// refuses an export whose approved name differs, so the image cannot fall
/// out of step with the header record (0102).
pub const SHARE_IMAGE_NAME: &str = "DeMar Pitman";

const LICENSES: &[(&str, &str)] = &[
    ("SOURCES.md", include_str!("../assets/licenses/SOURCES.md")),
    (
        "eb-garamond-OFL.txt",
        include_str!("../assets/licenses/eb-garamond-OFL.txt"),
    ),
    (
        "ibm-plex-mono-OFL.txt",
        include_str!("../assets/licenses/ibm-plex-mono-OFL.txt"),
    ),
    (
        "inter-OFL.txt",
        include_str!("../assets/licenses/inter-OFL.txt"),
    ),
    (
        "material-symbols-Apache-2.0.txt",
        include_str!("../assets/licenses/material-symbols-Apache-2.0.txt"),
    ),
];

pub fn site_files(d: &Data, units: &[Unit], preview: bool, updated: Option<String>) -> Vec<Bytes> {
    site_files_styled(d, units, preview, updated, STYLE)
}

/// The site with a given stylesheet. Presentation lives only in the
/// stylesheet and the page code; records and their fingerprints never
/// depend on either (tested in src/tests/extensibility_tests.rs).
pub fn site_files_styled(
    d: &Data,
    units: &[Unit],
    preview: bool,
    updated: Option<String>,
    style: &str,
) -> Vec<Bytes> {
    let view = View {
        d,
        preview,
        updated: updated.clone(),
        units,
        edition: edition(units),
    };
    let mut files: Vec<File> = view.render();
    // Each work's record beside its page: exactly the bytes whose SHA-256 is
    // the record's fingerprint, so anyone can check it with `sha256sum`.
    for u in units {
        if let Some(id) = u.key.strip_prefix("work:") {
            if d.work(id).is_some() {
                files.push((format!("w/{id}/record.json"), json::canonical(&u.form)));
            }
        }
    }
    files.push((
        "works.json".into(),
        machine::works_json(d, units, updated.as_deref()),
    ));
    files.push(("graph.json".into(), machine::graph_json(d)));
    files.push(("llms.txt".into(), machine::llms_txt(d)));
    files.push(("feed.xml".into(), machine::feed_xml(d, updated.as_deref())));
    files.push(("style.css".into(), style.into()));
    files.push(("theme.js".into(), THEME_JS.into()));
    files.push(("site.js".into(), SITE_JS.into()));
    if preview {
        files.push(("tune.js".into(), TUNE_JS.into()));
    }
    files.push((".nojekyll".into(), String::new()));
    if !preview {
        if let Some(domain) = custom_domain(&d.site.url) {
            files.push(("CNAME".into(), format!("{domain}\n")));
        }
    }
    for (n, t) in LICENSES {
        files.push((format!("licenses/{n}"), t.to_string()));
    }
    let mut out: Vec<Bytes> = files
        .into_iter()
        .map(|(p, b)| (p, b.into_bytes()))
        .collect();
    for (n, b) in FONTS {
        out.push((format!("fonts/{n}.woff2"), b.to_vec()));
    }
    for (n, b) in IDENTITY {
        out.push((n.to_string(), b.to_vec()));
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// A copy of the site that opens straight from the disk, with no web server,
/// for the owner's local preview only (never exported). Two differences, made
/// here once for every page:
/// - a link to a page names the page's file (`w/x/index.html`), because a
///   browser opening files does not turn a folder into its page as a web
///   server does;
/// - the font preload hints are left out; they only help over a network, and
///   a browser opening files refuses them.
///
/// Everything else is byte for byte the same.
pub fn for_disk(files: Vec<Bytes>) -> Vec<Bytes> {
    files
        .into_iter()
        .map(|(p, b)| {
            if !p.ends_with(".html") {
                return (p, b);
            }
            let html = String::from_utf8_lossy(&b);
            let html: String = html
                .split_inclusive('\n')
                .filter(|l| !l.starts_with("<link rel=\"preload\""))
                .collect();
            (p, disk_links(&html).into_bytes())
        })
        .collect()
}

/// Rewrites every `href` in a page that points to a folder of this site.
fn disk_links(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 512);
    let mut rest = html;
    while let Some(i) = rest.find("href=\"") {
        let (head, tail) = rest.split_at(i + 6);
        out.push_str(head);
        let end = tail.find('"').unwrap_or(tail.len());
        out.push_str(&disk_href(&tail[..end]));
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// `w/x/` becomes `w/x/index.html`; `../../#aeiiea` becomes
/// `../../index.html#aeiiea`. Addresses elsewhere, files and in-page anchors
/// stay as they are.
pub fn disk_href(v: &str) -> String {
    if v.contains("://") || v.starts_with("mailto:") || v.starts_with('#') || v.starts_with("//") {
        return v.to_string();
    }
    let (path, frag) = v.split_at(v.find('#').unwrap_or(v.len()));
    if path.is_empty() || path.ends_with('/') {
        format!("{path}index.html{frag}")
    } else {
        v.to_string()
    }
}

/// The second half: the site from the public dataset and release manifest.
pub fn from_public(public_json: &str, release_json: &str) -> Result<Vec<Bytes>, String> {
    let value = json::parse(public_json).map_err(|e| format!("data/public.json, {e}"))?;
    let d = data::read(&value, Mode::Public)
        .map_err(|e| {
            format!(
                "data/public.json has {} problem(s):\n  - {}",
                e.len(),
                e.join("\n  - ")
            )
        })?
        .data;
    let manifests = approval::manifests_from_public(release_json)?;
    let units = approval::units(&d, &manifests);
    // Exact correspondence (E08): the manifest approves nothing that the public
    // data does not hold.
    let held: std::collections::BTreeSet<&str> = units.iter().map(|u| u.key.as_str()).collect();
    let extra: Vec<&str> = manifests
        .iter()
        .flat_map(|m| m.items.iter().map(|(k, _)| k.as_str()))
        .filter(|k| !held.contains(k))
        .collect();
    if !extra.is_empty() {
        return Err(format!(
            "data/release.json approves records that data/public.json does not hold: {}",
            extra.join(", ")
        ));
    }
    let published = approval::published(&units);
    // Every fingerprint the manifest gives, the SHA3-512 included (0148),
    // must be the one its record gives now: the manifest must be exactly
    // what the records and their releases produce.
    let expected = json::pretty(&approval::release_public(&units, &published, &manifests));
    if expected != release_json {
        return Err("data/release.json is not exactly what the records and their releases give: a fingerprint, a release or a date differs".into());
    }
    let unpublished: Vec<&str> = units
        .iter()
        .filter(|u| !published.contains(&u.key))
        .map(|u| u.key.as_str())
        .collect();
    if !unpublished.is_empty() {
        return Err(format!(
            "data/public.json holds records that data/release.json does not approve: {}",
            unpublished.join(", ")
        ));
    }
    Ok(site_files(&d, &units, false, latest(&units)))
}

pub fn latest(units: &[Unit]) -> Option<String> {
    units
        .iter()
        .filter_map(|u| match &u.state {
            State::Approved { date, .. } => Some(date.clone()),
            _ => None,
        })
        .max()
}

/// The newest release's number among the records shown: the edition named
/// in the footer (0102). It comes from the release manifests, as the date in
/// "Updated" does; in a public build, from data/release.json.
pub fn edition(units: &[Unit]) -> Option<i64> {
    units
        .iter()
        .filter_map(|u| match &u.state {
            State::Approved { release, .. } => Some(*release),
            _ => None,
        })
        .max()
}

pub struct Dev {
    pub data: Data,
    pub units: Vec<Unit>,
    pub manifests: Vec<Manifest>,
    pub warnings: Vec<String>,
}

/// Reads the private data file and every release manifest.
pub fn load_dev(root: &Path) -> Result<Dev, String> {
    let path = root.join("data/site.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("cannot read data/site.json: {e}"))?;
    let value = json::parse(&text).map_err(|e| format!("data/site.json, {e}"))?;
    let loaded = data::read(&value, Mode::Dev).map_err(|errs| {
        format!(
            "data/site.json has {} problem(s):\n  - {}",
            errs.len(),
            errs.join("\n  - ")
        )
    })?;
    let manifests = load_manifests(&root.join("releases"))?;
    let units = approval::units(&loaded.data, &manifests);
    let mut warnings = loaded.warnings;
    for m in &manifests {
        for (k, _) in &m.items {
            if !units.iter().any(|u| &u.key == k) {
                warnings.push(format!(
                    "{} approves \"{k}\", which is no longer in the data file",
                    m.file
                ));
            }
        }
    }
    for u in &units {
        if let State::Cleared { release, .. } = &u.state {
            warnings.push(format!(
                "{} has changed since release {release}; it is off the site until a new release",
                u.key
            ));
        }
    }
    Ok(Dev {
        data: loaded.data,
        units,
        manifests,
        warnings,
    })
}

pub fn load_manifests(dir: &Path) -> Result<Vec<Manifest>, String> {
    let mut out = Vec::new();
    let mut errors = Vec::new();
    let mut names: Vec<PathBuf> = match fs::read_dir(dir) {
        Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).collect(),
        Err(_) => return Ok(out),
    };
    names.sort();
    for p in names {
        let name = p
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if !name.ends_with(".json") {
            continue;
        }
        let text =
            fs::read_to_string(&p).map_err(|e| format!("cannot read releases/{name}: {e}"))?;
        match approval::parse_manifest(&format!("releases/{name}"), &text) {
            Ok(m) => {
                if name != format!("{:04}.json", m.release) {
                    errors.push(format!(
                        "releases/{name}: a release {} manifest should be named {:04}.json",
                        m.release, m.release
                    ));
                }
                out.push(m);
            }
            Err(e) => errors.extend(e),
        }
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors.join("\n"))
    }
}

pub struct Package {
    /// (path inside the public repository, bytes)
    pub files: Vec<(String, Vec<u8>)>,
    pub published: usize,
    pub total: usize,
}

/// The public repository's README. The site's address comes from the data
/// (`site.url`), its one home; nothing here names a domain of its own
/// (decision 0069). For the real site it reads exactly as it always has.
pub(crate) fn readme(url: &str) -> String {
    let name = url.trim_start_matches("https://");
    README.replace("{NAME}", name).replace("{URL}", url)
}

/// The custom domain GitHub Pages is to serve the site under, written to
/// `docs/CNAME`: the site's address (`site.url`) when it is a bare domain of
/// its own, and nothing otherwise. An address with a path (a project page) or
/// on github.io has no custom domain, and a `CNAME` holding one would be
/// invalid (found in T3 of the SHA-256 plan, decision 0071). For the real
/// site it is exactly the domain it always was.
pub(crate) fn custom_domain(url: &str) -> Option<&str> {
    let host = url.strip_prefix("https://")?.trim_end_matches('/');
    let lower = host.to_ascii_lowercase();
    let bare = !host.is_empty() && !host.contains(['/', '?', '#', ':', '@']);
    let github = lower == "github.io" || lower.ends_with(".github.io");
    (bare && !github).then_some(host)
}

const README: &str = "# {NAME}

The published files of [{NAME}]({URL}), and everything needed to rebuild them.
This repository holds only approved, published material. It is made by a build tool from a private
working repository; nothing here is edited by hand.

| Path | What it is |
|---|---|
| `docs/` | The site, exactly as served |
| `data/public.json` | The approved records the site is built from |
| `data/release.json` | Which release approved each record, with each record's fingerprint |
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
published it, or in trusting the approval. The owner's approval of each record is of its SHA-256; its
SHA3-512 is taken of exactly the same bytes and published beside it, derived rather than separately
approved.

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
python3 -c \"import hashlib,sys; bad=[p for h,p in (l.rstrip('\\n').split('  ',1) for l in open('../SHA3-512SUMS')) if hashlib.sha3_512(open(p,'rb').read()).hexdigest()!=h]; print('\\n'.join(bad) or 'All OK'); sys.exit(1 if bad else 0)\"
```

It prints `All OK`, or the files that differ and then ends with an error status. It checks each line of
the list against its file; it is a cross-check, not the complete check. That both lists name exactly the
same files, and every file of the site, is checked by the rebuild above and by `verify` below.

## Check the live site

```
cargo run --release --manifest-path tool/Cargo.toml -- verify {URL}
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
   (for example `\"key\": \"work:an-example-work\"`) and, for a term, `facet`.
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
";

/// Builds the whole publication package in memory.
pub fn build_package(root: &Path) -> Result<Package, String> {
    assemble(root, &load_dev(root)?)
}

/// Assembles the package from data already loaded (the tool's source and
/// assets are read from `root`).
pub fn assemble(root: &Path, dev: &Dev) -> Result<Package, String> {
    let published = approval::published(&dev.units);
    let projection = approval::projection(&dev.data, &dev.units, &published)?;
    let public_json = json::pretty(&projection);
    let release_json = json::pretty(&approval::release_public(
        &dev.units,
        &published,
        &dev.manifests,
    ));
    let site = from_public(&public_json, &release_json)?;

    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    for (p, body) in &site {
        files.push((format!("docs/{p}"), body.clone()));
    }
    // One checksum list per fingerprint method (decision 0148), each in the
    // form `sha256sum` writes.
    for m in Method::ALL {
        files.push((m.list().into(), sums(m, &site).into_bytes()));
    }
    files.push(("data/public.json".into(), public_json.into_bytes()));
    files.push(("data/release.json".into(), release_json.into_bytes()));
    files.push(("README.md".into(), readme(&dev.data.site.url).into_bytes()));
    files.push((".gitignore".into(), b"/rebuilt\n/tool/target\n".to_vec()));
    for f in ["Cargo.toml", "Cargo.lock"] {
        files.push((format!("tool/{f}"), read(root, f)?));
    }
    files.push((
        "rust-toolchain.toml".into(),
        read(root, "rust-toolchain.toml")?,
    ));
    // The tool's own source and assets: exactly the files on TOOL_FILES.
    for (p, b) in tool_files(root)? {
        files.push((format!("tool/{p}"), b));
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(Package {
        files,
        published: published.len(),
        total: dev.units.len(),
    })
}

/// A checksum list of the site's files, one "fingerprint  path" per line.
pub fn sums(m: Method, site: &[Bytes]) -> String {
    site.iter()
        .map(|(p, body)| format!("{}  {p}\n", m.hex(body)))
        .collect()
}

fn read(root: &Path, rel: &str) -> Result<Vec<u8>, String> {
    fs::read(root.join(rel)).map_err(|e| format!("cannot read {rel}: {e}"))
}

pub fn write_tree(dir: &Path, files: &[(String, Vec<u8>)]) -> Result<(), String> {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|e| format!("cannot clear {}: {e}", dir.display()))?;
    }
    for (p, body) in files {
        let full = dir.join(p);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        fs::write(&full, body).map_err(|e| format!("cannot write {}: {e}", full.display()))?;
    }
    Ok(())
}

/// Every file under a folder, as (relative path, bytes), sorted. Nothing is
/// read through a link: a link, or anything else that is not a plain file
/// or folder, stops the reading (Assurance review 01, F04).
pub fn read_tree(dir: &Path) -> Result<Vec<Bytes>, String> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<Bytes>) -> Result<(), String> {
        for e in fs::read_dir(dir).map_err(|e| format!("cannot list {}: {e}", dir.display()))? {
            let e = e.map_err(|e| format!("cannot list {}: {e}", dir.display()))?;
            let p = e.path();
            let kind = e
                .file_type()
                .map_err(|e| format!("cannot read {}: {e}", p.display()))?;
            if kind.is_dir() {
                walk(base, &p, out)?;
            } else if kind.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                let body = fs::read(&p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
                out.push((rel, body));
            } else {
                return Err(format!(
                    "{} is a link or a special file: only plain files and folders are read",
                    p.display()
                ));
            }
        }
        Ok(())
    }
    let top =
        fs::symlink_metadata(dir).map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
    if !top.is_dir() {
        return Err(format!(
            "{} is not a plain folder (it may be a link)",
            dir.display()
        ));
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

/// Reads the files on TOOL_FILES. Stops if one is missing, is a link or is
/// not the reviewed bytes, or if src/ or assets/ holds anything not on the
/// list. src/tests/ (tests that use the private data) is the one thing there
/// that stays behind.
pub fn tool_files(root: &Path) -> Result<Vec<Bytes>, String> {
    let mut found: Vec<Bytes> = Vec::new();
    for e in fs::read_dir(root.join("src")).map_err(|e| format!("cannot list src/: {e}"))? {
        let e = e.map_err(|e| format!("cannot list src/: {e}"))?;
        let name = e.file_name().to_string_lossy().into_owned();
        let kind = e
            .file_type()
            .map_err(|e| format!("cannot read src/{name}: {e}"))?;
        if kind.is_dir() && name == "tests" {
            continue;
        }
        if !kind.is_file() {
            return Err(format!(
                "src/{name} is not a plain file (it is a link or a folder): the export takes plain files only"
            ));
        }
        let body = fs::read(e.path()).map_err(|e| format!("cannot read src/{name}: {e}"))?;
        found.push((format!("src/{name}"), body));
    }
    for (p, b) in read_tree(&root.join("assets"))? {
        found.push((format!("assets/{p}"), b));
    }
    let unexpected: Vec<&str> = found
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| !TOOL_FILES.iter().any(|(q, _)| q == p))
        .collect();
    if !unexpected.is_empty() {
        return Err(format!(
            "not on the tool's export list (TOOL_FILES, in src/package.rs): {}. If the public build tool needs a file, add it to that list on purpose; otherwise move it out of src/ or assets/",
            unexpected.join(", ")
        ));
    }
    let mut out = Vec::new();
    for (p, reviewed) in TOOL_FILES {
        let Some((_, body)) = found.iter().find(|(q, _)| q == p) else {
            return Err(format!("{p} is on the tool's export list but is missing"));
        };
        if let Some(h) = reviewed {
            if sha256::hex(body) != *h {
                return Err(format!(
                    "{p} is not the reviewed file: its SHA-256 is not the one on the tool's export list"
                ));
            }
        }
        out.push((p.to_string(), body.clone()));
    }
    Ok(out)
}

/// How the files under `dir` differ from `files`: changed, missing, or
/// there but not produced by the build. Empty when they are exactly the
/// same, byte for byte. `label` goes before each path.
pub fn differences(dir: &Path, files: &[Bytes], label: &str) -> Result<Vec<String>, String> {
    let on_disk = read_tree(dir)?;
    let mut out = Vec::new();
    for (p, body) in files {
        match on_disk.iter().find(|(q, _)| q == p) {
            Some((_, b)) if b == body => {}
            Some(_) => out.push(format!("{label}{p} differs")),
            None => out.push(format!("{label}{p} is missing")),
        }
    }
    for (q, _) in &on_disk {
        if !files.iter().any(|(p, _)| p == q) {
            out.push(format!("{label}{q} is not produced by the build"));
        }
    }
    Ok(out)
}

/// Moves a checked copy of a package from `staged` to `dest`, once it is
/// confirmed to be exactly `files`. Whatever was at `dest` is replaced.
pub fn promote(staged: &Path, dest: &Path, files: &[Bytes]) -> Result<(), String> {
    let changed = differences(staged, files, "")?;
    if !changed.is_empty() {
        return Err(format!(
            "the checked copy changed before it could be moved into place: {}",
            changed.join("; ")
        ));
    }
    if fs::symlink_metadata(dest).is_ok() {
        fs::remove_dir_all(dest).map_err(|e| format!("cannot clear {}: {e}", dest.display()))?;
    }
    fs::rename(staged, dest).map_err(|e| {
        format!(
            "cannot move {} to {}: {e}",
            staged.display(),
            dest.display()
        )
    })
}

/// Both checksum lists of a package, judged against the rebuilt site (G3
/// F3): each must be there, well formed, and name every rebuilt file
/// exactly once with its fingerprint, and nothing else. The same rule as
/// `site check` (crate::verify::judge). Returns what each list covers, or
/// every problem.
pub fn check_lists(pkg: &Path, site: &[Bytes]) -> Result<Vec<String>, Vec<String>> {
    let files: Vec<(&str, &[u8])> = site.iter().map(|(p, b)| (p.as_str(), b.as_slice())).collect();
    let mut ok = Vec::new();
    let mut problems = Vec::new();
    for m in Method::ALL {
        let name = m.list();
        match fs::read_to_string(pkg.join(name)) {
            Err(_) => problems.push(format!("{name} is missing")),
            Ok(text) => match crate::verify::judge(m, &text, &files) {
                Ok(n) => ok.push(format!(
                    "{name} lists every rebuilt file exactly once, with its {} fingerprint ({n} files)",
                    m.name()
                )),
                Err(e) => problems.push(e),
            },
        }
    }
    if problems.is_empty() {
        Ok(ok)
    } else {
        Err(problems)
    }
}

/// Rebuilds the site from a publication package and compares it with docs/.
pub fn rebuild(pkg: &Path) -> Result<(Vec<Bytes>, Vec<String>), String> {
    let public_json = fs::read_to_string(pkg.join("data/public.json"))
        .map_err(|e| format!("cannot read data/public.json: {e}"))?;
    let release_json = fs::read_to_string(pkg.join("data/release.json"))
        .map_err(|e| format!("cannot read data/release.json: {e}"))?;
    let files = from_public(&public_json, &release_json)?;
    let changed = differences(&pkg.join("docs"), &files, "docs/")?;
    Ok((files, changed))
}
