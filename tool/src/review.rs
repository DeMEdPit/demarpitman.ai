//! The approval sheet: every record, with exactly the words its fingerprint
//! covers, its state, and what it waits on. When a release is proposed, the
//! sheet lists that release's records first. For the owner's eyes; written to
//! preview/, never committed, never published.
//!
//! Each record shows both of its fingerprints in full (0150, O9), labelled by
//! the rule of the release that approves it (approval rules, version 2, §6):
//! under rule 1 (releases 1 to 5) the approval commits to the SHA-256, and the
//! SHA3-512 of the same bytes is derived, not separately approved; under rule
//! 2 (release 6 on) the approval commits to both. A record not approved yet
//! is labelled as such (G3-F2, 0186).

use crate::approval::{waiting_on, State, Unit};
use crate::json::Value;
use crate::rules;
use std::collections::BTreeSet;

/// Both fingerprints, labelled by what an approval commits to: under `Some(1)`
/// the historical rule 1, word for word as before release 6; under `Some(2)`
/// both; under `None`, not approved.
fn fingerprints(sha: &str, sha3: &str, rule: Option<i64>) -> String {
    match rule {
        Some(1) => format!(
            "\n   SHA-256 (the approval commitment): {sha}\n   SHA3-512 (derived from the same bytes, not separately approved): {sha3}\n\n"
        ),
        Some(_) => format!(
            "\n   SHA-256 (an approval commitment, with the SHA3-512): {sha}\n   SHA3-512 (an approval commitment, with the SHA-256): {sha3}\n\n"
        ),
        None => format!(
            "\n   SHA-256 (not approved): {sha}\n   SHA3-512 (not approved): {sha3}\n\n"
        ),
    }
}

fn describe(out: &mut String, v: &Value, indent: usize, label: Option<&str>) {
    let pad = " ".repeat(indent);
    let lead = label.map(|l| format!("{l}: ")).unwrap_or_default();
    match v {
        Value::Str(s) => out.push_str(&format!("{pad}{lead}{s}\n")),
        Value::Num(n) => out.push_str(&format!("{pad}{lead}{n}\n")),
        Value::Null => out.push_str(&format!("{pad}{lead}(none)\n")),
        Value::Bool(b) => out.push_str(&format!("{pad}{lead}{b}\n")),
        Value::Arr(a) if a.is_empty() => out.push_str(&format!("{pad}{lead}(none)\n")),
        Value::Arr(a) if a.iter().all(|x| matches!(x, Value::Str(_))) => {
            let items: Vec<&str> = a.iter().filter_map(|x| x.as_str()).collect();
            out.push_str(&format!("{pad}{lead}{}\n", items.join(" · ")));
        }
        Value::Arr(a) => {
            out.push_str(&format!("{pad}{lead}\n"));
            for (i, x) in a.iter().enumerate() {
                describe(out, x, indent + 2, Some(&format!("{}", i + 1)));
            }
        }
        Value::Obj(o) if o.is_empty() => out.push_str(&format!("{pad}{lead}(none)\n")),
        Value::Obj(o) => {
            if label.is_some() {
                out.push_str(&format!("{pad}{lead}\n"));
            }
            let inner = if label.is_some() { indent + 2 } else { indent };
            for (k, x) in o {
                if k == "key" {
                    continue;
                }
                describe(out, x, inner, Some(k));
            }
        }
    }
}

/// `proposal`: the keys of a release being proposed, if any.
pub fn sheet(
    units: &[Unit],
    published: &BTreeSet<String>,
    proposal: Option<(i64, &[(String, String)])>,
    notes: &[String],
) -> String {
    let approved = units
        .iter()
        .filter(|u| matches!(u.state, State::Approved { .. }))
        .count();
    let cleared = units
        .iter()
        .filter(|u| matches!(u.state, State::Cleared { .. }))
        .count();
    let mut t = String::new();
    t.push_str("APPROVAL SHEET\n==============\n\n");
    t.push_str("Made from data/site.json. Not part of the site. Never committed or published.\n\n");
    t.push_str(&format!(
        "{} records. {approved} approved, {} published, {cleared} changed since approval, {} waiting.\n\n",
        units.len(),
        published.len(),
        units.len() - approved - cleared
    ));
    if let Some((n, items)) = proposal {
        t.push_str(&format!("RELEASE {n} (proposed)\n\n"));
        t.push_str(&format!(
            "Merging release {n} approves exactly the {} records below, at exactly the words shown. If any of\n",
            items.len()
        ));
        t.push_str("them changes afterwards, it comes off the site until a new release approves the new words.\n");
        t.push_str("Nothing else is approved by this merge.\n\n");
        if rules::rule_of(n) == 1 {
            t.push_str("What the merge commits to is each record's SHA-256. Each record's SHA3-512 is shown as well: it is\n");
            t.push_str("taken of the same bytes and published beside it, but it is derived, not separately approved.\n\n");
        } else {
            t.push_str("What the merge commits to is both fingerprints of each record: its SHA-256 and its SHA3-512, each\n");
            t.push_str("taken of the same bytes (the approval rules, version 2, rule 2). Releases 1 to 5 committed to the\n");
            t.push_str("SHA-256 alone (rule 1); their lists stay as they were approved.\n\n");
            let unchanged = items
                .iter()
                .filter(|(k, _)| {
                    units.iter().any(|u| &u.key == k && matches!(u.state, State::Approved { .. }))
                })
                .count();
            if n == rules::CUTOVER {
                t.push_str(&format!(
                    "Release {n} is the migration: it names exactly the records releases 1 to 5 last approved. {unchanged} of\n"
                ));
                t.push_str(&format!(
                    "the {} records below are unchanged since that approval, with the same SHA-256. For each, this merge\n",
                    items.len()
                ));
                t.push_str("commits to its SHA-256 and its SHA3-512 together.\n\n");
            } else if unchanged > 0 {
                t.push_str(&format!(
                    "{unchanged} of the {} records below are unchanged since an earlier approval. For each, this merge\n",
                    items.len()
                ));
                t.push_str("commits to its SHA-256 and its SHA3-512 together.\n\n");
            }
        }
    } else {
        t.push_str(
            "Records are approved by merging a release proposed by a session (see releases/).\n\n",
        );
    }
    if !notes.is_empty() {
        t.push_str("Notes from the build:\n");
        for n in notes {
            t.push_str(&format!("  - {n}\n"));
        }
        t.push('\n');
    }
    let in_proposal =
        |k: &str| proposal.is_some_and(|(_, items)| items.iter().any(|(x, _)| x == k));
    let mut order: Vec<&Unit> = units.iter().filter(|u| in_proposal(&u.key)).collect();
    order.extend(units.iter().filter(|u| !in_proposal(&u.key)));
    for (i, u) in order.iter().enumerate() {
        let state = if in_proposal(&u.key) {
            match &u.state {
                State::Approved { release, date } => {
                    format!("IN THIS RELEASE; unchanged since release {release} ({date})")
                }
                _ => "IN THIS RELEASE".to_string(),
            }
        } else {
            match &u.state {
                State::Approved { release, date } if published.contains(&u.key) => {
                    format!("PUBLISHED (release {release}, {date})")
                }
                State::Approved { release, date } => {
                    format!("APPROVED (release {release}, {date}), not yet published")
                }
                State::Waiting => "WAITING".into(),
                State::Cleared { release, date } => format!(
                    "CHANGED since release {release} ({date}); off the site until re-approved"
                ),
            }
        };
        t.push_str("------------------------------------------------------------------\n");
        t.push_str(&format!(
            "{}. {}   [{state}]\n   key: {}\n\n",
            i + 1,
            u.title,
            u.key
        ));
        describe(&mut t, &u.form, 3, None);
        if let Some(b) = &u.blocked {
            t.push_str(&format!("\n   Cannot go into a release yet: {b}.\n"));
        }
        let w = waiting_on(u, published);
        if !w.is_empty() && !in_proposal(&u.key) {
            t.push_str(&format!(
                "\n   Shows only once these are published too: {}\n",
                w.join(", ")
            ));
        }
        // The rule that binds this record's words: the proposed release's
        // for a record in it; else the rule of the release that approved it.
        let rule = match (proposal, &u.state) {
            (Some((n, _)), _) if in_proposal(&u.key) => Some(rules::rule_of(n)),
            (_, State::Approved { release, .. }) => Some(rules::rule_of(*release)),
            _ => None,
        };
        t.push_str(&fingerprints(&u.sha, &u.sha3, rule));
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::Value;

    fn unit(key: &str, words: &str) -> Unit {
        let form = Value::Obj(vec![
            ("key".into(), Value::Str(key.into())),
            ("words".into(), Value::Str(words.into())),
        ]);
        Unit {
            key: key.into(),
            title: words.into(),
            sha: crate::approval::fingerprint(&form),
            sha3: crate::approval::fingerprint_sha3(&form),
            form,
            refs: vec![],
            blocked: None,
            state: State::Waiting,
        }
    }

    fn approved(key: &str, words: &str, release: i64) -> Unit {
        let mut u = unit(key, words);
        u.state = State::Approved { release, date: "2026-12-01".into() };
        u
    }

    const RULE1_SHA: &str = "SHA-256 (the approval commitment): ";
    const RULE1_SHA3: &str = "SHA3-512 (derived from the same bytes, not separately approved): ";
    const RULE2_SHA: &str = "SHA-256 (an approval commitment, with the SHA3-512): ";
    const RULE2_SHA3: &str = "SHA3-512 (an approval commitment, with the SHA-256): ";

    /// O9 (0150), kept for rule 1: a release before 6 commits to the SHA-256
    /// alone, and the sheet says so in exactly the words it always used, with
    /// both full fingerprints, each labelled.
    #[test]
    fn a_rule_1_sheet_keeps_its_historical_words() {
        let units = [unit("work:zz-sheet", "Sample words")];
        let u = &units[0];
        let items = vec![(u.key.clone(), u.sha.clone())];
        let t = sheet(&units, &BTreeSet::new(), Some((5, &items)), &[]);
        assert!(t.contains(&format!("{RULE1_SHA}{}", u.sha)), "{t}");
        assert!(t.contains(&format!("{RULE1_SHA3}{}", u.sha3)), "{t}");
        assert_eq!(u.sha.len(), 64);
        assert_eq!(u.sha3.len(), 128);
        assert!(t.contains("What the merge commits to is each record's SHA-256. Each record's SHA3-512 is shown as well: it is\ntaken of the same bytes and published beside it, but it is derived, not separately approved."), "{t}");
        assert!(!t.contains("both fingerprints") && !t.contains(RULE2_SHA), "{t}");
        assert!(!t.contains("   fingerprint: "), "{t}");
    }

    /// G3-F2 (0186): release 6, the migration, commits to both fingerprints
    /// of every record it names, each of them unchanged since releases 1 to
    /// 5; no record in it is called derived or not separately approved.
    #[test]
    fn release_6_commits_to_both_fingerprints_of_every_unchanged_record() {
        let units = [
            approved("work:zz-one", "First words", 1),
            approved("work:zz-two", "Second words", 5),
        ];
        let items: Vec<(String, String)> = units.iter().map(|u| (u.key.clone(), u.sha.clone())).collect();
        let t = sheet(&units, &units.iter().map(|u| u.key.clone()).collect(), Some((6, &items)), &[]);
        assert!(t.contains("What the merge commits to is both fingerprints of each record: its SHA-256 and its SHA3-512"), "{t}");
        assert!(t.contains("Release 6 is the migration"), "{t}");
        assert!(t.contains("2 of\nthe 2 records below are unchanged since that approval, with the same SHA-256."), "{t}");
        for u in &units {
            assert!(t.contains(&format!("{RULE2_SHA}{}", u.sha)), "{t}");
            assert!(t.contains(&format!("{RULE2_SHA3}{}", u.sha3)), "{t}");
        }
        assert!(t.contains("[IN THIS RELEASE; unchanged since release 1 (2026-12-01)]"), "{t}");
        assert!(t.contains("[IN THIS RELEASE; unchanged since release 5 (2026-12-01)]"), "{t}");
        assert!(!t.contains("derived") && !t.contains("not separately approved"), "{t}");
        assert!(!t.contains("What the merge commits to is each record's SHA-256."), "{t}");
    }

    /// After release 6, every release is under rule 2; a new record says so.
    #[test]
    fn a_later_release_commits_to_both_fingerprints() {
        let units = [unit("work:zz-sheet", "Sample words")];
        let u = &units[0];
        let items = vec![(u.key.clone(), u.sha.clone())];
        let t = sheet(&units, &BTreeSet::new(), Some((9, &items)), &[]);
        assert!(t.contains("What the merge commits to is both fingerprints of each record"), "{t}");
        assert!(t.contains(&format!("{RULE2_SHA}{}", u.sha)), "{t}");
        assert!(t.contains(&format!("{RULE2_SHA3}{}", u.sha3)), "{t}");
        assert!(!t.contains("migration") && !t.contains("unchanged since"), "{t}");
        assert!(t.contains("[IN THIS RELEASE]"), "{t}");
    }

    /// Outside a proposal, each record is labelled by the rule of the release
    /// that approved it; a record not approved is labelled so.
    #[test]
    fn each_record_is_labelled_by_the_rule_that_approved_it() {
        let units = [
            approved("work:zz-old", "Old words", 2),
            approved("work:zz-new", "New words", 6),
            unit("work:zz-waiting", "Waiting words"),
        ];
        let t = sheet(&units, &BTreeSet::new(), None, &[]);
        assert!(t.contains(&format!("{RULE1_SHA}{}", units[0].sha)), "{t}");
        assert!(t.contains(&format!("{RULE1_SHA3}{}", units[0].sha3)), "{t}");
        assert!(t.contains(&format!("{RULE2_SHA}{}", units[1].sha)), "{t}");
        assert!(t.contains(&format!("{RULE2_SHA3}{}", units[1].sha3)), "{t}");
        assert!(t.contains(&format!("SHA-256 (not approved): {}", units[2].sha)), "{t}");
        assert!(t.contains(&format!("SHA3-512 (not approved): {}", units[2].sha3)), "{t}");
    }
}
