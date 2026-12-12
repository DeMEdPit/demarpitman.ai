//! Checks a live copy of the site against the approved fingerprints.
//!
//!   site verify https://demarpitman.ai [SHA256SUMS [SHA3-512SUMS]] [--legacy-sha256-only]
//!
//! Both lists are required (decisions 0148, 0149): SHA256SUMS, and
//! SHA3-512SUMS (named, or the one beside the first). They must name exactly
//! the same files, or nothing is fetched. Every file is downloaded once with
//! `curl`, its two fingerprints are computed here (not with curl or any
//! other tool), and it matches only if both do; each failure names the
//! fingerprint that failed. Only `--legacy-sha256-only`, for a release from
//! before Release 004, checks SHA-256 alone; it says so on every run, and is
//! never reported as dual verification. Run it in the public repository,
//! where the lists sit at the top, or in the working repository after `site
//! build` (public/).
//!
//! Only https addresses are accepted (and file:// for testing a local copy);
//! a redirect to plain http is refused.

use crate::{sha256, sha3};
use std::process::Command;

/// The site's two fingerprint methods, each with its own checksum list
/// (decision 0148): SHA-256, as from the start, and SHA3-512, from another
/// family. Each list is written the way `sha256sum` writes one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Method {
    Sha256,
    Sha3_512,
}

impl Method {
    pub const ALL: [Method; 2] = [Method::Sha256, Method::Sha3_512];

    /// The checksum list's file name.
    pub fn list(self) -> &'static str {
        match self {
            Method::Sha256 => "SHA256SUMS",
            Method::Sha3_512 => "SHA3-512SUMS",
        }
    }

    /// The method's name, as people write it.
    pub fn name(self) -> &'static str {
        match self {
            Method::Sha256 => "SHA-256",
            Method::Sha3_512 => "SHA3-512",
        }
    }

    /// The fingerprint of `data`, in lowercase hexadecimal.
    pub fn hex(self, data: &[u8]) -> String {
        match self {
            Method::Sha256 => sha256::hex(data),
            Method::Sha3_512 => sha3::hex(data),
        }
    }

    /// How many hexadecimal characters a fingerprint has.
    pub fn width(self) -> usize {
        match self {
            Method::Sha256 => 64,
            Method::Sha3_512 => 128,
        }
    }
}

/// A checksum list as read: (fingerprint, path) pairs.
pub type Sums = Vec<(String, String)>;

/// The lists checked together, each with its method.
pub type Lists = Vec<(Method, Sums)>;

#[derive(Debug)]
pub struct Outcome {
    pub matched: Vec<String>,
    pub problems: Vec<String>,
}

/// Reads SHA256SUMS: one "hash  path" per line, as `sha256sum` writes it.
/// Strict, and shared with `site check` (Assurance review 01, F05): the
/// fingerprint is 64 lowercase hexadecimal characters; the path is plain
/// (letters, digits, - _ . /), relative, with no empty, "." or ".." part;
/// and no path is listed twice.
///
/// `site verify` checks the files this list names. It cannot find other
/// files a host may also serve, so the list must be the trusted one from
/// the release, never one fetched from the site being checked.
pub fn parse_sums(text: &str) -> Result<Vec<(String, String)>, String> {
    parse_sums_as(Method::Sha256, text)
}

/// Reads either checksum list, by the same strict rules; only the width of
/// the fingerprint differs (64 characters for SHA-256, 128 for SHA3-512).
pub fn parse_sums_as(m: Method, text: &str) -> Result<Vec<(String, String)>, String> {
    let list = m.list();
    let mut out: Vec<(String, String)> = Vec::new();
    // Split on \n alone, so a line ending in \r (a Windows line end) is refused.
    for (i, line) in text.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let n = i + 1;
        let (hash, path) = line
            .split_once("  ")
            .ok_or_else(|| format!("{list} line {n} is not \"fingerprint  path\""))?;
        if hash.len() != m.width()
            || !hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(format!(
                "{list} line {n}: not a {} fingerprint in lowercase hexadecimal",
                m.name()
            ));
        }
        if path
            .split('/')
            .any(|s| s.is_empty() || s == ".." || s == ".")
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
        {
            return Err(format!("{list} line {n}: unexpected path {path:?}"));
        }
        if out.iter().any(|(_, p)| p == path) {
            return Err(format!("{list} line {n}: {path} is listed more than once"));
        }
        out.push((hash.to_string(), path.to_string()));
    }
    if out.is_empty() {
        return Err(format!("{list} lists no files"));
    }
    Ok(out)
}

fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let out = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--max-time",
            "30",
            "--proto",
            "=https,file",
            "--proto-redir",
            "=https",
            "--",
            url,
        ])
        .output()
        .map_err(|e| format!("cannot run curl ({e}); install curl and try again"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Judges one checksum list against a set of files: it must be well formed
/// (the strict reader above), and name every file exactly once, with that
/// file's fingerprint, and nothing else. Returns how many files it names,
/// or every problem found. Shared by `site check` (the package) and `site
/// rebuild` (the rebuilt site), so both apply one rule (0148, G3 F3).
pub fn judge(m: Method, text: &str, files: &[(&str, &[u8])]) -> Result<usize, String> {
    let list = parse_sums_as(m, text)?;
    let mut problems = Vec::new();
    for (h, p) in &list {
        match files.iter().find(|(q, _)| q == p) {
            Some((_, b)) if m.hex(b) == *h => {}
            Some(_) => problems.push(format!("{p}: the fingerprint does not match")),
            None => problems.push(format!("{p}: listed, but not a published file")),
        }
    }
    for (q, _) in files {
        if !list.iter().any(|(_, p)| p == q) {
            problems.push(format!("{q}: published, but not listed"));
        }
    }
    if problems.is_empty() {
        Ok(list.len())
    } else {
        Err(format!("{}: {}", m.list(), problems.join("; ")))
    }
}

/// The command's arguments, read strictly (0150): the address, then at most
/// the SHA-256 list and the SHA3-512 list, and the one option
/// `--legacy-sha256-only` anywhere. Anything more, or any other option, is
/// refused rather than ignored.
#[derive(Debug, PartialEq)]
pub struct Args {
    pub url: String,
    pub sums: Option<String>,
    pub sums3: Option<String>,
    pub legacy: bool,
}

pub fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut legacy = false;
    let mut rest: Vec<&String> = Vec::new();
    for a in args {
        if a == "--legacy-sha256-only" {
            legacy = true;
        } else if a.starts_with("--") {
            return Err(format!("unknown option {a}"));
        } else {
            rest.push(a);
        }
    }
    if rest.len() > 3 {
        return Err(format!(
            "too many arguments: give the address, then at most SHA256SUMS and SHA3-512SUMS (unexpected: {})",
            rest[3..].iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ")
        ));
    }
    let url = rest
        .first()
        .ok_or("give the live site's address, for example: site verify https://demarpitman.ai")?
        .to_string();
    Ok(Args {
        url,
        sums: rest.get(1).map(|s| s.to_string()),
        sums3: rest.get(2).map(|s| s.to_string()),
        legacy,
    })
}

/// Reads the lists `site verify` checks against (G3 F2). By default both
/// are required: the SHA-256 list, and the SHA3-512 list (named, or the one
/// beside the first). A missing SHA3-512 list is an error, never a quiet
/// fall-back. Only with `legacy` (`--legacy-sha256-only`), for a release
/// from before Release 004, is the SHA-256 list checked alone; it is then
/// given no SHA3-512 list.
pub fn read_lists(
    path: &str,
    path3: Option<&str>,
    legacy: bool,
) -> Result<Lists, String> {
    let read = |p: &str| std::fs::read_to_string(p).map_err(|e| format!("cannot read {p}: {e}"));
    let first = (Method::Sha256, parse_sums(&read(path)?)?);
    if legacy {
        if path3.is_some() {
            return Err("--legacy-sha256-only checks SHA256SUMS alone: give no SHA3-512 list".into());
        }
        return Ok(vec![first]);
    }
    let beside = std::path::Path::new(path).with_file_name(Method::Sha3_512.list());
    let p3 = match path3 {
        Some(p) => p.to_string(),
        None if beside.exists() => beside.to_string_lossy().into_owned(),
        None => {
            return Err(format!(
                "{} not found beside {path}: from Release 004 on, every file is checked against both lists. \
For a release from before Release 004, which has only SHA256SUMS, add --legacy-sha256-only",
                Method::Sha3_512.list()
            ))
        }
    };
    let second = (Method::Sha3_512, parse_sums_as(Method::Sha3_512, &read(&p3)?)?);
    Ok(vec![first, second])
}

/// The lists given together must name exactly the same files (G3 F1): a
/// path in one and not the other stops the check before anything is
/// fetched, so no file is ever judged by one fingerprint when two were
/// given.
pub fn same_files(lists: &[(Method, Sums)]) -> Result<(), String> {
    let Some((m0, first)) = lists.first() else {
        return Err("no checksum list given".into());
    };
    let mut problems = Vec::new();
    for (m, list) in &lists[1..] {
        for (_, p) in first {
            if !list.iter().any(|(_, q)| q == p) {
                problems.push(format!("{} names {p}, {} does not", m0.list(), m.list()));
            }
        }
        for (_, q) in list {
            if !first.iter().any(|(_, p)| p == q) {
                problems.push(format!("{} names {q}, {} does not", m.list(), m0.list()));
            }
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "the checksum lists do not name the same files ({} difference{}): {}",
            problems.len(),
            if problems.len() == 1 { "" } else { "s" },
            problems.join("; ")
        ))
    }
}

/// Fetches every file the lists name under `base`, once each, and compares
/// it with every list. The lists must name the same files (`same_files`),
/// so every file is judged by every fingerprint given; a file matches only
/// if all of them do.
pub fn verify(base: &str, lists: &[(Method, Sums)]) -> Result<Outcome, String> {
    if !(base.starts_with("https://") || base.starts_with("file://")) {
        return Err(format!(
            "{base:?}: give the site's https:// address (or file:// for a local copy)"
        ));
    }
    same_files(lists)?;
    let base = base.trim_end_matches('/');
    let mut o = Outcome {
        matched: vec![],
        problems: vec![],
    };
    for (_, path) in &lists[0].1 {
        let body = match fetch(&format!("{base}/{path}")) {
            Ok(b) => b,
            Err(e) => {
                o.problems
                    .push(format!("{path}: could not be fetched ({e})"));
                continue;
            }
        };
        // Every list names this path (same_files), so each fingerprint is
        // checked; a missing entry would count as a difference, never a pass.
        let differ: Vec<&str> = lists
            .iter()
            .filter(|(m, list)| match list.iter().find(|(_, p)| p == path) {
                Some((h, _)) => m.hex(&body) != *h,
                None => true,
            })
            .map(|(m, _)| m.name())
            .collect();
        if differ.is_empty() {
            o.matched.push(path.clone());
        } else {
            o.problems.push(format!(
                "{path}: differs from the approved file ({})",
                differ.join(" and ")
            ));
        }
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_well_formed_lists() {
        let h = "a".repeat(64);
        assert_eq!(
            parse_sums(&format!("{h}  index.html\n{h}  w/x/index.html\n")).unwrap(),
            vec![
                (h.clone(), "index.html".into()),
                (h.clone(), "w/x/index.html".into())
            ]
        );
        assert!(parse_sums("").is_err());
        assert!(parse_sums(&format!("{h} index.html")).is_err());
        assert!(parse_sums("abc  index.html").is_err());
        assert!(parse_sums(&format!("{h}  ../secret")).is_err());
        assert!(parse_sums(&format!("{h}  /etc/passwd")).is_err());
        assert!(parse_sums(&format!("{h}  a b.html")).is_err());
    }

    // Assurance review 01, F05: a list that names one file twice, or a path
    // in any form but the plain one, is refused.
    #[test]
    fn refuses_duplicates_and_noncanonical_lines() {
        let h = "a".repeat(64);
        let g = "b".repeat(64);
        let dup = parse_sums(&format!("{h}  index.html\n{h}  index.html\n")).unwrap_err();
        assert!(dup.contains("more than once"), "{dup}");
        assert!(parse_sums(&format!("{h}  index.html\n{g}  index.html\n")).is_err());
        assert!(parse_sums(&format!("{}  index.html", "A".repeat(64))).is_err());
        assert!(parse_sums(&format!("{h}  w//index.html")).is_err());
        assert!(parse_sums(&format!("{h}  w/./index.html")).is_err());
        assert!(parse_sums(&format!("{h}  w/")).is_err());
        assert!(parse_sums(&format!("{h}  *index.html")).is_err());
        assert!(parse_sums(&format!("{h}  index.html\r\n")).is_err());
    }

    #[test]
    fn refuses_plain_http() {
        assert!(verify("http://example.org", &[]).is_err());
    }

    // Decision 0148: SHA3-512SUMS is read by the same rules, with
    // 128-character fingerprints; a SHA-256 one is refused there, and the
    // other way round.
    #[test]
    fn reads_the_sha3_list_by_the_same_rules() {
        let h = "c".repeat(128);
        assert_eq!(
            parse_sums_as(Method::Sha3_512, &format!("{h}  index.html\n")).unwrap(),
            vec![(h.clone(), "index.html".into())]
        );
        assert!(parse_sums_as(Method::Sha3_512, &format!("{}  index.html", "c".repeat(64))).is_err());
        assert!(parse_sums(&format!("{h}  index.html")).is_err());
        let dup = parse_sums_as(Method::Sha3_512, &format!("{h}  a.html\n{h}  a.html\n")).unwrap_err();
        assert!(dup.starts_with("SHA3-512SUMS line 2"), "{dup}");
        assert!(parse_sums_as(Method::Sha3_512, &format!("{h}  ../x")).is_err());
    }

    #[test]
    fn finds_a_changed_file_in_a_local_copy() {
        if Command::new("curl").arg("--version").output().is_err() {
            return; // no curl here
        }
        let dir = std::env::temp_dir().join(format!("site-verify-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("w")).unwrap();
        std::fs::write(dir.join("index.html"), b"home").unwrap();
        std::fs::write(dir.join("w/page.html"), b"page").unwrap();
        let list = |m: Method, files: &[(&[u8], &str)]| -> (Method, Vec<(String, String)>) {
            (m, files.iter().map(|(b, p)| (m.hex(b), p.to_string())).collect())
        };
        let good: &[(&[u8], &str)] = &[(b"home", "index.html"), (b"page", "w/page.html")];
        let both = vec![list(Method::Sha256, good), list(Method::Sha3_512, good)];
        let base = format!("file://{}", dir.display());
        // Intact: every file matches both.
        let o = verify(&base, &both).unwrap();
        assert_eq!(o.matched, vec!["index.html", "w/page.html"]);
        assert!(o.problems.is_empty());
        // A listed file that is not there.
        let gone: &[(&[u8], &str)] = &[(b"home", "index.html"), (b"page", "w/page.html"), (b"gone", "missing.html")];
        let o = verify(&base, &[list(Method::Sha256, gone), list(Method::Sha3_512, gone)]).unwrap();
        assert_eq!(o.problems.len(), 1);
        assert!(o.problems[0].starts_with("missing.html: could not be fetched"));
        // A changed file: caught by both fingerprints.
        std::fs::write(dir.join("w/page.html"), b"changed").unwrap();
        let o = verify(&base, &both).unwrap();
        assert!(o
            .problems
            .iter()
            .any(|p| p == "w/page.html: differs from the approved file (SHA-256 and SHA3-512)"));
        std::fs::write(dir.join("w/page.html"), b"page").unwrap();
        // G3: either algorithm's expected fingerprint corrupted is caught by
        // that algorithm alone: valid SHA-256 with an invalid SHA3-512, and
        // valid SHA3-512 with an invalid SHA-256.
        let other: &[(&[u8], &str)] = &[(b"home", "index.html"), (b"other", "w/page.html")];
        let o = verify(&base, &[list(Method::Sha256, good), list(Method::Sha3_512, other)]).unwrap();
        assert_eq!(o.problems, vec!["w/page.html: differs from the approved file (SHA3-512)"]);
        assert_eq!(o.matched, vec!["index.html"]);
        let o = verify(&base, &[list(Method::Sha256, other), list(Method::Sha3_512, good)]).unwrap();
        assert_eq!(o.problems, vec!["w/page.html: differs from the approved file (SHA-256)"]);
        // G3 F1: lists that do not name the same files stop the check before
        // anything is fetched: one SHA3-512 entry missing, one extra.
        let short: &[(&[u8], &str)] = &[(b"home", "index.html")];
        let e = verify(&base, &[list(Method::Sha256, good), list(Method::Sha3_512, short)]).unwrap_err();
        assert!(e.contains("the checksum lists do not name the same files"), "{e}");
        assert!(e.contains("SHA256SUMS names w/page.html, SHA3-512SUMS does not"), "{e}");
        let extra: &[(&[u8], &str)] = &[(b"home", "index.html"), (b"page", "w/page.html"), (b"x", "extra.html")];
        let e = verify(&base, &[list(Method::Sha256, good), list(Method::Sha3_512, extra)]).unwrap_err();
        assert!(e.contains("SHA3-512SUMS names extra.html, SHA256SUMS does not"), "{e}");
        // ... and the same the other way round: a SHA-256 entry missing.
        let e = verify(&base, &[list(Method::Sha256, short), list(Method::Sha3_512, good)]).unwrap_err();
        assert!(e.contains("SHA3-512SUMS names w/page.html, SHA256SUMS does not"), "{e}");
        // Explicit legacy verification: the SHA-256 list alone still checks.
        let o = verify(&base, &[list(Method::Sha256, good)]).unwrap();
        assert_eq!(o.matched.len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 0150: the arguments are read strictly; a surplus one or an unknown
    /// option is refused, never ignored, and the legacy option may stand
    /// anywhere.
    #[test]
    fn reads_the_arguments_strictly() {
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            parse_args(&v(&["https://x.test", "a", "b"])).unwrap(),
            Args { url: "https://x.test".into(), sums: Some("a".into()), sums3: Some("b".into()), legacy: false }
        );
        assert_eq!(
            parse_args(&v(&["--legacy-sha256-only", "https://x.test", "a"])).unwrap(),
            Args { url: "https://x.test".into(), sums: Some("a".into()), sums3: None, legacy: true }
        );
        let e = parse_args(&v(&["https://x.test", "a", "b", "c"])).unwrap_err();
        assert!(e.contains("too many arguments") && e.contains("unexpected: c"), "{e}");
        assert!(parse_args(&v(&["https://x.test", "--sha256-only"])).unwrap_err().contains("unknown option"));
        assert!(parse_args(&v(&[])).is_err());
    }

    /// G3 F2: by default both lists are required, and a missing SHA3-512
    /// list is an error, never a quiet fall-back; only the explicit legacy
    /// mode checks SHA-256 alone, and then takes no SHA3-512 list.
    #[test]
    fn both_lists_are_required_unless_legacy_is_asked_for() {
        let dir = std::env::temp_dir().join(format!("site-verify-lists-{}", std::process::id()));
        let only = dir.join("only");
        let both = dir.join("both");
        std::fs::create_dir_all(&only).unwrap();
        std::fs::create_dir_all(&both).unwrap();
        let s256 = format!("{}  index.html\n", sha256::hex(b"home"));
        let s3 = format!("{}  index.html\n", sha3::hex(b"home"));
        std::fs::write(only.join("SHA256SUMS"), &s256).unwrap();
        std::fs::write(both.join("SHA256SUMS"), &s256).unwrap();
        std::fs::write(both.join("SHA3-512SUMS"), &s3).unwrap();
        let p = |d: &std::path::Path, f: &str| d.join(f).to_string_lossy().into_owned();
        // Only SHA256SUMS, no legacy: refused, naming the way out.
        let e = read_lists(&p(&only, "SHA256SUMS"), None, false).unwrap_err();
        assert!(e.contains("SHA3-512SUMS not found beside"), "{e}");
        assert!(e.contains("--legacy-sha256-only"), "{e}");
        // Legacy: SHA-256 alone.
        let l = read_lists(&p(&only, "SHA256SUMS"), None, true).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].0, Method::Sha256);
        // Both beside each other: both read.
        let l = read_lists(&p(&both, "SHA256SUMS"), None, false).unwrap();
        assert_eq!(l.iter().map(|(m, _)| *m).collect::<Vec<_>>(), Method::ALL.to_vec());
        // Named explicitly: both read.
        let l = read_lists(&p(&only, "SHA256SUMS"), Some(&p(&both, "SHA3-512SUMS")), false).unwrap();
        assert_eq!(l.len(), 2);
        // Legacy with a SHA3-512 list given: refused, not silently ignored.
        assert!(read_lists(&p(&both, "SHA256SUMS"), Some(&p(&both, "SHA3-512SUMS")), true).is_err());
        // A named SHA3-512 list that is not there, or malformed: refused.
        assert!(read_lists(&p(&both, "SHA256SUMS"), Some(&p(&only, "SHA3-512SUMS")), false).is_err());
        std::fs::write(only.join("SHA3-512SUMS"), &s256).unwrap();
        let e = read_lists(&p(&only, "SHA256SUMS"), None, false).unwrap_err();
        assert!(e.contains("not a SHA3-512 fingerprint"), "{e}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
