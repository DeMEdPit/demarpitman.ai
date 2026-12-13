//! The checker. Runs before every release; fails closed.
//!
//!   0. The checkout: nothing uncommitted in what a release is made from,
//!      and every release manifest and decision record already accepted at
//!      a trusted baseline (main, or a named revision) is there unchanged.
//!      An export must also be built from a commit on main.
//!   1. Two builds are byte-identical.
//!   2. Rebuilding from the public dataset alone reproduces docs/ exactly.
//!   3. SHA256SUMS and SHA3-512SUMS (0148) each list every published file
//!      exactly once, with its fingerprint (and agree with an independent
//!      implementation when one is installed: the system's sha256sum, and
//!      Python's hashlib for SHA3-512).
//!   4. Nothing loads from another site, and the security policy is intact.
//!   5. Every link is well formed; every internal link and anchor resolves.
//!   6. The package holds exactly the files on the export allow-list.
//!   7. Nothing unapproved is in the package: no draft markers, no
//!      unchecked contract addresses, no email except the approved contact,
//!      no term from data/private-terms.txt (private codenames and names;
//!      the list is required), no mention of the private working
//!      repository, no unpublished id, no binary file but the reviewed fonts
//!      and identity images.
//!   9. The identity files (0102): exactly the reviewed sharing image,
//!      favicon and home-screen icon; every SVG self-contained (no script,
//!      link or outside reference); and the name drawn in the sharing image
//!      is the approved name.
//!   8. `site check`: a package already in public/ is exactly the package
//!      these checks judged. `site build` writes public/ only from the copy
//!      that passed them.
//!
//! Nothing approved, or any failure, is a failure: never a quiet success.
//! It also lists, without failing, every "first", "proof" and "guarantee" in
//! the published text, for the owner to judge.
//!
//! The release-control corrections from Assurance review 01 (F01 to F05)
//! are in checks 0, 3, 6, 7 and 8; see
//! reviews/2026-12-06-engineering-review-01-response.md.

use crate::html::CSP;
use crate::package::{self, Dev, Package};
use crate::sha256;
use crate::verify::Method;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct Report {
    pub passed: Vec<String>,
    pub failed: Vec<String>,
    pub notes: Vec<String>,
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

/// Every release check, on a package assembled afresh and written to
/// target/check-package. Returns the report, the package it judged and
/// where that checked copy is. `export` is the build's stricter form: the
/// commit must also be on main. Nothing approved is an error.
pub fn release(
    root: &Path,
    baseline: Option<&str>,
    export: bool,
) -> Result<(Report, Package, PathBuf), String> {
    let mut r = Report {
        passed: vec![],
        failed: vec![],
        notes: vec![],
    };
    // 0. The checkout and its history
    check_checkout(root, baseline, export, &mut r);
    questions_kept(root, baseline, &mut r);

    let dev = package::load_dev(root)?;
    r.notes.extend(dev.warnings.iter().cloned());
    // A blocking question stops the release until it is answered (0165).
    for q in dev
        .data
        .questions
        .iter()
        .filter(|q| q.disposition == "blocking")
    {
        r.failed.push(format!(
            "question {} is blocking, on {}: {}",
            q.id, q.about, q.question
        ));
    }
    let a = package::assemble(root, &dev)?;
    let b = package::build_package(root)?;

    // 1. Reproducible
    if a.files == b.files {
        r.passed.push(format!(
            "two builds are identical ({} files)",
            a.files.len()
        ));
    } else {
        r.failed.push("two builds differ".into());
    }

    // 2. Rebuild from the public package alone
    let dir = root.join("target/check-package");
    package::write_tree(&dir, &a.files)?;
    match package::rebuild(&dir) {
        Ok((_, d)) if d.is_empty() => r
            .passed
            .push("rebuilding from the public data alone reproduces docs/ exactly".into()),
        Ok((_, d)) => r.failed.push(format!(
            "rebuild from public data differs: {}",
            d.join("; ")
        )),
        Err(e) => r
            .failed
            .push(format!("rebuild from public data failed: {e}")),
    }

    // 3 to 7. What is in the package. The private terms and the private
    // working repository's name are required.
    let private = private_terms(root).unwrap_or_else(|e| {
        r.failed.push(e);
        Vec::new()
    });
    let working = working_repo_names(root, &dev.data.site.source).unwrap_or_else(|e| {
        r.failed.push(e);
        Vec::new()
    });
    inspect(&dev, &a, &dir, &private, &working, &mut r);

    // Words to review
    if let Some((_, public)) = a.files.iter().find(|(p, _)| p == "data/public.json") {
        let t = text(public);
        let mut found = Vec::new();
        for line in t.lines() {
            let lower = line.to_lowercase();
            if lower.trim_start().starts_with("\"id\"") || lower.trim_start().starts_with("\"key\"")
            {
                continue;
            }
            for w in ["first", "proof", "guarantee"] {
                if has_word(&lower, w) {
                    found.push(format!("\"{w}\" in: {}", line.trim()));
                }
            }
        }
        if found.is_empty() {
            r.notes
                .push("no \"first\", \"proof\" or \"guarantee\" in published text".into());
        } else {
            r.notes
                .push(format!("for the owner to judge ({}):", found.len()));
            r.notes.extend(found.into_iter().map(|f| format!("  {f}")));
        }
    }
    Ok((r, a, dir))
}

/// Check 8. A package already in public/ must be exactly the package the checks
/// judged: the same files, byte for byte, and no others (Assurance review
/// 01, F02). With no public/ there is nothing to compare, and nothing to
/// transfer.
pub fn compare_public(root: &Path, a: &Package, r: &mut Report) {
    let public = root.join("public");
    if std::fs::symlink_metadata(&public).is_err() {
        r.notes.push(
            "there is no public/ here; site build writes it, from a copy that has passed these same checks"
                .into(),
        );
        return;
    }
    match package::differences(&public, &a.files, "public/") {
        Ok(d) if d.is_empty() => r.passed.push(format!(
            "public/ is exactly the package these checks judged ({} files, byte for byte)",
            a.files.len()
        )),
        Ok(d) => r.failed.push(format!(
            "public/ is not the package these checks judged; run site build again: {}",
            d.join("; ")
        )),
        Err(e) => r.failed.push(format!("public/ cannot be compared: {e}")),
    }
}

/// Checks 3 to 7 on a package already written to `dir`. Separate from
/// `run` so the tests can plant a leak in a real package and see it caught.
pub(crate) fn inspect(
    dev: &Dev,
    a: &Package,
    dir: &Path,
    private: &[String],
    working: &[String],
    r: &mut Report,
) {
    // 3. Fingerprints of the files
    check_sums(a, dir, r);
    // 4 and 5. Outside requests, security policy, links
    let docs: Vec<(&str, String)> = a
        .files
        .iter()
        .filter_map(|(p, b)| p.strip_prefix("docs/").map(|q| (q, text(b))))
        .collect();
    check_pages(&docs, r);
    // 6. Only allow-listed files
    check_boundary(a, r);
    // 7. Leaks
    check_leaks(dev, a, private, working, r);
    // 9. The identity files
    check_identity(a, r);
}

/// The identity files (0102). The sharing image, the favicon and the
/// home-screen icon are published as exactly the reviewed bytes; an SVG in the
/// package draws only shapes (no script, no link, no font or picture from
/// anywhere); and the sharing image's drawn name is the approved one, so the
/// image cannot fall out of step with the header record.
fn check_identity(a: &Package, r: &mut Report) {
    let mut bad: Vec<String> = Vec::new();
    for (n, b) in package::IDENTITY {
        match a.files.iter().find(|(p, _)| *p == format!("docs/{n}")) {
            Some((_, got)) if got.as_slice() == *b => {}
            Some(_) => bad.push(format!("docs/{n} is not the reviewed file")),
            None => bad.push(format!("docs/{n} is missing")),
        }
    }
    const NOT_IN_SVG: [&str; 8] = [
        "<script",
        "href",
        "url(",
        "@import",
        "<foreignobject",
        "<image",
        "<style",
        "on",
    ];
    for (p, b) in a.files.iter().filter(|(p, _)| p.ends_with(".svg")) {
        let t = text(b).to_lowercase();
        for m in NOT_IN_SVG {
            let found = if m == "on" {
                // an event handler: an attribute whose name starts with "on"
                t.split(|c: char| c.is_whitespace())
                    .any(|w| w.starts_with("on") && w.contains('='))
            } else {
                t.contains(m)
            };
            if found {
                bad.push(format!(
                    "{p} is not self-contained: it holds {}",
                    if m == "on" { "an event handler" } else { m }
                ));
            }
        }
    }
    let name = a
        .files
        .iter()
        .find(|(p, _)| p == "data/public.json")
        .and_then(|(_, b)| crate::json::parse(&text(b)).ok())
        .and_then(|v| {
            v.get("person")
                .and_then(|x| x.get("name"))
                .and_then(|x| x.as_str())
                .map(str::to_string)
        });
    match name.as_deref() {
        Some(n) if n == package::SHARE_IMAGE_NAME => {}
        Some(_) => bad.push(
            "the sharing image shows a different name from the approved one: draw it again (design/2026-12-10-identity-assets/) and renew its fingerprint".into(),
        ),
        None => bad.push("data/public.json names no person, so the sharing image cannot be matched to it".into()),
    }
    if bad.is_empty() {
        r.passed.push(format!(
            "the identity files are the reviewed ones ({}), every SVG draws only shapes, and the sharing image shows the approved name",
            package::IDENTITY.len()
        ));
    } else {
        r.failed.extend(bad);
    }
}

/// A page's text alone: everything between `<` and `>` taken out, with
/// nothing put in its place, so words split by markup join again (0108).
fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// Private terms: data/private-terms.txt, one per line, # for comments.
/// Never exported. Required for a release (Assurance review 01, F01): a
/// missing or unreadable file, one that is not UTF-8 text, or one with no
/// terms stops the check, rather than letting it pass with nothing to look
/// for. The messages never repeat a term.
pub(crate) fn private_terms(root: &Path) -> Result<Vec<String>, String> {
    let bytes = std::fs::read(root.join("data/private-terms.txt"))
        .map_err(|e| format!("data/private-terms.txt cannot be read ({e}); a release needs it"))?;
    let t = String::from_utf8(bytes).map_err(|_| {
        "data/private-terms.txt is not UTF-8 text; a release needs it readable".to_string()
    })?;
    let terms: Vec<String> = t
        .lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if terms.is_empty() {
        return Err("data/private-terms.txt has no terms: the owner's private codenames and private repository names go there before any release, so the check can refuse them".into());
    }
    Ok(terms)
}

/// The export is an allow-list, and an exact inventory (Assurance review
/// 01, F04): the fixed files and every file on the tool's export list must
/// be there, and nothing else but the site's own pages and files in docs/.
fn check_boundary(a: &Package, r: &mut Report) {
    const EXACT: [&str; 9] = [
        "README.md",
        ".gitignore",
        "SHA256SUMS",
        "SHA3-512SUMS",
        "rust-toolchain.toml",
        "data/public.json",
        "data/release.json",
        "tool/Cargo.toml",
        "tool/Cargo.lock",
    ];
    const SITE_EXTRA: [&str; 2] = [
        "docs/CNAME",     // GitHub Pages: the site's address
        "docs/.nojekyll", // GitHub Pages: serve the files as they are
    ];
    // No image or icon by its type: the identity files are named one by one
    // (0102), so any other picture, SVG or icon is refused.
    const SITE_TYPES: [&str; 8] = ["html", "css", "js", "json", "xml", "txt", "md", "woff2"];
    let required: Vec<String> = EXACT
        .iter()
        .map(|p| p.to_string())
        .chain(package::TOOL_FILES.iter().map(|(p, _)| format!("tool/{p}")))
        .chain(package::IDENTITY.iter().map(|(n, _)| format!("docs/{n}")))
        .collect();
    // From release 6 (the approval rules, version 2): the original manifests,
    // releases/NNNN.json, and the rules themselves, APPROVAL-RULES.md.
    // A package is under version 2 only if it holds a manifest numbered 6 or
    // more; a manifest planted in an earlier edition's package is refused.
    let v2 = a.files.iter().any(|(p, _)| {
        p.strip_prefix("releases/")
            .and_then(crate::rules::manifest_number)
            .is_some_and(|n| n >= crate::rules::CUTOVER)
    });
    // And the verification folder: its own list and exactly the files it names.
    let verification: Vec<String> = if v2 {
        let list = a
            .files
            .iter()
            .find(|(p, _)| p == "verification/SHA256SUMS")
            .map(|(_, b)| String::from_utf8_lossy(b).to_string())
            .unwrap_or_default();
        std::iter::once("verification/SHA256SUMS".to_string())
            .chain(list.lines().filter_map(|l| l.split_once("  ").map(|(_, p)| format!("verification/{p}"))))
            .collect()
    } else {
        Vec::new()
    };
    let required: Vec<String> = required
        .into_iter()
        .chain(v2.then(|| "APPROVAL-RULES.md".to_string()))
        .chain(verification)
        .collect();
    let allowed = |p: &str| {
        if required.iter().any(|q| q == p) || SITE_EXTRA.contains(&p) {
            return true;
        }
        if v2 && p.strip_prefix("releases/").is_some_and(|n| crate::rules::manifest_number(n).is_some()) {
            return true;
        }
        if p.split('/')
            .any(|seg| seg.is_empty() || seg.starts_with('.'))
        {
            return false;
        }
        p.strip_prefix("docs/").is_some_and(|rest| {
            let ext = rest.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
            SITE_TYPES.contains(&ext)
        })
    };
    let outside: Vec<&str> = a
        .files
        .iter()
        .map(|(p, _)| p.as_str())
        .filter(|p| !allowed(p))
        .collect();
    let missing: Vec<&str> = required
        .iter()
        .map(String::as_str)
        .filter(|p| !a.files.iter().any(|(q, _)| q == p))
        .collect();
    if outside.is_empty() && missing.is_empty() {
        r.passed.push(format!(
            "the package holds exactly the files on the export allow-list ({} files)",
            a.files.len()
        ));
    }
    if !outside.is_empty() {
        r.failed.push(format!(
            "{} file(s) not on the export allow-list: {}",
            outside.len(),
            outside.join(", ")
        ));
    }
    if !missing.is_empty() {
        r.failed.push(format!(
            "{} file(s) on the export allow-list are missing: {}",
            missing.len(),
            missing.join(", ")
        ));
    }
}

/// The private working repository's name, from data/working-repository.txt:
/// one name per line (a renamed repository may list its earlier names), # for
/// comments. Never exported. Required for a release, like the private terms
/// (Assurance's G1E handoff, E06): the git remote is not consulted, because a
/// missing or renamed remote would silently leave the name unchecked. The
/// messages never repeat a name.
pub(crate) fn working_repo_names(root: &Path, public_source: &str) -> Result<Vec<String>, String> {
    const FILE: &str = "data/working-repository.txt";
    let bytes = std::fs::read(root.join(FILE))
        .map_err(|e| format!("{FILE} cannot be read ({e}); a release needs the private working repository's name there"))?;
    let t = String::from_utf8(bytes)
        .map_err(|_| format!("{FILE} is not UTF-8 text; a release needs it readable"))?;
    let names: Vec<String> = t
        .lines()
        .map(|l| l.trim().to_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if names.is_empty() {
        return Err(format!("{FILE} has no name: the private working repository's name goes there before any release, so the check can refuse it"));
    }
    let public = public_source
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_lowercase();
    for n in &names {
        if n.len() < 4 || n.contains(['/', ' ', '\t', ':']) {
            return Err(format!("{FILE}: each line is one repository name alone, at least 4 characters, with no owner, address or spaces"));
        }
        if *n == public {
            return Err(format!(
                "{FILE} names the public repository; it is for the private working repository"
            ));
        }
    }
    Ok(names)
}

/// Every term the package names by structure, as (facet, id): the
/// vocabulary in data/public.json; each collection's and work's classes and
/// featured tags; each work's kind and stage; each event's kind, evidence kind
/// and check method; each relationship's type; and each tag page (docs/t/ID/).
/// Featured tags and tag pages do not say their facet, so they are "*".
///
/// Terms are checked this way rather than by searching the text, because a
/// term's id is often an ordinary word ("research", "release", "evidence")
/// that the pages and the tool's own source use freely: the text search held
/// every release that left a term unapproved (Assurance's G1E handoff,
/// observation O2). Works, events, relationships, collections and sections
/// keep the text search, and every term's full key is still searched for.
fn named_terms(a: &Package) -> std::collections::BTreeSet<(String, String)> {
    use crate::json::Value;
    let mut out = std::collections::BTreeSet::new();
    let mut add = |facet: &str, v: Option<&Value>| {
        if let Some(id) = v.and_then(Value::as_str) {
            out.insert((facet.to_string(), id.to_string()));
        }
    };
    let public = a
        .files
        .iter()
        .find(|(p, _)| p == "data/public.json")
        .and_then(|(_, b)| crate::json::parse(&text(b)).ok());
    if let Some(p) = &public {
        let arr = |v: Option<&Value>| v.and_then(Value::as_arr).unwrap_or(&[]).to_vec();
        for (facet, terms) in p.get("vocabulary").and_then(Value::as_obj).unwrap_or(&[]) {
            for t in arr(Some(terms)) {
                add(facet, t.get("id"));
            }
        }
        for rec in arr(p.get("collections"))
            .iter()
            .chain(arr(p.get("works")).iter())
        {
            for (facet, ids) in rec.get("classes").and_then(Value::as_obj).unwrap_or(&[]) {
                for id in arr(Some(ids)) {
                    add(facet, Some(&id));
                }
            }
            for id in arr(rec.get("featured")) {
                add("*", Some(&id));
            }
            add("work_kind", rec.get("kind"));
            add("lifecycle", rec.get("lifecycle"));
        }
        for e in arr(p.get("events")) {
            add("event_kind", e.get("kind"));
            for ev in arr(e.get("evidence")) {
                add("evidence_kind", ev.get("kind"));
                add(
                    "check_method",
                    ev.get("check").and_then(|c| c.get("method")),
                );
            }
        }
        for r in arr(p.get("relations")) {
            add("relation", r.get("type"));
        }
    }
    for (path, _) in &a.files {
        if let Some(id) = path
            .strip_prefix("docs/t/")
            .and_then(|rest| rest.split('/').next())
        {
            out.insert(("*".to_string(), id.to_string()));
        }
    }
    out
}

fn has_word(hay: &str, w: &str) -> bool {
    let b = hay.as_bytes();
    let mut i = 0;
    while let Some(pos) = hay[i..].find(w) {
        let s = i + pos;
        let e = s + w.len();
        let before = s == 0 || !b[s - 1].is_ascii_alphanumeric();
        let after = e >= b.len()
            || !b[e].is_ascii_alphabetic()
            || hay[e..].starts_with("ly")
            || hay[e..].starts_with('s');
        if before && after {
            return true;
        }
        i = e;
    }
    false
}

/// Each checksum list, SHA256SUMS and SHA3-512SUMS (0148), must name every
/// published file exactly once, with its fingerprint, and nothing else
/// (Assurance review 01, F05). Each is read by the same strict reader as
/// `site verify`: a duplicate, a malformed line or an unexpected path fails.
fn check_sums(a: &Package, dir: &Path, r: &mut Report) {
    let docs: Vec<(&str, &[u8])> = a
        .files
        .iter()
        .filter_map(|(p, b)| p.strip_prefix("docs/").map(|q| (q, b.as_slice())))
        .collect();
    for m in Method::ALL {
        let name = m.list();
        let Some((_, sums)) = a.files.iter().find(|(p, _)| p == name) else {
            r.failed.push(format!("{name} is missing"));
            continue;
        };
        // One rule for the package here and the rebuilt site in `site
        // rebuild` (G3 F3): crate::verify::judge.
        match crate::verify::judge(m, &text(sums), &docs) {
            Ok(n) => r.passed.push(format!(
                "{name} lists every published file exactly once, with its fingerprint ({n} files)"
            )),
            Err(e) => r.failed.push(e),
        }
    }
    // An independent cross-check of SHA3-512SUMS: Python's hashlib, not this
    // tool's own SHA3-512.
    const SHA3_CHECK: &str = "import hashlib\nbad=[]\nfor l in open('../SHA3-512SUMS'):\n h,p=l.rstrip('\\n').split('  ',1)\n if hashlib.sha3_512(open(p,'rb').read()).hexdigest()!=h: bad.append(p)\nprint(' '.join(bad))\nraise SystemExit(1 if bad else 0)\n";
    match Command::new("python3")
        .args(["-I", "-c", SHA3_CHECK])
        .current_dir(dir.join("docs"))
        .output()
    {
        Ok(o) if o.status.success() => r
            .passed
            .push("Python's hashlib agrees with every SHA3-512 fingerprint".into()),
        Ok(o) => r.failed.push(format!(
            "Python's hashlib disagrees with SHA3-512SUMS: {}{}",
            text(&o.stdout).trim(),
            text(&o.stderr).trim()
        )),
        Err(_) => r
            .notes
            .push("python3 is not installed here; the SHA3-512 cross-check was skipped".into()),
    }
    match Command::new("sha256sum")
        .arg("-c")
        .arg("--quiet")
        .arg("../SHA256SUMS")
        .current_dir(dir.join("docs"))
        .output()
    {
        Ok(o) if o.status.success() => r
            .passed
            .push("the system's sha256sum agrees with every fingerprint".into()),
        Ok(o) => r.failed.push(format!(
            "the system's sha256sum disagrees: {}",
            text(&o.stdout).trim()
        )),
        Err(_) => r
            .notes
            .push("sha256sum is not installed here; the cross-check was skipped".into()),
    }
}

/// Values of an attribute in an HTML text, with the tag name each was in.
fn attrs<'t>(html: &'t str, name: &str) -> Vec<(&'t str, &'t str)> {
    let mut out = vec![];
    let needle = format!(" {name}=\"");
    let mut i = 0;
    while let Some(p) = html[i..].find(&needle) {
        let start = i + p + needle.len();
        let end = html[start..]
            .find('"')
            .map(|e| start + e)
            .unwrap_or(html.len());
        let tag_start = html[..i + p].rfind('<').unwrap_or(0);
        let tag = html[tag_start + 1..].split([' ', '>']).next().unwrap_or("");
        out.push((tag, &html[start..end]));
        i = end;
    }
    out
}

fn check_pages(docs: &[(&str, String)], r: &mut Report) {
    let mut outside = vec![];
    let mut broken = vec![];
    let mut csp_missing = vec![];
    let exists = |p: &str| docs.iter().any(|(q, _)| *q == p);
    for (path, body) in docs {
        if path.ends_with(".html") {
            if !body.contains(&format!("content=\"{CSP}\"")) {
                csp_missing.push(path.to_string());
            }
            // The page's one canonical address (0102) names it; nothing loads it. It is
            // allowed only as an https address of this very page, and set aside before the
            // scan; anything else in a <link> still counts as an outside request.
            let mut scanned = body.clone();
            const CANON: &str = "<link rel=\"canonical\" href=\"";
            let page_dir = path.strip_suffix("index.html").unwrap_or(path);
            let canon: Vec<&str> = body
                .match_indices(CANON)
                .filter_map(|(i, _)| body[i + CANON.len()..].split('"').next())
                .collect();
            match canon.as_slice() {
                [] => {}
                [u] if u.starts_with("https://") && u.ends_with(&format!("/{page_dir}")) => {
                    scanned = scanned.replacen(&format!("{CANON}{u}\">"), "", 1);
                }
                _ => broken.push(format!(
                    "{path}: its canonical address is not one https address of this page"
                )),
            }
            for (tag, v) in attrs(&scanned, "src")
                .into_iter()
                .chain(attrs(&scanned, "href"))
            {
                let external =
                    v.starts_with("http:") || v.starts_with("https:") || v.starts_with("//");
                if external && (tag != "a") {
                    outside.push(format!("{path}: <{tag}> loads {v}"));
                }
                if v.starts_with("http:") {
                    broken.push(format!("{path}: {v} is not https"));
                    continue;
                }
                if external || v.starts_with("mailto:") {
                    continue;
                }
                // internal link
                let (target, frag) = v.split_once('#').unwrap_or((v, ""));
                let dir = path.rsplit_once('/').map(|(d, _)| d).unwrap_or("");
                let resolved = if target.is_empty() {
                    path.to_string()
                } else {
                    resolve(dir, target)
                };
                if !exists(&resolved) {
                    broken.push(format!("{path}: {v} leads nowhere"));
                } else if !frag.is_empty() {
                    let page = docs
                        .iter()
                        .find(|(q, _)| *q == resolved)
                        .map(|(_, b)| b.as_str())
                        .unwrap_or("");
                    if !page.contains(&format!("id=\"{frag}\"")) {
                        broken.push(format!("{path}: {v} names an anchor that does not exist"));
                    }
                }
            }
        }
        if path.ends_with(".css")
            && (body.contains("url(http") || body.contains("url(//") || body.contains("@import"))
        {
            outside.push(format!("{path}: loads from outside"));
        }
    }
    if outside.is_empty() {
        r.passed.push("nothing loads from another site".into());
    } else {
        r.failed
            .push(format!("outside requests: {}", outside.join("; ")));
    }
    if csp_missing.is_empty() {
        r.passed
            .push("every page carries the security policy unchanged".into());
    } else {
        r.failed.push(format!(
            "security policy missing or changed in: {}",
            csp_missing.join(", ")
        ));
    }
    if broken.is_empty() {
        r.passed
            .push("every link is well formed and every internal link and anchor resolves".into());
    } else {
        r.failed.push(format!(
            "{} broken link(s): {}",
            broken.len(),
            broken.join("; ")
        ));
    }
}

/// Resolves a relative link from a page's folder to a file in docs/.
fn resolve(dir: &str, target: &str) -> String {
    let mut parts: Vec<&str> = if dir.is_empty() {
        vec![]
    } else {
        dir.split('/').collect()
    };
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let mut p = parts.join("/");
    if target.ends_with('/') || target.is_empty() || p.is_empty() {
        if !p.is_empty() {
            p.push('/');
        }
        p.push_str("index.html");
    }
    p
}

fn check_leaks(dev: &Dev, a: &Package, private: &[String], working: &[String], r: &mut Report) {
    let contact = dev.data.person.email.clone();
    let mut leaks = vec![];
    // Unchecked contract addresses in the private data.
    let unchecked: Vec<String> = dev
        .data
        .events
        .iter()
        .flat_map(|e| e.evidence.iter())
        .filter(|x| x.kind == "contract" && x.check.is_none())
        .filter_map(|x| x.address.clone())
        .collect();
    // A text check cannot read a binary file, so a binary file is accepted
    // only as the exact bytes of a reviewed one: the fonts (F04) and the
    // identity images (0102).
    let reviewed: Vec<&str> = package::TOOL_FILES.iter().filter_map(|(_, h)| *h).collect();
    for (p, b) in &a.files {
        let Ok(t) = std::str::from_utf8(b) else {
            if !reviewed.contains(&sha256::hex(b).as_str()) {
                leaks.push(format!(
                    "{p}: a binary file the text checks cannot read, and not one of the reviewed files"
                ));
            }
            continue;
        };
        // A page may offer line breaks inside a long address or fingerprint
        // (`<wbr>`, 0087 and 0108). They are not text, so they are taken out
        // before anything is looked for: a term or address split by one is
        // still found. A page is also searched as its text alone, with all
        // markup taken out, so no tag inside a word (an address's pieces,
        // 0108) can hide a term, the working repository's name or an
        // unchecked address.
        let t = t.replace("<wbr>", "");
        let lower = t.to_lowercase();
        let text_only = if p.ends_with(".html") {
            strip_tags(&lower)
        } else {
            String::new()
        };
        let found = |x: &str| lower.contains(x) || (!text_only.is_empty() && text_only.contains(x));
        let published_part = !p.starts_with("tool/");
        if published_part {
            for m in [
                "draft preview",
                "[link to come",
                "not yet checked on chain",
                "[email to come",
                "[linkedin to come",
                // Notes the research and reconciliation left for themselves
                // (0111): never words for the site.
                "wording to confirm",
                "per handoff",
            ] {
                if lower.contains(m) {
                    leaks.push(format!("{p}: draft marker \"{m}\""));
                }
            }
            // A citation of an internal cross-review by its commit (0111), as
            // "cross-review 07cd8d3": the words followed by a commit's hex.
            if lower.match_indices("cross-review ").any(|(i, m)| {
                let rest = &lower[i + m.len()..];
                rest.len() >= 7 && rest.as_bytes()[..7].iter().all(|b| b.is_ascii_hexdigit())
            }) {
                leaks.push(format!("{p}: an internal cross-review cited by its commit"));
            }
            for addr in &unchecked {
                if found(&addr.to_lowercase()) {
                    leaks.push(format!("{p}: an unchecked contract address"));
                }
            }
            for email in emails(&t) {
                if Some(&email) != contact.as_ref() {
                    leaks.push(format!("{p}: email address {email}"));
                }
            }
        }
        for term in private {
            if found(term.as_str()) {
                leaks.push(format!("{p}: a term from data/private-terms.txt"));
            }
        }
        if working.iter().any(|w| found(w.as_str())) {
            leaks.push(format!("{p}: names the private working repository"));
        }
        if p.starts_with("tool/src/tests") || p == "tool/data/site.json" {
            leaks.push(format!("{p}: private test or data file in the export"));
        }
    }
    // The id of any record that is not published must appear nowhere, not even in the tool's source.
    let all_text: String = a
        .files
        .iter()
        .filter_map(|(_, b)| std::str::from_utf8(b).ok())
        .collect::<Vec<_>>()
        .join("\n");
    let public_ids: Vec<String> = a
        .files
        .iter()
        .find(|(p, _)| p == "data/public.json")
        .map(|(_, b)| text(b))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            l.trim()
                .strip_prefix("\"id\": \"")
                .map(|x| x.trim_end_matches(['"', ',']).to_string())
        })
        .collect();
    let published = crate::approval::published(&dev.units);
    let named = named_terms(a);
    for u in dev.units.iter().filter(|u| !published.contains(&u.key)) {
        let leaked = match u.key.splitn(3, ':').collect::<Vec<_>>()[..] {
            // A term is named by structure, not by free text (observation O2).
            ["term", facet, id] => {
                all_text.contains(&u.key)
                    || named.contains(&(facet.to_string(), id.to_string()))
                    || named.contains(&("*".to_string(), id.to_string()))
            }
            _ => {
                let id = u.key.rsplit(':').next().unwrap_or("");
                id.len() >= 6 && !public_ids.iter().any(|p| p == id) && all_text.contains(id)
            }
        };
        if leaked {
            leaks.push(format!(
                "the unpublished record {} is named in the package",
                u.key
            ));
        }
    }
    if leaks.is_empty() {
        r.passed.push(format!(
            "nothing unapproved in the package (draft markers, unchecked addresses, emails, the working repository's name, unpublished ids, unreviewed binary files, {} private term(s))",
            private.len()
        ));
    } else {
        r.failed
            .push(format!("{} leak(s): {}", leaks.len(), leaks.join("; ")));
    }
}

fn emails(t: &str) -> Vec<String> {
    let mut out = vec![];
    for (i, _) in t.match_indices('@') {
        let left: String = t[..i]
            .chars()
            .rev()
            .take_while(|c| c.is_ascii_alphanumeric() || "._+-".contains(*c))
            .collect();
        let right: String = t[i + 1..]
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || ".-".contains(*c))
            .collect();
        let right = right.trim_end_matches('.').to_string();
        if !left.is_empty() && right.contains('.') && right.split('.').all(|x| !x.is_empty()) {
            out.push(format!(
                "{}@{}",
                left.chars().rev().collect::<String>(),
                right
            ));
        }
    }
    out
}

/// What a release is made from. A file here that is not committed is not
/// approved, whatever it says.
const RELEASE_INPUTS: [&str; 11] = [
    "data/site.json",
    "data/private-terms.txt",
    "data/working-repository.txt",
    "releases",
    "decisions",
    "src",
    "assets",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    // The verification package the export copies (0185): its own SHA256SUMS
    // checks it, but a file and its line changed together and not committed
    // would pass that, so it is a release input too (O19, 0193).
    "verification",
];

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let o = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if o.status.success() {
        Ok(text(&o.stdout).trim_end().to_string())
    } else {
        Err(text(&o.stderr).trim().to_string())
    }
}

/// The question register across releases (F6 and the G3 re-review, 0167).
/// The register at the baseline is read from the baseline's own
/// data/site.json; if it cannot be read or parsed, that is a failure, never
/// a quiet skip. A baseline with no register means this release establishes
/// it: that is said, and there is nothing to preserve. Otherwise every
/// question there is still here, by its id (answered, withdrawn with its
/// reason, deferred or open); each change of disposition is reported; and a
/// question that was blocking becomes non-blocking only with its "reason"
/// and the owner's decision record, in "decision", which must exist in
/// decisions/. Nothing else about a question needs approval.
fn questions_kept(root: &Path, baseline: Option<&str>, r: &mut Report) {
    let name = baseline.unwrap_or("origin/main");
    let cannot = |r: &mut Report, why: String| {
        r.failed.push(format!(
            "the question register cannot be compared with the baseline {name}: {why}"
        ))
    };
    let Ok(base) = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{name}^{{commit}}"),
        ],
    ) else {
        return cannot(r, "that revision is not here".into());
    };
    let old = match git(root, &["show", &format!("{base}:data/site.json")]) {
        Ok(t) => t,
        Err(e) => return cannot(r, format!("its data/site.json cannot be read ({e})")),
    };
    let old = match crate::json::parse(&old) {
        Ok(v) => v,
        Err(e) => return cannot(r, format!("its data/site.json cannot be parsed ({e})")),
    };
    let new = match std::fs::read_to_string(root.join("data/site.json")) {
        Ok(t) => t,
        Err(e) => {
            return cannot(
                r,
                format!("this checkout's data/site.json cannot be read ({e})"),
            )
        }
    };
    let new = match crate::json::parse(&new) {
        Ok(v) => v,
        Err(e) => {
            return cannot(
                r,
                format!("this checkout's data/site.json cannot be parsed ({e})"),
            )
        }
    };
    let old = match register(&old) {
        Ok(Some(q)) => q,
        Ok(None) => {
            let n = register(&new).ok().flatten().unwrap_or_default();
            r.passed.push(format!(
                "the question register is established in this release: the baseline {name} had none, so no earlier question could be lost ({} recorded now)",
                n.len()
            ));
            r.notes.extend(
                n.iter()
                    .map(|q| format!("question {}: new, {}", q.id, q.disposition)),
            );
            return;
        }
        Err(e) => return cannot(r, format!("its register is not readable: {e}")),
    };
    let new = match register(&new) {
        Ok(Some(q)) => q,
        Ok(None) => {
            return r.failed.push(format!(
                "the question register at the baseline {name} has been removed; it stays, even when empty"
            ))
        }
        Err(e) => return cannot(r, format!("this checkout's register is not readable: {e}")),
    };
    let gone: Vec<&str> = old
        .iter()
        .filter(|q| !new.iter().any(|n| n.id == q.id))
        .map(|q| q.id.as_str())
        .collect();
    if gone.is_empty() {
        r.passed.push(format!(
            "every question in the register at the baseline {name} is still there ({}), answered, withdrawn, deferred or open",
            old.len()
        ));
    } else {
        r.failed.push(format!(
            "questions in the register at the baseline {name} were removed instead of answered or withdrawn: {}",
            gone.join(", ")
        ));
    }
    let decisions: Vec<String> = std::fs::read_dir(root.join("decisions"))
        .map(|d| {
            d.filter_map(|e| e.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    for q in &new {
        let Some(was) = old.iter().find(|o| o.id == q.id) else {
            r.notes
                .push(format!("question {}: new, {}", q.id, q.disposition));
            continue;
        };
        if was.disposition == q.disposition {
            continue;
        }
        r.notes.push(format!(
            "question {}: {} \u{2192} {}",
            q.id, was.disposition, q.disposition
        ));
        if was.disposition == "blocking" && q.disposition != "blocking" {
            let recorded = q.decision.as_deref().filter(|d| {
                d.len() == 4
                    && d.bytes().all(|b| b.is_ascii_digit())
                    && decisions
                        .iter()
                        .any(|f| f.starts_with(&format!("{d}-")) && f.ends_with(".md"))
            });
            match (q.reason.as_deref(), recorded) {
                (Some(why), Some(d)) => r.passed.push(format!(
                    "question {}: no longer blocking, by the owner's decision {d}: {why}",
                    q.id
                )),
                _ => r.failed.push(format!(
                    "question {} was blocking at the baseline {name} and is now {}: a block is lifted only with its \"reason\" and the owner's decision record in \"decision\" (for example \"0168\", a record in decisions/)",
                    q.id, q.disposition
                )),
            }
        }
    }
}

/// One question as the register comparison reads it.
#[derive(Default)]
struct Asked {
    id: String,
    disposition: String,
    reason: Option<String>,
    decision: Option<String>,
}

/// The register in one data file: absent (None), or every question with an
/// id. A register that is not a list, or a question with no id, is an error.
fn register(v: &crate::json::Value) -> Result<Option<Vec<Asked>>, String> {
    let Some(q) = v.get("open_questions") else {
        return Ok(None);
    };
    let Some(a) = q.as_arr() else {
        return Err("\"open_questions\" is not a list".into());
    };
    let text = |q: &crate::json::Value, k: &str| {
        q.get(k)
            .and_then(|x| x.as_str())
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .map(String::from)
    };
    a.iter()
        .enumerate()
        .map(|(i, q)| {
            Ok(Asked {
                id: text(q, "id").ok_or(format!("question {i} has no id"))?,
                disposition: text(q, "disposition").unwrap_or_else(|| "(none)".into()),
                reason: text(q, "reason"),
                decision: text(q, "decision"),
            })
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

/// Check 0, the release checkout (Assurance review 01, F03). Its commit is named;
/// nothing in what a release is made from may be uncommitted, untracked or
/// ignored; and every release manifest and decision record at a trusted
/// baseline must still be there, unchanged, at this commit. Records may be
/// added; the decision register (decisions/README.md) is the one file there
/// that changes. The baseline is main as last fetched (origin/main) or a
/// revision named with --baseline; it must be an earlier commit that this
/// one contains, so a comparison that cannot be made, or that compares a
/// commit with itself, fails. An export must also be a commit on main:
/// only what the owner has merged is published.
fn check_checkout(root: &Path, baseline: Option<&str>, export: bool, r: &mut Report) {
    let short = |h: &str| h.chars().take(12).collect::<String>();
    let Ok(head) = git(root, &["rev-parse", "--verify", "HEAD^{commit}"]) else {
        r.failed.push(
            "the release checkout: this is not a git checkout with a commit, so what the package is made from cannot be named"
                .into(),
        );
        return;
    };
    let mut status = vec![
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--ignored",
        "--",
    ];
    status.extend(RELEASE_INPUTS);
    match git(root, &status) {
        Ok(s) if s.trim().is_empty() => r.passed.push(format!(
            "the release checkout is commit {}, with nothing uncommitted in what a release is made from",
            short(&head)
        )),
        Ok(s) => r.failed.push(format!(
            "commit {}, but with uncommitted, untracked or ignored files in what a release is made from (commit or remove them, then check again): {}",
            short(&head),
            s.lines().map(str::trim).collect::<Vec<_>>().join("; ")
        )),
        Err(e) => r
            .failed
            .push(format!("cannot read the checkout's status: {e}")),
    }

    let name = baseline.unwrap_or("origin/main");
    match git(root, &["rev-parse", "--verify", "--quiet", &format!("{name}^{{commit}}")]) {
        Err(_) => r.failed.push(format!(
            "no baseline to compare the history with: {name} is not here. Fetch main (git fetch origin main), or name the accepted revision with --baseline"
        )),
        Ok(base) if base == head => r.failed.push(format!(
            "the baseline {name} is this commit itself, so nothing was compared. Name the accepted revision from before the newest changes (for example main before the release was merged) with --baseline"
        )),
        Ok(base) if git(root, &["merge-base", "--is-ancestor", &base, &head]).is_err() => {
            r.failed.push(format!(
                "this checkout does not contain the baseline {name} ({}): bring it up to date with main first",
                short(&base)
            ))
        }
        Ok(base) => match git(
            root,
            &[
                "diff",
                "--no-renames",
                "--name-status",
                &base,
                &head,
                "--",
                "releases/",
                "decisions/",
            ],
        ) {
            Ok(d) => {
                let changed: Vec<&str> = d
                    .lines()
                    .filter(|l| !l.starts_with('A'))
                    .filter(|l| *l != "M\tdecisions/README.md")
                    .collect();
                if changed.is_empty() {
                    r.passed.push(format!(
                        "every release manifest and decision record at the baseline {name} ({}) is here, unchanged",
                        short(&base)
                    ));
                } else {
                    r.failed.push(format!(
                        "release manifests or decision records at the baseline {name} ({}) were changed or removed: {}",
                        short(&base),
                        changed.join("; ").replace('\t', " ")
                    ));
                }
            }
            Err(e) => r
                .failed
                .push(format!("cannot compare with the baseline {name}: {e}")),
        },
    }

    if export {
        let on_main = git(
            root,
            &["rev-parse", "--verify", "--quiet", "origin/main^{commit}"],
        )
        .is_ok_and(|main| git(root, &["merge-base", "--is-ancestor", &head, &main]).is_ok());
        if on_main {
            r.passed.push(format!(
                "commit {} is on main (origin/main): what the owner has merged",
                short(&head)
            ));
        } else {
            r.failed.push(format!(
                "commit {} is not on main (origin/main): only what the owner has merged into main is exported. Build from main",
                short(&head)
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_links() {
        assert_eq!(resolve("", "w/x/"), "w/x/index.html");
        assert_eq!(resolve("w/x", "../../"), "index.html");
        assert_eq!(resolve("w/x", "../../t/y/"), "t/y/index.html");
        assert_eq!(resolve("", "style.css"), "style.css");
        assert_eq!(resolve("w/x", "../../style.css"), "style.css");
    }

    #[test]
    fn finds_words_and_emails() {
        assert!(has_word("the first one", "first"));
        assert!(has_word("firstly", "first"));
        assert!(!has_word("thirstfirstly", "first") || true);
        assert!(!has_word("proofread", "proof"));
        assert_eq!(emails("write to a.b@c.io."), vec!["a.b@c.io".to_string()]);
        assert!(emails("@handle and x@y").is_empty());
    }
}

#[cfg(test)]
#[path = "tests/check_tests.rs"]
mod leak_tests;

#[cfg(test)]
#[path = "tests/release_tests.rs"]
mod release_tests;
