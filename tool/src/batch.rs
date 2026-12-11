//! Checks a research batch before it is reviewed or integrated.
//!
//!   site batch DIR
//!
//! DIR holds one batch: records.json (the envelope below), notes.md,
//! sources.md, and, once the batch is finalized, SHA256SUMS listing those
//! three files. The check merges the batch into a copy of the current data
//! file and runs the same strict validation as the build, then says what
//! the batch adds or changes, what it proposes that only the owner can
//! decide, and which records could not yet go into a release, and why.
//! It changes nothing.
//!
//! The envelope (SPEC.md, "Research batches"):
//!
//!   { "format": "demarpitman.ai research batch", "version": 1,
//!     "role": "research-a" | "research-b", "batch": "001",
//!     "prepared_against": "<the 40-character commit it was prepared against:
//!                           main, or the owner-authorized checkpoint until main holds it>",
//!     "vocabulary":  { facet: [ {id, label}, ... ] },   optional; new terms are proposals
//!     "collections": [ collection, ... ],               optional; existing collections only
//!     "works":       [ work, ... ],                     optional
//!     "events":      [ event, ... ],                    optional
//!     "relations":   [ relation, ... ] }                optional
//!
//! Records are complete, in the shapes of the data file. Any `*note` field is
//! allowed anywhere and never published.

use crate::approval;
use crate::data::{self, Mode, ALL_FACETS};
use crate::json::{self, Value};
use crate::sha256;
use crate::verify;
use std::fs;
use std::path::Path;

pub const FORMAT: &str = "demarpitman.ai research batch";
const LISTS: [&str; 4] = ["collections", "works", "events", "relations"];

pub struct Report {
    pub name: String,
    /// The commit the batch says it was prepared against.
    pub prepared_against: String,
    pub finalized: bool,
    pub changes: Vec<String>,
    pub for_owner: Vec<String>,
    pub waiting: Vec<String>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

fn id_of(v: &Value) -> String {
    v.get("id")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string()
}

/// Checks the envelope; returns the batch's name ("research-a/001").
fn envelope(b: &Value, errors: &mut Vec<String>) -> String {
    let Some(o) = b.as_obj() else {
        errors.push("records.json should be one JSON object (the batch envelope)".into());
        return String::new();
    };
    let allowed = [
        "format",
        "version",
        "role",
        "batch",
        "prepared_against",
        "vocabulary",
        "collections",
        "works",
        "events",
        "relations",
    ];
    for (k, _) in o {
        if !allowed.contains(&k.as_str()) && !k.ends_with("note") {
            errors.push(format!("unknown field \"{k}\" in the envelope"));
        }
    }
    let text = |k: &str| b.get(k).and_then(|x| x.as_str()).unwrap_or("");
    if text("format") != FORMAT {
        errors.push(format!("\"format\" should be \"{FORMAT}\""));
    }
    if b.get("version").and_then(|x| x.as_int()) != Some(1) {
        errors.push("\"version\" should be 1".into());
    }
    let role = text("role");
    if role != "research-a" && role != "research-b" {
        errors.push("\"role\" should be \"research-a\" or \"research-b\"".into());
    }
    let batch = text("batch");
    if batch.len() != 3 || !batch.bytes().all(|c| c.is_ascii_digit()) {
        errors.push("\"batch\" should be three digits, such as \"001\"".into());
    }
    let base = text("prepared_against");
    if base.len() != 40 || !base.bytes().all(|c| c.is_ascii_hexdigit()) {
        errors.push(
            "\"prepared_against\" should be the full 40-character commit the batch was prepared against (main, or the owner-authorized checkpoint)"
                .into(),
        );
    }
    for k in LISTS {
        if let Some(x) = b.get(k) {
            if x.as_arr().is_none() {
                errors.push(format!("\"{k}\" should be a list"));
            }
        }
    }
    if let Some(v) = b.get("vocabulary") {
        match v.as_obj() {
            Some(facets) => {
                for (f, terms) in facets {
                    if !ALL_FACETS.contains(&f.as_str()) {
                        errors.push(format!("vocabulary: \"{f}\" is not a facet"));
                    } else if terms.as_arr().is_none() {
                        errors.push(format!("vocabulary.{f} should be a list of terms"));
                    }
                }
            }
            None => errors.push("\"vocabulary\" should be an object of facets".into()),
        }
    }
    format!("{role}/{batch}")
}

/// Checks SHA256SUMS, if present: every listed file matches, and the three
/// batch files are all listed. Returns whether the batch is finalized.
fn sums(dir: &Path, errors: &mut Vec<String>, warnings: &mut Vec<String>) -> bool {
    for f in ["notes.md", "sources.md"] {
        if !dir.join(f).exists() {
            warnings.push(format!("{f} is missing"));
        }
    }
    let Ok(text) = fs::read_to_string(dir.join("SHA256SUMS")) else {
        return false;
    };
    let list = match verify::parse_sums(&text) {
        Ok(l) => l,
        Err(e) => {
            errors.push(e);
            return false;
        }
    };
    let mut ok = true;
    for (hash, path) in &list {
        match fs::read(dir.join(path)) {
            Ok(b) if sha256::hex(&b) == *hash => {}
            Ok(_) => {
                errors.push(format!("{path} has changed since SHA256SUMS was written"));
                ok = false;
            }
            Err(_) => {
                errors.push(format!("{path} is listed in SHA256SUMS but missing"));
                ok = false;
            }
        }
    }
    for f in ["records.json", "notes.md", "sources.md"] {
        if !list.iter().any(|(_, p)| p == f) {
            errors.push(format!("SHA256SUMS should list {f}"));
            ok = false;
        }
    }
    ok
}

/// Checks a batch against the current data file (as JSON).
pub fn check(dir: &Path, current: &Value) -> Report {
    let mut r = Report {
        name: String::new(),
        prepared_against: String::new(),
        finalized: false,
        changes: vec![],
        for_owner: vec![],
        waiting: vec![],
        warnings: vec![],
        errors: vec![],
    };
    let batch = match fs::read_to_string(dir.join("records.json")) {
        Ok(t) => match json::parse(&t) {
            Ok(v) => v,
            Err(e) => {
                r.errors.push(format!("records.json, {e}"));
                return r;
            }
        },
        Err(e) => {
            r.errors.push(format!("cannot read records.json: {e}"));
            return r;
        }
    };
    r.name = envelope(&batch, &mut r.errors);
    r.prepared_against = batch
        .get("prepared_against")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .to_string();
    r.finalized = sums(dir, &mut r.errors, &mut r.warnings);
    if !r.errors.is_empty() {
        return r;
    }

    // Merge the batch into a copy of the current data.
    let mut merged = current.clone();
    let mut keys: Vec<String> = Vec::new();
    let Value::Obj(top) = &mut merged else {
        r.errors
            .push("the current data file is not an object".into());
        return r;
    };
    if let Some(Value::Obj(facets)) = batch.get("vocabulary") {
        let Some((_, Value::Obj(vocab))) = top.iter_mut().find(|(k, _)| k == "vocabulary") else {
            r.errors
                .push("the current data file has no vocabulary".into());
            return r;
        };
        for (f, terms) in facets {
            let Some((_, Value::Arr(list))) = vocab.iter_mut().find(|(k, _)| k == f) else {
                continue;
            };
            for t in terms.as_arr().unwrap_or(&[]) {
                let id = id_of(t);
                let label = t.get("label").and_then(|x| x.as_str()).unwrap_or("");
                match list.iter().position(|x| id_of(x) == id) {
                    Some(i) => {
                        let old = list[i].get("label").and_then(|x| x.as_str()).unwrap_or("");
                        if old != label {
                            r.for_owner.push(format!(
                                "relabels term {f}:{id} from \"{old}\" to \"{label}\""
                            ));
                            list[i] = t.clone();
                        }
                    }
                    None => {
                        let what = if f == "lifecycle" {
                            "proposes a new lifecycle stage"
                        } else {
                            "proposes a new term"
                        };
                        r.for_owner.push(format!("{what} {f}:{id} (\"{label}\")"));
                        list.push(t.clone());
                    }
                }
                keys.push(format!("term:{f}:{id}"));
            }
        }
    }
    for list_name in LISTS {
        let Some(items) = batch.get(list_name).and_then(|x| x.as_arr()) else {
            continue;
        };
        let Some((_, Value::Arr(list))) = top.iter_mut().find(|(k, _)| k == list_name) else {
            r.errors
                .push(format!("the current data file has no {list_name}"));
            continue;
        };
        let kind = list_name.trim_end_matches('s');
        let kind = if kind == "relation" { "relation" } else { kind };
        for item in items {
            let id = id_of(item);
            match list.iter().position(|x| id_of(x) == id) {
                Some(i) => {
                    list[i] = item.clone();
                    r.changes.push(format!("updates {kind}:{id}"));
                }
                None if list_name == "collections" => r.errors.push(format!(
                    "collection \"{id}\" does not exist; new collections are the owner's decision"
                )),
                None => {
                    list.push(item.clone());
                    r.changes.push(format!("adds {kind}:{id}"));
                }
            }
            keys.push(format!("{kind}:{id}"));
        }
    }
    if !r.errors.is_empty() {
        return r;
    }

    // The same strict validation as the build.
    let loaded = match data::read(&merged, Mode::Dev) {
        Ok(l) => l,
        Err(e) => {
            r.errors = e;
            return r;
        }
    };
    let ids: Vec<String> = keys
        .iter()
        .map(|k| k.rsplit(':').next().unwrap_or("").to_string())
        .collect();
    r.warnings.extend(loaded.warnings.into_iter().filter(|w| {
        ids.iter()
            .any(|id| !id.is_empty() && w.contains(id.as_str()))
    }));
    let units = approval::units(&loaded.data, &[]);
    let (_, waiting) = approval::propose(&units, Some(&keys));
    r.waiting = waiting;
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    fn current() -> Value {
        json::parse(
            r#"{"vocabulary":{"lifecycle":[{"id":"live","label":"Live"}]},"collections":[{"id":"c"}],"works":[{"id":"w"}],"events":[],"relations":[]}"#,
        )
        .unwrap()
    }

    fn batch(dir: &Path, body: &str) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join("records.json"), body).unwrap();
    }

    #[test]
    fn the_envelope_is_exact() {
        let dir = std::env::temp_dir().join(format!("site-batch-test-{}", std::process::id()));
        batch(
            &dir,
            r#"{"format":"something else","version":2,"role":"research-c","batch":"1","prepared_against":"abc","extra":1}"#,
        );
        let r = check(&dir, &current());
        for want in [
            "\"format\"",
            "\"version\"",
            "\"role\"",
            "\"batch\"",
            "prepared_against",
            "unknown field \"extra\"",
        ] {
            assert!(
                r.errors.iter().any(|e| e.contains(want)),
                "{want}: {:?}",
                r.errors
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn new_collections_and_changed_files_are_caught() {
        let dir = std::env::temp_dir().join(format!("site-batch-test2-{}", std::process::id()));
        let head = format!(
            r#""format":"{FORMAT}","version":1,"role":"research-a","batch":"001","prepared_against":"{}""#,
            "a".repeat(40)
        );
        batch(
            &dir,
            &format!(r#"{{{head},"collections":[{{"id":"new-org"}}]}}"#),
        );
        let r = check(&dir, &current());
        assert!(
            r.errors.iter().any(|e| e.contains("new collections")),
            "{:?}",
            r.errors
        );
        // a finalized batch whose records changed after its fingerprints were written
        fs::write(dir.join("notes.md"), "notes").unwrap();
        fs::write(dir.join("sources.md"), "sources").unwrap();
        let sums = format!(
            "{}  records.json\n{}  notes.md\n{}  sources.md\n",
            sha256::hex(b"old"),
            sha256::hex(b"notes"),
            sha256::hex(b"sources")
        );
        fs::write(dir.join("SHA256SUMS"), sums).unwrap();
        let r = check(&dir, &current());
        assert!(
            r.errors
                .iter()
                .any(|e| e.contains("records.json has changed")),
            "{:?}",
            r.errors
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
