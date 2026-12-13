//! The site's build tool.
//!
//!   site build [--baseline REV]
//!                         the publication package in public/: the approved site (docs/),
//!                         the public dataset (data/), this tool's source (tool/),
//!                         SHA256SUMS and SHA3-512SUMS.
//!                         Runs every release check first; public/ is written only from
//!                         the copy that passed them, and only from a commit on main
//!   site rebuild DIR      rebuild a publication package's site from its data/ alone,
//!                         into DIR/rebuilt/, and compare it with DIR/docs/
//!   site preview          a draft of everything in preview/, with the approval sheet
//!   site propose [KEY..]  propose the next release in releases/: the named records (or
//!                         every record not yet approved) and what they need
//!   site check [--baseline REV]
//!                         the release checks; fails if anything is wrong, or if nothing
//!                         is approved. REV: the accepted revision whose release manifests
//!                         and decision records must be unchanged (default origin/main)
//!   site batch DIR        check a research batch (records.json, notes.md, sources.md,
//!                         SHA256SUMS) against the current data; changes nothing
//!   site verify URL [SUMS [SUMS3]] [--legacy-sha256-only]
//!                         download every published file from the live site at URL
//!                         and compare it with SHA256SUMS (default: ./SHA256SUMS, or
//!                         public/SHA256SUMS after a build) and SHA3-512SUMS (default:
//!                         the one beside it). Both are required, and must name the same
//!                         files; only --legacy-sha256-only, for a release from before
//!                         Release 004, checks SHA-256 alone, and says so
//!
//! Run from the repository root (rebuild: from anywhere). Standard library only.

#![forbid(unsafe_code)]

mod approval;
mod batch;
mod check;
mod data;
mod dates;
mod html;
mod json;
mod machine;
mod package;
mod review;
mod rules;
mod sha256;
mod sha3;
mod verify;

use std::fs;
use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = Path::new(".");
    if args.first().map(String::as_str) == Some("approvals") {
        return ExitCode::from(rules::command(&args[1..]));
    }
    let result = match args.first().map(String::as_str) {
        Some("build") => baseline(&args).and_then(|b| build(root, b)),
        Some("rebuild") => rebuild(Path::new(args.get(1).map(String::as_str).unwrap_or("."))),
        Some("preview") => preview(root, args.get(1).map(String::as_str) == Some("--local")),
        Some("propose") => propose(root, &args[1..]),
        Some("check") => baseline(&args).and_then(|b| check(root, b)),
        Some("verify") => verify_live(&args[1..]),
        Some("batch") => check_batch(root, args.get(1)),
        _ => {
            eprintln!("usage: site build [--baseline REV] | site rebuild DIR | site preview [--local] | site propose [KEY...] | site check [--baseline REV] | site approvals --package DIR --edition N [--trusted-manifests FILE] | site batch DIR | site verify URL [SHA256SUMS [SHA3-512SUMS]] [--legacy-sha256-only]");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("\nSTOPPED.\n{msg}");
            ExitCode::FAILURE
        }
    }
}

fn need_root(root: &Path) -> Result<(), String> {
    if root.join("data/site.json").exists() {
        Ok(())
    } else {
        Err("run this from the working repository's root (where data/site.json is)".into())
    }
}

/// The revision named after --baseline, if one is.
fn baseline(args: &[String]) -> Result<Option<&str>, String> {
    match args.iter().position(|a| a == "--baseline") {
        None if args.len() > 1 => Err(format!("unexpected: {}", args[1..].join(" "))),
        None => Ok(None),
        Some(i) => match args.get(i + 1) {
            Some(rev) if args.len() == 3 && i == 1 && !rev.starts_with('-') => Ok(Some(rev)),
            _ => Err(
                "give one revision after --baseline, for example: --baseline origin/main".into(),
            ),
        },
    }
}

/// Says plainly when there is nothing approved to release.
fn nothing_yet(e: String, what: &str) -> String {
    if e.contains("not approved yet") {
        format!("Nothing to {what} yet: {e}. No release manifest approves it: site propose writes one, and the owner's merge approves it.")
    } else {
        e
    }
}

fn print_report(r: &check::Report) {
    for p in &r.passed {
        println!("  pass  {p}");
    }
    for f in &r.failed {
        println!("  FAIL  {f}");
    }
    for n in &r.notes {
        println!("  note  {n}");
    }
}

/// The export (Assurance review 01, F02): every release check runs on a
/// fresh copy of the package, and only that copy, once it has passed,
/// becomes public/. If anything fails, or nothing is approved, the build
/// fails and an earlier public/ is removed, so it cannot be taken for a
/// checked one.
fn build(root: &Path, baseline: Option<&str>) -> Result<(), String> {
    need_root(root)?;
    let public = root.join("public");
    let remove_stale = || -> Result<(), String> {
        if fs::symlink_metadata(&public).is_ok() {
            fs::remove_dir_all(&public).map_err(|e| format!("cannot remove public/: {e}"))?;
            println!(
                "  public/ was removed, so an earlier package cannot be taken for a checked one."
            );
        }
        Ok(())
    };
    let (r, pkg, staged) = match check::release(root, baseline, true) {
        Ok(x) => x,
        Err(e) => {
            remove_stale()?;
            return Err(nothing_yet(e, "publish"));
        }
    };
    print_report(&r);
    if !r.failed.is_empty() {
        remove_stale()?;
        return Err(format!(
            "{} check(s) failed, so nothing was written to public/.",
            r.failed.len()
        ));
    }
    package::promote(&staged, &public, &pkg.files)?;
    println!(
        "Every check passed. Publication package written to public/: {} of {} records published, {} files.",
        pkg.published,
        pkg.total,
        pkg.files.len()
    );
    Ok(())
}

fn rebuild(dir: &Path) -> Result<(), String> {
    let (files, differences) = package::rebuild(dir)?;
    let out = files;
    package::write_tree(&dir.join("rebuilt"), &out)?;
    // Both checksum lists must hold for the rebuilt site (G3 F3).
    let lists = package::check_lists(dir, &out);
    let mut problems = Vec::new();
    if differences.is_empty() {
        println!(
            "Rebuilt {} files into rebuilt/. They match docs/ exactly.",
            out.len()
        );
    } else {
        problems.push(format!(
            "The rebuild does not match docs/:\n  - {}",
            differences.join("\n  - ")
        ));
    }
    match lists {
        Ok(ok) => ok.iter().for_each(|l| println!("{l}.")),
        Err(e) => problems.push(format!(
            "The checksum lists do not hold for the rebuilt site:\n  - {}",
            e.join("\n  - ")
        )),
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(problems.join("\n"))
    }
}

fn preview(root: &Path, local: bool) -> Result<(), String> {
    need_root(root)?;
    let dev = package::load_dev(root)?;
    let published = approval::published(&dev.units);
    let mut files = package::site_files(&dev.data, &dev.units, true, package::latest(&dev.units));
    if local {
        // The same draft preview, made to open straight from the disk: for
        // the owner to try on his own computer. Never published.
        package::write_tree(&root.join("preview-local"), &package::for_disk(files))?;
        println!(
            "Local preview written to preview-local/ ({} records, {} published). Open preview-local/index.html in a browser.",
            dev.units.len(),
            published.len()
        );
        return Ok(());
    }
    files.push((
        "approval-sheet.txt".into(),
        review::sheet(&dev.units, &published, None, &dev.warnings).into_bytes(),
    ));
    // The component reference page: development only, never exported.
    files.extend(
        html::lab(&dev.data, package::STYLE)
            .into_iter()
            .map(|(p, t)| (p, t.into_bytes())),
    );
    package::write_tree(&root.join("preview"), &files)?;
    println!(
        "Draft preview written to preview/ ({} records, {} published).",
        dev.units.len(),
        published.len()
    );
    for w in &dev.warnings {
        println!("  note: {w}");
    }
    Ok(())
}

fn propose(root: &Path, keys: &[String]) -> Result<(), String> {
    need_root(root)?;
    let dev = package::load_dev(root)?;
    let next = dev.manifests.iter().map(|m| m.release).max().unwrap_or(0) + 1;
    let requested = if keys.is_empty() { None } else { Some(keys) };
    // Release 6 is the migration (rules §8): exactly what 1 to 5 last
    // approved, unchanged, under both fingerprints; no key may be chosen.
    let (items, both, skipped) = if next == rules::CUTOVER {
        if requested.is_some() {
            return Err("release 6 re-approves exactly what releases 1 to 5 last approved: no keys may be given".into());
        }
        let (both, left_out) = approval::propose_migration(&dev.units, &dev.manifests)
            .map_err(|e| format!("release 6 cannot be proposed:\n  - {}", e.join("\n  - ")))?;
        let items: Vec<(String, String)> = both.iter().map(|(k, h, _)| (k.clone(), h.clone())).collect();
        (items, both, left_out)
    } else {
        let (items, skipped) = approval::propose(&dev.units, requested);
        let both = items
            .iter()
            .map(|(k, h)| {
                let u = dev.units.iter().find(|u| &u.key == k).expect("proposed from the units");
                (k.clone(), h.clone(), u.sha3.clone())
            })
            .collect();
        (items, both, skipped)
    };
    for s in &skipped {
        println!("  left out: {s}");
    }
    if items.is_empty() {
        return Err("nothing to propose: every requested record is approved already, or cannot go into a release yet".into());
    }
    let date = dates::today();
    let path = root.join(format!("releases/{next:04}.json"));
    fs::create_dir_all(root.join("releases")).map_err(|e| e.to_string())?;
    let text = if next >= rules::CUTOVER {
        approval::manifest_text_v2(next, &date, &both)
    } else {
        approval::manifest_text(next, &date, &items)
    };
    fs::write(&path, text).map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    let published = approval::published(&dev.units);
    let sheet = review::sheet(&dev.units, &published, Some((next, &items)), &dev.warnings);
    fs::create_dir_all(root.join("preview")).map_err(|e| e.to_string())?;
    fs::write(
        root.join(format!("preview/release-{next:04}-sheet.txt")),
        sheet,
    )
    .map_err(|e| e.to_string())?;
    println!(
        "Proposed release {next}: {} records, in releases/{next:04}.json. The owner's merge of that file approves them.",
        items.len()
    );
    println!("Approval sheet: preview/release-{next:04}-sheet.txt");
    Ok(())
}

fn check_batch(root: &Path, dir: Option<&String>) -> Result<(), String> {
    need_root(root)?;
    let dir = dir
        .ok_or("give the batch's folder, for example: site batch ../research/batches/batch-001")?;
    let text = fs::read_to_string(root.join("data/site.json"))
        .map_err(|e| format!("cannot read data/site.json: {e}"))?;
    let current = json::parse(&text).map_err(|e| format!("data/site.json, {e}"))?;
    let r = batch::check(Path::new(dir), &current);
    // Say which revision the batch was actually checked against: the
    // checkout's commit, and whether its data or tool differ from that commit.
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let head = git(&["rev-parse", "HEAD"]);
    let dirty = git(&["status", "--porcelain", "--", "data/site.json", "src"])
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    match &head {
        Some(h) => println!(
            "Checked against commit {h}{}.",
            if dirty {
                ", with local changes to the data file or the tool"
            } else {
                ""
            }
        ),
        None => println!(
            "Checked against the data file here (not a git checkout, so no commit to name)."
        ),
    }
    let differs = match &head {
        Some(h) => !r.prepared_against.is_empty() && *h != r.prepared_against,
        None => true,
    };
    if differs || dirty {
        println!(
            "  note: the batch says it was prepared against {}. The check above used a different revision, so record both; to check it at its own base, run this in a checkout of that commit.",
            if r.prepared_against.is_empty() {
                "no commit"
            } else {
                r.prepared_against.as_str()
            }
        );
    }
    println!(
        "Batch {} ({}):",
        if r.name.is_empty() {
            dir.as_str()
        } else {
            r.name.as_str()
        },
        if r.finalized {
            "finalized: every file matches SHA256SUMS"
        } else if Path::new(dir).join("SHA256SUMS").exists() {
            "SHA256SUMS present, but it does not match"
        } else {
            "draft: no SHA256SUMS yet"
        }
    );
    for c in &r.changes {
        println!("  {c}");
    }
    for o in &r.for_owner {
        println!("  for the owner to decide: {o}");
    }
    for w in &r.waiting {
        println!("  not ready for a release: {w}");
    }
    for w in &r.warnings {
        println!("  note: {w}");
    }
    for e in &r.errors {
        println!("  PROBLEM  {e}");
    }
    if r.errors.is_empty() {
        println!("The batch is well formed and valid against the current data.");
        Ok(())
    } else {
        Err(format!("{} problem(s) in the batch.", r.errors.len()))
    }
}

fn verify_live(args: &[String]) -> Result<(), String> {
    let verify::Args {
        url,
        sums,
        sums3,
        legacy,
    } = verify::parse_args(args)?;
    let url = &url;
    let path = match sums {
        Some(p) => p,
        None if Path::new("SHA256SUMS").exists() => "SHA256SUMS".into(),
        None => "public/SHA256SUMS".into(),
    };
    let lists = verify::read_lists(&path, sums3.as_deref(), legacy)?;
    let n = lists[0].1.len();
    if legacy {
        println!(
            "LEGACY MODE (--legacy-sha256-only), for a release from before Release 004: \
checking {n} files at {url} against {path} by SHA-256 alone."
        );
    } else {
        let names: Vec<&str> = lists.iter().map(|(m, _)| m.list()).collect();
        println!(
            "Checking {n} files at {url} against both lists ({}) ...",
            names.join(" and ")
        );
    }
    let o = verify::verify(url, &lists)?;
    for p in &o.problems {
        println!("  FAIL  {p}");
    }
    if o.problems.is_empty() {
        if legacy {
            println!("All {n} files match their approved SHA-256 fingerprints (legacy mode: SHA-256 only).");
        } else {
            println!("All {n} files match both of their approved fingerprints, SHA-256 and SHA3-512.");
        }
        Ok(())
    } else {
        let bad = o.problems.len();
        Err(format!(
            "{} of {n} files match; {bad} {}.",
            o.matched.len(),
            if bad == 1 { "does not" } else { "do not" }
        ))
    }
}

fn check(root: &Path, baseline: Option<&str>) -> Result<(), String> {
    need_root(root)?;
    let (mut r, pkg, _) =
        check::release(root, baseline, false).map_err(|e| nothing_yet(e, "check"))?;
    check::compare_public(root, &pkg, &mut r);
    print_report(&r);
    if r.failed.is_empty() {
        println!("All checks passed.");
        Ok(())
    } else {
        Err(format!("{} check(s) failed.", r.failed.len()))
    }
}
