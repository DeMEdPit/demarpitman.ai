//! The copies for machines: works.json, graph.json, llms.txt and the Atom
//! feed. All are made from the same published data as the pages.

use crate::approval::{State, Unit};
use crate::data::{Data, Event, CLASS_FACETS};
use crate::html::{esc, View};
use crate::json::{self, Value};

fn s(x: &str) -> Value {
    Value::str(x)
}
fn obj(pairs: Vec<(&str, Value)>) -> Value {
    Value::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// Every published record in its published form, with the release that
/// approved it and its fingerprint, grouped by kind.
pub fn works_json(d: &Data, units: &[Unit], updated: Option<&str>) -> String {
    // From release 6 (the approval rules, version 2): version 4, and each
    // approval as the rules' evaluator writes it, with its rule.
    let v2 = units
        .iter()
        .any(|u| matches!(u.state, State::Approved { release, .. } if release >= crate::rules::CUTOVER));
    let group = |prefix: &str| -> Value {
        Value::Arr(
            units
                .iter()
                .filter(|u| u.key.starts_with(prefix))
                .map(|u| {
                    let mut o = match &u.form {
                        Value::Obj(o) => o.clone(),
                        other => return other.clone(),
                    };
                    let approval = match &u.state {
                        State::Approved { release, date } if v2 => crate::rules::approval_member(
                            &crate::rules::Approval {
                                release: *release,
                                date: date.clone(),
                                rule: crate::rules::rule_of(*release),
                            },
                            &u.sha,
                            &u.sha3,
                        ),
                        State::Approved { release, date } => obj(vec![
                            ("release", Value::int(*release)),
                            ("date", s(date)),
                            ("sha256", s(&u.sha)),
                            ("sha3_512", s(&u.sha3)),
                        ]),
                        _ => Value::Null,
                    };
                    o.push(("approval".into(), approval));
                    Value::Obj(o)
                })
                .collect(),
        )
    };
    let format = if v2 { crate::rules::WORKS_FORMAT } else { "demarpitman.ai works.json, version 3" };
    let fingerprints = if v2 {
        "Each record's approval.sha256 and approval.sha3_512 are the SHA-256 and SHA3-512 of that record with its approval \
field removed (keeping key and every other field, and facet for a term), written as JSON with no spaces or line breaks, \
object keys sorted by their UTF-8 bytes, and only quotation marks, backslashes and control characters escaped. \
From release 6 the owner's approval covers both (approval.rule 2). The approval rules, version 2, are in APPROVAL-RULES.md \
in the source repository, with the original approval lists."
    } else {
        "Each record's approval.sha256 is the SHA-256 of that record with its approval field removed \
(keeping key and every other field, and facet for a term), written as JSON with no spaces or line breaks, \
object keys sorted by their UTF-8 bytes, and only quotation marks, backslashes and control characters escaped. \
Its approval.sha3_512 is the SHA3-512 of the same bytes: a second fingerprint, from another family. \
The owner's approval is of the sha256. The rule and the build tool that applies it are in the source repository."
    };
    let top = obj(vec![
        ("format", s(format)),
        ("note", s(d.ui.get("machines_note"))),
        ("site", s(&d.site.url)),
        ("source", s(&d.site.source)),
        ("lang", s(&d.lang)),
        ("updated", updated.map(s).unwrap_or(Value::Null)),
        ("fingerprints", s(fingerprints)),
        ("sections", group("section:")),
        ("vocabulary", group("term:")),
        ("collections", group("collection:")),
        ("works", group("work:")),
        ("events", group("event:")),
        ("relations", group("relation:")),
    ]);
    json::pretty(&top)
}

/// Nodes and edges for exploring how the work connects. Edges from shared
/// classification are marked explicit: false; they assert nothing about how
/// two works relate. Only typed relationships are explicit.
pub fn graph_json(d: &Data) -> String {
    let mut nodes = vec![];
    let mut edges = vec![];
    for c in &d.collections {
        nodes.push(obj(vec![
            ("id", s(&format!("collection:{}", c.id))),
            ("type", s("collection")),
            ("label", s(&c.name)),
        ]));
    }
    let mut used_terms: Vec<(&str, String)> = vec![];
    for w in &d.works {
        nodes.push(obj(vec![
            ("id", s(&format!("work:{}", w.id))),
            ("type", s("work")),
            ("kind", s(&w.kind)),
            ("label", s(&w.title)),
            ("url", s(&format!("{}/w/{}/", d.site.url, w.id))),
        ]));
        for c in &w.collections {
            edges.push(obj(vec![
                ("source", s(&format!("work:{}", w.id))),
                ("target", s(&format!("collection:{c}"))),
                ("type", s("member-of")),
                ("explicit", Value::Bool(true)),
            ]));
        }
        for (f, ids) in &w.classes {
            for id in ids {
                let f: &str = CLASS_FACETS
                    .iter()
                    .copied()
                    .find(|x| x == f)
                    .unwrap_or("concept");
                if !used_terms.iter().any(|(ff, i)| *ff == f && i == id) {
                    used_terms.push((f, id.clone()));
                }
                edges.push(obj(vec![
                    ("source", s(&format!("work:{}", w.id))),
                    ("target", s(&format!("term:{id}"))),
                    ("type", s("classified-as")),
                    ("explicit", Value::Bool(false)),
                ]));
            }
        }
    }
    for (f, id) in &used_terms {
        nodes.push(obj(vec![
            ("id", s(&format!("term:{id}"))),
            ("type", s("term")),
            ("facet", s(f)),
            ("label", s(&d.label(f, id))),
            ("url", s(&format!("{}/t/{id}/", d.site.url))),
        ]));
    }
    for r in &d.relations {
        let mut e = vec![
            ("id", s(&r.id)),
            ("source", s(&format!("work:{}", r.source))),
            ("target", s(&format!("work:{}", r.target))),
            ("type", s(&r.rtype)),
            ("explicit", Value::Bool(true)),
        ];
        if let Some(n) = &r.note {
            e.push(("note", s(n)));
        }
        edges.push(obj(e));
    }
    json::pretty(&obj(vec![
        ("format", s("demarpitman.ai graph.json, version 1")),
        (
            "note",
            s("Edges with explicit: false come from shared classification only. They do not claim that two works \
depend on, cause, or verify each other. Only typed relationships between works are explicit."),
        ),
        ("nodes", Value::Arr(nodes)),
        ("edges", Value::Arr(edges)),
    ]))
}

pub fn llms_txt(d: &Data) -> String {
    let ui = |k: &str| d.ui.get(k).to_string();
    let url = &d.site.url;
    let mut t = format!(
        "# {}\n\n> {}\n\n",
        d.person.name,
        d.person.statement.join(" ")
    );
    t.push_str(&format!(
        "{} {} {url}/works.json · {url}/graph.json · {url}/feed.xml\n{}: {}\n",
        ui("machines_note"),
        ui("machines"),
        ui("source"),
        d.site.source
    ));
    let entry_line = |e: &Event| -> String {
        let mut l = format!("{}: {}", View::entry_date_long(e), e.text);
        for x in &e.evidence {
            if let (Some(a), Some(c), Some(chk)) = (&x.address, &x.chain, &x.check) {
                l.push_str(&format!(
                    " Contract on {c}: {a} (checked {}: {})",
                    chk.date, chk.how
                ));
            } else if let Some(u) = &x.url {
                l.push_str(&format!(" Evidence: {u}"));
            }
        }
        l
    };
    let work_block = |t: &mut String, w: &crate::data::Work| {
        let life = w
            .lifecycle
            .as_deref()
            .map(|l| d.label("lifecycle", l))
            .unwrap_or_default();
        t.push_str(&format!(
            "- {} ({}{}{}): {url}/w/{}/\n",
            w.title,
            d.label("work_kind", &w.kind),
            if life.is_empty() { "" } else { ", " },
            life,
            w.id
        ));
        if let Some(x) = &w.summary {
            t.push_str(&format!("  {x}\n"));
        }
        if let Some(desc) = &w.description {
            t.push_str(&format!("  {desc}\n"));
        }
        for (f, ids) in &w.classes {
            if !ids.is_empty() {
                let labels: Vec<String> = ids.iter().map(|i| d.label(f, i)).collect();
                t.push_str(&format!(
                    "  {}: {}\n",
                    ui(&format!("facet_{f}")),
                    labels.join(", ")
                ));
            }
        }
        if let Some(c) = &w.credits {
            t.push_str(&format!("  {}: {c}\n", ui("credits")));
        }
        for l in w.links.iter().filter(|l| l.url.is_some()) {
            t.push_str(&format!(
                "  {}: {}\n",
                l.label,
                l.url.as_deref().unwrap_or("")
            ));
        }
        let mut es: Vec<&Event> = d
            .events
            .iter()
            .filter(|e| e.work.as_deref() == Some(&w.id))
            .collect();
        es.sort_by(|a, b| crate::data::newest_first(a, b));
        for e in es {
            t.push_str(&format!("  - {}\n", entry_line(e)));
        }
        for r in d.relations.iter().filter(|r| r.source == w.id) {
            if let Some(o) = d.work(&r.target) {
                t.push_str(&format!(
                    "  {} {}: {url}/w/{}/\n",
                    d.label("relation", &r.rtype),
                    o.title,
                    o.id
                ));
            }
        }
    };
    if !d.works.is_empty() || !d.events.is_empty() {
        t.push_str(&format!("\n## {}\n", ui("collections_heading")));
    }
    for c in &d.collections {
        t.push_str(&format!("\n### {}\n\n{}\n\n", c.name, c.line));
        for w in d.works.iter().filter(|w| w.collections.contains(&c.id)) {
            work_block(&mut t, w);
        }
        for e in d
            .events
            .iter()
            .filter(|e| e.work.is_none() && e.collection.as_deref() == Some(&c.id))
        {
            t.push_str(&format!("- {}\n", entry_line(e)));
        }
    }
    let independent: Vec<_> = d
        .works
        .iter()
        .filter(|w| w.collections.is_empty())
        .collect();
    if !independent.is_empty() {
        t.push_str(&format!("\n### {}\n\n", ui("independent")));
        for w in independent {
            work_block(&mut t, w);
        }
    }
    if !d.how.is_empty() {
        t.push_str(&format!("\n## {}\n\n", ui("how_heading")));
        for p in &d.how.intro {
            t.push_str(&format!("{p}\n\n"));
        }
        for (i, p) in d.how.principles.iter().enumerate() {
            t.push_str(&format!("{}. {}: {}\n", i + 1, p.title, p.text));
        }
        // The diagram, in words, from the same record (0098).
        if let Some(dg) = &d.how.diagram {
            t.push_str(&format!("\n{}\n\n", dg.caption));
            for (i, s) in dg.steps.iter().enumerate() {
                t.push_str(&format!("{}. {}: {}\n", i + 1, s.title, s.detail));
            }
            for r in &dg.returns {
                let line = crate::data::return_words(&ui("diagram_return"), dg, r);
                t.push_str(&format!("- {line}\n"));
            }
        }
    }
    if let Some(a) = &d.about {
        t.push_str(&format!("\n## {}\n\n", ui("about_heading")));
        for p in &a.paragraphs {
            t.push_str(&format!("{p}\n\n"));
        }
        for sec in &a.sections {
            t.push_str(&format!("### {}\n\n{}\n\n", sec.title, sec.summary));
            for e in &sec.entries {
                // "- Apr 2018: Course name; Institution, platform. A sentence more. (link)"
                let mut line = format!("- {}: {}", e.when, e.title);
                if let Some(o) = &e.org {
                    line.push_str(&format!("; {o}"));
                    if let Some(v) = &e.via {
                        line.push_str(&format!(", {v}"));
                    }
                }
                line.push('.');
                if let Some(d) = &e.detail {
                    line.push_str(&format!(" {d}"));
                }
                if let Some(u) = &e.url {
                    line.push_str(&format!(" ({u})"));
                }
                t.push_str(&line);
                t.push('\n');
            }
            t.push('\n');
        }
        let mut c = vec![];
        if let Some(e) = &d.person.email {
            c.push(e.clone());
        }
        if let Some(l) = &d.person.linkedin {
            c.push(format!("{}: {l}", ui("contact_linkedin")));
        }
        if let Some(g) = &d.person.github {
            c.push(format!("{}: {g}", ui("contact_github")));
        }
        if let Some(x) = &d.person.x {
            c.push(format!("{}: {x}", ui("contact_x")));
        }
        if !c.is_empty() {
            t.push_str(&format!("{}: {}\n", ui("contact"), c.join(" · ")));
        }
    }
    t
}

pub fn feed_xml(d: &Data, updated: Option<&str>) -> String {
    let v = View {
        d,
        preview: false,
        updated: None,
        units: &[],
        edition: None,
    };
    let url = &d.site.url;
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<feed xmlns=\"http://www.w3.org/2005/Atom\">\n");
    x.push_str(&format!("<title>{}</title>\n", esc(&d.person.name)));
    x.push_str(&format!(
        "<subtitle>{}</subtitle>\n",
        esc(&d.person.statement.join(" "))
    ));
    x.push_str(&format!("<id>{}/</id>\n", esc(url)));
    x.push_str(&format!(
        "<link rel=\"alternate\" href=\"{}/\"/>\n",
        esc(url)
    ));
    x.push_str(&format!(
        "<link rel=\"self\" href=\"{}/feed.xml\"/>\n",
        esc(url)
    ));
    x.push_str(&format!(
        "<updated>{}T00:00:00Z</updated>\n",
        updated.unwrap_or("1970-01-01")
    ));
    x.push_str(&format!(
        "<author><name>{}</name></author>\n",
        esc(&d.person.name)
    ));
    for e in v.dated() {
        let when = e.when.map(|w| w.rfc3339_at(e.time.as_deref())).unwrap_or_default();
        let (title, text) = v.log_what(e);
        let heading = match title {
            Some(t) => format!("{t}: {text}"),
            None => text.clone(),
        };
        let link = match &e.work {
            Some(w) => format!("{url}/w/{w}/"),
            None => format!("{url}/#e-{}", e.id),
        };
        x.push_str("<entry>\n");
        x.push_str(&format!("<title>{}</title>\n", esc(&heading)));
        x.push_str(&format!("<id>{}/#e-{}</id>\n", esc(url), e.id));
        x.push_str(&format!(
            "<link rel=\"alternate\" href=\"{}\"/>\n",
            esc(&link)
        ));
        x.push_str(&format!("<updated>{when}</updated>\n"));
        for c in d
            .event_collections(e)
            .iter()
            .filter_map(|c| d.collection(c))
        {
            x.push_str(&format!("<category term=\"{}\"/>\n", esc(&c.name)));
        }
        x.push_str(&format!(
            "<content type=\"text\">{} ({})</content>\n",
            esc(&text),
            esc(&View::entry_date_long(e))
        ));
        x.push_str("</entry>\n");
    }
    x.push_str("</feed>\n");
    x
}
