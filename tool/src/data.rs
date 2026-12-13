//! The data file, schema 3, read into typed records and checked. Every rule
//! written in SPEC.md under "Data" is enforced here. All problems
//! are collected and reported together, each with the place it was found.
//!
//! Two modes: `Dev` reads the full private data file; `Public` reads the
//! approved projection published in the public repository, which leaves out
//! internal fields (sources, notes, placeholders) and may omit sections that
//! were not approved.

use crate::dates::{self, Precision, When};
use crate::json::Value;

/// Facets that classify works and collections. Term ids must be unique across these.
pub const CLASS_FACETS: &[&str] = &["domain", "concept", "technology", "platform", "methodology"];
/// Every vocabulary list, including the fixed lists used by fields.
pub const ALL_FACETS: &[&str] = &[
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Dev,
    Public,
}

pub struct Data {
    pub lang: String,
    pub site: Site,
    pub person: Person,
    pub vocab: Vec<Facet>,
    pub collections: Vec<Collection>,
    pub works: Vec<Work>,
    pub events: Vec<Event>,
    pub relations: Vec<Relation>,
    pub how: How,
    pub about: Option<About>,
    pub ui: Interface,
    /// Open questions (0165): internal, read only from the working data,
    /// never published. Each concerns a record and has a disposition.
    pub questions: Vec<Question>,
}

/// A question left open about a record (0165), kept as data so that every
/// check lists it. Only a "blocking" one stops a release.
pub struct Question {
    pub id: String,
    pub about: String,
    pub question: String,
    pub disposition: String,
}

/// A work's licence, as read in its licence files (0165): one of these.
/// Internal: it never changes a record's published form or fingerprint.
pub const LICENCE_STATES: [&str; 6] = [
    "open",
    "public-unlicensed",
    "private",
    "mixed",
    "unchecked",
    "not-applicable",
];
/// The kinds of work whose licence must be stated (0165); writing need not.
fn needs_licence(kind: &str) -> bool {
    !matches!(kind, "essay" | "paper")
}

/// What a licence's `checked` says (F4, F4a): a calendar date (YYYY-MM-DD),
/// a comma, then what was read. It is read character by character, never
/// cut at a byte position, so no text can stop the program: every fault is
/// an ordinary validation error, given back as the reason. What was read is
/// required but has no minimum length: a few words can say it.
pub fn parse_checked(s: &str) -> Result<(When, &str), String> {
    if let Some(c) = s.chars().find(|c| c.is_control() || *c == '\u{FFFD}') {
        return Err(format!(
            "contains U+{:04X}, a control or replacement character; write it as plain text",
            c as u32
        ));
    }
    let Some((day, what)) = s.split_once(',') else {
        return Err(
            "has no comma after the date: write the date, a comma, then what was read".into(),
        );
    };
    let day = day.trim();
    let Some(when) = dates::parse_day(day) else {
        return Err(format!(
            "does not start with a calendar date in the form YYYY-MM-DD (\"{day}\")"
        ));
    };
    let what = what.trim();
    if !what.chars().any(char::is_alphanumeric) {
        return Err("says nothing after the date about what was read".into());
    }
    Ok((when, what))
}

pub struct Facet {
    pub name: String,
    pub terms: Vec<Term>,
}

pub struct Term {
    pub id: String,
    pub label: String,
}

pub struct Site {
    pub url: String,
    pub source: String,
    pub years_from: i32,
    pub log_shown: usize,
    pub chains: Vec<Chain>,
}

pub struct Chain {
    pub id: String,
    pub explorer: String,
}

pub struct Person {
    pub name: String,
    pub statement: Vec<String>,
    pub based_in: Option<String>,
    pub email: Option<String>,
    pub linkedin: Option<String>,
    pub github: Option<String>,
    /// The owner's X (formerly Twitter) profile (0164).
    pub x: Option<String>,
}

/// Classifications: (facet, term ids), in the order given.
pub type Classes = Vec<(String, Vec<String>)>;

#[derive(Clone)]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub line: String,
    pub since: i64,
    pub classes: Classes,
    /// At most three of its own classes, shown on the closed folder row.
    pub featured: Vec<String>,
    pub quiet_line: Option<String>,
}

#[derive(Clone)]
pub struct Link {
    pub label: String,
    pub text: Option<String>,
    pub url: Option<String>,
}

#[derive(Clone)]
pub struct Work {
    pub id: String,
    pub kind: String,
    pub lang: String,
    pub collections: Vec<String>,
    pub title: String,
    pub description: Option<String>,
    /// One line under the title in a folder: what the work is. Optional;
    /// part of the work's approved words. The description is the fuller
    /// account, on the work's own page.
    pub summary: Option<String>,
    pub lifecycle: Option<String>,
    pub classes: Classes,
    pub featured: Vec<String>,
    pub links: Vec<Link>,
    pub credits: Option<String>,
}

/// A verification receipt: who checked what, how, and with what result.
/// Published with its evidence. Restricted provenance goes in a `*note`
/// field, which is never published.
#[derive(Clone)]
pub struct Check {
    pub date: String,
    /// From vocabulary.check_method: ran it, inspected it, reproduced it,
    /// read a dated record, a document says so, or someone reports it.
    pub method: String,
    pub how: String,
    pub scope: Option<String>,
    pub result: Option<String>,
}

#[derive(Clone)]
pub struct Evidence {
    pub kind: String,
    pub label: Option<String>,
    pub url: Option<String>,
    pub chain: Option<String>,
    pub address: Option<String>,
    pub target: Option<String>,
    pub check: Option<Check>,
}

#[derive(Clone)]
pub struct Event {
    pub id: String,
    pub work: Option<String>,
    pub collection: Option<String>,
    pub date: Option<String>,
    pub precision: Precision,
    pub when: Option<When>,
    pub kind: String,
    pub label: Option<String>,
    pub text: String,
    pub evidence: Vec<Evidence>,
    /// "owner": a statement by the owner, approved as his own and shown as
    /// such, rather than an independently checkable event.
    pub attested_by: Option<String>,
    /// The time of day, in UTC as "HH:MM", where the evidence gives it (as a
    /// release's merge does). Only with a day's precision. It orders entries
    /// of the same day; absent, a record's published form is unchanged (0163).
    pub time: Option<String>,
}

/// Newest first, the one order of dated entries everywhere they are listed
/// (0163): by date; on the same day, by time where it is known, entries with
/// a time first; then by id. The id only makes the order fixed. It does not
/// claim which of two entries of the same day happened first, and neither does
/// the place an entry has in the data file.
pub fn newest_first(a: &Event, b: &Event) -> std::cmp::Ordering {
    (b.when, &b.time)
        .cmp(&(a.when, &a.time))
        .then_with(|| a.id.cmp(&b.id))
}

fn is_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b[..2].iter().chain(&b[3..]).all(u8::is_ascii_digit)
        && s[..2] < *"24"
        && s[3..] < *"60"
}

pub struct Relation {
    pub id: String,
    pub source: String,
    pub rtype: String,
    pub target: String,
    pub note: Option<String>,
}

/// How I build (0097, 0098): an introduction, the titled principles, and an
/// optional diagram whose words and relationships are part of the same
/// record, `section:how`, approved and fingerprinted as one.
#[derive(Default)]
pub struct How {
    pub intro: Vec<String>,
    pub principles: Vec<Principle>,
    pub diagram: Option<Diagram>,
}

impl How {
    pub fn is_empty(&self) -> bool {
        self.principles.is_empty()
    }
}

pub struct Principle {
    pub title: String,
    pub text: String,
}

/// A vertical sequence of steps, with return paths drawn beside it.
pub struct Diagram {
    pub caption: String,
    pub steps: Vec<Step>,
    pub returns: Vec<Return>,
}

pub struct Step {
    pub title: String,
    pub detail: String,
}

/// A return path, from a later step back to an earlier one (1-based).
pub struct Return {
    pub from: usize,
    pub to: usize,
    pub label: Option<String>,
}

/// What fits a step's box on a 320-pixel phone (measured, 0098).
pub const STEP_TITLE_MAX: usize = 30;
pub const STEP_DETAIL_MAX: usize = 36;
pub const RETURNS_MAX: usize = 3;

pub struct About {
    pub paragraphs: Vec<String>,
    /// The background, as rows that open like a folder's works (0058):
    /// fellowships, work in schools, education and the like.
    pub sections: Vec<AboutSection>,
}

/// One row of the About tree: a title, a one-line summary, and dated
/// entries, newest first. An entry may link to where it can be checked.
pub struct AboutSection {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub entries: Vec<AboutEntry>,
}

/// One dated entry in an About section (0061), stacked when shown: the
/// date; the organisation, with the platform it was on; its title (a role,
/// a fellowship, a degree, a course); a sentence more; and a link.
pub struct AboutEntry {
    pub when: String,
    pub org: Option<String>,
    pub via: Option<String>,
    pub title: String,
    pub detail: Option<String>,
    pub url: Option<String>,
}

/// Every label and fixed line on the page. All keys are required.
pub struct Interface {
    pub items: Vec<(String, String)>,
}

/// A guide, not a limit: past this, a summary usually runs beyond two lines
/// on a phone. The build warns; it never shortens anything.
pub const SUMMARY_AIM: usize = 90;

pub const INTERFACE_KEYS: &[&str] = &[
    "theme",
    "theme_day",
    "theme_night",
    "stage",
    "owner_stated",
    "checked",
    "collections_heading",
    "documents_heading",
    "latest",
    "independent",
    "work_one",
    "work_many",
    "entry_one",
    "entry_many",
    "piece_one",
    "piece_many",
    "principle_one",
    "principle_many",
    "tag_one",
    "tag_many",
    "tag_description",
    "since",
    "history",
    "history_done",
    "planned",
    "credits",
    "related",
    "related_in",
    "related_out",
    "about_work",
    "fact_collection",
    "fact_kind",
    "fact_dates",
    "classification",
    "resources",
    "provenance",
    "approved_in",
    "fingerprint",
    "fingerprint_sha3",
    "record_file",
    "all_records",
    "open_work",
    "index_heading",
    "log_heading",
    "log_earlier",
    "how_heading",
    "diagram_return",
    "writing_heading",
    "about_heading",
    "about_link",
    "contact",
    "contact_linkedin",
    "contact_github",
    "contact_x",
    "machines",
    "machines_note",
    // The title a link preview shows for the homepage (0194), in place of the
    // name, which the sharing image and the site name already show.
    "share_title",
    "source",
    "edition",
    "edition_value",
    // The footer's colophon (0138, 0140): its labels, words, counts' nouns,
    // and the two verification addresses beside the source.
    "catalogue",
    "record_one",
    "record_many",
    "build",
    "build_value",
    "integrity",
    "integrity_value",
    "verification",
    "repository",
    "checksums",
    "checksums_url",
    "rebuild",
    "rebuild_url",
    // Said to screen readers in every link to another website (0136, 0140).
    "new_tab",
    "facet_domain",
    "facet_concept",
    "facet_technology",
    "facet_platform",
    "facet_methodology",
];

impl Interface {
    pub fn get(&self, k: &str) -> &str {
        self.items
            .iter()
            .find(|(key, _)| key == k)
            .map(|(_, v)| v.as_str())
            .unwrap_or("")
    }
}

impl Data {
    pub fn collection(&self, id: &str) -> Option<&Collection> {
        self.collections.iter().find(|c| c.id == id)
    }
    pub fn work(&self, id: &str) -> Option<&Work> {
        self.works.iter().find(|w| w.id == id)
    }
    pub fn chain(&self, id: &str) -> Option<&Chain> {
        self.site.chains.iter().find(|c| c.id == id)
    }
    pub fn facet(&self, name: &str) -> &[Term] {
        self.vocab
            .iter()
            .find(|f| f.name == name)
            .map(|f| f.terms.as_slice())
            .unwrap_or(&[])
    }
    pub fn label(&self, facet: &str, id: &str) -> String {
        self.facet(facet)
            .iter()
            .find(|t| t.id == id)
            .map(|t| t.label.clone())
            .unwrap_or_default()
    }
    /// The facet a class term belongs to (term ids are unique across class facets).
    pub fn class_facet(&self, id: &str) -> Option<&'static str> {
        CLASS_FACETS
            .iter()
            .copied()
            .find(|f| self.facet(f).iter().any(|t| t.id == id))
    }
    /// The collections an event belongs to: its work's collections, or its own.
    pub fn event_collections(&self, e: &Event) -> Vec<String> {
        match (&e.work, &e.collection) {
            (Some(w), _) => self
                .work(w)
                .map(|w| w.collections.clone())
                .unwrap_or_default(),
            (None, Some(c)) => vec![c.clone()],
            _ => vec![],
        }
    }
}

// ---------------------------------------------------------------------------
// Reading helpers

struct R {
    errors: Vec<String>,
    warnings: Vec<String>,
}

struct O<'a> {
    at: String,
    v: &'a [(String, Value)],
}

fn get<'a>(o: &O<'a>, k: &str) -> Option<&'a Value> {
    o.v.iter().find(|(key, _)| key == k).map(|(_, v)| v)
}

impl R {
    fn err(&mut self, at: &str, msg: impl AsRef<str>) {
        self.errors.push(format!("{at}: {}", msg.as_ref()));
    }

    fn obj<'a>(&mut self, at: &str, v: Option<&'a Value>, allowed: &[&str]) -> Option<O<'a>> {
        match v {
            Some(Value::Obj(o)) => {
                for (k, _) in o {
                    if !allowed.contains(&k.as_str()) && !k.ends_with("note") {
                        self.err(
                            at,
                            format!("unknown field \"{k}\" (allowed: {})", allowed.join(", ")),
                        );
                    }
                }
                Some(O {
                    at: at.to_string(),
                    v: o,
                })
            }
            Some(other) => {
                self.err(at, format!("should be an object, found {}", other.kind()));
                None
            }
            None => {
                self.err(at, "is missing");
                None
            }
        }
    }

    fn req_str(&mut self, o: &O, k: &str) -> String {
        match get(o, k) {
            Some(Value::Str(s)) if !s.trim().is_empty() => {
                if s.trim() != s {
                    self.err(&o.at, format!("\"{k}\" starts or ends with a space"));
                }
                s.clone()
            }
            Some(Value::Str(_)) => {
                self.err(&o.at, format!("\"{k}\" is empty"));
                String::new()
            }
            Some(other) => {
                self.err(
                    &o.at,
                    format!("\"{k}\" should be text, found {}", other.kind()),
                );
                String::new()
            }
            None => {
                self.err(&o.at, format!("\"{k}\" is required"));
                String::new()
            }
        }
    }

    fn opt_str(&mut self, o: &O, k: &str) -> Option<String> {
        match get(o, k) {
            None | Some(Value::Null) => None,
            Some(Value::Str(s)) if !s.trim().is_empty() => Some(s.clone()),
            Some(Value::Str(_)) => {
                self.err(&o.at, format!("\"{k}\" is empty; use null instead"));
                None
            }
            Some(other) => {
                self.err(
                    &o.at,
                    format!("\"{k}\" should be text or null, found {}", other.kind()),
                );
                None
            }
        }
    }

    fn req_int(&mut self, o: &O, k: &str) -> i64 {
        match get(o, k).map(|v| (v, v.as_int())) {
            Some((_, Some(n))) => n,
            Some((v, None)) => {
                self.err(
                    &o.at,
                    format!("\"{k}\" should be a whole number, found {}", v.kind()),
                );
                0
            }
            None => {
                self.err(&o.at, format!("\"{k}\" is required"));
                0
            }
        }
    }

    fn arr<'a>(&mut self, at: &str, v: Option<&'a Value>) -> &'a [Value] {
        match v {
            Some(Value::Arr(a)) => a,
            Some(other) => {
                self.err(at, format!("should be a list, found {}", other.kind()));
                &[]
            }
            None => {
                self.err(at, "is missing");
                &[]
            }
        }
    }

    fn str_list(&mut self, at: &str, v: Option<&Value>) -> Vec<String> {
        let mut out = Vec::new();
        for (i, x) in self.arr(at, v).iter().enumerate() {
            match x {
                Value::Str(s) if !s.trim().is_empty() => {
                    if out.contains(s) {
                        self.err(&format!("{at}[{i}]"), format!("\"{s}\" is listed twice"));
                    }
                    out.push(s.clone())
                }
                _ => self.err(&format!("{at}[{i}]"), "should be non-empty text"),
            }
        }
        out
    }

    fn id_of(&mut self, o: &O) -> String {
        let id = self.req_str(o, "id");
        if !id.is_empty() && !valid_id(&id) {
            self.err(&o.at, format!("id \"{id}\" may use only a-z, 0-9 and -"));
        }
        id
    }

    fn url(&mut self, at: &str, u: &Option<String>, mailto_ok: bool) {
        if let Some(u) = u {
            if !well_formed_url(u, mailto_ok) {
                self.err(at, format!("\"{u}\" is not a well-formed https address"));
            }
        }
    }
}

pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !id.starts_with('-')
        && !id.ends_with('-')
}

/// https only, a plausible host, no spaces or quotes. mailto: allowed for email.
pub fn well_formed_url(u: &str, mailto_ok: bool) -> bool {
    if u.chars()
        .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>' | '\\' | '`'))
    {
        return false;
    }
    if mailto_ok {
        if let Some(addr) = u.strip_prefix("mailto:") {
            let parts: Vec<&str> = addr.split('@').collect();
            return parts.len() == 2 && !parts[0].is_empty() && parts[1].contains('.');
        }
    }
    let Some(rest) = u.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    !host.is_empty()
        && host.contains('.')
        && host.split('.').all(|l| !l.is_empty())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
}

pub fn is_address(a: &str) -> bool {
    a.len() == 42 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn valid_lang(l: &str) -> bool {
    (2..=12).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

// ---------------------------------------------------------------------------

pub struct Loaded {
    pub data: Data,
    pub warnings: Vec<String>,
}

pub fn read(root: &Value, mode: Mode) -> Result<Loaded, Vec<String>> {
    let mut r = R {
        errors: Vec::new(),
        warnings: Vec::new(),
    };
    let top = r
        .obj(
            "the file",
            Some(root),
            &[
                "about_this_file",
                "version",
                "lang",
                "site",
                "person",
                "vocabulary",
                "collections",
                "works",
                "events",
                "relations",
                "how_i_build",
                "about",
                "interface",
                "placeholders",
                "open_questions",
            ],
        )
        .ok_or_else(|| vec!["the file should be one JSON object".to_string()])?;
    if r.req_int(&top, "version") != 3 {
        r.err(
            "the file",
            "\"version\" should be 3 (the shape described in SPEC.md)",
        );
    }
    let lang = r.req_str(&top, "lang");
    if !lang.is_empty() && !valid_lang(&lang) {
        r.err(
            "the file",
            format!("lang \"{lang}\" should be a language code such as en or zh-Hans"),
        );
    }

    // site
    let mut site = Site {
        url: String::new(),
        source: String::new(),
        years_from: 0,
        log_shown: 1,
        chains: vec![],
    };
    if let Some(o) = r.obj(
        "site",
        get(&top, "site"),
        &["url", "source", "years_from", "log_shown", "chains"],
    ) {
        site.url = r.req_str(&o, "url");
        site.source = r.req_str(&o, "source");
        r.url("site.url", &Some(site.url.clone()), false);
        r.url("site.source", &Some(site.source.clone()), false);
        if site.url.ends_with('/') {
            r.err("site.url", "leave off the final /");
        }
        site.years_from = r.req_int(&o, "years_from") as i32;
        let n = r.req_int(&o, "log_shown");
        if n < 1 {
            r.err("site.log_shown", "should be at least 1");
        }
        site.log_shown = n.max(1) as usize;
        for (i, c) in r.arr("site.chains", get(&o, "chains")).iter().enumerate() {
            let at = format!("site.chains[{i}]");
            if let Some(co) = r.obj(&at, Some(c), &["id", "explorer"]) {
                let id = r.id_of(&co);
                let explorer = r.req_str(&co, "explorer");
                r.url(&at, &Some(explorer.clone()), false);
                if !explorer.ends_with('/') {
                    r.err(
                        &at,
                        "explorer should end with / so the address can follow it",
                    );
                }
                site.chains.push(Chain { id, explorer });
            }
        }
    }

    // person
    let mut person = Person {
        name: String::new(),
        statement: vec![],
        based_in: None,
        email: None,
        linkedin: None,
        github: None,
        x: None,
    };
    if let Some(o) = r.obj(
        "person",
        get(&top, "person"),
        &["name", "statement", "based_in", "contact"],
    ) {
        person.name = r.req_str(&o, "name");
        person.statement = r.str_list("person.statement", get(&o, "statement"));
        // The introduction (0089): one item per paragraph, wrapped by the
        // page, never broken by hand. One to three paragraphs, none empty and
        // none holding a line break of its own.
        if person.statement.is_empty() || person.statement.len() > 3 {
            r.err("person.statement", "should be one to three paragraphs");
        }
        for (i, para) in person.statement.iter().enumerate() {
            if para.trim().is_empty() || para.contains('\n') {
                r.err(
                    &format!("person.statement[{i}]"),
                    "a paragraph must hold text and no line break",
                );
            }
        }
        person.based_in = r.opt_str(&o, "based_in");
        if get(&o, "contact").is_some() || mode == Mode::Dev {
            if let Some(c) = r.obj(
                "person.contact",
                get(&o, "contact"),
                &["email", "linkedin", "github", "x"],
            ) {
                person.email = r.opt_str(&c, "email");
                person.linkedin = r.opt_str(&c, "linkedin");
                person.github = r.opt_str(&c, "github");
                person.x = r.opt_str(&c, "x");
                if let Some(e) = &person.email {
                    if !well_formed_url(&format!("mailto:{e}"), true) {
                        r.err(
                            "person.contact.email",
                            format!("\"{e}\" does not look like an email address"),
                        );
                    }
                }
                r.url("person.contact.linkedin", &person.linkedin, false);
                r.url("person.contact.github", &person.github, false);
                r.url("person.contact.x", &person.x, false);
            }
        }
    }

    // vocabulary
    let mut vocab: Vec<Facet> = Vec::new();
    if let Some(o) = r.obj("vocabulary", get(&top, "vocabulary"), ALL_FACETS) {
        for f in ALL_FACETS {
            let at = format!("vocabulary.{f}");
            let mut terms: Vec<Term> = Vec::new();
            for (i, t) in r.arr(&at, get(&o, f)).iter().enumerate() {
                let tat = format!("{at}[{i}]");
                if let Some(to) = r.obj(&tat, Some(t), &["id", "label"]) {
                    let id = r.id_of(&to);
                    if terms.iter().any(|x| x.id == id) {
                        r.err(&tat, format!("term \"{id}\" is listed twice"));
                    }
                    terms.push(Term {
                        label: r.req_str(&to, "label"),
                        id,
                    });
                }
            }
            vocab.push(Facet {
                name: f.to_string(),
                terms,
            });
        }
        let mut seen: Vec<(&str, &str)> = Vec::new();
        for f in vocab
            .iter()
            .filter(|f| CLASS_FACETS.contains(&f.name.as_str()))
        {
            for t in &f.terms {
                if let Some((other, _)) = seen.iter().find(|(_, id)| *id == t.id) {
                    r.err(
                        "vocabulary",
                        format!(
                            "term \"{}\" is in both {other} and {}; class terms need unique ids",
                            t.id, f.name
                        ),
                    );
                }
                seen.push((f.name.as_str(), t.id.as_str()));
            }
        }
    }
    let has = |vocab: &Vec<Facet>, f: &str, id: &str| {
        vocab
            .iter()
            .any(|x| x.name == f && x.terms.iter().any(|t| t.id == id))
    };

    // Featured terms: at most three, each one of the record's own classes.
    let read_featured =
        |r: &mut R, at: &str, v: Option<&Value>, classes: &Classes, what: &str| -> Vec<String> {
            let featured = r.str_list(&format!("{at}.featured"), v);
            if featured.len() > 3 {
                r.err(at, "featured holds at most three terms");
            }
            for f in &featured {
                if !classes.iter().any(|(_, ids)| ids.contains(f)) {
                    r.err(
                        at,
                        format!("featured term \"{f}\" is not one of this {what}'s classes"),
                    );
                }
            }
            featured
        };
    let read_classes = |r: &mut R, at: &str, v: Option<&Value>| -> Classes {
        let mut out: Classes = Vec::new();
        match v {
            None | Some(Value::Null) => {}
            Some(Value::Obj(o)) => {
                for (facet, list) in o {
                    let fat = format!("{at}.{facet}");
                    if !CLASS_FACETS.contains(&facet.as_str()) {
                        r.err(
                            at,
                            format!(
                                "\"{facet}\" is not a classification facet ({})",
                                CLASS_FACETS.join(", ")
                            ),
                        );
                        continue;
                    }
                    let ids = r.str_list(&fat, Some(list));
                    for id in &ids {
                        if !has(&vocab, facet, id) {
                            r.err(
                                &fat,
                                format!("\"{id}\" is not a {facet} term in the vocabulary"),
                            );
                        }
                    }
                    out.push((facet.clone(), ids));
                }
            }
            Some(other) => r.err(
                at,
                format!(
                    "classes should be an object of facets, found {}",
                    other.kind()
                ),
            ),
        }
        out
    };

    // collections
    let mut collections: Vec<Collection> = Vec::new();
    for (i, c) in r
        .arr("collections", get(&top, "collections"))
        .iter()
        .enumerate()
    {
        let at = format!("collections[{i}]");
        if let Some(o) = r.obj(
            &at,
            Some(c),
            &[
                "id",
                "name",
                "line",
                "since",
                "classes",
                "featured",
                "quiet_line",
            ],
        ) {
            let id = r.id_of(&o);
            let o = O {
                at: format!("collections[{i}] \"{id}\""),
                v: o.v,
            };
            if collections.iter().any(|x| x.id == id) {
                r.err(&o.at, "this id is used twice");
            }
            let classes = read_classes(&mut r, &format!("{}.classes", o.at), get(&o, "classes"));
            let featured =
                read_featured(&mut r, &o.at, get(&o, "featured"), &classes, "collection");
            collections.push(Collection {
                name: r.req_str(&o, "name"),
                line: r.req_str(&o, "line"),
                since: r.req_int(&o, "since"),
                quiet_line: r.opt_str(&o, "quiet_line"),
                classes,
                featured,
                id,
            });
        }
    }

    // works
    let mut works: Vec<Work> = Vec::new();
    for (i, w) in r.arr("works", get(&top, "works")).iter().enumerate() {
        let at = format!("works[{i}]");
        let Some(o) = r.obj(
            &at,
            Some(w),
            &[
                "id",
                "kind",
                "lang",
                "collections",
                "title",
                "summary",
                "description",
                "lifecycle",
                "classes",
                "featured",
                "links",
                "credits",
                "count",
                "licence",
            ],
        ) else {
            continue;
        };
        let id = r.id_of(&o);
        let at = format!("works[{i}] \"{id}\"");
        let o = O {
            at: at.clone(),
            v: o.v,
        };
        if works.iter().any(|x| x.id == id) {
            r.err(&at, "this id is used twice");
        }
        if collections.iter().any(|c| c.id == id) {
            r.err(&at, "a collection already uses this id");
        }
        let kind = r.req_str(&o, "kind");
        if !kind.is_empty() && !has(&vocab, "work_kind", &kind) {
            r.err(
                &at,
                format!("kind \"{kind}\" is not in vocabulary.work_kind"),
            );
        }
        let wlang = r.req_str(&o, "lang");
        if !wlang.is_empty() && !valid_lang(&wlang) {
            r.err(&at, format!("lang \"{wlang}\" should be a language code"));
        }
        let colls = r.str_list(&format!("{at}.collections"), get(&o, "collections"));
        for c in &colls {
            if !collections.iter().any(|x| &x.id == c) {
                r.err(
                    &at,
                    format!("collection \"{c}\" is not one of the collections"),
                );
            }
        }
        let lifecycle = r.opt_str(&o, "lifecycle");
        match &lifecycle {
            Some(l) if !has(&vocab, "lifecycle", l) => r.err(&at, format!("lifecycle \"{l}\" is not in vocabulary.lifecycle")),
            None if mode == Mode::Dev => r.warnings.push(format!(
                "work:{id} has no lifecycle yet; it cannot go into a release until research sets one"
            )),
            None => r.err(&at, "a published work needs its lifecycle"),
            _ => {}
        }
        let classes = read_classes(&mut r, &format!("{at}.classes"), get(&o, "classes"));
        let featured = read_featured(&mut r, &at, get(&o, "featured"), &classes, "work");
        let mut links = Vec::new();
        for (j, l) in r
            .arr(&format!("{at}.links"), get(&o, "links"))
            .iter()
            .enumerate()
        {
            let lat = format!("{at}.links[{j}]");
            if let Some(lo) = r.obj(&lat, Some(l), &["label", "text", "url"]) {
                let link = Link {
                    label: r.req_str(&lo, "label"),
                    text: r.opt_str(&lo, "text"),
                    url: r.opt_str(&lo, "url"),
                };
                r.url(&lat, &link.url, false);
                links.push(link);
            }
        }
        if let Some(c) = get(&o, "count") {
            r.obj(
                &format!("{at}.count"),
                Some(c),
                &["text", "as_of", "source"],
            );
        }
        let summary = r.opt_str(&o, "summary");
        if let Some(x) = &summary {
            if x.contains('\n') {
                r.err(&at, "summary is one line: no line breaks");
            }
            let n = x.chars().count();
            if n > SUMMARY_AIM && mode == Mode::Dev {
                r.warnings.push(format!(
                    "work:{id}: the summary is {n} characters; aim for about {SUMMARY_AIM} or fewer, so it fits two lines on a phone"
                ));
            }
        } else if mode == Mode::Dev {
            r.warnings.push(format!(
                "work:{id} has no summary yet; it cannot go into a release until research supplies one"
            ));
        } else {
            r.err(&at, "a published work needs its summary");
        }
        // Its licence (0165, 0167): stated for every work that is not writing,
        // and for any work tagged Open source, whatever its kind (F5). A state
        // that asserts something says what was read and when (F4); "unchecked"
        // needs nothing more, and "not-applicable" only its reason, so no
        // inspection date is ever invented. The tag follows the state. Internal.
        let tagged = classes
            .iter()
            .any(|(f, ids)| f == "methodology" && ids.iter().any(|x| x == "open-source"));
        match (mode, get(&o, "licence")) {
            (Mode::Public, Some(_)) => r.err(&at, "\"licence\" is internal and never published"),
            (Mode::Public, None) => {}
            (Mode::Dev, None) if needs_licence(&kind) || tagged => r.err(
                &at,
                format!(
                    "{} states its licence (0165): one of {}",
                    if tagged { "a work tagged Open source".to_string() } else { format!("a work of kind \"{kind}\"") },
                    LICENCE_STATES.join(", ")
                ),
            ),
            (Mode::Dev, None) => {}
            (Mode::Dev, Some(l)) => {
                if let Some(lo) = r.obj(&format!("{at}.licence"), Some(l), &["state", "detail", "checked"]) {
                    let state = r.req_str(&lo, "state");
                    let detail = r.opt_str(&lo, "detail").filter(|x| !x.trim().is_empty());
                    let checked = r.opt_str(&lo, "checked").filter(|x| !x.trim().is_empty());
                    if !LICENCE_STATES.contains(&state.as_str()) {
                        r.err(&at, format!("licence state \"{state}\": one of {}", LICENCE_STATES.join(", ")));
                    } else if tagged && state != "open" {
                        r.err(&at, format!("tagged Open source, but its licence is recorded as \"{state}\" (0164, 0165)"));
                    } else if !tagged && state == "open" {
                        r.err(&at, "its licence is recorded as open, but it is not tagged Open source (0164, 0165)");
                    } else if state == "unchecked" {
                        r.warnings.push(format!("work:{id}: its licence has not been checked yet"));
                    } else if state == "not-applicable" {
                        if detail.is_none() {
                            r.err(&at, "a licence that does not apply says why, in \"detail\" (F4)");
                        }
                    } else {
                        if detail.is_none() {
                            r.err(&at, format!("a licence recorded as \"{state}\" says what was found, in \"detail\" (F4)"));
                        }
                        match checked.as_deref().map(parse_checked) {
                            Some(Ok(_)) => {}
                            Some(Err(why)) => r.err(&at, format!("a licence recorded as \"{state}\": its \"checked\" {why} (F4a)")),
                            None => r.err(&at, format!("a licence recorded as \"{state}\" says when and what was read, in \"checked\": a date (YYYY-MM-DD), a comma, then the files or source (F4)")),
                        }
                    }
                }
            }
        }
        works.push(Work {
            title: r.req_str(&o, "title"),
            summary,
            description: r.opt_str(&o, "description"),
            credits: r.opt_str(&o, "credits"),
            id,
            kind,
            lang: wlang,
            collections: colls,
            lifecycle,
            classes,
            featured,
            links,
        });
    }

    // events
    let mut events: Vec<Event> = Vec::new();
    for (i, e) in r.arr("events", get(&top, "events")).iter().enumerate() {
        let at = format!("events[{i}]");
        let Some(o) = r.obj(
            &at,
            Some(e),
            &[
                "id",
                "work",
                "collection",
                "date",
                "precision",
                "kind",
                "label",
                "text",
                "evidence",
                "attested_by",
                "time",
                "source",
            ],
        ) else {
            continue;
        };
        let id = r.id_of(&o);
        let at = format!("events[{i}] \"{id}\"");
        let o = O {
            at: at.clone(),
            v: o.v,
        };
        if events.iter().any(|x| x.id == id) {
            r.err(&at, "this id is used twice");
        }
        let work = r.opt_str(&o, "work");
        let collection = r.opt_str(&o, "collection");
        match (&work, &collection) {
            (Some(w), None) => {
                if !works.iter().any(|x| &x.id == w) {
                    r.err(&at, format!("work \"{w}\" is not one of the works"));
                }
            }
            (None, Some(c)) => {
                if !collections.iter().any(|x| &x.id == c) {
                    r.err(
                        &at,
                        format!("collection \"{c}\" is not one of the collections"),
                    );
                }
            }
            (Some(_), Some(_)) => r.err(&at, "give either \"work\" or \"collection\", not both"),
            (None, None) => r.err(
                &at,
                "needs a \"work\", or a \"collection\" if it stands alone",
            ),
        }
        let date = r.opt_str(&o, "date");
        let precision_s = r.req_str(&o, "precision");
        let (precision, when) = match dates::parse(&precision_s, date.as_deref()) {
            Ok(x) => x,
            Err(m) => {
                r.err(&at, m);
                (Precision::Day, None)
            }
        };
        let kind = r.req_str(&o, "kind");
        if !kind.is_empty() && !has(&vocab, "event_kind", &kind) {
            r.err(
                &at,
                format!("kind \"{kind}\" is not in vocabulary.event_kind"),
            );
        }
        if (precision == Precision::Planned) != (kind == "planned") {
            r.err(
                &at,
                "a planned event has kind \"planned\" and precision \"planned\"; both or neither",
            );
        }
        let label = r.opt_str(&o, "label");
        if precision == Precision::Planned && label.is_none() {
            r.err(&at, "a planned event needs a label, such as \"Planned\"");
        }
        let mut evidence = Vec::new();
        for (j, ev) in r
            .arr(&format!("{at}.evidence"), get(&o, "evidence"))
            .iter()
            .enumerate()
        {
            let eat = format!("{at}.evidence[{j}]");
            let Some(eo) = r.obj(
                &eat,
                Some(ev),
                &[
                    "kind", "label", "url", "chain", "address", "target", "check",
                ],
            ) else {
                continue;
            };
            let ek = r.req_str(&eo, "kind");
            if !ek.is_empty() && !has(&vocab, "evidence_kind", &ek) {
                r.err(
                    &eat,
                    format!("kind \"{ek}\" is not in vocabulary.evidence_kind"),
                );
            }
            let item = Evidence {
                label: r.opt_str(&eo, "label"),
                url: r.opt_str(&eo, "url"),
                chain: r.opt_str(&eo, "chain"),
                address: r.opt_str(&eo, "address"),
                target: r.opt_str(&eo, "target"),
                check: match get(&eo, "check") {
                    None | Some(Value::Null) => None,
                    Some(v) => {
                        let cat = format!("{eat}.check");
                        r.obj(&cat, Some(v), &["date", "method", "how", "scope", "result"])
                            .map(|co| {
                                let c = Check {
                                    date: r.req_str(&co, "date"),
                                    method: r.req_str(&co, "method"),
                                    how: r.req_str(&co, "how"),
                                    scope: r.opt_str(&co, "scope"),
                                    result: r.opt_str(&co, "result"),
                                };
                                if dates::parse_day(&c.date).is_none() {
                                    r.err(&cat, "date should be YYYY-MM-DD");
                                }
                                if !c.method.is_empty() && !has(&vocab, "check_method", &c.method) {
                                    r.err(
                                        &cat,
                                        format!(
                                            "method \"{}\" is not in vocabulary.check_method",
                                            c.method
                                        ),
                                    );
                                }
                                c
                            })
                    }
                },
                kind: ek.clone(),
            };
            r.url(&eat, &item.url, false);
            match ek.as_str() {
                "contract" => {
                    match &item.address {
                        Some(a) if is_address(a) => {}
                        Some(a) => r.err(
                            &eat,
                            format!("address \"{a}\" should be 0x followed by 40 hex digits"),
                        ),
                        None => r.err(&eat, "a contract needs an \"address\""),
                    }
                    match &item.chain {
                        Some(c) if site.chains.iter().any(|x| &x.id == c) => {}
                        Some(c) => r.err(&eat, format!("chain \"{c}\" is not in site.chains")),
                        None => r.err(&eat, "a contract needs a \"chain\""),
                    }
                    if item.check.is_none() && mode == Mode::Dev {
                        r.warnings.push(format!(
                            "event:{id} has a contract with no check; the address will not show until research records one"
                        ));
                    }
                    if mode == Mode::Public && item.check.is_none() {
                        r.err(&eat, "a published contract must carry its check");
                    }
                }
                "work" => match &item.target {
                    Some(t) if works.iter().any(|w| &w.id == t) => {}
                    Some(t) => r.err(&eat, format!("target \"{t}\" is not one of the works")),
                    None => r.err(&eat, "evidence of kind \"work\" needs a \"target\" work id"),
                },
                _ => {
                    if item.url.is_none() {
                        r.err(&eat, "this evidence needs a public \"url\"");
                    }
                }
            }
            if item.address.is_some() && ek != "contract" {
                r.err(&eat, "only a contract has an address");
            }
            evidence.push(item);
        }
        if mode == Mode::Dev {
            r.req_str(&o, "source");
        } else if get(&o, "source").is_some() {
            r.err(&at, "\"source\" is internal and never published");
        }
        let attested_by = r.opt_str(&o, "attested_by");
        match attested_by.as_deref() {
            None | Some("owner") => {}
            Some(x) => r.err(
                &at,
                format!("attested_by \"{x}\": only \"owner\" is allowed"),
            ),
        }
        if mode == Mode::Public && attested_by.is_none() && evidence.is_empty() {
            r.err(&at, "a published event needs public evidence, or the owner's own statement (attested_by)");
        }
        let time = r.opt_str(&o, "time");
        match (&time, precision) {
            (None, _) => {}
            (Some(x), Precision::Day) if is_time(x) => {}
            (Some(x), Precision::Day) => {
                r.err(&at, format!("time \"{x}\" should be HH:MM, in UTC"))
            }
            (Some(_), _) => r.err(&at, "a time needs a date with a day's precision"),
        }
        events.push(Event {
            time,
            attested_by,
            text: r.req_str(&o, "text"),
            id,
            work,
            collection,
            date,
            precision,
            when,
            kind,
            label,
            evidence,
        });
    }

    // relations
    let mut relations: Vec<Relation> = Vec::new();
    for (i, x) in r
        .arr("relations", get(&top, "relations"))
        .iter()
        .enumerate()
    {
        let at = format!("relations[{i}]");
        let Some(o) = r.obj(&at, Some(x), &["id", "source", "type", "target", "note"]) else {
            continue;
        };
        let id = r.id_of(&o);
        let at = format!("relations[{i}] \"{id}\"");
        let o = O {
            at: at.clone(),
            v: o.v,
        };
        if relations.iter().any(|x| x.id == id) {
            r.err(&at, "this id is used twice");
        }
        let rel = Relation {
            source: r.req_str(&o, "source"),
            rtype: r.req_str(&o, "type"),
            target: r.req_str(&o, "target"),
            note: r.opt_str(&o, "note"),
            id,
        };
        for end in [&rel.source, &rel.target] {
            if !end.is_empty() && !works.iter().any(|w| &w.id == end) {
                r.err(&at, format!("\"{end}\" is not one of the works"));
            }
        }
        if rel.source == rel.target {
            r.err(&at, "a work cannot relate to itself");
        }
        if !rel.rtype.is_empty() && !has(&vocab, "relation", &rel.rtype) {
            r.err(
                &at,
                format!("type \"{}\" is not in vocabulary.relation", rel.rtype),
            );
        }
        if relations
            .iter()
            .any(|x| x.source == rel.source && x.rtype == rel.rtype && x.target == rel.target)
        {
            r.err(&at, "the same relationship is listed twice");
        }
        relations.push(rel);
    }

    let how = if mode == Mode::Public && get(&top, "how_i_build").is_none() {
        How::default()
    } else {
        read_how(&mut r, get(&top, "how_i_build"))
    };

    let about = if mode == Mode::Public && get(&top, "about").is_none() {
        None
    } else {
        r.obj("about", get(&top, "about"), &["paragraphs", "sections"])
            .map(|o| {
                let paragraphs = r.str_list("about.paragraphs", get(&o, "paragraphs"));
                let mut sections: Vec<AboutSection> = Vec::new();
                let list = match get(&o, "sections") {
                    None => &[][..],
                    some => r.arr("about.sections", some),
                };
                for (i, x) in list.iter().enumerate() {
                    let at = format!("about.sections[{i}]");
                    let Some(so) = r.obj(&at, Some(x), &["id", "title", "summary", "entries"])
                    else {
                        continue;
                    };
                    let id = r.id_of(&so);
                    if sections.iter().any(|s| s.id == id) {
                        r.err(&at, format!("id \"{id}\" is used twice"));
                    }
                    let title = r.req_str(&so, "title");
                    let summary = r.req_str(&so, "summary");
                    let mut entries = Vec::new();
                    let ea = r.arr(&format!("{at}.entries"), get(&so, "entries"));
                    if ea.is_empty() {
                        r.err(&at, "has no entries");
                    }
                    for (j, e) in ea.iter().enumerate() {
                        let eat = format!("{at}.entries[{j}]");
                        let Some(eo) = r.obj(
                            &eat,
                            Some(e),
                            &["when", "org", "via", "title", "detail", "url"],
                        ) else {
                            continue;
                        };
                        let when = r.req_str(&eo, "when");
                        let org = r.opt_str(&eo, "org");
                        let via = r.opt_str(&eo, "via");
                        if via.is_some() && org.is_none() {
                            r.err(&eat, "\"via\" (the platform) needs \"org\" (who gave it)");
                        }
                        let title = r.req_str(&eo, "title");
                        let detail = r.opt_str(&eo, "detail");
                        let url = r.opt_str(&eo, "url");
                        r.url(&eat, &url, false);
                        entries.push(AboutEntry {
                            when,
                            org,
                            via,
                            title,
                            detail,
                            url,
                        });
                    }
                    sections.push(AboutSection {
                        id,
                        title,
                        summary,
                        entries,
                    });
                }
                About {
                    paragraphs,
                    sections,
                }
            })
    };

    let mut ui = Interface { items: vec![] };
    if let Some(o) = r.obj("interface", get(&top, "interface"), INTERFACE_KEYS) {
        for k in INTERFACE_KEYS {
            let v = r.req_str(&o, k);
            // The two relationship lines name the relationship where "{}" is.
            if (*k == "related_in" || *k == "related_out") && !v.contains("{}") {
                r.err(
                    &format!("interface.{k}"),
                    "needs \"{}\" where the relationship's name goes (for example \"{} this work\")",
                );
            }
            // The Log's older rows name their year where "{}" is (0100).
            if *k == "log_earlier" && v.matches("{}").count() != 1 {
                r.err(
                    &format!("interface.{k}"),
                    "needs one \"{}\" where the year goes (for example \"Earlier in {}\")",
                );
            }
            // The footer's edition: the release's number, three digits, where "{}" is (0102, 0140).
            if *k == "edition_value" && v.matches("{}").count() != 1 {
                r.err(
                    &format!("interface.{k}"),
                    "needs one \"{}\" where the release's number goes (for example \"{}\", shown as 002)",
                );
            }
            // The footer's verification addresses (0140): well-formed https addresses.
            if k.ends_with("_url") && !well_formed_url(&v, false) {
                r.err(
                    &format!("interface.{k}"),
                    format!("\"{v}\" is not a well-formed https address"),
                );
            }
            // A classification page's description: its label, then its works' titles (0102).
            if *k == "tag_description" && v.matches("{}").count() != 2 {
                r.err(
                    &format!("interface.{k}"),
                    "needs two \"{}\": the tag's label, then its works' titles (for example \"Works classified {}: {}\")",
                );
            }
            // A diagram's return path, in words: where it starts, then where it goes back to (0098).
            if *k == "diagram_return" && v.matches("{}").count() != 2 {
                r.err(
                    &format!("interface.{k}"),
                    "needs two \"{}\": the step it starts from, then the step it goes back to (for example \"From {} back to {}\")",
                );
            }
            ui.items.push((k.to_string(), v));
        }
    }

    // Works with no dated entry (0165): listed, never blocking. A folder's
    // date comes from its works' entries, so a work without one can make a
    // folder look older than it is.
    if mode == Mode::Dev {
        for w in &works {
            if !events
                .iter()
                .any(|e| e.work.as_deref() == Some(w.id.as_str()) && e.when.is_some())
            {
                r.warnings.push(format!("work:{} has no dated entry", w.id));
            }
        }
    }
    // Open questions (0165): internal, from the working data only.
    let mut questions: Vec<Question> = Vec::new();
    match (mode, get(&top, "open_questions")) {
        (Mode::Public, Some(_)) => r.err("open_questions", "internal and never published"),
        (Mode::Public, None) => {}
        (Mode::Dev, None) => r.err(
            "open_questions",
            "the register of open questions is required, even when it is empty (F6)",
        ),
        (Mode::Dev, Some(v)) => {
            for (i, q) in r.arr("open_questions", Some(v)).iter().enumerate() {
                let at = format!("open_questions[{i}]");
                let Some(o) = r.obj(
                    &at,
                    Some(q),
                    &["id", "about", "question", "raised", "disposition", "answer", "evidence", "reason", "decision"],
                ) else {
                    continue;
                };
                let id = r.req_str(&o, "id");
                let about = r.req_str(&o, "about");
                let question = r.req_str(&o, "question");
                r.req_str(&o, "raised");
                let disposition = r.req_str(&o, "disposition");
                let answer = r.opt_str(&o, "answer");
                if questions.iter().any(|x| x.id == id) {
                    r.err(&at, format!("id \"{id}\" is used twice"));
                }
                // The owner's decision that lifted a block (the G3 re-review):
                // a decision number; `site check` finds its record.
                if let Some(d) = r.opt_str(&o, "decision") {
                    if d.len() != 4 || !d.bytes().all(|b| b.is_ascii_digit()) {
                        r.err(&at, format!("decision \"{d}\": the number of a decision record, four digits, such as \"0168\""));
                    }
                }
                match disposition.as_str() {
                    "resolved" if answer.is_none() || r.opt_str(&o, "evidence").is_none() => r.err(
                        &at,
                        "a resolved question records its answer, and its evidence or decision (for example \"0161\") (F6)",
                    ),
                    "resolved" => {}
                    "withdrawn" if r.opt_str(&o, "reason").is_none() => r.err(
                        &at,
                        "a withdrawn question says why, in \"reason\"; it stays in the register (F6)",
                    ),
                    "withdrawn" => {}
                    "open" | "deferred" => r.warnings.push(format!(
                        "question {id} ({disposition}), on {about}: {question}"
                    )),
                    "blocking" => r
                        .warnings
                        .push(format!("question {id} is BLOCKING, on {about}: {question}")),
                    x => r.err(
                        &at,
                        format!("disposition \"{x}\": one of open, deferred, resolved, withdrawn, blocking"),
                    ),
                }
                questions.push(Question {
                    id,
                    about,
                    question,
                    disposition,
                });
            }
        }
    }

    if r.errors.is_empty() {
        Ok(Loaded {
            data: Data {
                lang,
                site,
                person,
                vocab,
                collections,
                works,
                events,
                relations,
                how,
                about,
                ui,
                questions,
            },
            warnings: r.warnings,
        })
    } else {
        Err(r.errors)
    }
}

#[cfg(test)]
#[path = "tests/data_tests.rs"]
pub(crate) mod tests;

/// How I build (0098): one record, `section:how`, so every word of it and
/// every relationship in its diagram is approved and fingerprinted together.
/// A changed label or return path changes the record's fingerprint, so an
/// approval of the old words no longer matches.
fn read_how(r: &mut R, v: Option<&Value>) -> How {
    let Some(o) = r.obj("how_i_build", v, &["intro", "principles", "diagram"]) else {
        return How::default();
    };
    let intro = match get(&o, "intro") {
        None => vec![],
        some => r.str_list("how_i_build.intro", some),
    };
    let mut principles: Vec<Principle> = Vec::new();
    for (i, x) in r
        .arr("how_i_build.principles", get(&o, "principles"))
        .iter()
        .enumerate()
    {
        let at = format!("how_i_build.principles[{i}]");
        let Some(p) = r.obj(&at, Some(x), &["title", "text"]) else {
            continue;
        };
        let title = r.req_str(&p, "title");
        let text = r.req_str(&p, "text");
        if principles.iter().any(|q| q.title == title) {
            r.err(&at, format!("the title \"{title}\" is used twice"));
        }
        principles.push(Principle { title, text });
    }
    if principles.is_empty() {
        r.err(
            "how_i_build.principles",
            "should list at least one principle",
        );
    }
    let diagram = match get(&o, "diagram") {
        None | Some(Value::Null) => None,
        some => r
            .obj("how_i_build.diagram", some, &["caption", "steps", "returns"])
            .map(|d| {
                let caption = r.req_str(&d, "caption");
                let mut steps: Vec<Step> = Vec::new();
                for (i, x) in r
                    .arr("how_i_build.diagram.steps", get(&d, "steps"))
                    .iter()
                    .enumerate()
                {
                    let at = format!("how_i_build.diagram.steps[{i}]");
                    let Some(s) = r.obj(&at, Some(x), &["title", "detail"]) else {
                        continue;
                    };
                    let title = r.req_str(&s, "title");
                    let detail = r.req_str(&s, "detail");
                    for (k, v, max) in [("title", &title, STEP_TITLE_MAX), ("detail", &detail, STEP_DETAIL_MAX)] {
                        if v.chars().count() > max {
                            r.err(&at, format!("\"{k}\" is longer than {max} characters, which do not fit a step on a phone"));
                        }
                    }
                    steps.push(Step { title, detail });
                }
                if !(3..=7).contains(&steps.len()) {
                    r.err("how_i_build.diagram.steps", "should list three to seven steps");
                }
                let n = steps.len() as i64;
                let mut returns: Vec<Return> = Vec::new();
                let list = match get(&d, "returns") {
                    None => &[][..],
                    some => r.arr("how_i_build.diagram.returns", some),
                };
                for (i, x) in list.iter().enumerate() {
                    let at = format!("how_i_build.diagram.returns[{i}]");
                    let Some(o) = r.obj(&at, Some(x), &["from", "to", "label"]) else {
                        continue;
                    };
                    let (from, to) = (r.req_int(&o, "from"), r.req_int(&o, "to"));
                    let label = r.opt_str(&o, "label");
                    if !(1..=n).contains(&from) || !(1..=n).contains(&to) {
                        r.err(&at, format!("\"from\" and \"to\" should be step numbers, 1 to {n}"));
                        continue;
                    }
                    if to >= from {
                        r.err(&at, "a return path goes back, to an earlier step");
                        continue;
                    }
                    if returns.iter().any(|x| x.from as i64 == from && x.to as i64 == to) {
                        r.err(&at, "the same return path is listed twice");
                    }
                    returns.push(Return { from: from as usize, to: to as usize, label });
                }
                if returns.len() > RETURNS_MAX {
                    r.err("how_i_build.diagram.returns", format!("at most {RETURNS_MAX} return paths fit beside the steps"));
                }
                Diagram { caption, steps, returns }
            }),
    };
    How {
        intro,
        principles,
        diagram,
    }
}

/// A return path in words, from the interface phrase ("From {} back to {}"),
/// with its label after a colon when it has one: one wording for the page's
/// text equivalent and the machine copy alike (0098).
pub fn return_words(phrase: &str, dg: &Diagram, r: &Return) -> String {
    let from = &dg.steps[r.from - 1].title;
    let to = &dg.steps[r.to - 1].title;
    let s = phrase.replacen("{}", from, 1).replacen("{}", to, 1);
    match &r.label {
        Some(l) => format!("{s}: {l}"),
        None => s,
    }
}
