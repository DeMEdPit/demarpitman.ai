//! Approval and publication (schema 3).
//!
//! Every approvable record (a section, a vocabulary term, a collection, a
//! work, an event, a relationship) has a "published form": exactly the fields
//! that would go out for it, and only its own fields. Its fingerprint is the
//! SHA-256 of that form in canonical JSON, so changing one record never
//! changes another record's fingerprint.
//!
//! Approvals come from release manifests in releases/. A session proposes a
//! release (a manifest listing record keys and fingerprints); the owner's merge
//! of that manifest is the approval. A record is approved when some manifest
//! lists its current fingerprint; any later change to its words changes the
//! fingerprint and needs a new release.
//!
//! A record is published when it is approved AND every record it refers to is
//! published (its collections, its terms, its work, a relationship's two ends).
//! So approving one end of a relationship can never publish a relationship that
//! was not itself approved, and nothing unpublished is ever named in public.

use crate::data::{Data, Event, Work, ALL_FACETS};
use crate::json::{self, Value};
use crate::{dates, sha256, sha3};
use std::collections::{BTreeMap, BTreeSet};

pub struct Unit {
    pub key: String,
    pub title: String,
    pub form: Value,
    pub sha: String,
    /// The SHA3-512 of the same bytes as `sha` (decision 0148): a second
    /// fingerprint, from another family, published beside the first.
    /// Approval is of `sha`, the SHA-256, as before.
    pub sha3: String,
    /// Keys of the records this one refers to; all must be published first.
    pub refs: Vec<String>,
    /// Why this record cannot go into a release yet, if it cannot.
    pub blocked: Option<String>,
    pub state: State,
}

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Approved {
        release: i64,
        date: String,
    },
    Waiting,
    /// Approved once, but the words have changed since.
    Cleared {
        release: i64,
        date: String,
    },
}

pub struct Manifest {
    pub file: String,
    pub release: i64,
    pub date: String,
    pub items: Vec<(String, String)>,
    /// SHA-256 of the manifest file's bytes.
    pub sha: String,
}

fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
fn s(x: &str) -> Value {
    Value::str(x)
}
fn strs(xs: &[String]) -> Value {
    Value::Arr(xs.iter().map(|x| s(x)).collect())
}
fn classes_value(c: &[(String, Vec<String>)]) -> Value {
    Value::Obj(c.iter().map(|(f, ids)| (f.clone(), strs(ids))).collect())
}

// ---------------------------------------------------------------------------
// Published forms. Field names match the data file, so the public dataset is
// simply these forms (without "key") and can be read back by the same reader.

pub fn form_header(d: &Data) -> Value {
    obj(vec![
        ("key", s("section:header")),
        ("name", s(&d.person.name)),
        ("statement", strs(&d.person.statement)),
    ])
}

pub fn form_interface(d: &Data) -> Value {
    let chains = d
        .site
        .chains
        .iter()
        .map(|c| obj(vec![("id", s(&c.id)), ("explorer", s(&c.explorer))]))
        .collect();
    let site = obj(vec![
        ("url", s(&d.site.url)),
        ("source", s(&d.site.source)),
        ("years_from", Value::int(d.site.years_from as i64)),
        ("log_shown", Value::int(d.site.log_shown as i64)),
        ("chains", Value::Arr(chains)),
    ]);
    let text = Value::Obj(d.ui.items.iter().map(|(k, v)| (k.clone(), s(v))).collect());
    obj(vec![
        ("key", s("section:interface")),
        ("lang", s(&d.lang)),
        ("site", site),
        ("text", text),
    ])
}

pub fn form_how(d: &Data) -> Value {
    let h = &d.how;
    let mut p = vec![("key", s("section:how"))];
    if !h.intro.is_empty() {
        p.push(("intro", strs(&h.intro)));
    }
    let principles = h
        .principles
        .iter()
        .map(|x| obj(vec![("title", s(&x.title)), ("text", s(&x.text))]))
        .collect();
    p.push(("principles", Value::Arr(principles)));
    if let Some(dg) = &h.diagram {
        let steps = dg
            .steps
            .iter()
            .map(|x| obj(vec![("title", s(&x.title)), ("detail", s(&x.detail))]))
            .collect();
        let returns = dg
            .returns
            .iter()
            .map(|r| {
                let mut f = vec![
                    ("from", Value::int(r.from as i64)),
                    ("to", Value::int(r.to as i64)),
                ];
                if let Some(l) = &r.label {
                    f.push(("label", s(l)));
                }
                obj(f)
            })
            .collect();
        p.push((
            "diagram",
            obj(vec![
                ("caption", s(&dg.caption)),
                ("steps", Value::Arr(steps)),
                ("returns", Value::Arr(returns)),
            ]),
        ));
    }
    obj(p)
}

/// The About tree as published (0058): every section and entry, in order.
fn about_sections(a: &crate::data::About) -> Value {
    Value::Arr(
        a.sections
            .iter()
            .map(|sec| {
                let entries = sec
                    .entries
                    .iter()
                    .map(|e| {
                        let mut f = vec![("when", s(&e.when))];
                        let opt = [("org", &e.org), ("via", &e.via)];
                        f.extend(
                            opt.iter()
                                .filter_map(|(k, v)| v.as_ref().map(|v| (*k, s(v)))),
                        );
                        f.push(("title", s(&e.title)));
                        let opt = [("detail", &e.detail), ("url", &e.url)];
                        f.extend(
                            opt.iter()
                                .filter_map(|(k, v)| v.as_ref().map(|v| (*k, s(v)))),
                        );
                        obj(f)
                    })
                    .collect();
                obj(vec![
                    ("id", s(&sec.id)),
                    ("title", s(&sec.title)),
                    ("summary", s(&sec.summary)),
                    ("entries", Value::Arr(entries)),
                ])
            })
            .collect(),
    )
}

pub fn form_about(d: &Data) -> Value {
    let mut contact = vec![];
    if let Some(e) = &d.person.email {
        contact.push(("email", s(e)));
    }
    if let Some(l) = &d.person.linkedin {
        contact.push(("linkedin", s(l)));
    }
    if let Some(g) = &d.person.github {
        contact.push(("github", s(g)));
    }
    if let Some(x) = &d.person.x {
        contact.push(("x", s(x)));
    }
    let a = d.about.as_ref();
    let mut p = vec![
        ("key", s("section:about")),
        (
            "paragraphs",
            a.map(|a| strs(&a.paragraphs)).unwrap_or(Value::Arr(vec![])),
        ),
        ("contact", obj(contact)),
    ];
    if let Some(a) = a.filter(|a| !a.sections.is_empty()) {
        p.push(("sections", about_sections(a)));
    }
    if let Some(b) = &d.person.based_in {
        p.push(("based_in", s(b)));
    }
    obj(p)
}

pub fn form_term(facet: &str, id: &str, label: &str) -> Value {
    obj(vec![
        ("key", s(&format!("term:{facet}:{id}"))),
        ("facet", s(facet)),
        ("id", s(id)),
        ("label", s(label)),
    ])
}

pub fn form_collection(c: &crate::data::Collection) -> Value {
    let mut p = vec![
        ("key", s(&format!("collection:{}", c.id))),
        ("id", s(&c.id)),
        ("name", s(&c.name)),
        ("line", s(&c.line)),
        ("since", Value::int(c.since)),
        ("classes", classes_value(&c.classes)),
        ("featured", strs(&c.featured)),
    ];
    if let Some(q) = &c.quiet_line {
        p.push(("quiet_line", s(q)));
    }
    obj(p)
}

pub fn form_work(w: &Work) -> Value {
    let links = w
        .links
        .iter()
        .filter_map(|l| {
            let url = l.url.as_ref()?;
            let mut p = vec![("label", s(&l.label)), ("url", s(url))];
            if let Some(t) = &l.text {
                p.push(("text", s(t)));
            }
            Some(obj(p))
        })
        .collect();
    let mut p = vec![
        ("key", s(&format!("work:{}", w.id))),
        ("id", s(&w.id)),
        ("kind", s(&w.kind)),
        ("lang", s(&w.lang)),
        ("collections", strs(&w.collections)),
        ("title", s(&w.title)),
        ("classes", classes_value(&w.classes)),
        ("featured", strs(&w.featured)),
        ("links", Value::Arr(links)),
    ];
    if let Some(x) = &w.summary {
        p.push(("summary", s(x)));
    }
    if let Some(x) = &w.description {
        p.push(("description", s(x)));
    }
    if let Some(x) = &w.lifecycle {
        p.push(("lifecycle", s(x)));
    }
    if let Some(x) = &w.credits {
        p.push(("credits", s(x)));
    }
    obj(p)
}

/// A contract is part of the published form only with its on-chain check.
pub fn form_event(e: &Event) -> Value {
    let evidence = e
        .evidence
        .iter()
        .filter_map(|x| {
            let mut p = vec![("kind", s(&x.kind))];
            if let Some(l) = &x.label {
                p.push(("label", s(l)));
            }
            match x.kind.as_str() {
                "contract" => {
                    x.check.as_ref()?;
                    p.push(("chain", s(x.chain.as_deref()?)));
                    p.push(("address", s(x.address.as_deref()?)));
                }
                "work" => p.push(("target", s(x.target.as_deref()?))),
                _ => p.push(("url", s(x.url.as_deref()?))),
            }
            if let Some(c) = &x.check {
                let mut q = vec![
                    ("date", s(&c.date)),
                    ("method", s(&c.method)),
                    ("how", s(&c.how)),
                ];
                if let Some(v) = &c.scope {
                    q.push(("scope", s(v)));
                }
                if let Some(v) = &c.result {
                    q.push(("result", s(v)));
                }
                p.push(("check", obj(q)));
            }
            Some(obj(p))
        })
        .collect();
    let mut p = vec![
        ("key", s(&format!("event:{}", e.id))),
        ("id", s(&e.id)),
        ("date", e.date.as_deref().map(s).unwrap_or(Value::Null)),
        ("precision", s(e.precision.name())),
        ("kind", s(&e.kind)),
        ("text", s(&e.text)),
        ("evidence", Value::Arr(evidence)),
    ];
    match (&e.work, &e.collection) {
        (Some(w), _) => p.push(("work", s(w))),
        (None, Some(c)) => p.push(("collection", s(c))),
        _ => {}
    }
    if let Some(l) = &e.label {
        p.push(("label", s(l)));
    }
    if let Some(a) = &e.attested_by {
        p.push(("attested_by", s(a)));
    }
    // Only when present, so that every record published before (0163) keeps
    // its exact published form, and its approved fingerprint.
    if let Some(x) = &e.time {
        p.push(("time", s(x)));
    }
    obj(p)
}

pub fn form_relation(r: &crate::data::Relation) -> Value {
    let mut p = vec![
        ("key", s(&format!("relation:{}", r.id))),
        ("id", s(&r.id)),
        ("source", s(&r.source)),
        ("type", s(&r.rtype)),
        ("target", s(&r.target)),
    ];
    if let Some(n) = &r.note {
        p.push(("note", s(n)));
    }
    obj(p)
}

pub fn fingerprint(form: &Value) -> String {
    sha256::hex(json::canonical(form).as_bytes())
}

/// The record's second fingerprint: the SHA3-512 of exactly the bytes whose
/// SHA-256 is `fingerprint` (decision 0148).
pub fn fingerprint_sha3(form: &Value) -> String {
    sha3::hex(json::canonical(form).as_bytes())
}

// ---------------------------------------------------------------------------
// Release manifests

pub fn parse_manifest(file: &str, text: &str) -> Result<Manifest, Vec<String>> {
    let mut errors = Vec::new();
    let v = json::parse(text).map_err(|e| vec![format!("{file}, {e}")])?;
    let mut m = Manifest {
        file: file.to_string(),
        release: v.get("release").and_then(|x| x.as_int()).unwrap_or(0),
        date: v
            .get("date")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string(),
        items: vec![],
        sha: sha256::hex(text.as_bytes()),
    };
    if let Some(o) = v.as_obj() {
        for (k, _) in o {
            if !["release", "date", "items"].contains(&k.as_str()) && !k.ends_with("note") {
                errors.push(format!("{file}: unknown field \"{k}\""));
            }
        }
    }
    if m.release < 1 {
        errors.push(format!(
            "{file}: \"release\" should be a whole number from 1"
        ));
    }
    if dates::parse_day(&m.date).is_none() {
        errors.push(format!("{file}: \"date\" should be YYYY-MM-DD"));
    }
    match v.get("items").and_then(|x| x.as_arr()) {
        Some(items) => {
            for (i, it) in items.iter().enumerate() {
                let key = it.get("key").and_then(|x| x.as_str()).unwrap_or("");
                let sha = it.get("sha256").and_then(|x| x.as_str()).unwrap_or("");
                if key.split(':').count() < 2 {
                    errors.push(format!(
                        "{file}: items[{i}] needs a \"key\" such as work:an-example-work"
                    ));
                }
                if sha.len() != 64
                    || !sha
                        .bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                {
                    errors.push(format!(
                        "{file}: items[{i}] \"sha256\" should be 64 lowercase hex digits"
                    ));
                }
                if m.items.iter().any(|(k, _)| k == key) {
                    errors.push(format!("{file}: \"{key}\" is listed twice"));
                }
                m.items.push((key.to_string(), sha.to_string()));
            }
        }
        None => errors.push(format!("{file}: \"items\" should be a list")),
    }
    if errors.is_empty() {
        Ok(m)
    } else {
        Err(errors)
    }
}

/// A rule-2 manifest (rules §5): from release 6, each item gives both
/// fingerprints, and the manifest carries the rule's marker.
pub fn manifest_text_v2(release: i64, date: &str, items: &[(String, String, String)]) -> String {
    let items = Value::Arr(
        items
            .iter()
            .map(|(k, h2, h3)| obj(vec![("key", s(k)), ("sha256", s(h2)), ("sha3_512", s(h3))]))
            .collect(),
    );
    json::pretty(&obj(vec![
        ("release", Value::int(release)),
        ("date", s(date)),
        ("rule", s(crate::rules::RULE2_MARKER)),
        (
            "note",
            s("Proposed by a session. Merging this file into main is the owner's approval of exactly these records, \
at exactly these fingerprints, SHA-256 and SHA3-512 together. Any later change to a record's words needs a new release."),
        ),
        ("items", items),
    ]))
}

/// A rule-2 manifest item: key, SHA-256 and SHA3-512.
pub type BothItem = (String, String, String);

/// Release 6, the migration (rules §8): exactly the keys manifests 1 to 5
/// named, each with the SHA-256 the latest of them gave it, and both of its
/// fingerprints now. Refused if a key is no longer a record, or a record's
/// bytes have changed since; records never approved before are left out
/// (they can join in release 7).
pub fn propose_migration(
    units: &[Unit],
    manifests: &[Manifest],
) -> Result<(Vec<BothItem>, Vec<String>), Vec<String>> {
    let mut sorted: Vec<&Manifest> = manifests.iter().filter(|m| m.release < crate::rules::CUTOVER).collect();
    sorted.sort_by_key(|m| m.release);
    let mut latest: BTreeMap<&str, &str> = BTreeMap::new();
    for m in sorted {
        for (k, h) in &m.items {
            latest.insert(k, h);
        }
    }
    let mut errors = Vec::new();
    for k in latest.keys() {
        if !units.iter().any(|u| u.key == *k) {
            errors.push(format!("{k} was approved before release 6 but is no longer a record: version 2 cannot withdraw it"));
        }
    }
    let mut items = Vec::new();
    let mut left_out = Vec::new();
    for u in units {
        match latest.get(u.key.as_str()) {
            Some(h) if *h == u.sha => items.push((u.key.clone(), u.sha.clone(), u.sha3.clone())),
            Some(_) => errors.push(format!(
                "{} has changed since it was last approved: release 6 re-approves records unchanged",
                u.key
            )),
            None => left_out.push(format!("{}: never approved before release 6; it can join in release 7", u.key)),
        }
    }
    if errors.is_empty() {
        Ok((items, left_out))
    } else {
        Err(errors)
    }
}

pub fn manifest_text(release: i64, date: &str, items: &[(String, String)]) -> String {
    let items = Value::Arr(
        items
            .iter()
            .map(|(k, sha)| obj(vec![("key", s(k)), ("sha256", s(sha))]))
            .collect(),
    );
    json::pretty(&obj(vec![
        ("release", Value::int(release)),
        ("date", s(date)),
        (
            "note",
            s("Proposed by a session. Merging this file into main is the owner's approval of exactly these records, \
at exactly these fingerprints. Any later change to a record's words needs a new release."),
        ),
        ("items", items),
    ]))
}

// ---------------------------------------------------------------------------
// Units

fn term_ref(facet: &str, id: &str) -> String {
    format!("term:{facet}:{id}")
}

/// One record before approval: its title, published form, internal
/// references and, if it cannot go into a release yet, why.
type Raw = (String, Value, Vec<String>, Option<String>);

fn raw_units(d: &Data) -> Vec<Raw> {
    let mut raw: Vec<Raw> = vec![
        (
            "The header: name and statement".into(),
            form_header(d),
            vec![],
            None,
        ),
        (
            "Labels, fixed lines and site settings".into(),
            form_interface(d),
            vec![],
            None,
        ),
        ("How I build".into(), form_how(d), vec![], None),
        ("About and contact".into(), form_about(d), vec![], None),
    ];
    for f in ALL_FACETS {
        for t in d.facet(f) {
            raw.push((
                format!("Term ({f}): {}", t.label),
                form_term(f, &t.id, &t.label),
                vec![],
                None,
            ));
        }
    }
    for c in &d.collections {
        let refs = c
            .classes
            .iter()
            .flat_map(|(f, ids)| ids.iter().map(move |i| term_ref(f, i)))
            .collect();
        raw.push((
            format!("Collection: {}", c.name),
            form_collection(c),
            refs,
            None,
        ));
    }
    let work_unit = |w: &Work| {
        let mut refs: Vec<String> = w
            .collections
            .iter()
            .map(|c| format!("collection:{c}"))
            .collect();
        refs.push(term_ref("work_kind", &w.kind));
        if let Some(l) = &w.lifecycle {
            refs.push(term_ref("lifecycle", l));
        }
        for (f, ids) in &w.classes {
            refs.extend(ids.iter().map(|i| term_ref(f, i)));
        }
        // A work's first release needs its stage and its one-line summary.
        let missing: Vec<&str> = [
            w.lifecycle.is_none().then_some("a lifecycle"),
            w.summary.is_none().then_some("a summary"),
        ]
        .into_iter()
        .flatten()
        .collect();
        let blocked =
            (!missing.is_empty()).then(|| format!("needs {} from research", missing.join(" and ")));
        (format!("Work: {}", w.title), form_work(w), refs, blocked)
    };
    let event_unit = |e: &Event, d: &Data| {
        let mut refs = vec![match (&e.work, &e.collection) {
            (Some(w), _) => format!("work:{w}"),
            (None, Some(c)) => format!("collection:{c}"),
            _ => String::new(),
        }];
        refs.push(term_ref("event_kind", &e.kind));
        let form = form_event(e);
        let shown = form
            .get("evidence")
            .and_then(|x| x.as_arr())
            .is_some_and(|x| !x.is_empty());
        let blocked = (!shown && e.attested_by.is_none()).then(|| {
            "needs public evidence from research, or the owner's own statement".to_string()
        });
        refs.extend(
            e.evidence
                .iter()
                .filter_map(|x| x.check.as_ref())
                .map(|c| term_ref("check_method", &c.method)),
        );
        if let Some(ev) = form.get("evidence").and_then(|x| x.as_arr()) {
            for x in ev {
                let k = x.get("kind").and_then(|k| k.as_str()).unwrap_or("");
                refs.push(term_ref("evidence_kind", k));
                if let Some(t) = x.get("target").and_then(|t| t.as_str()) {
                    refs.push(format!("work:{t}"));
                }
            }
        }
        let owner = e
            .work
            .as_deref()
            .and_then(|w| d.work(w))
            .map(|w| w.title.clone());
        let title = match owner {
            Some(t) => format!("Event on {t}"),
            None => format!("Event for {}", e.collection.as_deref().unwrap_or("")),
        };
        (title, form, refs, blocked)
    };
    // Works and their events, grouped by first collection, then independent ones.
    let mut ordered: Vec<&Work> = Vec::new();
    for c in &d.collections {
        ordered.extend(
            d.works
                .iter()
                .filter(|w| w.collections.first() == Some(&c.id)),
        );
    }
    ordered.extend(d.works.iter().filter(|w| w.collections.is_empty()));
    for w in ordered {
        raw.push(work_unit(w));
        for e in d.events.iter().filter(|e| e.work.as_deref() == Some(&w.id)) {
            raw.push(event_unit(e, d));
        }
    }
    for e in d.events.iter().filter(|e| e.work.is_none()) {
        raw.push(event_unit(e, d));
    }
    for r in &d.relations {
        let refs = vec![
            format!("work:{}", r.source),
            format!("work:{}", r.target),
            term_ref("relation", &r.rtype),
        ];
        raw.push((
            format!("Relationship: {} {} {}", r.source, r.rtype, r.target),
            form_relation(r),
            refs,
            None,
        ));
    }

    raw
}

/// Release 005's rules (approval of the SHA-256, by the latest manifest
/// that matches): used only while the manifests end before the cutover, to
/// build and check the live edition (decision 0180 §5).
pub fn units(d: &Data, manifests: &[Manifest]) -> Vec<Unit> {
    raw_units(d)
        .into_iter()
        .map(|(title, form, refs, blocked)| {
            let key = form
                .get("key")
                .and_then(|k| k.as_str())
                .unwrap_or("")
                .to_string();
            let sha = fingerprint(&form);
            let sha3 = fingerprint_sha3(&form);
            let mut matching: Option<(i64, String)> = None;
            let mut any: Option<(i64, String)> = None;
            for m in manifests {
                for (k, h) in &m.items {
                    if *k == key {
                        if any.as_ref().is_none_or(|(r, _)| m.release > *r) {
                            any = Some((m.release, m.date.clone()));
                        }
                        if *h == sha && matching.as_ref().is_none_or(|(r, _)| m.release > *r) {
                            matching = Some((m.release, m.date.clone()));
                        }
                    }
                }
            }
            let state = match (matching, any) {
                (Some((release, date)), _) => State::Approved { release, date },
                (None, Some((release, date))) => State::Cleared { release, date },
                (None, None) => State::Waiting,
            };
            Unit {
                key,
                title,
                form,
                sha,
                sha3,
                refs,
                blocked,
                state,
            }
        })
        .collect()
}

/// From release 6, the approval rules, version 2: every record's
/// fingerprints, references and approval come from the one evaluator
/// (src/rules.rs), and nothing here decides them (specification §4).
pub fn units_v2(d: &Data, manifests: &[crate::rules::Manifest]) -> Vec<Unit> {
    raw_units(d)
        .into_iter()
        .map(|(title, form, _internal_refs, blocked)| {
            let key = form.get("key").and_then(|k| k.as_str()).unwrap_or("").to_string();
            let (sha, sha3) = crate::rules::fingerprints(&form);
            let refs = crate::rules::references(&form);
            let state = match crate::rules::approve(&key, &sha, &sha3, manifests) {
                Ok(a) => State::Approved {
                    release: a.release,
                    date: a.date,
                },
                Err("R3") => {
                    let m = manifests
                        .iter()
                        .filter(|m| m.names(&key).is_some())
                        .max_by_key(|m| m.number)
                        .expect("R3 means a manifest names it");
                    State::Cleared {
                        release: m.number,
                        date: m.date.clone().unwrap_or_default(),
                    }
                }
                Err(_) => State::Waiting,
            };
            Unit {
                key,
                title,
                form,
                sha,
                sha3,
                refs,
                blocked,
                state,
            }
        })
        .collect()
}

/// Each record's references as the tool derived them before version 2,
/// from its internal data: kept for the test that the published-form
/// derivation (rules §10) agrees with them on the real records.
#[cfg(test)]
pub fn internal_refs(d: &Data) -> Vec<(String, Vec<String>)> {
    raw_units(d)
        .into_iter()
        .map(|(_, form, refs, _)| {
            let key = form.get("key").and_then(|k| k.as_str()).unwrap_or("").to_string();
            (key, refs)
        })
        .collect()
}

/// The published set: approved records whose references are all published,
/// worked out in rounds by the approval rules' evaluator (rules §10). The
/// set is the same as the earlier loop's: the least fixed point.
pub fn published(units: &[Unit]) -> BTreeSet<String> {
    let candidates: Vec<(String, Vec<String>)> = units
        .iter()
        .filter(|u| matches!(u.state, State::Approved { .. }))
        .map(|u| (u.key.clone(), u.refs.clone()))
        .collect();
    crate::rules::publish(&candidates)
}

/// The loop used before version 2, kept to test that the evaluator's rounds
/// give the same set.
#[cfg(test)]
pub fn published_by_the_earlier_loop(units: &[Unit]) -> BTreeSet<String> {
    let approved: BTreeSet<&str> = units
        .iter()
        .filter(|u| matches!(u.state, State::Approved { .. }))
        .map(|u| u.key.as_str())
        .collect();
    let mut out: BTreeSet<String> = BTreeSet::new();
    loop {
        let before = out.len();
        for u in units {
            if approved.contains(u.key.as_str())
                && !out.contains(&u.key)
                && u.refs.iter().all(|r| out.contains(r))
            {
                out.insert(u.key.clone());
            }
        }
        if out.len() == before {
            return out;
        }
    }
}

/// Keys a unit is waiting on before it can be published.
pub fn waiting_on(u: &Unit, published: &BTreeSet<String>) -> Vec<String> {
    u.refs
        .iter()
        .filter(|r| !published.contains(*r))
        .cloned()
        .collect()
}

/// Proposes a release: the requested keys (or everything not yet approved),
/// plus everything they refer to that is not yet approved. Blocked records,
/// and anything that depends on one, are left out with a reason.
pub fn propose(
    units: &[Unit],
    requested: Option<&[String]>,
) -> (Vec<(String, String)>, Vec<String>) {
    let by_key: BTreeMap<&str, &Unit> = units.iter().map(|u| (u.key.as_str(), u)).collect();
    let approved = |k: &str| {
        by_key
            .get(k)
            .is_some_and(|u| matches!(u.state, State::Approved { .. }))
    };
    let wanted: Vec<String> = match requested {
        Some(r) => r.to_vec(),
        None => units
            .iter()
            .filter(|u| !approved(&u.key))
            .map(|u| u.key.clone())
            .collect(),
    };
    let mut skipped = Vec::new();
    let mut take: BTreeSet<String> = BTreeSet::new();
    // returns false if this key (or something it needs) is blocked
    fn visit(
        k: &str,
        by_key: &BTreeMap<&str, &Unit>,
        approved: &dyn Fn(&str) -> bool,
        take: &mut BTreeSet<String>,
        stack: &mut Vec<String>,
    ) -> Result<(), String> {
        if approved(k) || take.contains(k) {
            return Ok(());
        }
        let u = by_key
            .get(k)
            .ok_or_else(|| format!("{k} is not a record in the data file"))?;
        if let Some(b) = &u.blocked {
            return Err(format!("{k} {b}"));
        }
        if stack.iter().any(|s| s == k) {
            return Ok(());
        }
        stack.push(k.to_string());
        for r in &u.refs {
            visit(r, by_key, approved, take, stack)?;
        }
        stack.pop();
        take.insert(k.to_string());
        Ok(())
    }
    for k in &wanted {
        let mut trial = take.clone();
        match visit(k, &by_key, &approved, &mut trial, &mut vec![]) {
            Ok(()) => take = trial,
            Err(why) => skipped.push(if why.starts_with(k.as_str()) {
                why
            } else {
                format!("{k}: waits on {why}")
            }),
        }
    }
    let items = units
        .iter()
        .filter(|u| take.contains(&u.key))
        .map(|u| (u.key.clone(), u.sha.clone()))
        .collect();
    (items, skipped)
}

// ---------------------------------------------------------------------------
// The public projection: the approved, published records as a data file.

fn without_key(v: &Value) -> Value {
    match v {
        Value::Obj(o) => Value::Obj(o.iter().filter(|(k, _)| k != "key").cloned().collect()),
        other => other.clone(),
    }
}

/// Builds the public dataset. Fails if the header or interface is not
/// published, since nothing can be shown without them.
pub fn projection(d: &Data, units: &[Unit], published: &BTreeSet<String>) -> Result<Value, String> {
    let get = |key: &str| {
        units
            .iter()
            .find(|u| u.key == key && published.contains(key))
            .map(|u| &u.form)
    };
    let header = get("section:header").ok_or("the header (section:header) is not approved yet")?;
    let iface =
        get("section:interface").ok_or("the labels (section:interface) are not approved yet")?;
    let mut person = vec![
        (
            "name".to_string(),
            header.get("name").cloned().unwrap_or(Value::Null),
        ),
        (
            "statement".to_string(),
            header.get("statement").cloned().unwrap_or(Value::Null),
        ),
    ];
    let about = get("section:about");
    if let Some(a) = about {
        if let Some(b) = a.get("based_in") {
            person.push(("based_in".into(), b.clone()));
        }
        person.push((
            "contact".into(),
            a.get("contact").cloned().unwrap_or(Value::Obj(vec![])),
        ));
    }
    let vocab: Vec<(String, Value)> = ALL_FACETS
        .iter()
        .map(|f| {
            let terms = d
                .facet(f)
                .iter()
                .filter(|t| published.contains(&term_ref(f, &t.id)))
                .map(|t| obj(vec![("id", s(&t.id)), ("label", s(&t.label))]))
                .collect();
            (f.to_string(), Value::Arr(terms))
        })
        .collect();
    let list = |prefix: &str| -> Value {
        Value::Arr(
            units
                .iter()
                .filter(|u| u.key.starts_with(prefix) && published.contains(&u.key))
                .map(|u| without_key(&u.form))
                .collect(),
        )
    };
    let mut top: Vec<(String, Value)> = vec![
        ("version".into(), Value::int(3)),
        (
            "lang".into(),
            iface.get("lang").cloned().unwrap_or(Value::Null),
        ),
        (
            "site".into(),
            iface.get("site").cloned().unwrap_or(Value::Null),
        ),
        ("person".into(), Value::Obj(person)),
        ("vocabulary".into(), Value::Obj(vocab)),
        ("collections".into(), list("collection:")),
        ("works".into(), list("work:")),
        ("events".into(), list("event:")),
        ("relations".into(), list("relation:")),
    ];
    if let Some(h) = get("section:how") {
        top.push(("how_i_build".into(), without_key(h)));
    }
    if let Some(a) = about {
        let mut ab = vec![(
            "paragraphs".to_string(),
            a.get("paragraphs").cloned().unwrap_or(Value::Arr(vec![])),
        )];
        if let Some(sec) = a.get("sections") {
            ab.push(("sections".into(), sec.clone()));
        }
        top.push(("about".into(), Value::Obj(ab)));
    }
    top.push((
        "interface".into(),
        iface.get("text").cloned().unwrap_or(Value::Obj(vec![])),
    ));
    Ok(Value::Obj(top))
}

/// The public release manifest: every published record with its fingerprint
/// and the release that approved it, and a fingerprint of each release file.
/// Records that are approved but not yet published are not named.
pub fn release_public(
    units: &[Unit],
    published: &BTreeSet<String>,
    manifests: &[Manifest],
) -> Value {
    let items = units
        .iter()
        .filter(|u| published.contains(&u.key))
        .filter_map(|u| match &u.state {
            State::Approved { release, date } => Some(obj(vec![
                ("key", s(&u.key)),
                ("sha256", s(&u.sha)),
                ("sha3_512", s(&u.sha3)),
                ("release", Value::int(*release)),
                ("date", s(date)),
            ])),
            _ => None,
        })
        .collect();
    let used: BTreeSet<i64> = units
        .iter()
        .filter(|u| published.contains(&u.key))
        .filter_map(|u| match &u.state {
            State::Approved { release, .. } => Some(*release),
            _ => None,
        })
        .collect();
    let releases = manifests
        .iter()
        .filter(|m| used.contains(&m.release))
        .map(|m| {
            obj(vec![
                ("release", Value::int(m.release)),
                ("date", s(&m.date)),
                ("manifest_sha256", s(&m.sha)),
            ])
        })
        .collect();
    obj(vec![
        ("format", s("demarpitman.ai public release manifest, version 2")),
        (
            "fingerprints",
            s("Each record's sha256 is the SHA-256 of its published form: the record as it appears in docs/works.json \
without its \"approval\" field, keeping \"key\" and every other field (\"facet\" for a term), written as JSON \
with no spaces or line breaks, object keys sorted by their UTF-8 bytes, and only quotation marks, backslashes \
and control characters escaped. Its sha3_512 is the SHA3-512 of the same bytes, a second fingerprint from \
another family; the owner's approval is of the sha256. The README gives the steps."),
        ),
        ("releases", Value::Arr(releases)),
        ("items", Value::Arr(items)),
    ])
}

/// The manifests as a public package records them (data/release.json), read
/// as strictly as the private manifests (Assurance's G1E handoff, E08): every
/// field known and well formed; each release, and each record, listed once;
/// each item's release listed, and its date that release's date. Anything
/// else is refused, with every problem named.
pub fn manifests_from_public(text: &str) -> Result<Vec<Manifest>, String> {
    let v = json::parse(text).map_err(|e| format!("release.json, {e}"))?;
    let mut errors: Vec<String> = Vec::new();
    let hex_of = |s: &str, n: usize| {
        s.len() == n
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    let hex64 = |s: &str| hex_of(s, 64);
    let known = |o: &[(String, Value)], allowed: &[&str], at: &str, errors: &mut Vec<String>| {
        for (k, _) in o {
            if !allowed.contains(&k.as_str()) {
                errors.push(format!("{at}: unknown field \"{k}\""));
            }
        }
    };
    let top = v.as_obj().ok_or("release.json is not a JSON object")?;
    known(
        top,
        &["format", "fingerprints", "releases", "items"],
        "release.json",
        &mut errors,
    );
    let releases = v
        .get("releases")
        .and_then(|x| x.as_arr())
        .ok_or("release.json has no releases list")?;
    let mut by_release: BTreeMap<i64, Manifest> = BTreeMap::new();
    for (i, r) in releases.iter().enumerate() {
        let at = format!("release.json releases[{i}]");
        let Some(o) = r.as_obj() else {
            errors.push(format!("{at}: not an object"));
            continue;
        };
        known(o, &["release", "date", "manifest_sha256"], &at, &mut errors);
        let n = r
            .get("release")
            .and_then(|x| x.as_int())
            .filter(|n| *n >= 1);
        let date = r.get("date").and_then(|x| x.as_str()).unwrap_or("");
        let sha = r
            .get("manifest_sha256")
            .and_then(|x| x.as_str())
            .unwrap_or("");
        if dates::parse_day(date).is_none() {
            errors.push(format!("{at}: \"date\" should be YYYY-MM-DD"));
        }
        if !hex64(sha) {
            errors.push(format!(
                "{at}: \"manifest_sha256\" should be 64 lowercase hexadecimal characters"
            ));
        }
        let Some(n) = n else {
            errors.push(format!("{at}: \"release\" should be a whole number from 1"));
            continue;
        };
        let m = Manifest {
            file: format!("release {n}"),
            release: n,
            date: date.into(),
            items: vec![],
            sha: sha.into(),
        };
        if by_release.insert(n, m).is_some() {
            errors.push(format!("{at}: release {n} is listed twice"));
        }
    }
    let items = v
        .get("items")
        .and_then(|x| x.as_arr())
        .ok_or("release.json has no items list")?;
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for (i, it) in items.iter().enumerate() {
        let at = format!("release.json items[{i}]");
        let Some(o) = it.as_obj() else {
            errors.push(format!("{at}: not an object"));
            continue;
        };
        known(
            o,
            &["key", "sha256", "sha3_512", "release", "date"],
            &at,
            &mut errors,
        );
        let key = it.get("key").and_then(|x| x.as_str()).unwrap_or("");
        let sha = it.get("sha256").and_then(|x| x.as_str()).unwrap_or("");
        let sha3 = it.get("sha3_512").and_then(|x| x.as_str()).unwrap_or("");
        let date = it.get("date").and_then(|x| x.as_str()).unwrap_or("");
        if key.is_empty() {
            errors.push(format!("{at}: \"key\" is missing"));
        } else if !seen.insert(key.to_string()) {
            errors.push(format!("{at}: {key} is listed twice"));
        }
        if !hex64(sha) {
            errors.push(format!(
                "{at}: \"sha256\" should be 64 lowercase hexadecimal characters"
            ));
        }
        if !hex_of(sha3, 128) {
            errors.push(format!(
                "{at}: \"sha3_512\" should be 128 lowercase hexadecimal characters"
            ));
        }
        if dates::parse_day(date).is_none() {
            errors.push(format!("{at}: \"date\" should be YYYY-MM-DD"));
        }
        let Some(n) = it.get("release").and_then(|x| x.as_int()) else {
            errors.push(format!("{at}: \"release\" is missing"));
            continue;
        };
        let Some(m) = by_release.get_mut(&n) else {
            errors.push(format!("{at}: release {n} is not in the releases list"));
            continue;
        };
        if m.date != date {
            errors.push(format!("{at}: its date is not release {n}'s date"));
        }
        m.items.push((key.into(), sha.into()));
    }
    if !errors.is_empty() {
        return Err(format!(
            "data/release.json has {} problem(s):\n  - {}",
            errors.len(),
            errors.join("\n  - ")
        ));
    }
    Ok(by_release.into_values().collect())
}

#[cfg(test)]
#[path = "tests/approval_tests.rs"]
mod tests;
