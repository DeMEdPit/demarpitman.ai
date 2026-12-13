//! The approval rules, version 2 (`APPROVAL-RULES.md`): the one evaluator.
//!
//! Every judgment about approval and publication under version 2 is made
//! here: by `site approvals` (the checker's command and report), by the
//! build, by `site check` and by `site rebuild`. No other code decides which
//! manifest approves a record, which records are published, or what the
//! published approvals and summary must say (specification §4).
//!
//! The section numbers in the comments are those of the rules.

use crate::json::{self, Value};
use std::collections::{BTreeMap, BTreeSet};

/// §6: the cutover is a constant of the rules, not read from the data.
pub const CUTOVER: i64 = 6;
/// §5: the marker a rule-2 manifest carries.
pub const RULE2_MARKER: &str = "sha256 and sha3-512";
/// §11.6.
pub const WORKS_FORMAT: &str = "demarpitman.ai works.json, version 4";
/// §11.5.
pub const RELEASE_FORMAT: &str = "demarpitman.ai public release manifest, version 3";
/// §3: the catalogue's arrays, in order.
pub const GROUPS: [&str; 6] = [
    "sections",
    "vocabulary",
    "collections",
    "works",
    "events",
    "relations",
];
/// §2: exactly these eleven facets.
pub const FACETS: [&str; 11] = [
    "domain",
    "concept",
    "technology",
    "platform",
    "methodology",
    "lifecycle",
    "work_kind",
    "event_kind",
    "evidence_kind",
    "relation",
    "check_method",
];

// ---------------------------------------------------------------------------
// §2: reading JSON, integers, ids, facets and catalogue keys
// ---------------------------------------------------------------------------

/// A JSON file nested deeper than 128 containers before any defect was
/// reached: not judged; the checks cannot run (§2, clarification 1).
#[derive(Debug, PartialEq)]
pub struct TooDeep;

/// Reads a JSON file as §2 says, in its order: UTF-8 and no byte-order mark
/// first; then, reading from the start, the first defect or the opening of a
/// container at depth 129, whichever is reached first. `Ok(Some)`: strict
/// JSON. `Ok(None)`: not strict JSON. `Err(TooDeep)`: the checks cannot run.
pub fn read_json(bytes: &[u8]) -> Result<Option<Value>, TooDeep> {
    let Ok(text) = std::str::from_utf8(bytes) else {
        return Ok(None);
    };
    if text.starts_with('\u{feff}') {
        return Ok(None);
    }
    match json::parse(text) {
        Ok(v) => Ok(Some(v)),
        Err(e) if e.too_deep() => Err(TooDeep),
        Err(_) => Ok(None),
    }
}


/// An integer as §2 defines it: `-?(0|[1-9][0-9]*)`, signed 64-bit, not `-0`.
/// Never `true`, `false`, `null` or a string.
pub fn int(v: &Value) -> Option<i64> {
    let Value::Num(n) = v else { return None };
    if n == "-0" {
        return None;
    }
    let digits = n.strip_prefix('-').unwrap_or(n);
    if digits.is_empty()
        || !digits.bytes().all(|c| c.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
    {
        return None;
    }
    n.parse::<i64>().ok()
}

/// An id (§2): `a`–`z`, `0`–`9` and single hyphens, not at either end.
pub fn is_id(s: &str) -> bool {
    !s.is_empty()
        && s.split('-').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        })
}

fn id_value(v: Option<&Value>) -> Option<&str> {
    v.and_then(Value::as_str).filter(|s| is_id(s))
}

pub fn is_facet(s: &str) -> bool {
    FACETS.contains(&s)
}

/// The parts of a catalogue key (§2): its prefix, and for a term its facet,
/// then its id. `None` if the string is not a catalogue key.
pub fn key_parts(key: &str) -> Option<(&str, Option<&str>, &str)> {
    let mut parts = key.split(':');
    let prefix = parts.next()?;
    match prefix {
        "term" => {
            let facet = parts.next()?;
            let id = parts.next()?;
            (parts.next().is_none() && is_facet(facet) && is_id(id)).then_some((
                prefix,
                Some(facet),
                id,
            ))
        }
        "section" | "collection" | "work" | "event" | "relation" => {
            let id = parts.next()?;
            (parts.next().is_none() && is_id(id)).then_some((prefix, None, id))
        }
        _ => None,
    }
}

pub fn is_catalogue_key(key: &str) -> bool {
    key_parts(key).is_some()
}

/// The key prefix each group's records carry (§3).
pub fn group_prefix(group: &str) -> &'static str {
    match group {
        "sections" => "section",
        "vocabulary" => "term",
        "collections" => "collection",
        "works" => "work",
        "events" => "event",
        _ => "relation",
    }
}

fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// §5: `YYYY-MM-DD`, a real Gregorian date, year 0001 to 9999.
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| -> Option<u32> {
        let part = &s[r];
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())
            .flatten()
    };
    let (Some(y), Some(m), Some(d)) = (num(0..4), num(5..7), num(8..10)) else {
        return false;
    };
    if y == 0 || !(1..=12).contains(&m) || d == 0 {
        return false;
    }
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    d <= days
}

// ---------------------------------------------------------------------------
// §3, §4: records, published forms, canonical bytes, fingerprints
// ---------------------------------------------------------------------------

/// §3: the record with exactly one member removed, its top-level `approval`.
pub fn published_form(record: &Value) -> Value {
    match record {
        Value::Obj(o) => Value::Obj(o.iter().filter(|(k, _)| k != "approval").cloned().collect()),
        other => other.clone(),
    }
}

/// §3: only objects, arrays, strings, integers, `true`, `false` and `null`.
fn values_allowed(v: &Value) -> bool {
    match v {
        Value::Null | Value::Bool(_) | Value::Str(_) => true,
        Value::Num(_) => int(v).is_some(),
        Value::Arr(a) => a.iter().all(values_allowed),
        Value::Obj(o) => o.iter().all(|(_, x)| values_allowed(x)),
    }
}

/// §4: the canonical bytes of a published form.
pub fn canonical(form: &Value) -> Vec<u8> {
    json::canonical(form).into_bytes()
}

/// §4: SHA-256 and SHA3-512 of the canonical bytes, lowercase hexadecimal.
pub fn fingerprints(form: &Value) -> (String, String) {
    let bytes = canonical(form);
    (crate::sha256::hex(&bytes), crate::sha3::hex(&bytes))
}

fn classes_ok(v: Option<&Value>) -> bool {
    match v {
        None => true,
        Some(Value::Obj(o)) => o.iter().all(|(facet, ids)| {
            is_facet(facet)
                && ids
                    .as_arr()
                    .is_some_and(|a| a.iter().all(|x| id_value(Some(x)).is_some()))
        }),
        Some(_) => false,
    }
}

/// §3: whether one element is a valid record of its group, apart from the
/// uniqueness of its key, which needs the whole catalogue.
pub fn record_shape_ok(group: &str, record: &Value) -> bool {
    if record.as_obj().is_none() {
        return false;
    }
    let Some(key) = record.get("key").and_then(Value::as_str) else {
        return false;
    };
    let Some((prefix, facet, id)) = key_parts(key) else {
        return false;
    };
    if prefix != group_prefix(group) {
        return false;
    }
    let id_matches = record.get("id").and_then(Value::as_str) == Some(id);
    let members_ok = match group {
        "sections" => true,
        "vocabulary" => {
            id_matches && record.get("facet").and_then(Value::as_str) == facet
        }
        "collections" => id_matches && classes_ok(record.get("classes")),
        "works" => {
            id_matches
                && record
                    .get("collections")
                    .and_then(Value::as_arr)
                    .is_some_and(|a| a.iter().all(|x| id_value(Some(x)).is_some()))
                && id_value(record.get("kind")).is_some()
                && (record.get("lifecycle").is_none() || id_value(record.get("lifecycle")).is_some())
                && classes_ok(record.get("classes"))
        }
        "events" => {
            let work = record.get("work");
            let collection = record.get("collection");
            let owner_ok = match (work, collection) {
                (Some(w), None) => id_value(Some(w)).is_some(),
                (None, Some(c)) => id_value(Some(c)).is_some(),
                _ => false,
            };
            let evidence_ok = match record.get("evidence") {
                None => true,
                Some(Value::Arr(items)) => items.iter().all(|e| {
                    e.as_obj().is_some()
                        && id_value(e.get("kind")).is_some()
                        && match e.get("check") {
                            None => true,
                            Some(c) => c.as_obj().is_some() && id_value(c.get("method")).is_some(),
                        }
                        && (e.get("target").is_none() || id_value(e.get("target")).is_some())
                }),
                Some(_) => false,
            };
            id_matches && owner_ok && id_value(record.get("kind")).is_some() && evidence_ok
        }
        _ => {
            id_matches
                && id_value(record.get("source")).is_some()
                && id_value(record.get("target")).is_some()
                && id_value(record.get("type")).is_some()
        }
    };
    members_ok && values_allowed(&published_form(record))
}

/// §10: a valid record's references, from its published form alone. An
/// absent optional member contributes none.
pub fn references(form: &Value) -> Vec<String> {
    let key = form.get("key").and_then(Value::as_str).unwrap_or("");
    let prefix = key.split(':').next().unwrap_or("");
    let s = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    let mut out = Vec::new();
    let classes = |out: &mut Vec<String>| {
        if let Some(o) = form.get("classes").and_then(Value::as_obj) {
            for (facet, ids) in o {
                for id in ids.as_arr().unwrap_or(&[]) {
                    if let Some(id) = id.as_str() {
                        out.push(format!("term:{facet}:{id}"));
                    }
                }
            }
        }
    };
    match prefix {
        "collection" => classes(&mut out),
        "work" => {
            for c in form.get("collections").and_then(Value::as_arr).unwrap_or(&[]) {
                if let Some(c) = c.as_str() {
                    out.push(format!("collection:{c}"));
                }
            }
            if let Some(k) = s(form.get("kind")) {
                out.push(format!("term:work_kind:{k}"));
            }
            if let Some(l) = s(form.get("lifecycle")) {
                out.push(format!("term:lifecycle:{l}"));
            }
            classes(&mut out);
        }
        "event" => {
            if let Some(w) = s(form.get("work")) {
                out.push(format!("work:{w}"));
            }
            if let Some(c) = s(form.get("collection")) {
                out.push(format!("collection:{c}"));
            }
            if let Some(k) = s(form.get("kind")) {
                out.push(format!("term:event_kind:{k}"));
            }
            for e in form.get("evidence").and_then(Value::as_arr).unwrap_or(&[]) {
                if let Some(k) = s(e.get("kind")) {
                    out.push(format!("term:evidence_kind:{k}"));
                }
                if let Some(m) = s(e.get("check").and_then(|c| c.get("method"))) {
                    out.push(format!("term:check_method:{m}"));
                }
                if let Some(t) = s(e.get("target")) {
                    out.push(format!("work:{t}"));
                }
            }
        }
        "relation" => {
            if let Some(x) = s(form.get("source")) {
                out.push(format!("work:{x}"));
            }
            if let Some(x) = s(form.get("target")) {
                out.push(format!("work:{x}"));
            }
            if let Some(x) = s(form.get("type")) {
                out.push(format!("term:relation:{x}"));
            }
        }
        _ => {}
    }
    out
}

// ---------------------------------------------------------------------------
// §5, §6: manifests
// ---------------------------------------------------------------------------

/// One approval in a manifest.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub key: String,
    pub sha256: String,
    /// Present in a rule-2 manifest.
    pub sha3_512: Option<String>,
}

/// A file in `releases/` read as a manifest, with its own codes (§12 stage 1).
#[derive(Clone, Debug)]
pub struct Manifest {
    pub file: String,
    pub number: i64,
    /// 1 or 2, by the number alone (§6).
    pub rule: i64,
    /// The SHA-256 of the file's exact bytes.
    pub sha256: String,
    /// The `date`, when it is present and valid (for `S2`).
    pub date: Option<String>,
    /// The items, when the manifest is valid.
    pub items: Vec<Item>,
    pub codes: BTreeSet<&'static str>,
}

impl Manifest {
    pub fn valid(&self) -> bool {
        self.codes.is_empty()
    }
    pub fn names(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key == key)
    }
}

/// The rule of a manifest numbered `n` (§6).
pub fn rule_of(n: i64) -> i64 {
    if n < CUTOVER {
        1
    } else {
        2
    }
}

/// The number in a manifest's file name, if the name is `NNNN.json` from
/// `0001` to `9999`.
pub fn manifest_number(name: &str) -> Option<i64> {
    let digits = name.strip_suffix(".json")?;
    if digits.len() != 4 || !digits.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: i64 = digits.parse().ok()?;
    (n >= 1).then_some(n)
}

/// §12 stage 1 for one file read as a manifest. `Err(TooDeep)` if it is
/// nested too deeply to be judged (clarification 1).
pub fn read_manifest(file: &str, number: i64, bytes: &[u8], trusted: Option<&str>) -> Result<Manifest, TooDeep> {
    let rule = rule_of(number);
    let mut m = Manifest {
        file: file.to_string(),
        number,
        rule,
        sha256: crate::sha256::hex(bytes),
        date: None,
        items: Vec::new(),
        codes: BTreeSet::new(),
    };
    if trusted.is_some_and(|t| t != m.sha256) {
        m.codes.insert("M8");
    }
    let Some(v) = read_json(bytes)? else {
        m.codes.insert("J1");
        return Ok(m);
    };
    let Some(members) = v.as_obj() else {
        m.codes.insert("M3");
        return Ok(m);
    };
    let has = |name: &str| members.iter().any(|(k, _)| k == name);
    // M3: presence, absence, members not allowed, notes not strings.
    let mut required = vec!["release", "date", "items"];
    if rule == 2 {
        required.push("rule");
    }
    let missing = required.iter().any(|r| !has(r));
    let not_allowed = members.iter().any(|(k, x)| {
        if k.ends_with("note") {
            x.as_str().is_none()
        } else {
            !(k == "release" || k == "date" || k == "items" || (k == "rule" && rule == 2))
        }
    });
    if missing || not_allowed {
        m.codes.insert("M3");
    }
    if let Some(r) = v.get("release") {
        if int(r) != Some(number) {
            m.codes.insert("M1");
        }
    }
    if let Some(d) = v.get("date") {
        match d.as_str().filter(|s| is_date(s)) {
            Some(s) => m.date = Some(s.to_string()),
            None => {
                m.codes.insert("M2");
            }
        }
    }
    if rule == 2 {
        if let Some(r) = v.get("rule") {
            if r.as_str() != Some(RULE2_MARKER) {
                m.codes.insert("M4");
            }
        }
    }
    let mut items = Vec::new();
    if let Some(list) = v.get("items") {
        match list.as_arr() {
            Some(a) if !a.is_empty() => {
                let mut seen = BTreeSet::new();
                let mut repeated = false;
                let mut malformed = false;
                for it in a {
                    if let Some(k) = it.as_obj().and(it.get("key")).and_then(Value::as_str) {
                        if !seen.insert(k.to_string()) {
                            repeated = true;
                        }
                    }
                    match item(it, rule) {
                        Some(i) => items.push(i),
                        None => malformed = true,
                    }
                }
                if malformed {
                    m.codes.insert("M5");
                }
                if repeated {
                    m.codes.insert("M6");
                }
            }
            _ => {
                m.codes.insert("M7");
            }
        }
    }
    if m.codes.is_empty() {
        m.items = items;
    }
    Ok(m)
}

/// §5: one item, with exactly the members of its rule.
fn item(v: &Value, rule: i64) -> Option<Item> {
    let o = v.as_obj()?;
    let names: BTreeSet<&str> = o.iter().map(|(k, _)| k.as_str()).collect();
    let expected: BTreeSet<&str> = if rule == 1 {
        ["key", "sha256"].into()
    } else {
        ["key", "sha256", "sha3_512"].into()
    };
    if names != expected || names.len() != o.len() {
        return None;
    }
    let key = v.get("key")?.as_str().filter(|k| is_catalogue_key(k))?;
    let sha256 = v.get("sha256")?.as_str().filter(|h| is_hex(h, 64))?;
    let sha3_512 = if rule == 2 {
        Some(v.get("sha3_512")?.as_str().filter(|h| is_hex(h, 128))?.to_string())
    } else {
        None
    };
    Some(Item {
        key: key.to_string(),
        sha256: sha256.to_string(),
        sha3_512,
    })
}

// ---------------------------------------------------------------------------
// §7, §8: the set and the migration
// ---------------------------------------------------------------------------

/// One entry in `releases/`: a regular file or a folder. Anything else means
/// the checks cannot run, and is never opened (§1, clarification 1).
pub enum Entry {
    File(String, Vec<u8>),
    Folder(String),
}

impl Entry {
    pub fn name(&self) -> &str {
        match self {
            Entry::File(n, _) | Entry::Folder(n) => n,
        }
    }
}

/// §8: the keys named in manifests 1 to 5, each with the SHA-256 the
/// highest-numbered of them gave it.
pub fn latest_before_cutover(manifests: &[Manifest]) -> BTreeMap<String, String> {
    let mut sorted: Vec<&Manifest> = manifests.iter().filter(|m| m.number < CUTOVER).collect();
    sorted.sort_by_key(|m| m.number);
    let mut out = BTreeMap::new();
    for m in sorted {
        for i in &m.items {
            out.insert(i.key.clone(), i.sha256.clone());
        }
    }
    out
}

/// §8: `G1` and `G2` for a valid set.
pub fn migration_codes(manifests: &[Manifest]) -> BTreeSet<&'static str> {
    let mut codes = BTreeSet::new();
    let before = latest_before_cutover(manifests);
    let Some(six) = manifests.iter().find(|m| m.number == CUTOVER) else {
        codes.insert("G1");
        return codes;
    };
    let six_keys: BTreeSet<&str> = six.items.iter().map(|i| i.key.as_str()).collect();
    let before_keys: BTreeSet<&str> = before.keys().map(String::as_str).collect();
    if six_keys != before_keys {
        codes.insert("G1");
    }
    for i in &six.items {
        if before.get(&i.key).is_some_and(|h| *h != i.sha256) {
            codes.insert("G2");
        }
    }
    codes
}

// ---------------------------------------------------------------------------
// §9, §10: approval and publication
// ---------------------------------------------------------------------------

/// A record's approval (§9).
#[derive(Clone, Debug, PartialEq)]
pub struct Approval {
    pub release: i64,
    pub date: String,
    pub rule: i64,
}

/// §9: the highest-numbered manifest naming the key decides; no fallback.
/// `Err("R2")` if none names it, `Err("R3")` if that one does not give both
/// of the record's fingerprints.
pub fn approve(key: &str, sha256: &str, sha3_512: &str, manifests: &[Manifest]) -> Result<Approval, &'static str> {
    let latest = manifests
        .iter()
        .filter(|m| m.names(key).is_some())
        .max_by_key(|m| m.number)
        .ok_or("R2")?;
    let it = latest.names(key).expect("named");
    if it.sha256 == sha256 && it.sha3_512.as_deref() == Some(sha3_512) {
        Ok(Approval {
            release: latest.number,
            date: latest.date.clone().unwrap_or_default(),
            rule: latest.rule,
        })
    } else {
        Err("R3")
    }
}

/// §10: the published set, in rounds from empty. `candidates` are the
/// approved records, each with its references.
pub fn publish(candidates: &[(String, Vec<String>)]) -> BTreeSet<String> {
    let mut set: BTreeSet<String> = BTreeSet::new();
    loop {
        let round: Vec<&String> = candidates
            .iter()
            .filter(|(k, refs)| !set.contains(k) && refs.iter().all(|r| set.contains(r)))
            .map(|(k, _)| k)
            .collect();
        if round.is_empty() {
            return set;
        }
        for k in round {
            set.insert(k.clone());
        }
    }
}

/// §11.4: the `approval` member a published record must carry.
pub fn approval_member(a: &Approval, sha256: &str, sha3_512: &str) -> Value {
    Value::Obj(vec![
        ("release".into(), Value::int(a.release)),
        ("date".into(), Value::str(&a.date)),
        ("rule".into(), Value::int(a.rule)),
        ("sha256".into(), Value::str(sha256)),
        ("sha3_512".into(), Value::str(sha3_512)),
    ])
}

/// One entry of the summary's `items` (§11.5).
pub struct SummaryItem {
    pub key: String,
    pub sha256: String,
    pub sha3_512: String,
    pub approval: Approval,
}

/// §11.5: `data/release.json`, derived from the manifests and the records.
/// `fingerprints_note` is the free text of its `fingerprints` member.
pub fn summary(manifests: &[Manifest], items: &[SummaryItem], fingerprints_note: &str) -> Value {
    let mut ms: Vec<&Manifest> = manifests.iter().collect();
    ms.sort_by_key(|m| m.number);
    let releases = ms
        .iter()
        .map(|m| {
            Value::Obj(vec![
                ("release".into(), Value::int(m.number)),
                ("date".into(), Value::str(m.date.as_deref().unwrap_or(""))),
                ("rule".into(), Value::int(m.rule)),
                ("manifest_sha256".into(), Value::str(&m.sha256)),
            ])
        })
        .collect();
    let mut sorted: Vec<&SummaryItem> = items.iter().collect();
    sorted.sort_by(|a, b| a.key.as_bytes().cmp(b.key.as_bytes()));
    let items = sorted
        .iter()
        .map(|i| {
            Value::Obj(vec![
                ("key".into(), Value::str(&i.key)),
                ("sha256".into(), Value::str(&i.sha256)),
                ("sha3_512".into(), Value::str(&i.sha3_512)),
                ("release".into(), Value::int(i.approval.release)),
                ("date".into(), Value::str(&i.approval.date)),
                ("rule".into(), Value::int(i.approval.rule)),
            ])
        })
        .collect();
    Value::Obj(vec![
        ("format".into(), Value::str(RELEASE_FORMAT)),
        ("fingerprints".into(), Value::str(fingerprints_note)),
        ("releases".into(), Value::Arr(releases)),
        ("items".into(), Value::Arr(items)),
    ])
}

/// Equality as JSON values: member order does not matter, array order does,
/// numbers must be integers (§2) of equal value.
pub fn same_value(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Null, Value::Null) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::Num(_), Value::Num(_)) => int(a).is_some() && int(a) == int(b),
        (Value::Arr(x), Value::Arr(y)) => x.len() == y.len() && x.iter().zip(y).all(|(p, q)| same_value(p, q)),
        (Value::Obj(x), Value::Obj(y)) => {
            x.len() == y.len()
                && x.iter().all(|(k, v)| y.iter().any(|(k2, v2)| k == k2 && same_value(v, v2)))
        }
        _ => false,
    }
}

/// §11.5: whether a summary is the one derived. Its `fingerprints` member
/// may be any string.
fn summary_ok(actual: &Value, expected: &Value) -> bool {
    let Some(o) = actual.as_obj() else { return false };
    if !o.iter().any(|(k, v)| k == "fingerprints" && v.as_str().is_some()) {
        return false;
    }
    let without = |v: &Value| match v {
        Value::Obj(o) => Value::Obj(o.iter().filter(|(k, _)| k != "fingerprints").cloned().collect()),
        x => x.clone(),
    };
    same_value(&without(actual), &without(expected))
}

// ---------------------------------------------------------------------------
// §12: the whole evaluation, in six stages, and its report
// ---------------------------------------------------------------------------

/// What the checker is given (§1, §12).
pub struct Input {
    pub works: Vec<u8>,
    pub release: Vec<u8>,
    pub entries: Vec<Entry>,
    /// File name → trusted SHA-256.
    pub trusted: BTreeMap<String, String>,
    pub edition: i64,
}

/// One manifest's line in the report.
pub struct ManifestLine {
    pub file: String,
    pub release: Option<i64>,
    pub rule: Option<i64>,
    pub sha256: Option<String>,
    pub valid: bool,
    pub codes: BTreeSet<&'static str>,
}

/// One record's line in the report.
pub struct RecordLine {
    pub group: &'static str,
    pub index: usize,
    pub key: Option<String>,
    pub approval: Option<Approval>,
    pub published: bool,
    pub codes: BTreeSet<&'static str>,
    /// The published form and fingerprints, for the build (not reported).
    pub form: Option<Value>,
    pub fingerprints: Option<(String, String)>,
}

pub struct Report {
    pub edition: i64,
    pub manifests: Vec<ManifestLine>,
    /// The files read as manifests, valid or not. Read by the build's wiring
    /// (specification §4), not by the report.
    #[allow(dead_code)]
    pub read: Vec<Manifest>,
    pub set_codes: BTreeSet<&'static str>,
    pub records: Vec<RecordLine>,
    pub summary_codes: BTreeSet<&'static str>,
    /// The summary §11.5 derives, when stage 5 ran. Read by the build's
    /// wiring (specification §4), not by the report.
    #[allow(dead_code)]
    pub expected_summary: Option<Value>,
}

impl Report {
    pub fn set_valid(&self) -> bool {
        self.manifests.iter().all(|m| m.valid) && self.set_codes.is_empty()
    }
    pub fn pass(&self) -> bool {
        self.manifests.iter().all(|m| m.codes.is_empty())
            && self.set_codes.is_empty()
            && self.records.iter().all(|r| r.codes.is_empty())
            && self.summary_codes.is_empty()
    }

    /// The JSON report (§12).
    pub fn to_json(&self) -> Value {
        let codes = |c: &BTreeSet<&'static str>| Value::Arr(c.iter().map(|x| Value::str(x)).collect());
        let opt_int = |x: Option<i64>| x.map(Value::int).unwrap_or(Value::Null);
        let manifests = self
            .manifests
            .iter()
            .map(|m| {
                Value::Obj(vec![
                    ("file".into(), Value::str(&m.file)),
                    ("release".into(), opt_int(m.release)),
                    ("rule".into(), opt_int(m.rule)),
                    ("sha256".into(), m.sha256.as_deref().map(Value::str).unwrap_or(Value::Null)),
                    ("valid".into(), Value::Bool(m.valid)),
                    ("codes".into(), codes(&m.codes)),
                ])
            })
            .collect();
        let records = self
            .records
            .iter()
            .map(|r| {
                Value::Obj(vec![
                    ("group".into(), Value::str(r.group)),
                    ("index".into(), Value::int(r.index as i64)),
                    ("key".into(), r.key.as_deref().map(Value::str).unwrap_or(Value::Null)),
                    ("approved".into(), Value::Bool(r.approval.is_some())),
                    ("release".into(), opt_int(r.approval.as_ref().map(|a| a.release))),
                    ("rule".into(), opt_int(r.approval.as_ref().map(|a| a.rule))),
                    ("published".into(), Value::Bool(r.published)),
                    ("codes".into(), codes(&r.codes)),
                ])
            })
            .collect();
        Value::Obj(vec![
            ("rules".into(), Value::int(2)),
            ("expected_edition".into(), Value::int(self.edition)),
            ("result".into(), Value::str(if self.pass() { "pass" } else { "fail" })),
            ("manifests".into(), Value::Arr(manifests)),
            (
                "set".into(),
                Value::Obj(vec![
                    ("valid".into(), Value::Bool(self.set_valid())),
                    ("codes".into(), codes(&self.set_codes)),
                ]),
            ),
            ("records".into(), Value::Arr(records)),
            (
                "summary".into(),
                Value::Obj(vec![
                    ("valid".into(), Value::Bool(self.summary_codes.is_empty())),
                    ("codes".into(), codes(&self.summary_codes)),
                ]),
            ),
        ])
    }
}

/// The six stages of §12, in order. `Err` is exit status 2: a JSON file
/// nested too deeply to be judged (clarification 1).
pub fn evaluate(input: &Input) -> Result<Report, String> {
    // Stage 1: each manifest.
    let mut entries: Vec<&Entry> = input.entries.iter().collect();
    entries.sort_by(|a, b| a.name().as_bytes().cmp(b.name().as_bytes()));
    let mut lines = Vec::new();
    let mut read: Vec<Manifest> = Vec::new();
    let mut set_codes: BTreeSet<&'static str> = BTreeSet::new();
    for e in &entries {
        match (e, manifest_number(e.name())) {
            (Entry::File(name, bytes), Some(n)) => {
                let m = read_manifest(name, n, bytes, input.trusted.get(name).map(String::as_str))
                    .map_err(|_| format!("releases/{name} is nested deeper than 128 containers: not judged (clarification 1)"))?;
                lines.push(ManifestLine {
                    file: name.clone(),
                    release: Some(n),
                    rule: Some(m.rule),
                    sha256: Some(m.sha256.clone()),
                    valid: m.valid(),
                    codes: m.codes.clone(),
                });
                read.push(m);
            }
            (entry, _) => {
                set_codes.insert("S1");
                lines.push(ManifestLine {
                    file: entry.name().to_string(),
                    release: None,
                    rule: None,
                    sha256: match entry {
                        Entry::File(_, b) => Some(crate::sha256::hex(b)),
                        Entry::Folder(_) => None,
                    },
                    valid: false,
                    codes: BTreeSet::new(),
                });
            }
        }
    }

    // Stage 2: the set.
    let numbers: BTreeSet<i64> = read.iter().map(|m| m.number).collect();
    let n = numbers.iter().max().copied().unwrap_or(0);
    if numbers.is_empty() || numbers != (1..=n).collect() {
        set_codes.insert("S1");
    }
    let by_number: BTreeMap<i64, &Manifest> = read.iter().map(|m| (m.number, m)).collect();
    for k in 2..=n {
        if let (Some(a), Some(b)) = (by_number.get(&(k - 1)), by_number.get(&k)) {
            if let (Some(da), Some(db)) = (&a.date, &b.date) {
                if db < da {
                    set_codes.insert("S2");
                }
            }
        }
    }
    if n != input.edition || n < CUTOVER {
        set_codes.insert("S3");
    }
    if input.trusted.keys().any(|name| !read.iter().any(|m| &m.file == name)) {
        set_codes.insert("T1");
    }
    let set_ok_2 = read.iter().all(Manifest::valid) && lines.iter().all(|l| l.release.is_some()) && set_codes.is_empty();

    // Stage 3: the catalogue.
    let mut summary_codes: BTreeSet<&'static str> = BTreeSet::new();
    let works = read_json(&input.works)
        .map_err(|_| "docs/works.json is nested deeper than 128 containers: not judged (clarification 1)".to_string())?;
    let release = read_json(&input.release)
        .map_err(|_| "data/release.json is nested deeper than 128 containers: not judged (clarification 1)".to_string())?;
    if works.is_none() {
        summary_codes.insert("J1");
    }
    if release.is_none() {
        summary_codes.insert("J1");
    }
    let mut catalogue: Option<Vec<(&'static str, usize, &Value)>> = None;
    if let Some(w) = &works {
        let arrays_ok = w.as_obj().is_some() && GROUPS.iter().all(|g| w.get(g).and_then(Value::as_arr).is_some());
        if !arrays_ok || w.get("format").and_then(Value::as_str) != Some(WORKS_FORMAT) {
            summary_codes.insert("A2");
        }
        if arrays_ok {
            let mut c = Vec::new();
            for g in GROUPS {
                for (i, r) in w.get(g).and_then(Value::as_arr).unwrap_or(&[]).iter().enumerate() {
                    c.push((g, i, r));
                }
            }
            catalogue = Some(c);
        }
    }
    let mut records: Vec<RecordLine> = Vec::new();
    let mut valid: Vec<bool> = Vec::new();
    if let Some(c) = &catalogue {
        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        for (_, _, r) in c {
            if let Some(k) = r.get("key").and_then(Value::as_str).filter(|_| r.as_obj().is_some()) {
                *counts.entry(k).or_default() += 1;
            }
        }
        for (g, i, r) in c {
            let key = r.as_obj().and(r.get("key")).and_then(Value::as_str).map(str::to_string);
            let ok = record_shape_ok(g, r) && key.as_deref().is_some_and(|k| counts.get(k) == Some(&1));
            let mut codes = BTreeSet::new();
            let (form, fps) = if ok {
                let f = published_form(r);
                let fp = fingerprints(&f);
                (Some(f), Some(fp))
            } else {
                codes.insert("R1");
                (None, None)
            };
            valid.push(ok);
            records.push(RecordLine {
                group: g,
                index: *i,
                key,
                approval: None,
                published: false,
                codes,
                form,
                fingerprints: fps,
            });
        }
    }

    // Stage 4: the migration and continuity.
    let mut stage4_clean = false;
    if set_ok_2 {
        let g = migration_codes(&read);
        set_codes.extend(g);
        if let Some(c) = &catalogue {
            let keys: BTreeSet<&str> = c
                .iter()
                .filter_map(|(_, _, r)| r.as_obj().and(r.get("key")).and_then(Value::as_str))
                .collect();
            if read.iter().flat_map(|m| &m.items).any(|i| !keys.contains(i.key.as_str())) {
                set_codes.insert("K1");
            }
        }
        stage4_clean = set_codes.is_empty();
    }

    // Stage 5: approval and publication.
    let mut expected_summary = None;
    let stage5 = stage4_clean && catalogue.is_some();
    if stage5 {
        let mut candidates = Vec::new();
        for r in records.iter_mut() {
            let (Some(form), Some((h2, h3)), Some(key)) = (&r.form, &r.fingerprints, &r.key) else {
                continue;
            };
            match approve(key, h2, h3, &read) {
                Ok(a) => {
                    r.approval = Some(a);
                    candidates.push((key.clone(), references(form)));
                }
                Err(code) => {
                    r.codes.insert(code);
                }
            }
        }
        let published = publish(&candidates);
        let c = catalogue.as_ref().expect("read");
        for (r, (_, _, raw)) in records.iter_mut().zip(c.iter()) {
            let (Some(a), Some((h2, h3))) = (&r.approval, &r.fingerprints) else {
                continue;
            };
            r.published = published.contains(r.key.as_deref().unwrap_or(""));
            if !r.published {
                r.codes.insert("R4");
            }
            let wanted = approval_member(a, h2, h3);
            if !raw.get("approval").is_some_and(|x| same_value(x, &wanted)) {
                r.codes.insert("A1");
            }
        }
        // Stage 6: the summary.
        let all_approved = records.iter().all(|r| r.approval.is_some()) && valid.iter().all(|v| *v);
        if all_approved {
            let items: Vec<SummaryItem> = records
                .iter()
                .map(|r| {
                    let (h2, h3) = r.fingerprints.clone().expect("valid");
                    SummaryItem {
                        key: r.key.clone().expect("valid"),
                        sha256: h2,
                        sha3_512: h3,
                        approval: r.approval.clone().expect("approved"),
                    }
                })
                .collect();
            let expected = summary(&read, &items, "");
            if let Some(actual) = &release {
                if !summary_ok(actual, &expected) {
                    summary_codes.insert("A3");
                }
            }
            expected_summary = Some(expected);
        }
    } else {
        for (r, ok) in records.iter_mut().zip(&valid) {
            if *ok {
                r.codes.insert("U1");
            }
        }
    }
    if expected_summary.is_none() && release.is_some() {
        summary_codes.insert("U1");
    }
    Ok(Report {
        edition: input.edition,
        manifests: lines,
        read,
        set_codes,
        records,
        summary_codes,
        expected_summary,
    })
}

/// The exit-2 report (§12).
pub fn error_report(reason: &str) -> Value {
    Value::Obj(vec![
        ("rules".into(), Value::int(2)),
        ("result".into(), Value::str("error")),
        ("error".into(), Value::str(reason)),
    ])
}

// ---------------------------------------------------------------------------
// The command: `site approvals --package DIR --edition N [--trusted-manifests FILE]`
// ---------------------------------------------------------------------------

/// The arguments of §12, read exactly.
pub fn parse_args(args: &[String]) -> Result<(String, i64, Option<String>), String> {
    let mut package = None;
    let mut edition = None;
    let mut trusted = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        let value = args.get(i + 1).ok_or_else(|| format!("{flag} needs a value"))?;
        let slot = match flag {
            "--package" => &mut package,
            "--edition" => &mut edition,
            "--trusted-manifests" => &mut trusted,
            other => return Err(format!("unknown argument {other}")),
        };
        if slot.is_some() {
            return Err(format!("{flag} given twice"));
        }
        *slot = Some(value.clone());
        i += 2;
    }
    let package = package.ok_or("--package is required")?;
    let edition_text = edition.ok_or("--edition is required")?;
    let ok = !edition_text.is_empty()
        && edition_text.len() <= 4
        && edition_text.bytes().all(|c| c.is_ascii_digit())
        && !edition_text.starts_with('0');
    if !ok {
        return Err("--edition must be a whole number from 1 to 9999, with no sign or leading zero".into());
    }
    Ok((package, edition_text.parse().expect("digits"), trusted))
}

/// The trusted-manifests file (§12): every line 64 lowercase hex digits,
/// two spaces, `NNNN.json`, a line feed; no blank lines, no name twice.
pub fn parse_trusted(bytes: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the trusted-manifests file is not UTF-8".to_string())?;
    let mut out = BTreeMap::new();
    if text.is_empty() {
        return Ok(out);
    }
    let body = text
        .strip_suffix('\n')
        .ok_or("the trusted-manifests file must end with a line feed")?;
    for line in body.split('\n') {
        let ok = line.len() == 75
            && line.is_ascii()
            && is_hex(&line[..64], 64)
            && &line[64..66] == "  "
            && manifest_number(&line[66..]).is_some();
        if !ok {
            return Err(format!("malformed line in the trusted-manifests file: {line:?}"));
        }
        if out.insert(line[66..].to_string(), line[..64].to_string()).is_some() {
            return Err(format!("{} appears twice in the trusted-manifests file", &line[66..]));
        }
    }
    Ok(out)
}

/// A package's bytes, as `evaluate` reads them: works.json, release.json
/// and the entries of `releases/`.
pub type PackageBytes = (Vec<u8>, Vec<u8>, Vec<Entry>);

/// Reads a package folder for `evaluate`. Any `Err` is exit status 2.
pub fn read_package(dir: &std::path::Path) -> Result<PackageBytes, String> {
    use std::fs;
    // DIR itself is named by whoever runs the checker, and may be a link.
    if !dir.is_dir() {
        return Err(format!("{} is not a folder", dir.display()));
    }
    // The package's own paths are taken as they are, never followed through
    // a link (§1, clarification 1).
    let kind = |rel: &str| fs::symlink_metadata(dir.join(rel)).map(|m| m.file_type());
    let not_a_link = |rel: &str| -> Result<(), String> {
        match kind(rel) {
            Ok(k) if k.is_symlink() => Err(format!(
                "{rel} is a symbolic link; a package's own paths are not followed (clarification 1)"
            )),
            _ => Ok(()),
        }
    };
    for folder in ["docs", "data", "releases"] {
        not_a_link(folder)?;
    }
    let file = |rel: &str| -> Result<Vec<u8>, String> {
        not_a_link(rel)?;
        match kind(rel) {
            Ok(k) if k.is_file() => fs::read(dir.join(rel)).map_err(|e| format!("cannot read {rel}: {e}")),
            _ => Err(format!("{rel} is missing or not a regular file")),
        }
    };
    let works = file("docs/works.json")?;
    let release = file("data/release.json")?;
    if !kind("releases").is_ok_and(|k| k.is_dir()) {
        return Err("releases/ is missing or not a folder".into());
    }
    let mut entries = Vec::new();
    for e in fs::read_dir(dir.join("releases")).map_err(|e| format!("cannot read releases/: {e}"))? {
        let e = e.map_err(|e| format!("cannot read releases/: {e}"))?;
        let name = e
            .file_name()
            .into_string()
            .map_err(|_| "an entry in releases/ has a name that is not valid UTF-8".to_string())?;
        // The entry's own kind, not what a link points to; nothing but a
        // regular file is ever opened.
        let k = e.file_type().map_err(|err| format!("cannot read releases/{name}: {err}"))?;
        if k.is_symlink() {
            return Err(format!(
                "releases/{name} is a symbolic link; a package's own paths are not followed (clarification 1)"
            ));
        } else if k.is_dir() {
            entries.push(Entry::Folder(name));
        } else if k.is_file() {
            let bytes = fs::read(e.path()).map_err(|err| format!("cannot read releases/{name}: {err}"))?;
            entries.push(Entry::File(name, bytes));
        } else {
            return Err(format!(
                "releases/{name} is neither a regular file nor a folder; it is not opened (clarification 1)"
            ));
        }
    }
    Ok((works, release, entries))
}

/// `site approvals`: prints the JSON report, returns the exit status.
pub fn command(args: &[String]) -> u8 {
    let run = || -> Result<Report, String> {
        let (package, edition, trusted) = parse_args(args)?;
        let trusted = match trusted {
            Some(path) => parse_trusted(&std::fs::read(&path).map_err(|e| format!("cannot read {path}: {e}"))?)?,
            None => BTreeMap::new(),
        };
        let (works, release, entries) = read_package(std::path::Path::new(&package))?;
        evaluate(&Input {
            works,
            release,
            entries,
            trusted,
            edition,
        })
    };
    match run() {
        Ok(report) => {
            println!("{}", json::pretty(&report.to_json()).trim_end());
            let codes: BTreeSet<&str> = report
                .manifests
                .iter()
                .flat_map(|m| m.codes.iter().copied())
                .chain(report.set_codes.iter().copied())
                .chain(report.records.iter().flat_map(|r| r.codes.iter().copied()))
                .chain(report.summary_codes.iter().copied())
                .collect();
            let published = report.records.iter().filter(|r| r.published).count();
            eprintln!(
                "approval rules version 2: {} for edition {}; {} manifests, {} records, {} published{}",
                if report.pass() { "PASS" } else { "FAIL" },
                report.edition,
                report.manifests.len(),
                report.records.len(),
                published,
                if codes.is_empty() {
                    String::new()
                } else {
                    format!("; codes: {}", codes.into_iter().collect::<Vec<_>>().join(", "))
                }
            );
            if report.pass() {
                0
            } else {
                1
            }
        }
        Err(reason) => {
            println!("{}", json::pretty(&error_report(&reason)).trim_end());
            eprintln!("approval rules version 2: could not run: {reason}");
            2
        }
    }
}

#[cfg(test)]
#[path = "tests/rules_tests.rs"]
mod tests;
