//! Checks a live copy of the site against the approved fingerprints.
//!
//!   site verify https://demarpitman.ai [SHA256SUMS]
//!
//! Downloads every file listed in SHA256SUMS from that address with `curl`,
//! computes each file's SHA-256 here (not with curl or any other tool), and
//! says which files match and which do not. Run it in the public repository,
//! where SHA256SUMS sits at the top, or in the working repository after
//! `site build` (public/SHA256SUMS).
//!
//! Only https addresses are accepted (and file:// for testing a local copy);
//! a redirect to plain http is refused.

use crate::sha256;
use std::process::Command;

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
    let mut out: Vec<(String, String)> = Vec::new();
    // Split on \n alone, so a line ending in \r (a Windows line end) is refused.
    for (i, line) in text.split('\n').enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let n = i + 1;
        let (hash, path) = line
            .split_once("  ")
            .ok_or_else(|| format!("SHA256SUMS line {n} is not \"fingerprint  path\""))?;
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(format!(
                "SHA256SUMS line {n}: not a SHA-256 fingerprint in lowercase hexadecimal"
            ));
        }
        if path
            .split('/')
            .any(|s| s.is_empty() || s == ".." || s == ".")
            || !path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b))
        {
            return Err(format!("SHA256SUMS line {n}: unexpected path {path:?}"));
        }
        if out.iter().any(|(_, p)| p == path) {
            return Err(format!(
                "SHA256SUMS line {n}: {path} is listed more than once"
            ));
        }
        out.push((hash.to_string(), path.to_string()));
    }
    if out.is_empty() {
        return Err("SHA256SUMS lists no files".into());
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

/// Fetches every listed file under `base` and compares fingerprints.
pub fn verify(base: &str, sums: &[(String, String)]) -> Result<Outcome, String> {
    if !(base.starts_with("https://") || base.starts_with("file://")) {
        return Err(format!(
            "{base:?}: give the site's https:// address (or file:// for a local copy)"
        ));
    }
    let base = base.trim_end_matches('/');
    let mut o = Outcome {
        matched: vec![],
        problems: vec![],
    };
    for (hash, path) in sums {
        match fetch(&format!("{base}/{path}")) {
            Ok(body) if sha256::hex(&body) == *hash => o.matched.push(path.clone()),
            Ok(_) => o
                .problems
                .push(format!("{path}: differs from the approved file")),
            Err(e) => o
                .problems
                .push(format!("{path}: could not be fetched ({e})")),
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

    #[test]
    fn finds_a_changed_file_in_a_local_copy() {
        if Command::new("curl").arg("--version").output().is_err() {
            return; // no curl here
        }
        let dir = std::env::temp_dir().join(format!("site-verify-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("w")).unwrap();
        std::fs::write(dir.join("index.html"), b"home").unwrap();
        std::fs::write(dir.join("w/page.html"), b"page").unwrap();
        let sums = vec![
            (sha256::hex(b"home"), "index.html".to_string()),
            (sha256::hex(b"page"), "w/page.html".to_string()),
            (sha256::hex(b"gone"), "missing.html".to_string()),
        ];
        let base = format!("file://{}", dir.display());
        let o = verify(&base, &sums).unwrap();
        assert_eq!(o.matched, vec!["index.html", "w/page.html"]);
        assert_eq!(o.problems.len(), 1);
        assert!(o.problems[0].starts_with("missing.html: could not be fetched"));
        std::fs::write(dir.join("w/page.html"), b"changed").unwrap();
        let o = verify(&base, &sums).unwrap();
        assert!(o
            .problems
            .iter()
            .any(|p| p == "w/page.html: differs from the approved file"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
