//! The approval sheet: every record, with exactly the words its fingerprint
//! covers, its state, and what it waits on. When a release is proposed, the
//! sheet lists that release's records first. For the owner's eyes; written to
//! preview/, never committed, never published.

use crate::approval::{waiting_on, State, Unit};
use crate::json::Value;
use std::collections::BTreeSet;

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
            "IN THIS RELEASE".to_string()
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
        t.push_str(&format!("\n   fingerprint: {}\n\n", u.sha));
    }
    t
}
