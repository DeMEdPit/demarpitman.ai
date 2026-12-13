//! The pages. Every word comes from the data file; this code only arranges
//! them, formats dates and counts, and links records together.
//!
//! Components (one function each, used everywhere they appear):
//!   masthead · latest line · collection folder · work preview row · metadata
//!   row · stage chip · chip · document row · index · log record · evidence
//!   link and receipt · footer; and on a work's own page: header · facts ·
//!   classification · resources · history · credits · related work row ·
//!   record provenance.
//!
//! Layouts arrange components and never draw anything themselves: the
//! homepage, `work_body` (a work's page content) inside the page shell, and
//! the tag page. A new layout (such as a desktop workspace with a directory
//! panel) reuses the components and `work_body` unchanged.
//!
//! The renderer receives data that has already been projected: in a build it
//! holds only published records, so nothing here decides what may show. In a
//! draft preview it holds everything, and withheld items are marked.

use crate::approval::{State, Unit};
use crate::data::{Collection, Data, Event, Evidence, Work, CLASS_FACETS};
use crate::dates::{Precision, When};

/// Escapes running text, and keeps a term joined by an en dash between
/// letters or digits ("K–12", "2016–2017") on one line, since browsers may
/// break after the dash (0089). The characters are unchanged; only a span is
/// added around such a term.
fn keep_ranges(text: &str) -> String {
    text.split(' ')
        .map(|w| {
            let c: Vec<char> = w.chars().collect();
            let joined = c
                .windows(3)
                .any(|x| x[1] == '\u{2013}' && x[0].is_alphanumeric() && x[2].is_alphanumeric());
            if joined {
                format!("<span class=\"nw\">{}</span>", esc(w))
            } else {
                esc(w)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// An address shown as text (decision 0108): each part, up to and including
/// its "/", is one piece (`<span class="p">`, kept whole by the stylesheet
/// unless it alone is longer than the line), with a line-break opportunity
/// (`<wbr>`) between pieces. So a long address wraps only after a "/", never
/// inside a word or at a hyphen. Neither adds anything to the text: a copy is
/// still the exact address.
pub fn address_breaks(shown: &str) -> String {
    shown
        .split_inclusive('/')
        .map(|part| format!("<span class=\"p\">{}</span>", esc(part)))
        .collect::<Vec<_>>()
        .join("<wbr>")
}

pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            c => o.push(c),
        }
    }
    o
}

/// The security policy, in the page because GitHub Pages cannot send headers.
/// Nothing may load from anywhere but this site, and only our own files run.
pub const CSP: &str =
    "default-src 'none'; style-src 'self'; script-src 'self'; img-src 'self'; font-src 'self'; \
base-uri 'none'; form-action 'none'";

/// One generated file: its path under the site folder, and its text.
pub type File = (String, String);

const ICONS: &[(&str, &str)] = &[
    ("folder", include_str!("../assets/icons/folder-fill.svg")),
    (
        "folder_open",
        include_str!("../assets/icons/folder_open-fill.svg"),
    ),
    ("sell", include_str!("../assets/icons/sell.svg")),
    ("history", include_str!("../assets/icons/history.svg")),
    ("article", include_str!("../assets/icons/article.svg")),
    (
        "construction",
        include_str!("../assets/icons/construction.svg"),
    ),
    ("person", include_str!("../assets/icons/person.svg")),
];

/// An icon, drawn inline (no request), hidden from screen readers.
fn icon(name: &str, class: &str) -> String {
    let svg = ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, s)| s.trim())
        .unwrap_or("");
    svg.replacen(
        " width=\"48\" height=\"48\"",
        &format!(" class=\"ic {class}\" aria-hidden=\"true\" focusable=\"false\""),
        1,
    )
}

pub struct View<'a> {
    pub d: &'a Data,
    pub preview: bool,
    /// The newest approval date among published records, for "last updated".
    pub updated: Option<String>,
    /// Every record's approval unit (its fingerprint and approval state), for
    /// the provenance shown on each work's page.
    pub units: &'a [Unit],
    /// The newest release's number, for the footer's edition (0102).
    pub edition: Option<i64>,
}

/// What a page says about itself to browsers, search engines and link
/// previews (0102): its path under the site's address, its own title, and a
/// short description. All three come from the page's own approved words, so a
/// page built from the public data can say nothing the public data does not.
pub struct Meta {
    pub path: String,
    pub title: String,
    pub description: String,
}

/// A description cut to DESCRIPTION_MAX characters at a space, with an
/// ellipsis, when it is longer; otherwise as it is.
pub fn shorten(text: &str) -> String {
    if text.chars().count() <= DESCRIPTION_MAX {
        return text.to_string();
    }
    let cut: String = text.chars().take(DESCRIPTION_MAX).collect();
    let cut = match cut.rfind(' ') {
        Some(i) if i > 0 => &cut[..i],
        _ => &cut[..],
    };
    format!("{}…", cut.trim_end_matches([',', ';', ':', '.', ' ']))
}

/// The sharing image, its size, and the description's length limit for a
/// classification page, whose description lists its works (0102).
pub const SHARE_IMAGE: &str = "share.png";

/// Whether a work belongs in its folder's Writing row (0194): essays do; every
/// other kind, papers included, stays among the folder's main works.
pub fn in_writing_row(w: &Work) -> bool {
    w.kind == "essay"
}

/// The stage every piece in a Writing row is expected to have, and so the one
/// its rows leave out (0194). Any other stage is shown.
pub const WRITING_STAGE: &str = "published";
pub const SHARE_SIZE: (u32, u32) = (1200, 630);
pub const DESCRIPTION_MAX: usize = 160;

fn newest_first(a: Option<When>, b: Option<When>) -> std::cmp::Ordering {
    match (a, b) {
        (Some(x), Some(y)) => y.cmp(&x),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

impl<'a> View<'a> {
    fn ui(&self, k: &str) -> String {
        esc(self.d.ui.get(k))
    }
    fn label(&self, facet: &str, id: &str) -> String {
        esc(&self.d.label(facet, id))
    }
    fn count(&self, n: usize, one: &str, many: &str) -> String {
        format!("{n} {}", if n == 1 { self.ui(one) } else { self.ui(many) })
    }

    /// Events with a date, newest first; equal dates keep the data file's order.
    pub fn dated(&self) -> Vec<&'a Event> {
        let mut v: Vec<&Event> = self.d.events.iter().filter(|e| e.when.is_some()).collect();
        v.sort_by(|a, b| crate::data::newest_first(a, b));
        v
    }

    fn work_events(&self, id: &str) -> (Vec<&'a Event>, Vec<&'a Event>) {
        let mut dated: Vec<&Event> = self
            .d
            .events
            .iter()
            .filter(|e| e.work.as_deref() == Some(id) && e.when.is_some())
            .collect();
        dated.sort_by(|a, b| crate::data::newest_first(a, b));
        let planned = self
            .d
            .events
            .iter()
            .filter(|e| e.work.as_deref() == Some(id) && e.when.is_none())
            .collect();
        (dated, planned)
    }

    /// A dated entry (decision 0043): the date on its own line, in the
    /// metadata type, and what happened just below it, with one small gap
    /// (`--entry-gap`). Every dated entry is made here: a work's preview,
    /// its History, the Log, a collection's own events and the lab sheet.
    /// `after` follows the date on its line (the Log's link to the work);
    /// `more` follows the description (evidence).
    fn entry(date: &str, after: &str, body: &str, more: &str) -> String {
        format!(
            "<p class=\"d\"><span data-shimmer=\"label\">{date}</span>{after}</p><p class=\"dt\">{body}</p>{more}"
        )
    }

    /// The same dated entry with its description in several lines (0061):
    /// an About entry's organisation (and platform), its title and a
    /// sentence more, stacked under the date.
    fn entry_lines(date: &str, lines: &str, more: &str) -> String {
        format!(
            "<p class=\"d\"><span data-shimmer=\"label\">{date}</span></p><div class=\"dt\">{lines}</div>{more}"
        )
    }

    pub fn entry_date_long(e: &Event) -> String {
        match (&e.label, e.when) {
            (Some(l), Some(w)) => format!("{l} {}", w.y),
            (Some(l), None) => l.clone(),
            (None, Some(w)) => w.long(),
            (None, None) => String::new(),
        }
    }

    /// The year of the edition being shown (the newest release's date), so
    /// that a short date can leave out only that year (0163).
    fn edition_year(&self) -> Option<i32> {
        self.updated
            .as_deref()
            .and_then(crate::dates::parse_day)
            .map(|w| w.y)
    }

    fn entry_date_short(e: &Event, year: Option<i32>) -> String {
        match (&e.label, e.when) {
            (Some(l), _) => l.clone(),
            (None, Some(w)) if w.d > 0 || w.m > 0 => w.short_in(year),
            (None, Some(w)) => w.y.to_string(),
            _ => String::new(),
        }
    }

    /// The quiet "Author's account" mark, with its leading space, when an
    /// event is the owner's own statement rather than an independently
    /// checkable event; otherwise nothing. Every place an entry appears
    /// takes the mark from here (0029, 0031).
    fn att(&self, e: &Event) -> String {
        match e.attested_by.as_deref() {
            Some("owner") => format!(" <span class=\"att\">{}</span>", self.ui("owner_stated")),
            _ => String::new(),
        }
    }

    /// An event's text, followed by the mark when it is the owner's own
    /// statement.
    fn said(&self, e: &Event, text: &str) -> String {
        format!("{}{}", esc(text), self.att(e))
    }

    /// The work an event belongs to, resolved from its `work` field alone.
    fn event_work(&self, e: &Event) -> Option<&'a Work> {
        e.work.as_deref().and_then(|w| self.d.work(w))
    }

    /// A Log line: the work's title before the event's text, left out only
    /// when the text already begins with it. A view that shows the title
    /// without the text takes the work from `event_work` instead.
    pub fn log_what(&self, e: &Event) -> (Option<String>, String) {
        match self.event_work(e) {
            Some(w) if !e.text.starts_with(&w.title) => (Some(w.title.clone()), e.text.clone()),
            _ => (None, e.text.clone()),
        }
    }

    fn works_in(&self, coll: Option<&str>) -> Vec<&'a Work> {
        let mut v: Vec<&Work> = self
            .d
            .works
            .iter()
            .filter(|w| match coll {
                Some(c) => w.collections.iter().any(|x| x == c),
                None => w.collections.is_empty(),
            })
            .collect();
        v.sort_by(|a, b| newest_first(self.latest_of(&a.id), self.latest_of(&b.id)));
        v
    }

    fn latest_of(&self, work: &str) -> Option<When> {
        self.work_events(work).0.first().and_then(|e| e.when)
    }

    fn latest_in(&self, coll: Option<&str>) -> Option<When> {
        let works = self
            .works_in(coll)
            .into_iter()
            .filter_map(|w| self.latest_of(&w.id));
        let own = self
            .d
            .events
            .iter()
            .filter(|e| e.work.is_none() && e.collection.as_deref() == coll && coll.is_some())
            .filter_map(|e| e.when);
        works.chain(own).max()
    }

    fn terms_used(&self, facet: &str) -> Vec<(&'a str, &'a str, usize)> {
        self.d
            .facet(facet)
            .iter()
            .filter_map(|t| {
                let n = self
                    .d
                    .works
                    .iter()
                    .filter(|w| w.classes.iter().any(|(_, ids)| ids.contains(&t.id)))
                    .count();
                (n > 0).then_some((t.id.as_str(), t.label.as_str(), n))
            })
            .collect()
    }

    // ---- Shared page parts -------------------------------------------------

    fn head(&self, h: &mut String, title: &str, p: &str, meta: Option<&Meta>) {
        self.head_in(h, title, p, "wrap", meta);
    }

    /// The page shell's opening, with the class of the column the page sits
    /// in ("wrap", or "wrap wide" for a work page's two columns on a wide
    /// screen).
    fn head_in(&self, h: &mut String, title: &str, p: &str, wrap: &str, meta: Option<&Meta>) {
        h.push_str("<!doctype html>\n");
        h.push_str(&format!(
            "<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n",
            esc(&self.d.lang)
        ));
        h.push_str("<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n");
        h.push_str(&format!(
            "<meta http-equiv=\"Content-Security-Policy\" content=\"{CSP}\">\n"
        ));
        h.push_str("<meta name=\"referrer\" content=\"no-referrer\">\n");
        if self.preview {
            h.push_str("<meta name=\"robots\" content=\"noindex\">\n");
        }
        h.push_str(&format!(
            "<title>{}{}</title>\n",
            if self.preview { "DRAFT · " } else { "" },
            esc(title)
        ));
        if let Some(m) = meta {
            h.push_str(&self.meta_lines(m));
        }
        // The icons (0102): the SVG for current browsers, the ICO for the rest,
        // and a square for a phone's home screen. All from the site itself.
        h.push_str(&format!(
            "<link rel=\"icon\" href=\"{p}favicon.ico\" sizes=\"32x32\">\n\
<link rel=\"icon\" href=\"{p}favicon.svg\" type=\"image/svg+xml\">\n\
<link rel=\"apple-touch-icon\" href=\"{p}apple-touch-icon.png\">\n"
        ));
        h.push_str(&format!(
            "<link rel=\"stylesheet\" href=\"{p}style.css\">\n"
        ));
        for (f, w) in [
            ("inter-latin-400-normal", ""),
            ("ibm-plex-mono-latin-400-normal", ""),
        ] {
            let _ = w;
            h.push_str(&format!(
                "<link rel=\"preload\" href=\"{p}fonts/{f}.woff2\" as=\"font\" type=\"font/woff2\" crossorigin>\n"
            ));
        }
        h.push_str(&format!(
            "<link rel=\"alternate\" type=\"application/atom+xml\" href=\"{p}feed.xml\" title=\"{}\">\n",
            esc(&self.d.person.name)
        ));
        h.push_str(&format!(
            "<link rel=\"alternate\" type=\"application/json\" href=\"{p}works.json\">\n"
        ));
        h.push_str(&format!(
            "<script src=\"{p}theme.js\"></script>\n<script src=\"{p}site.js\" defer></script>\n"
        ));
        if self.preview {
            // The shimmer tuning panel: the private preview only.
            h.push_str(&format!("<script src=\"{p}tune.js\" defer></script>\n"));
        }
        h.push_str("</head>\n<body>\n");
        h.push_str(&format!("<div class=\"{wrap}\">\n"));
        h.push_str(&self.signs());
    }

    /// The page's description, its one address (canonical), and what a link
    /// preview shows: Open Graph, which most sites read, and X's large-image
    /// card, which takes the rest from Open Graph (0102). Addresses are absolute,
    /// from the site's address in the approved interface record.
    fn meta_lines(&self, m: &Meta) -> String {
        let site = &self.d.site.url;
        let url = format!("{site}/{}", m.path);
        let (w, h) = SHARE_SIZE;
        format!(
            "<meta name=\"description\" content=\"{desc}\">\n\
<link rel=\"canonical\" href=\"{url}\">\n\
<meta property=\"og:type\" content=\"website\">\n\
<meta property=\"og:site_name\" content=\"{name}\">\n\
<meta property=\"og:title\" content=\"{title}\">\n\
<meta property=\"og:description\" content=\"{desc}\">\n\
<meta property=\"og:url\" content=\"{url}\">\n\
<meta property=\"og:image\" content=\"{site}/{SHARE_IMAGE}\">\n\
<meta property=\"og:image:type\" content=\"image/png\">\n\
<meta property=\"og:image:width\" content=\"{w}\">\n\
<meta property=\"og:image:height\" content=\"{h}\">\n\
<meta property=\"og:image:alt\" content=\"{name}\">\n\
<meta name=\"twitter:card\" content=\"summary_large_image\">\n",
            desc = esc(&m.description),
            url = esc(&url),
            site = esc(site),
            name = esc(&self.d.person.name),
            title = esc(&m.title),
        )
    }

    /// A classification page's description: the label, then the titles of its
    /// works, as whole titles, until DESCRIPTION_MAX characters; then an
    /// ellipsis for the rest (0102).
    fn term_description(&self, label: &str, works: &[&Work]) -> String {
        let phrase = self.d.ui.get("tag_description");
        let with = |titles: &str| phrase.replacen("{}", label, 1).replacen("{}", titles, 1);
        let mut shown: Vec<&str> = Vec::new();
        for w in works {
            let mut next = shown.clone();
            next.push(&w.title);
            let more = next.len() < works.len();
            let text = with(&(next.join(", ") + if more { ", …" } else { "" }));
            if !shown.is_empty() && text.chars().count() > DESCRIPTION_MAX {
                break;
            }
            shown = next;
        }
        let more = shown.len() < works.len();
        with(&(shown.join(", ") + if more { ", …" } else { "" }))
    }

    /// The theme (0062): the alchemical signs for the Sun and the Moon,
    /// above the name, on its left edge. Two buttons, both shown: the
    /// current one in full ink, the other faint. Dark unless the visitor
    /// picks daylight. Shown only with scripts, which do the switching.
    fn signs(&self) -> String {
        format!(
            "<div class=\"signs\" role=\"group\" aria-label=\"{}\">\
<button type=\"button\" class=\"sign\" data-theme-to=\"light\" aria-pressed=\"false\" aria-label=\"{day}\" title=\"{day}\">\
<svg viewBox=\"18 18 64 64\" aria-hidden=\"true\"><circle cx=\"50\" cy=\"50\" r=\"30\"/><circle class=\"f\" cx=\"50\" cy=\"50\" r=\"5.5\"/></svg></button>\
<button type=\"button\" class=\"sign\" data-theme-to=\"dark\" aria-pressed=\"true\" aria-label=\"{night}\" title=\"{night}\">\
<svg viewBox=\"13 18 64 64\" aria-hidden=\"true\"><path d=\"M51.9 19.6A31 31 0 1 0 69 70.8A27 27 0 0 1 51.9 19.6Z\"/></svg></button></div>\n",
            self.ui("theme"),
            day = self.ui("theme_day"),
            night = self.ui("theme_night"),
        )
    }

    fn footer(&self, p: &str) -> String {
        let src = &self.d.site.source;
        let updated = match &self.updated {
            Some(d) => crate::dates::parse_day(d)
                .map(|w| w.long())
                .unwrap_or_default(),
            None if self.preview => "[the date of the newest release]".into(),
            None => String::new(),
        };
        // The colophon (0057), as the structured editorial colophon (version A;
        // 0138, 0140). Edition and Catalogue lead, their figures in the text
        // face; Build and Integrity sit quieter; under a hairline, Source &
        // verification and the files for machines. Every word, the edition's
        // form and both verification addresses come from the interface record.
        // The counts are of the records eligible for publication (approved, and
        // everything they refer to published too), never of drafts.
        let published = crate::approval::published(self.units);
        let records = published.len();
        let works = published.iter().filter(|k| k.starts_with("work:")).count();
        let edition = match self.edition {
            Some(n) => self
                .d
                .ui
                .get("edition_value")
                .replacen("{}", &format!("{n:03}"), 1),
            None if self.preview => "[the newest release's number]".into(),
            None => String::new(),
        };
        let row = |class: &str, label: &str, value: String| {
            format!("<div class=\"{class}\"><dt>{label}</dt><dd>{value}</dd></div>\n")
        };
        let sep = "<span class=\"sep\"> · </span>";
        let mut rows = String::new();
        if !edition.is_empty() {
            let date = if updated.is_empty() {
                String::new()
            } else {
                format!("<span class=\"sub\" data-shimmer=\"label\">{}</span>", esc(&updated))
            };
            rows.push_str(&row(
                "lead",
                &self.ui("edition"),
                format!("<span class=\"num\" data-shimmer=\"label\">{}</span>{date}", esc(&edition)),
            ));
        }
        rows.push_str(&row(
            "lead",
            &self.ui("catalogue"),
            format!(
                "<span class=\"num\">{}</span><span class=\"sub\">{}</span>",
                self.count_grouped(works, "work_one", "work_many"),
                self.count_grouped(records, "record_one", "record_many")
            ),
        ));
        rows.push_str(&row("quiet", &self.ui("build"), self.ui("build_value")));
        rows.push_str(&row("quiet", &self.ui("integrity"), self.ui("integrity_value")));
        let verify = [
            (src.as_str(), "repository"),
            (self.d.ui.get("checksums_url"), "checksums"),
            (self.d.ui.get("rebuild_url"), "rebuild"),
        ]
        .iter()
        .map(|(u, k)| self.link(u, "", &self.ui(k)))
        .collect::<Vec<_>>()
        .join(sep);
        rows.push_str(&row("wide src", &self.ui("verification"), verify));
        // The files for programs, labelled like the rest; the label drops the
        // colon a sentence needs ("For machines:", 0109).
        let m = self.ui("machines");
        let machines = m.strip_suffix(':').unwrap_or(&m);
        let files = ["works.json", "llms.txt", "feed.xml", "graph.json"]
            .iter()
            .map(|f| format!("<a href=\"{p}{f}\">{f}</a>"))
            .collect::<Vec<_>>()
            .join(sep);
        rows.push_str(&row("wide files", machines, files));
        // The description every link to another website points to (0140): once
        // per page, never shown.
        format!(
            "<footer class=\"foot\">\n<dl class=\"colophon\">\n{rows}</dl>\n<span id=\"{NEW_TAB}\" hidden>{}</span>\n</footer>\n",
            self.ui("new_tab")
        )
    }

    /// A count with its noun, the figure grouped in thousands ("2,400 works").
    fn count_grouped(&self, n: usize, one: &str, many: &str) -> String {
        let d = n.to_string();
        let mut g = String::new();
        for (i, c) in d.chars().enumerate() {
            if i > 0 && (d.len() - i).is_multiple_of(3) {
                g.push(',');
            }
            g.push(c);
        }
        format!("{g} {}", if n == 1 { self.ui(one) } else { self.ui(many) })
    }

    /// Every link to another website goes through here (0136, 0140). It opens
    /// in a new tab; rel="noopener noreferrer" keeps the other site from
    /// reaching back into this page and from learning which page sent the
    /// visitor; its description, the interface's words "(opens in a new tab)"
    /// held once per page in the footer, is said by screen readers. The words
    /// are a description, not part of the link's text, so a link whose text is
    /// an address still shows and copies exactly that address (0108). Links
    /// inside the site, to its machine-readable files and to email are written
    /// as they always were. Every page is checked for this (release_tests.rs,
    /// and the browser suite's newTabs).
    fn link(&self, href: &str, attrs: &str, inner: &str) -> String {
        if !outside(href, &self.d.site.url) {
            return format!("<a href=\"{}\"{attrs}>{inner}</a>", esc(href));
        }
        format!(
            "<a href=\"{}\"{attrs} target=\"_blank\" rel=\"noopener noreferrer\" aria-describedby=\"{NEW_TAB}\">{inner}</a>",
            esc(href)
        )
    }

    fn close(&self, h: &mut String, p: &str) {
        h.push_str(&self.footer(p));
        h.push_str("</div>\n");
        // The private preview's notice sits below the page's frame (0066), so
        // the top and the footer look as they will on the site, short pages
        // included.
        if self.preview {
            h.push_str("<div class=\"wrap tail\"><p class=\"draft\" data-shimmer=\"off\">DRAFT PREVIEW. Not the site, and never published. It shows every record in the data file as if all were approved. Marked lines would not appear.</p></div>\n");
        }
        h.push_str("</body>\n</html>\n");
    }

    /// A metadata chip. As a link on pages and in the Index; as plain text
    /// inside a disclosure row, so it never competes with the row's tap.
    fn chip(&self, id: &str, text: &str, p: &str, link: bool, n: Option<usize>) -> String {
        let count = n
            .map(|n| format!(" <span class=\"n\">{n}</span>"))
            .unwrap_or_default();
        if link {
            format!(
                "<a class=\"chip\" data-shimmer=\"tag\" href=\"{p}t/{}/\">{}{count}</a>",
                esc(id),
                esc(text)
            )
        } else {
            format!(
                "<span class=\"chip\" data-shimmer=\"tag\">{}{count}</span>",
                esc(text)
            )
        }
    }

    fn evidence(&self, e: &Event, p: &str) -> String {
        let mut h = String::new();
        for x in &e.evidence {
            h.push_str(&self.evidence_item(x, p));
        }
        h
    }

    /// A verification receipt, shown under its evidence: when it was checked
    /// and by which method. The full receipt (how, scope, result) is in the
    /// public data and works.json.
    fn receipt(&self, x: &Evidence) -> String {
        let Some(c) = &x.check else {
            return String::new();
        };
        let when = crate::dates::parse_day(&c.date)
            .map(|w| w.long())
            .unwrap_or_else(|| c.date.clone());
        format!(
            "<span class=\"rcpt\" data-shimmer=\"label\">{} {} · {}</span>",
            self.ui("checked"),
            esc(&when),
            self.label("check_method", &c.method)
        )
    }

    fn evidence_item(&self, x: &Evidence, p: &str) -> String {
        let html = self.evidence_line(x, p);
        let r = self.receipt(x);
        if html.is_empty() || r.is_empty() {
            return html;
        }
        html.replacen("</p>", &format!("{r}</p>"), 1)
    }

    fn evidence_line(&self, x: &Evidence, p: &str) -> String {
        let kind = self.label("evidence_kind", &x.kind);
        let lead = x.label.as_deref().map(esc).unwrap_or(kind);
        match x.kind.as_str() {
            "contract" => {
                let (Some(a), Some(c)) = (&x.address, &x.chain) else { return String::new() };
                let explorer = self.d.chain(c).map(|x| x.explorer.as_str()).unwrap_or("");
                if x.check.is_some() {
                    format!(
                        "<p class=\"ev\"><span class=\"evl\">{lead}</span> {}</p>",
                        self.link(&format!("{explorer}{a}"), " class=\"hex\" data-shimmer=\"address\"", &esc(a))
                    )
                } else if self.preview {
                    format!("<p class=\"ev wh\">{lead} {} [not yet checked on chain; will not show until research records its check]</p>", esc(a))
                } else {
                    String::new()
                }
            }
            "work" => match x.target.as_deref().and_then(|t| self.d.work(t)) {
                Some(w) => format!("<p class=\"ev\"><span class=\"evl\">{lead}</span> <a href=\"{p}w/{}/\">{}</a></p>", esc(&w.id), esc(&w.title)),
                None => String::new(),
            },
            _ => match &x.url {
                Some(u) => format!(
                    "<p class=\"ev\"><span class=\"evl\">{lead}</span> {}</p>",
                    self.link(u, " class=\"addr\"", &address_breaks(u.trim_start_matches("https://")))
                ),
                None => String::new(),
            },
        }
    }

    // ---- The homepage -----------------------------------------------------

    pub fn render(&self) -> Vec<File> {
        let mut files = vec![("index.html".to_string(), self.home())];
        for w in &self.d.works {
            files.push((format!("w/{}/index.html", w.id), self.work_page(w)));
        }
        for f in CLASS_FACETS {
            for (id, _, _) in self.terms_used(f) {
                files.push((format!("t/{id}/index.html"), self.term_page(f, id)));
            }
        }
        files
    }

    fn home(&self) -> String {
        let mut h = String::new();
        // The browser's tab keeps the name; a link preview's title line says
        // what the site is (0194), since its picture and site name already
        // show the name.
        let meta = Meta {
            path: String::new(),
            title: self.d.ui.get("share_title").to_string(),
            description: self.d.person.statement.first().cloned().unwrap_or_default(),
        };
        self.head(&mut h, &self.d.person.name, "", Some(&meta));
        h.push_str(&self.masthead());
        h.push_str("<main>\n");
        h.push_str(&self.collections());
        h.push_str(&self.documents());
        h.push_str("</main>\n");
        self.close(&mut h, "");
        h
    }

    fn masthead(&self) -> String {
        let mut h = String::from("<header class=\"mast\">\n");
        h.push_str(&format!(
            "<h1 class=\"name\" data-shimmer=\"title\">{}</h1>\n",
            esc(&self.d.person.name)
        ));
        // Each item of the statement is its own paragraph (0089).
        for para in &self.d.person.statement {
            h.push_str(&format!("<p class=\"intro\">{}</p>\n", keep_ranges(para)));
        }
        h.push_str("</header>\n");
        h
    }

    /// The Collections heading, with the newest dated entry beside it (0089):
    /// "Latest · date" and the work's title as a link, or the entry itself
    /// when it belongs to no work. The line is a paragraph beside the heading,
    /// never part of it. The stylesheet leaves it out on phones, keeps it to
    /// one line, and shortens a title past about 40 characters on screen; the
    /// page keeps the whole title for the link and for screen readers.
    fn collections_head(&self) -> String {
        self.collections_head_with(self.dated().into_iter().next())
    }

    /// The Collections heading, with Latest beside it for the given entry.
    fn collections_head_with(&self, latest: Option<&Event>) -> String {
        let head = format!(
            "<h2 class=\"glabel\" id=\"g-coll\"><span data-shimmer=\"label\">{}</span></h2>",
            self.ui("collections_heading")
        );
        let Some(e) = latest else {
            return format!("<div class=\"ghead\">{head}</div>\n");
        };
        // Latest shows a work's title, not the event's words, so the work is
        // resolved directly; the Log's rule for leaving the title out does not
        // apply here. The mark sits outside the shortened title, so it is
        // never cut off.
        let what = match self.event_work(e) {
            Some(w) => format!(
                "<a class=\"gl-w\" data-shimmer=\"title\" href=\"w/{}/\">{}</a>",
                esc(&w.id),
                esc(&w.title)
            ),
            None => format!("<span class=\"gl-w\">{}</span>", esc(&e.text)),
        };
        format!(
            "<div class=\"ghead\">{head}<p class=\"glatest\"><span class=\"lbl\" data-shimmer=\"label\">{} · {}</span> {what}{}</p></div>\n",
            self.ui("latest"),
            esc(&e.when.map(|w| w.short_in(self.edition_year())).unwrap_or_default()),
            self.att(e)
        )
    }

    fn collections(&self) -> String {
        let mut rows: Vec<(Option<When>, String)> = self
            .d
            .collections
            .iter()
            .filter(|c| {
                !self.works_in(Some(&c.id)).is_empty()
                    || self
                        .d
                        .events
                        .iter()
                        .any(|e| e.collection.as_deref() == Some(&c.id))
            })
            .map(|c| (self.latest_in(Some(&c.id)), self.folder(Some(c))))
            .collect();
        rows.sort_by(|a, b| newest_first(a.0, b.0));
        if !self.works_in(None).is_empty() {
            rows.push((None, self.folder(None)));
        }
        if rows.is_empty() {
            return String::new();
        }
        let mut h = format!(
            "<section class=\"group\" aria-labelledby=\"g-coll\">\n{}",
            self.collections_head()
        );
        for (_, r) in rows {
            h.push_str(&r);
        }
        h.push_str("</section>\n");
        h
    }

    fn folder(&self, c: Option<&Collection>) -> String {
        let cid = c.map(|c| c.id.as_str());
        let works = self.works_in(cid);
        let (id, name) = match c {
            Some(c) => (c.id.clone(), esc(&c.name)),
            None => ("independent".to_string(), self.ui("independent")),
        };
        let mut meta = vec![];
        if !works.is_empty() {
            meta.push(self.count(works.len(), "work_one", "work_many"));
        }
        match (self.latest_in(cid), c) {
            (Some(w), _) => meta.push(w.short_in(self.edition_year())),
            (None, Some(c)) => meta.push(format!("{} {}", self.ui("since"), c.since)),
            _ => {}
        }
        // A collection's featured tags sit under its name on the closed row.
        // They are labels, not links: tapping anywhere on the row opens it.
        let tags: Vec<String> = c
            .map(|c| c.featured.as_slice())
            .unwrap_or_default()
            .iter()
            .filter_map(|i| {
                let f = self.d.class_facet(i)?;
                Some(self.chip(i, &self.d.label(f, i), "", false, None))
            })
            .collect();
        let tags = if tags.is_empty() {
            String::new()
        } else {
            format!("<span class=\"rtags\">{}</span>", tags.join(""))
        };
        let mut h = format!(
            "<details class=\"row coll\" id=\"{}\">\n<summary><span class=\"ico\">{}{}</span><span class=\"rname\" data-shimmer=\"title\">{name}</span><span class=\"rmeta\" data-shimmer=\"label\">{}</span>{tags}</summary>\n<div class=\"rbody tree\">\n",
            esc(&id),
            icon("folder", "closed"),
            icon("folder_open", "open"),
            meta.join(" · ")
        );
        if let Some(c) = c {
            h.push_str(&format!("<p class=\"cline\">{}</p>\n", esc(&c.line)));
        }
        // The folder's main works first; its essays gathered in one Writing
        // row at the end, which opens like the others (0194). The grouping
        // follows each work's kind, so a new essay finds its place by itself.
        let (writing, main): (Vec<&Work>, Vec<&Work>) =
            works.iter().copied().partition(|w| in_writing_row(w));
        h.push_str("<ul class=\"items works\">\n");
        for w in &main {
            h.push_str(&format!("<li>{}</li>\n", self.preview_row(w, Some(&id))));
        }
        if !writing.is_empty() {
            h.push_str(&format!("<li>{}</li>\n", self.writing_row(&writing, &id)));
        }
        h.push_str("</ul>\n");
        if let Some(c) = cid {
            // A folder's own entries read newest first, as every history on
            // the site does (the Log, a work's History); entries with no date
            // come last. Never the data file's order (0091).
            let mut own: Vec<&Event> = self
                .d
                .events
                .iter()
                .filter(|e| e.work.is_none() && e.collection.as_deref() == Some(c))
                .collect();
            own.sort_by(|a, b| crate::data::newest_first(a, b));
            if !own.is_empty() {
                h.push_str("<ol class=\"rail mini\">\n");
                for e in own {
                    h.push_str(&format!(
                        "<li class=\"rec entry\">{}</li>\n",
                        Self::entry(
                            &esc(&Self::entry_date_long(e)),
                            "",
                            &self.said(e, &e.text),
                            ""
                        )
                    ));
                }
                h.push_str("</ol>\n");
            }
        }
        h.push_str("</div>\n</details>\n");
        h
    }

    /// A work's lifecycle stage: one reusable component, driven by the
    /// vocabulary. A rounded chip with a small coloured dot; the colour comes
    /// from the stage's id in the stylesheet, and a stage with no colour of its
    /// own is shown neutral. It is a statement of stage, not a topic: never a
    /// link, and never a claim that anything was checked or is running now.
    fn stage(&self, id: &str) -> String {
        self.stage_chip(id, true)
    }

    /// The stage chip; `named` adds the hidden word "Stage:" for screen
    /// readers, left out where a visible label already names it.
    fn stage_chip(&self, id: &str, named: bool) -> String {
        let name = if named {
            format!("<span class=\"vh\">{}: </span>", self.ui("stage"))
        } else {
            String::new()
        };
        format!(
            "<span class=\"stage\" data-stage=\"{}\"><span class=\"stage-dot\" aria-hidden=\"true\"></span>{name}<span class=\"stage-label\" data-shimmer=\"label\">{}</span></span>",
            esc(id),
            self.label("lifecycle", id)
        )
    }

    /// One piece in the Writing list: the year of its latest published entry,
    /// then its title. A piece with no dated entry is never shown next to an
    /// empty slot: the year column holds a dash, and its stage follows the
    /// title in the same small type as the years, in the vocabulary's own
    /// words (decision 0081). The dash is only a mark, hidden from screen
    /// readers; the stage is what they read.
    fn writing_item(&self, when: Option<When>, w: &Work) -> String {
        let link = format!("<a href=\"w/{}/\">{}</a>", esc(&w.id), esc(&w.title));
        match when {
            Some(x) => format!(
                "<li><span class=\"d\" data-shimmer=\"label\">{}</span>{link}</li>\n",
                x.y
            ),
            None => {
                let stage = w
                    .lifecycle
                    .as_deref()
                    .map(|l| {
                        format!(
                            " <span class=\"ws\" data-shimmer=\"label\">{}</span>",
                            self.label("lifecycle", l)
                        )
                    })
                    .unwrap_or_default();
                format!(
                    "<li><span class=\"d\" aria-hidden=\"true\">—</span><span class=\"wt\">{link}{stage}</span></li>\n"
                )
            }
        }
    }

    /// A work's row inside a folder: the title, its one-line summary, then
    /// one metadata row with the stage first and the featured tags after a
    /// thin divider. Opening it adds what the row does not show: the latest
    /// entry and the way to the work's own page.
    /// A work in two folders (A System of Record for Education Decision
    /// Context is in Discriminology and AEIIEA) keeps its plain id, `p-{id}`,
    /// in its first folder; in another, the id names that folder too, so each
    /// id is used once on the page and a link to the work opens one row (0103).
    fn preview_row(&self, w: &Work, folder: Option<&str>) -> String {
        let row_id = Self::row_id(w, folder);
        let summary = w
            .summary
            .as_deref()
            .map(|x| format!("<span class=\"psum\">{}</span>", esc(x)))
            .unwrap_or_default();
        let meta = self.meta_row(w);
        let mut h = format!(
            "<details class=\"prev\" id=\"{}\"><summary><span class=\"ptitle\" data-shimmer=\"title\">{}</span>{summary}{meta}</summary>\n<div class=\"pbody\">\n",
            esc(&row_id),
            esc(&w.title)
        );
        if let Some(e) = self.work_events(&w.id).0.first() {
            h.push_str(&format!(
                "<div class=\"plast entry\">{}</div>\n",
                Self::entry(
                    &esc(&Self::entry_date_long(e)),
                    "",
                    &self.said(e, &e.text),
                    ""
                )
            ));
        }
        h.push_str(&format!(
            "<p class=\"open\"><a href=\"w/{}/\">{} →</a></p>\n</div>\n</details>",
            esc(&w.id),
            self.ui("open_work")
        ));
        h
    }

    /// A work's id on the homepage: `p-{id}`, or `p-{id}-in-{folder}` in a
    /// folder that is not its first (0103). Kept wherever the work is shown in
    /// a folder, its own row or the Writing row, so links to it keep working.
    fn row_id(w: &Work, folder: Option<&str>) -> String {
        match folder {
            Some(f) if w.collections.first().is_some_and(|c| c != f) => {
                format!("p-{}-in-{f}", w.id)
            }
            _ => format!("p-{}", w.id),
        }
    }

    /// A folder's Writing row (0194): one row, closed, holding the folder's
    /// essays, which opens like every other row. Inside, each essay is a link
    /// row, the component the tag pages use: its title, its one line and its
    /// labels, then the way to its page. There is no [+]: nothing opens in
    /// between. Its stage is left out when it is the stage every piece here
    /// has (WRITING_STAGE), so any other stage still shows. Only approved
    /// words: the Writing heading, the count's nouns, "Open work".
    fn writing_row(&self, pieces: &[&Work], folder: &str) -> String {
        let mut h = format!(
            "<details class=\"prev wrow\"><summary><span class=\"ptitle\" data-shimmer=\"title\">{}</span><span class=\"psum\">{}</span></summary>\n<div class=\"pbody\">\n<ul class=\"wl-list\">\n",
            self.ui("writing_heading"),
            self.count(pieces.len(), "piece_one", "piece_many")
        );
        for w in pieces {
            let summary = w
                .summary
                .as_deref()
                .map(|x| format!("<span class=\"psum\">{}</span>", esc(x)))
                .unwrap_or_default();
            h.push_str(&format!(
                "<li class=\"wl wl-open\" id=\"{}\"><a class=\"ptitle\" data-shimmer=\"title\" href=\"w/{}/\">{}</a>{summary}{}<p class=\"open\"><a href=\"w/{}/\">{} →</a></p></li>\n",
                esc(&Self::row_id(w, Some(folder))),
                esc(&w.id),
                esc(&w.title),
                self.meta_row_shown(w, w.lifecycle.as_deref() != Some(WRITING_STAGE)),
                esc(&w.id),
                self.ui("open_work")
            ));
        }
        h.push_str("</ul>\n</div>\n</details>");
        h
    }

    /// A work's metadata row, shared by the homepage rows, related works and
    /// tag pages: the stage first, then the featured tags after a thin
    /// divider. The tags are plain text here, never links.
    fn meta_row(&self, w: &Work) -> String {
        self.meta_row_shown(w, true)
    }

    /// The metadata row, with or without the stage. Without it, the tags run
    /// across the whole row, wrapping where they must.
    fn meta_row_shown(&self, w: &Work, with_stage: bool) -> String {
        let tags: Vec<String> = w
            .featured
            .iter()
            .filter_map(|id| {
                self.d
                    .class_facet(id)
                    .map(|f| self.chip(id, &self.d.label(f, id), "", false, None))
            })
            .collect();
        // The stage and the divider travel together, so the divider never
        // ends up alone on a line.
        let stage = w
            .lifecycle
            .as_deref()
            .filter(|_| with_stage)
            .map(|l| {
                let sep = if tags.is_empty() {
                    ""
                } else {
                    "<span class=\"stage-sep\" aria-hidden=\"true\"></span>"
                };
                format!("<span class=\"stage-group\">{}{sep}</span>", self.stage(l))
            })
            .unwrap_or_default();
        if stage.is_empty() && tags.is_empty() {
            String::new()
        } else {
            // With a stage, the tags are a group of their own beside it, so a
            // second line of tags starts under the first tag, never under the
            // stage (0109).
            let tags = if stage.is_empty() || tags.is_empty() {
                tags.join("")
            } else {
                format!("<span class=\"ptags\">{}</span>", tags.join(""))
            };
            format!("<span class=\"prow\">{stage}{tags}</span>")
        }
    }

    // ---- Indexes & Documents ----------------------------------------------

    fn doc_row(&self, id: &str, ico: &str, name: &str, meta: &str, body: &str) -> String {
        self.fold_row(id, ico, name, meta, body, false)
    }

    /// A document row. `tree` marks one whose body holds a list of items
    /// (0058): it then draws the folders' line and branches to them, from
    /// the one set of rules for any row that holds items.
    fn fold_row(
        &self,
        id: &str,
        ico: &str,
        name: &str,
        meta: &str,
        body: &str,
        tree: bool,
    ) -> String {
        let tree = if tree { " tree" } else { "" };
        format!(
            "<details class=\"row doc\" id=\"{id}\">\n<summary><span class=\"ico\">{}</span><span class=\"rname\" data-shimmer=\"title\">{name}</span><span class=\"rmeta\" data-shimmer=\"label\">{meta}</span></summary>\n<div class=\"rbody{tree}\">\n{body}</div>\n</details>\n",
            icon(ico, "")
        )
    }

    /// One section of About (0058), made as a folder's work is: its title and
    /// one-line summary on the closed row, and, opened, its dated entries,
    /// each from the dated-entry component, stacked (0061): the date, who
    /// (and on what platform), the title, a sentence more. An entry with an address
    /// (a certificate's credential page) ends with "Open credential ↗" on a
    /// line of its own, the same link as an opened work's "Open work" (0060).
    fn about_section(&self, s: &crate::data::AboutSection) -> String {
        let mut h = format!(
            "<details class=\"prev\" id=\"about-{}\"><summary><span class=\"ptitle\" data-shimmer=\"title\">{}</span><span class=\"psum\">{}</span></summary>\n<div class=\"pbody\">\n",
            esc(&s.id),
            esc(&s.title),
            esc(&s.summary)
        );
        for e in &s.entries {
            let link = e
                .url
                .as_deref()
                .map(|u| {
                    format!(
                        "<p class=\"open\">{}</p>",
                        self.link(u, "", &self.ui("about_link"))
                    )
                })
                .unwrap_or_default();
            let mut lines = String::new();
            if let Some(o) = &e.org {
                let via = e
                    .via
                    .as_deref()
                    .map(|v| format!(" · {}", esc(v)))
                    .unwrap_or_default();
                lines.push_str(&format!("<p class=\"eorg\">{}{via}</p>", esc(o)));
            }
            lines.push_str(&format!("<p class=\"ettl\">{}</p>", esc(&e.title)));
            if let Some(d) = &e.detail {
                lines.push_str(&format!("<p class=\"edet\">{}</p>", esc(d)));
            }
            h.push_str(&format!(
                "<div class=\"entry\">{}</div>\n",
                Self::entry_lines(&esc(&e.when), &lines, &link)
            ));
        }
        h.push_str("</div>\n</details>");
        h
    }

    /// How I build's diagram (0098, 0099): the steps top to bottom, centred,
    /// a solid arrow from each to the next, and dashed return paths in lanes on
    /// both sides: the longest return on the left, outermost; the next on the
    /// right; the next on the left, inside. Every word comes from the record;
    /// only the geometry is here. Horizontal positions are fractions of the
    /// drawing's width, so the boxes widen with the screen while the lettering
    /// keeps its size; the drawing is never scaled. Static, self-contained,
    /// coloured by the site's named values, and hidden from screen readers,
    /// which read the lists after it (shown in its place on very narrow screens).
    fn how_diagram(&self, dg: &crate::data::Diagram) -> String {
        const NH: i64 = 46; // a step's box
        const GAP: i64 = 24; // between boxes, for the arrow
        const BOX_L: f64 = 13.0; // the boxes' left edge, % of the width
        const BOX_R: f64 = 87.0;
        const LANES: [f64; 2] = [4.5, 8.75]; // outer and inner lane, % from either side
        const CHAR: f64 = 6.46; // a label's advance per character (mono 9.5 px, 0.08 em apart)
        let top = |i: usize| i as i64 * (NH + GAP);
        let mid = |step: usize| top(step - 1) + NH / 2;
        let h = top(dg.steps.len()) - GAP;
        let mut s = format!(
            "<svg class=\"hd\" width=\"420\" height=\"{h}\" aria-hidden=\"true\" focusable=\"false\">"
        );
        for (i, st) in dg.steps.iter().enumerate() {
            let y = top(i);
            s.push_str(&format!(
                "<rect class=\"hd-box\" x=\"{BOX_L}%\" y=\"{}.5\" width=\"{}%\" height=\"{}\" rx=\"4\"/><text class=\"hd-t\" x=\"50%\" y=\"{}\" text-anchor=\"middle\">{}</text><text class=\"hd-d\" x=\"50%\" y=\"{}\" text-anchor=\"middle\">{}</text>",
                y,
                BOX_R - BOX_L,
                NH - 1,
                y + 20,
                esc(&st.title),
                y + 36,
                esc(&st.detail)
            ));
            if i + 1 < dg.steps.len() {
                let (y0, y1) = (y + NH + 3, y + NH + GAP - 2);
                s.push_str(&format!(
                    "<svg x=\"50%\" overflow=\"visible\"><path class=\"hd-a\" d=\"M0 {y0}V{}\"/><path class=\"hd-h\" d=\"M-4 {}L0 {y1}L4 {}Z\"/></svg>",
                    y1 - 4,
                    y1 - 5,
                    y1 - 5
                ));
            }
        }
        // Lanes: longest first, alternating sides, the first on each side outermost.
        let mut order: Vec<&crate::data::Return> = dg.returns.iter().collect();
        order.sort_by_key(|r| (std::cmp::Reverse(r.from - r.to), r.to));
        for (k, r) in order.iter().enumerate() {
            let left = k % 2 == 0;
            let lane = LANES[k / 2];
            let (lx, edge) = if left {
                (lane, BOX_L)
            } else {
                (100.0 - lane, BOX_R)
            };
            let (ya, yb) = (mid(r.from), mid(r.to));
            s.push_str(&format!(
                "<line class=\"hd-r\" x1=\"{edge}%\" y1=\"{ya}\" x2=\"{lx}%\" y2=\"{ya}\"/><line class=\"hd-r\" x1=\"{lx}%\" y1=\"{ya}\" x2=\"{lx}%\" y2=\"{yb}\"/><line class=\"hd-r\" x1=\"{lx}%\" y1=\"{yb}\" x2=\"{edge}%\" y2=\"{yb}\"/>"
            ));
            let d = if left { -6 } else { 6 };
            s.push_str(&format!(
                "<svg x=\"{edge}%\" overflow=\"visible\"><path class=\"hd-h\" d=\"M0 {yb}L{d} {}L{d} {}Z\"/></svg>",
                yb - 4,
                yb + 4
            ));
            if let Some(l) = &r.label {
                let up = l.to_uppercase();
                let len = (up.chars().count() as f64 * CHAR).round() as i64 + 10;
                let ym = (ya + yb) / 2;
                s.push_str(&format!(
                    "<svg x=\"{lx}%\" overflow=\"visible\"><rect class=\"hd-lb\" x=\"-6\" y=\"{}\" width=\"12\" height=\"{len}\"/><text class=\"hd-l\" transform=\"translate(0 {ym}) rotate(-90)\" text-anchor=\"middle\" dy=\".35em\">{}</text></svg>",
                    ym - len / 2,
                    esc(&up)
                ));
            }
        }
        s.push_str("</svg>");
        // The text equivalent: what the drawing shows, in order.
        let mut alt = String::from("<ol class=\"hd-alt\" data-shimmer=\"off\">");
        for st in &dg.steps {
            alt.push_str(&format!(
                "<li>{}: {}.</li>",
                esc(&st.title),
                esc(&st.detail)
            ));
        }
        alt.push_str("</ol><ul class=\"hd-alt\" data-shimmer=\"off\">");
        for r in &dg.returns {
            let line = crate::data::return_words(self.d.ui.get("diagram_return"), dg, r);
            alt.push_str(&format!("<li>{}.</li>", esc(&line)));
        }
        alt.push_str("</ul>");
        format!(
            "<figure class=\"howfig\">{s}<figcaption class=\"hd-c\">{}</figcaption>{alt}</figure>\n",
            esc(&dg.caption)
        )
    }

    fn documents(&self) -> String {
        let mut rows = String::new();
        // Index
        let mut body = String::new();
        let mut total = 0;
        for f in CLASS_FACETS {
            let used = self.terms_used(f);
            if used.is_empty() {
                continue;
            }
            total += used.len();
            let chips: Vec<String> = used
                .iter()
                .map(|(id, label, n)| self.chip(id, label, "", true, Some(*n)))
                .collect();
            body.push_str(&format!(
                "<p class=\"flabel\" data-shimmer=\"label\">{}</p>\n<p class=\"chips\">{}</p>\n",
                self.ui(&format!("facet_{f}")),
                chips.join("")
            ));
        }
        if total > 0 {
            rows.push_str(&self.doc_row(
                "index",
                "sell",
                &self.ui("index_heading"),
                &self.count(total, "tag_one", "tag_many"),
                &body,
            ));
        }
        // Log
        let dated = self.dated();
        if let Some(first) = dated.first() {
            let mut months: Vec<(String, Vec<&Event>)> = vec![];
            for e in &dated {
                let w = e.when.unwrap_or(When { y: 0, m: 0, d: 0 });
                let key = if w.m > 0 {
                    When {
                        y: w.y,
                        m: w.m,
                        d: 0,
                    }
                    .long()
                } else {
                    w.y.to_string()
                };
                match months.last_mut() {
                    Some((k, v)) if *k == key => v.push(e),
                    _ => months.push((key, vec![e])),
                }
            }
            // A month: its label, then its entries on a rail, each stacked
            // as every dated entry is (0061, 0100): the date; the work's
            // name, a quiet link; then what happened.
            let month = |(k, es): &(String, Vec<&Event>)| -> String {
                let mut m = format!("<li class=\"month\"><p class=\"mlabel\" data-shimmer=\"label\">{}</p>\n<ol class=\"rail\">\n", esc(k));
                for e in es {
                    let who = e
                        .work
                        .as_deref()
                        .and_then(|w| self.d.work(w))
                        .map(|w| {
                            format!(
                                "<p class=\"eorg\"><a href=\"w/{}/\">{}</a></p>",
                                esc(&w.id),
                                esc(&w.title)
                            )
                        })
                        .unwrap_or_default();
                    m.push_str(&format!(
                        "<li class=\"rec entry\" id=\"e-{}\">{}</li>\n",
                        e.id,
                        Self::entry_lines(
                            &esc(&Self::entry_date_short(e, self.edition_year())),
                            &format!("{who}<p>{}</p>", self.said(e, &e.text)),
                            ""
                        )
                    ));
                }
                m.push_str("</ol></li>\n");
                m
            };
            let shown = self.d.site.log_shown.min(months.len()).max(1);
            let shown_months = {
                // show whole months until about log_shown entries are visible
                let mut n = 0;
                let mut k = 0;
                for (_, es) in &months {
                    if k > 0 && n >= shown {
                        break;
                    }
                    n += es.len();
                    k += 1;
                }
                k
            };
            let mut body = String::from("<ol class=\"months\">\n");
            for m in months.iter().take(shown_months) {
                body.push_str(&month(m));
            }
            body.push_str("</ol>\n");
            // The older entries, by year (0100): a folding row per year,
            // opening to its months. The rest of the newest year is "Earlier
            // in" that year. A year with fewer than LOG_ROW_MIN entries joins
            // the years before it in one row ("2017–2023"); a year with no
            // entries never appears.
            let older: Vec<&(String, Vec<&Event>)> = months.iter().skip(shown_months).collect();
            if !older.is_empty() {
                let newest_year = first.when.map(|w| w.y as i64).unwrap_or(0);
                body.push_str("<ul class=\"items\">\n");
                for (hi, lo, group) in log_years(&older, newest_year) {
                    let title = if hi == newest_year {
                        self.d
                            .ui
                            .get("log_earlier")
                            .replacen("{}", &hi.to_string(), 1)
                    } else if hi == lo {
                        hi.to_string()
                    } else {
                        format!("{lo}\u{2013}{hi}")
                    };
                    let n: usize = group.iter().map(|m| m.1.len()).sum();
                    let mut inner = String::from("<ol class=\"months\">\n");
                    for m in &group {
                        inner.push_str(&month(m));
                    }
                    inner.push_str("</ol>\n");
                    body.push_str(&format!(
                        "<li><details class=\"prev\"><summary><span class=\"ptitle\" data-shimmer=\"title\">{}</span><span class=\"psum\">{}</span></summary>\n<div class=\"pbody\">\n{inner}</div>\n</details></li>\n",
                        esc(&title),
                        self.count(n, "entry_one", "entry_many")
                    ));
                }
                body.push_str("</ul>\n");
            }
            let meta = format!(
                "{} · {}",
                self.count(dated.len(), "entry_one", "entry_many"),
                first.when.map(|w| w.short_in(self.edition_year())).unwrap_or_default()
            );
            rows.push_str(&self.doc_row("log", "history", &self.ui("log_heading"), &meta, &body));
        }
        // Writing
        let mut ws: Vec<(Option<When>, &Work)> = self
            .d
            .works
            .iter()
            .filter(|w| w.kind == "paper" || w.kind == "essay")
            .map(|w| (self.work_events(&w.id).0.last().and_then(|e| e.when), w))
            .collect();
        if !ws.is_empty() {
            ws.sort_by(|a, b| newest_first(a.0, b.0));
            let mut body = String::from("<ul class=\"list\">\n");
            for (when, w) in &ws {
                body.push_str(&self.writing_item(*when, w));
            }
            body.push_str("</ul>\n");
            rows.push_str(&self.doc_row(
                "writing",
                "article",
                &self.ui("writing_heading"),
                &self.count(ws.len(), "piece_one", "piece_many"),
                &body,
            ));
        }
        // How I build (0097 to 0099): the introduction, then the diagram,
        // then the numbered principles, each title on its own line. All of
        // it from the one record.
        if !self.d.how.is_empty() {
            let h = &self.d.how;
            let mut body = String::new();
            for p in &h.intro {
                body.push_str(&format!("<p class=\"para\">{}</p>\n", esc(p)));
            }
            if let Some(dg) = &h.diagram {
                body.push_str(&self.how_diagram(dg));
            }
            body.push_str("<ol class=\"list how\">\n");
            for (i, p) in h.principles.iter().enumerate() {
                body.push_str(&format!(
                    "<li><span class=\"d\">{:02}</span><span><span class=\"pt\">{}</span> <span class=\"px\">{}</span></span></li>\n",
                    i + 1,
                    esc(&p.title),
                    esc(&p.text)
                ));
            }
            body.push_str("</ol>\n");
            rows.push_str(&self.doc_row(
                "how",
                "construction",
                &self.ui("how_heading"),
                &self.count(h.principles.len(), "principle_one", "principle_many"),
                &body,
            ));
        }
        // About (0058): the paragraphs and the contact line, then its
        // sections as a tree, made of the same parts as a folder's works.
        if let Some(a) = &self.d.about {
            let mut body = String::new();
            for p in &a.paragraphs {
                body.push_str(&format!("<p class=\"para\">{}</p>\n", esc(p)));
            }
            body.push_str(&self.contact());
            if !a.sections.is_empty() {
                body.push_str("<ul class=\"items\">\n");
                for s in &a.sections {
                    body.push_str(&format!("<li>{}</li>\n", self.about_section(s)));
                }
                body.push_str("</ul>\n");
            }
            let meta = self
                .d
                .person
                .based_in
                .as_deref()
                .map(esc)
                .unwrap_or_default();
            let tree = !a.sections.is_empty();
            rows.push_str(&self.fold_row(
                "about",
                "person",
                &self.ui("about_heading"),
                &meta,
                &body,
                tree,
            ));
        }
        if rows.is_empty() {
            return String::new();
        }
        format!(
            "<section class=\"group\" aria-labelledby=\"g-docs\">\n<h2 class=\"glabel\" id=\"g-docs\"><span data-shimmer=\"label\">{}</span></h2>\n{rows}</section>\n",
            self.ui("documents_heading")
        )
    }

    fn contact(&self) -> String {
        let p = &self.d.person;
        let mut c: Vec<String> = vec![];
        match &p.email {
            Some(e) => c.push(format!("<a href=\"mailto:{0}\">{0}</a>", esc(e))),
            None if self.preview => c.push("<span class=\"wh\">[email to come]</span>".into()),
            None => {}
        }
        match &p.linkedin {
            Some(l) => c.push(self.link(l, "", &self.ui("contact_linkedin"))),
            None if self.preview => c.push("<span class=\"wh\">[LinkedIn to come]</span>".into()),
            None => {}
        }
        if let Some(g) = &p.github {
            c.push(self.link(g, "", &self.ui("contact_github")));
        }
        if let Some(x) = &p.x {
            c.push(self.link(x, "", &self.ui("contact_x")));
        }
        if c.is_empty() {
            return String::new();
        }
        // The label and a thin divider travel together, as a work's stage and
        // its divider do; the links are a group of their own beside them, so a
        // line that wraps starts under the first link, never under the label.
        format!(
            "<p class=\"contact\"><span class=\"cgroup\"><span class=\"d\">{}</span><span class=\"stage-sep\" aria-hidden=\"true\"></span></span> <span class=\"clinks\">{}</span></p>\n",
            self.ui("contact"),
            c.join(" · ")
        )
    }

    // ---- Work pages and term pages -----------------------------------------
    //
    // A work page is made of components. Each returns its own section, or
    // nothing when it has nothing to show: the header, the facts about the
    // work, its classification, resources, history, credits, related works
    // and the record's provenance. `work_body` arranges them, and `work_page`
    // puts that arrangement inside the page shell (head, crumb, footer). A
    // later layout, such as a desktop workspace with the directory on the
    // left, wraps the same `work_body` in a different shell; the components,
    // the addresses and the data stay as they are.

    fn crumb(&self, p: &str, coll: Option<&Collection>) -> String {
        let mut h = format!(
            "<nav class=\"crumb\" data-shimmer=\"label\"><a href=\"{p}\">{}</a>",
            esc(&self.d.person.name)
        );
        if let Some(c) = coll {
            h.push_str(&format!(
                " <span aria-hidden=\"true\">/</span> <a href=\"{p}#{}\">{}</a>",
                esc(&c.id),
                esc(&c.name)
            ));
        }
        h.push_str("</nav>\n");
        h
    }

    /// One section of a work page: a quiet heading (with an optional note on
    /// its right), then the content. Nothing at all when there is no content.
    fn section(&self, class: &str, id: &str, heading: &str, aside: &str, body: &str) -> String {
        if body.is_empty() {
            return String::new();
        }
        format!(
            "<section class=\"wp-sec {class}\" aria-labelledby=\"h-{id}\">\n<h2 class=\"wp-h\" id=\"h-{id}\" data-shimmer=\"label\">{heading}{aside}</h2>\n{body}</section>\n"
        )
    }

    /// The work's title, and its description as the opening paragraph. The
    /// one-line summary is the row text on the homepage (decision 0025), so
    /// it is not repeated here. The kind is one of the facts, shown once
    /// there (decision 0064).
    fn work_header(&self, w: &Work) -> String {
        let lede = w
            .description
            .as_deref()
            .map(|x| format!("<p class=\"lede\">{}</p>\n", esc(x)))
            .unwrap_or_default();
        format!(
            "<header class=\"wp-head\">\n<h1 class=\"wtitle\" data-shimmer=\"title\">{}</h1>\n{lede}</header>\n",
            esc(&w.title)
        )
    }

    /// Facts about the work: its stage (only when one is established; an
    /// unknown stage is left out, never shown as Planned), its kind, its
    /// collection, and the span of its dated history (0064: what it is, then
    /// where, then when). On a phone they read as
    /// one line under the description; on a wide screen, as a list in the
    /// sidebar. There are no evidence counts (decision 0032).
    fn work_facts(&self, w: &Work, p: &str) -> String {
        let mut f = String::new();
        let mut item = |class: &str, dt: String, dd: String| {
            f.push_str(&format!(
                "<div class=\"f {class}\"><dt>{dt}</dt><dd>{dd}</dd></div>\n"
            ));
        };
        if let Some(l) = &w.lifecycle {
            item("f-stage", self.ui("stage"), self.stage_chip(l, false));
        }
        item(
            "f-kind",
            self.ui("fact_kind"),
            self.label("work_kind", &w.kind),
        );
        let colls: Vec<String> = w
            .collections
            .iter()
            .filter_map(|c| self.d.collection(c))
            .map(|c| format!("<a href=\"{p}#{}\">{}</a>", esc(&c.id), esc(&c.name)))
            .collect();
        let (label, value) = match colls.len() {
            0 => (self.ui("fact_collection"), self.ui("independent")),
            1 => (self.ui("fact_collection"), colls[0].clone()),
            _ => (self.ui("collections_heading"), colls.join(", ")),
        };
        item("f-coll", label, value);
        let (dated, _) = self.work_events(&w.id);
        if let (Some(newest), Some(oldest)) = (dated.first(), dated.last()) {
            // Each date stays on one line; a long span breaks after the dash.
            let one = |e: &Event| esc(&Self::entry_date_long(e)).replace(' ', "\u{a0}");
            let (a, b) = (one(oldest), one(newest));
            let span = if a == b { a } else { format!("{a} – {b}") };
            item(
                "f-dates",
                self.ui("fact_dates"),
                format!("<span data-shimmer=\"label\">{span}</span>"),
            );
        }
        self.section(
            "wp-about",
            "about",
            &self.ui("about_work"),
            "",
            &format!("<dl class=\"wp-facts\">\n{f}</dl>\n"),
        )
    }

    /// The work's classification, grouped by facet; each tag links to its
    /// own page.
    fn classification(&self, w: &Work, p: &str) -> String {
        let mut cls = String::new();
        for (f, ids) in &w.classes {
            if ids.is_empty() {
                continue;
            }
            let chips: Vec<String> = ids
                .iter()
                .map(|id| self.chip(id, &self.d.label(f, id), p, true, None))
                .collect();
            cls.push_str(&format!(
                "<div><dt data-shimmer=\"label\">{}</dt><dd class=\"chips\">{}</dd></div>\n",
                self.ui(&format!("facet_{f}")),
                chips.join("")
            ));
        }
        if cls.is_empty() {
            return String::new();
        }
        self.section(
            "wp-cls",
            "class",
            &self.ui("classification"),
            "",
            &format!("<dl class=\"wp-classes\">\n{cls}</dl>\n"),
        )
    }

    /// The work's public links: what to do (its label), the link, and the
    /// address it goes to. "Resources", not "Artifacts", which is kept for
    /// real artifacts (decision 0032).
    fn resources(&self, w: &Work) -> String {
        let mut h = String::new();
        for l in &w.links {
            match &l.url {
                Some(u) => {
                    let shown = u.trim_start_matches("https://");
                    let (text, addr) = match &l.text {
                        Some(t) => (esc(t), format!("<span class=\"u\">{}</span>", address_breaks(shown))),
                        None => (esc(shown), String::new()),
                    };
                    h.push_str(&format!(
                        "<li class=\"res\"><span class=\"v\" data-shimmer=\"label\">{}</span>{}{addr}</li>\n",
                        esc(&l.label),
                        self.link(u, " data-shimmer=\"title\"", &text)
                    ));
                }
                None if self.preview => h.push_str(&format!(
                    "<li class=\"res wh\">{}: [link to come; this line will not show until it has one]</li>\n",
                    esc(&l.label)
                )),
                None => {}
            }
        }
        if h.is_empty() {
            return String::new();
        }
        self.section(
            "wp-res",
            "res",
            &self.ui("resources"),
            "",
            &format!("<ul class=\"res-list\">\n{h}</ul>\n"),
        )
    }

    fn history(&self, w: &Work, p: &str) -> String {
        let (dated, planned) = self.work_events(&w.id);
        if dated.is_empty() && planned.is_empty() {
            return String::new();
        }
        let mut counts = vec![];
        if !dated.is_empty() {
            counts.push(format!("{} {}", dated.len(), self.ui("history_done")));
        }
        if !planned.is_empty() {
            counts.push(format!(
                "{} {}",
                planned.len(),
                self.ui("planned").to_lowercase()
            ));
        }
        let mut h = String::new();
        if !dated.is_empty() {
            h.push_str("<ol class=\"rail done\">\n");
            for e in &dated {
                h.push_str(&format!(
                    "<li class=\"rec entry\" id=\"e-{}\">{}</li>\n",
                    e.id,
                    Self::entry(
                        &esc(&Self::entry_date_long(e)),
                        "",
                        &self.said(e, &e.text),
                        &self.evidence(e, p)
                    )
                ));
            }
            h.push_str("</ol>\n");
        }
        if !planned.is_empty() {
            h.push_str("<ol class=\"rail plan\">\n");
            for e in &planned {
                let cls = if e.precision == Precision::Planned {
                    " planned"
                } else {
                    ""
                };
                h.push_str(&format!(
                    "<li class=\"rec entry{cls}\" id=\"e-{}\">{}</li>\n",
                    e.id,
                    Self::entry(
                        &esc(e.label.as_deref().unwrap_or(self.d.ui.get("planned"))),
                        "",
                        &self.said(e, &e.text),
                        ""
                    )
                ));
            }
            h.push_str("</ol>\n");
        }
        self.section(
            "wp-hist",
            "hist",
            &self.ui("history"),
            &format!(
                "<span class=\"n\" data-shimmer=\"label\">{}</span>",
                counts.join(" · ")
            ),
            &h,
        )
    }

    fn credits(&self, w: &Work) -> String {
        match &w.credits {
            Some(c) => self.section(
                "wp-cred",
                "cred",
                &self.ui("credits"),
                "",
                &format!("<p class=\"para\">{}</p>\n", esc(c)),
            ),
            None => String::new(),
        }
    }

    /// How another work relates to this one, in the interface's words:
    /// "This work extends" when this work is the source, "Extends this work"
    /// when it is the target. Only approved relationships are shown, never
    /// works that merely share a tag.
    fn relation_line(&self, rtype: &str, outgoing: bool) -> String {
        let rel = self.d.label("relation", rtype);
        let line = if outgoing {
            self.d
                .ui
                .get("related_out")
                .replace("{}", &lower_first(&rel))
        } else {
            self.d.ui.get("related_in").replace("{}", &rel)
        };
        esc(&line)
    }

    fn related(&self, w: &Work, p: &str) -> String {
        let rows: String = self
            .d
            .relations
            .iter()
            .filter(|r| r.source == w.id || r.target == w.id)
            .filter_map(|r| {
                let outgoing = r.source == w.id;
                let o = self.d.work(if outgoing { &r.target } else { &r.source })?;
                let note = r
                    .note
                    .as_deref()
                    .map(|n| format!("<span class=\"rnote\">{}</span>", esc(n)))
                    .unwrap_or_default();
                Some(self.work_link(o, &self.relation_line(&r.rtype, outgoing), &note, p))
            })
            .collect();
        if rows.is_empty() {
            return String::new();
        }
        self.section(
            "wp-rel",
            "rel",
            &self.ui("related"),
            "",
            &format!("<ul class=\"wl-list\">\n{rows}</ul>\n"),
        )
    }

    /// A work as one row that leads to its page: an optional line above it
    /// (how it relates, or where it sits), its title, its one-line summary,
    /// then its stage and featured tags, exactly as on the homepage rows.
    /// Only the title is a link, so it is announced by its title alone; the
    /// whole row is its tap area, and the tags in it are plain text.
    fn work_link(&self, w: &Work, above: &str, extra: &str, p: &str) -> String {
        let above = if above.is_empty() {
            String::new()
        } else {
            format!("<span class=\"rt\">{above}</span>")
        };
        let summary = w
            .summary
            .as_deref()
            .map(|x| format!("<span class=\"psum\">{}</span>", esc(x)))
            .unwrap_or_default();
        format!(
            "<li class=\"wl\">{above}<a class=\"ptitle\" data-shimmer=\"title\" href=\"{p}w/{}/\">{}</a>{summary}{extra}{}</li>\n",
            esc(&w.id),
            esc(&w.title),
            self.meta_row(w)
        )
    }

    /// Where the work's record came from: the release that approved it, its
    /// date and the record's two full fingerprints, SHA-256 and then SHA3-512
    /// (0148), with the record itself beside the page (`record.json`, whose
    /// SHA-256 and SHA3-512 are those fingerprints).
    /// The history entries are records of their own, with their fingerprints
    /// in works.json. `here` is the path from the page to the work's folder.
    fn provenance(&self, w: &Work, p: &str, here: &str) -> String {
        let key = format!("work:{}", w.id);
        let Some(u) = self.units.iter().find(|u| u.key == key) else {
            return String::new();
        };
        let status = match &u.state {
            State::Approved { release, date } => format!(
                "<p>{} {release} · {}</p>\n",
                self.ui("approved_in"),
                esc(&crate::dates::parse_day(date).map(|x| x.long()).unwrap_or_else(|| date.clone()))
            ),
            State::Cleared { release, .. } if self.preview => format!(
                "<p class=\"wh\">[approved in release {release}, but the words have changed since; they need a new release]</p>\n"
            ),
            State::Waiting if self.preview => "<p class=\"wh\">[draft: not approved yet. The fingerprint is of the words as they stand now]</p>\n".to_string(),
            _ => return String::new(),
        };
        // A line may break only between groups of 16 characters, so a
        // fingerprint shows in rows of 32 (or 16 where the column is
        // narrower), never with one stray character: two rows for the
        // SHA-256, four for the SHA3-512 (0087, 0148). <wbr> adds nothing to
        // the text: a copy is still the whole fingerprint, and a screen
        // reader reads it as one.
        let rows = |hex: &str, label: &str| {
            let groups = hex
                .as_bytes()
                .chunks(16)
                .map(|c| esc(&String::from_utf8_lossy(c)))
                .collect::<Vec<_>>()
                .join("<wbr>");
            format!("<p class=\"fp\"><span class=\"fl\">{label}</span> <code>{groups}</code></p>\n")
        };
        let body = format!(
            "{status}{}{}<p class=\"files\"><a href=\"{here}record.json\">{}</a> · <a href=\"{p}works.json\">{}</a></p>\n",
            rows(&u.sha, &self.ui("fingerprint")),
            rows(&u.sha3, &self.ui("fingerprint_sha3")),
            self.ui("record_file"),
            self.ui("all_records")
        );
        self.section("wp-prov", "prov", &self.ui("provenance"), "", &body)
    }

    /// The work's page content, arranged. On a phone the parts stack in the
    /// order they are written: header, facts, classification, the main column
    /// (resources, history, credits, related), then provenance, so the order
    /// on screen is the order read aloud. From 1000px wide, the facts,
    /// classification and provenance move to a sidebar on the right.
    fn work_body(&self, w: &Work, p: &str, here: &str) -> String {
        let main = [
            self.resources(w),
            self.history(w, p),
            self.credits(w),
            self.related(w, p),
        ]
        .concat();
        let (grid, main) = if main.is_empty() {
            ("wp-grid solo", main)
        } else {
            (
                "wp-grid",
                format!("<div class=\"wp-main\">\n{main}</div>\n"),
            )
        };
        format!(
            "{}<div class=\"{grid}\">\n{}{}{main}{}</div>\n",
            self.work_header(w),
            self.work_facts(w, p),
            self.classification(w, p),
            self.provenance(w, p, here)
        )
    }

    /// The standalone work page: the page shell around `work_body`.
    fn work_page(&self, w: &Work) -> String {
        let p = "../../";
        let mut h = String::new();
        let meta = Meta {
            path: format!("w/{}/", w.id),
            title: w.title.clone(),
            // Its one-line summary; without one, its description, shortened;
            // without either, its title. Each is the work's own approved words.
            description: w
                .summary
                .clone()
                .or_else(|| w.description.as_deref().map(shorten))
                .unwrap_or_else(|| w.title.clone()),
        };
        self.head_in(
            &mut h,
            &format!("{} · {}", w.title, self.d.person.name),
            p,
            "wrap wide",
            Some(&meta),
        );
        let first = w.collections.first().and_then(|c| self.d.collection(c));
        h.push_str(&self.crumb(p, first));
        h.push_str("<main class=\"page wp\">\n");
        h.push_str(&self.work_body(w, p, ""));
        h.push_str("</main>\n");
        self.close(&mut h, p);
        h
    }

    /// A tag's page: every work with that tag, newest first, as the same work
    /// rows as related works, each with where it sits above it.
    fn term_page(&self, facet: &str, id: &str) -> String {
        let p = "../../";
        let label = self.d.label(facet, id);
        let mut ws: Vec<&Work> = self
            .d
            .works
            .iter()
            .filter(|w| w.classes.iter().any(|(_, ids)| ids.iter().any(|x| x == id)))
            .collect();
        ws.sort_by(|a, b| newest_first(self.latest_of(&a.id), self.latest_of(&b.id)));
        let meta = Meta {
            path: format!("t/{id}/"),
            title: label.clone(),
            description: self.term_description(&label, &ws),
        };
        let mut h = String::new();
        self.head(
            &mut h,
            &format!("{label} · {}", self.d.person.name),
            p,
            Some(&meta),
        );
        h.push_str(&format!("<nav class=\"crumb\" data-shimmer=\"label\"><a href=\"{p}\">{}</a> <span aria-hidden=\"true\">/</span> <a href=\"{p}#index\">{}</a></nav>\n", esc(&self.d.person.name), self.ui("index_heading")));
        h.push_str("<main class=\"page\">\n<header class=\"wp-head\">\n");
        h.push_str(&format!(
            "<p class=\"kicker\" data-shimmer=\"label\">{}</p>\n<h1 class=\"wtitle\" data-shimmer=\"title\">{}</h1>\n</header>\n<ul class=\"wl-list terms\">\n",
            self.ui(&format!("facet_{facet}")),
            esc(&label)
        ));
        for w in ws {
            let colls: Vec<String> = w
                .collections
                .iter()
                .filter_map(|c| self.d.collection(c))
                .map(|c| esc(&c.name))
                .collect();
            let where_ = if colls.is_empty() {
                self.ui("independent")
            } else {
                colls.join(" · ")
            };
            h.push_str(&self.work_link(w, &where_, "", p));
        }
        h.push_str("</ul>\n</main>\n");
        self.close(&mut h, p);
        h
    }
}

/// Lower-cases a label's first letter for use inside a sentence ("Extends"
/// becomes "extends"). An acronym ("AI", where the second letter is also a
/// capital) stays as it is.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match (c.next(), s.chars().nth(1)) {
        (Some(a), Some(b)) if a.is_uppercase() && !b.is_uppercase() => {
            a.to_lowercase().chain(c).collect()
        }
        _ => s.to_string(),
    }
}

// ---- Component reference page (development only, never exported) ----------
//
// Every part of the design, in light and dark side by side, built by the same
// functions as the site from the real data, plus samples for states the data
// does not have yet (every lifecycle stage, a long title, a folder with tags).
// `site preview` writes it to preview/lab/index.html. The design values are
// read from the stylesheet itself, so the page never drifts from it.

/// Design values from the first `:root{...}` block of the stylesheet, in order.
fn tokens(css: &str) -> Vec<(String, String)> {
    let Some(start) = css.find(":root{") else {
        return vec![];
    };
    let block = &css[start + 6..];
    let block = &block[..block.find('}').unwrap_or(block.len())];
    block
        .split(';')
        .filter_map(|decl| {
            let decl = decl.trim();
            let decl = decl.rsplit("*/").next().unwrap_or(decl).trim();
            let (k, v) = decl.split_once(':')?;
            k.trim()
                .strip_prefix("--")
                .map(|k| (k.to_string(), v.trim().to_string()))
        })
        .collect()
}

fn lab_css(tokens: &[(String, String)]) -> String {
    let mut c = String::from(
        "/* Component reference page only. Never part of the site. */\n\
.lab-frames{display:flex;flex-wrap:wrap;gap:16px;align-items:flex-start}\n\
.lab-frames iframe{width:420px;max-width:100%;height:85vh;border:1px solid var(--rule);border-radius:var(--radius);background:var(--bg)}\n\
.lab-note{color:var(--muted);font-size:var(--t-small);margin:var(--s2) 0 var(--s4);max-width:62ch}\n\
.lab-grid{display:grid;grid-template-columns:repeat(auto-fill,minmax(150px,1fr));gap:var(--s2) var(--s3);margin-top:var(--s3)}\n\
.lab-tok{display:flex;align-items:center;gap:var(--s2);font:400 var(--t-meta)/1.3 var(--mono);color:var(--muted)}\n\
.lab-sw{flex:none;width:26px;height:26px;border-radius:var(--radius);box-shadow:inset 0 0 0 1px var(--rule)}\n\
.lab-type{margin-top:var(--s2);color:var(--strong);line-height:1.2}\n\
.lab-bar{height:10px;background:var(--strong);border-radius:2px}\n\
.lab-sec{margin-top:var(--s7)}\n.lab-sec>.lab-note{margin-bottom:var(--s3)}\n",
    );
    for (k, v) in tokens {
        if v.starts_with('#') || v.starts_with("color-mix") {
            c.push_str(&format!(".lab-c-{k}{{background:var(--{k})}}\n"));
        } else if k.starts_with("t-") {
            c.push_str(&format!(".lab-t-{k}{{font-size:var(--{k})}}\n"));
        } else if k.starts_with('s') && k[1..].chars().all(|x| x.is_ascii_digit()) {
            c.push_str(&format!(".lab-s-{k}{{width:var(--{k})}}\n"));
        }
    }
    c
}

/// The work shown whole on the reference sheet: the one with the most entries.
fn lab_work(d: &Data) -> Option<&Work> {
    d.works.iter().max_by_key(|w| {
        d.events
            .iter()
            .filter(|e| e.work.as_deref() == Some(&w.id))
            .count()
    })
}

pub fn lab(d: &Data, css: &str) -> Vec<File> {
    let toks = tokens(css);
    // A sample approval for the work shown whole, so its provenance appears
    // as it would on the site. Nothing is approved by this.
    let mut units = crate::approval::units(d, &[]);
    if let Some(w) = lab_work(d) {
        let key = format!("work:{}", w.id);
        for u in units.iter_mut().filter(|u| u.key == key) {
            u.state = State::Approved {
                release: 1,
                date: "2026-12-04".into(),
            };
        }
    }
    let v = View {
        d,
        preview: false,
        updated: None,
        units: &units,
        edition: None,
    };
    let mut frames = String::new();
    frames.push_str(&format!(
        "<!doctype html>\n<html lang=\"{}\">\n<head>\n<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'self'; font-src 'self'; frame-src 'self'; base-uri 'none'; form-action 'none'\">\n\
<meta name=\"robots\" content=\"noindex\">\n<title>Component reference</title>\n\
<link rel=\"stylesheet\" href=\"../style.css\">\n<link rel=\"stylesheet\" href=\"lab.css\">\n</head>\n<body>\n<div class=\"wrap\" style-free>\n\
<h1 class=\"wtitle\">Component reference</h1>\n\
<p class=\"lab-note\">Development only; never published. Every part of the design, built by the same code as the site from the data file, with samples where the data has no example yet. Light on the left, dark on the right, each at phone width.</p>\n\
<div class=\"lab-frames\">\n<iframe src=\"../lab-light.html\" title=\"Components, light theme\"></iframe>\n\
<iframe src=\"../lab-dark.html\" title=\"Components, dark theme\"></iframe>\n</div>\n</div>\n</body>\n</html>\n",
        esc(&d.lang)
    ));
    let frames = frames.replace(" style-free", "");
    vec![
        ("lab/index.html".into(), frames),
        ("lab/lab.css".into(), lab_css(&toks)),
        ("lab-light.html".into(), v.lab_sheet("light", &toks)),
        ("lab-dark.html".into(), v.lab_sheet("dark", &toks)),
    ]
}

impl View<'_> {
    fn lab_sheet(&self, theme: &str, toks: &[(String, String)]) -> String {
        let mut h = String::new();
        self.head(&mut h, &format!("Components, {theme}"), "", None);
        // A fixed theme for this sheet: the attribute is set, and the script
        // that restores a visitor's saved choice is left out.
        let mut h = h
            .replacen("<html lang=", &format!("<html data-theme=\"{theme}\" lang="), 1)
            .replacen("<script src=\"theme.js\"></script>\n", "", 1)
            .replacen(
                "<link rel=\"stylesheet\" href=\"style.css\">\n",
                "<link rel=\"stylesheet\" href=\"style.css\">\n<link rel=\"stylesheet\" href=\"lab/lab.css\">\n",
                1,
            );
        let sec = |h: &mut String, title: &str, note: &str| {
            h.push_str(&format!(
                "<section class=\"lab-sec\">\n<h2 class=\"glabel\">{}</h2>\n<p class=\"lab-note\">{}</p>\n",
                esc(title),
                esc(note)
            ));
        };
        h.push_str(&format!(
            "<p class=\"wtitle\">Components · {theme}</p>\n<main>\n"
        ));

        // Design values
        sec(&mut h, "Colours", "Named values from the top of style.css.");
        h.push_str("<div class=\"lab-grid\">\n");
        for (k, v) in toks
            .iter()
            .filter(|(_, v)| v.starts_with('#') || v.starts_with("color-mix"))
        {
            let _ = v;
            h.push_str(&format!(
                "<span class=\"lab-tok\"><span class=\"lab-sw lab-c-{k}\"></span>--{k}</span>\n"
            ));
        }
        h.push_str("</div>\n</section>\n");
        sec(
            &mut h,
            "Type sizes",
            "Each size role, in the reading typeface.",
        );
        for (k, v) in toks.iter().filter(|(k, _)| k.starts_with("t-")) {
            h.push_str(&format!(
                "<p class=\"lab-tok\">--{k} · {v}</p><p class=\"lab-type lab-t-{k}\">Records anyone can check</p>\n",
                v = esc(v)
            ));
        }
        h.push_str("</section>\n");
        sec(
            &mut h,
            "Shimmer settings",
            "Named values that site.js reads each time the shimmer runs (decision 0036). In the private preview, the Tune shimmer panel changes them live.",
        );
        for (k, v) in toks.iter().filter(|(k, _)| k.starts_with("shimmer-")) {
            h.push_str(&format!("<p class=\"lab-tok\">--{k} · {}</p>\n", esc(v)));
        }
        h.push_str("</section>\n");
        sec(&mut h, "Spacing", "The spacing scale.");
        for (k, v) in toks
            .iter()
            .filter(|(k, _)| k.starts_with('s') && k[1..].chars().all(|x| x.is_ascii_digit()))
        {
            h.push_str(&format!(
                "<p class=\"lab-tok\">--{k} · {v}</p><div class=\"lab-bar lab-s-{k}\"></div>\n",
                v = esc(v)
            ));
        }
        h.push_str("</section>\n");

        // Page parts, from the real data
        sec(&mut h, "Masthead, and the Collections heading with Latest", "From the data file. The Latest line is left out below 720 px wide, and a title past about 40 characters is shortened on screen (0089).");
        h.push_str(&self.masthead());
        h.push_str(&self.collections_head());
        h.push_str("</section>\n");
        // A sample for a state the data may not have: the newest entry is the
        // owner's own account, and its words begin with the work's title.
        if let Some(w) = self.dated().into_iter().find_map(|e| self.event_work(e)) {
            let mut sample = self.dated()[0].clone();
            sample.work = Some(w.id.clone());
            sample.text = format!("{}: a sample entry.", w.title);
            sample.attested_by = Some("owner".into());
            sec(&mut h, "Latest, when the newest entry is the owner's own account", "A sample. The work's title and link come from the entry's work, even when the entry's words begin with that title; the mark for the owner's own account follows the title and is never shortened (0029, 0031).");
            h.push_str(
                &self
                    .collections_head_with(Some(&sample))
                    .replace("id=\"g-coll\"", "id=\"g-coll-sample\""),
            );
            h.push_str("</section>\n");
        }
        sec(
            &mut h,
            "Folders",
            "Every collection in the data file, closed; open any of them.",
        );
        h.push_str(&self.collections());
        h.push_str("</section>\n");

        // Samples for states the data does not have yet
        let in_use: Vec<&str> = CLASS_FACETS
            .iter()
            .flat_map(|f| self.terms_used(f))
            .map(|(id, _, _)| id)
            .collect();
        if let Some(c) = self.d.collections.first() {
            let mut sample = c.clone();
            sample.id = "lab-folder".into();
            sample.name = format!("{} (sample, with tags)", c.name);
            sample.featured = in_use.iter().take(3).map(|s| s.to_string()).collect();
            sec(&mut h, "A folder with featured tags", "A sample: the first collection, given three tags in use. Research supplies the real ones.");
            h.push_str(&self.folder(Some(&sample)));
            h.push_str("</section>\n");
        }
        if let Some(base) = self
            .d
            .works
            .iter()
            .max_by_key(|w| w.featured.len())
            .cloned()
        {
            sec(&mut h, "Lifecycle stage", "The stage component on its own, for every stage in the vocabulary. A stage without its own colour is neutral.");
            h.push_str("<p class=\"chips\">");
            for t in self.d.facet("lifecycle") {
                h.push_str(&self.stage(&t.id));
            }
            h.push_str("</p>\n</section>\n");
            sec(&mut h, "Work rows: every lifecycle stage", "Samples: title, one-line summary, then the stage and up to three tags. Then a long canonical title with a long stage, one with no summary, and one with no tags.");
            h.push_str("<ul class=\"items works\">\n");
            let mut samples: Vec<Work> = self
                .d
                .facet("lifecycle")
                .iter()
                .map(|t| {
                    let mut w = base.clone();
                    w.id = format!("lab-{}", t.id);
                    w.title = format!("Sample work, {}", t.label.to_lowercase());
                    w.summary = Some("A one-line sample summary of what this work is.".into());
                    w.lifecycle = Some(t.id.clone());
                    w
                })
                .collect();
            let mut long = base.clone();
            long.id = "lab-long".into();
            long.title = "A long canonical title, as a paper might have, that wraps onto several lines on the narrowest phone screen".into();
            long.summary = Some("A longer sample summary that runs to about ninety characters, the length to aim for.".into());
            long.lifecycle = Some("in-development".into());
            samples.push(long);
            let mut bare = base.clone();
            bare.id = "lab-bare".into();
            bare.title = "A sample work without tags".into();
            bare.summary = Some("Only the stage shows, with no divider after it.".into());
            bare.featured.clear();
            samples.push(bare);
            let mut quiet = base.clone();
            quiet.id = "lab-nosummary".into();
            quiet.title = "A sample work with no summary yet".into();
            quiet.summary = None;
            samples.push(quiet);
            for w in &samples {
                h.push_str(&format!("<li>{}</li>\n", self.preview_row(w, None)));
            }
            h.push_str("</ul>\n</section>\n");
            sec(&mut h, "Writing: dated and undated pieces", "Samples: a piece with a year; a piece with no date, whose stage follows its title (0081); the same with a long title; and one with no stage, which keeps only the dash.");
            h.push_str("<ul class=\"list\">\n");
            let piece = |id: &str, title: &str, stage: Option<&str>| {
                let mut w = base.clone();
                w.id = id.into();
                w.kind = "paper".into();
                w.title = title.into();
                w.lifecycle = stage.map(String::from);
                w
            };
            let dated = piece(
                "lab-writing-dated",
                "A sample essay with a year",
                Some("published"),
            );
            h.push_str(&self.writing_item(
                Some(When {
                    y: 2026,
                    m: 0,
                    d: 0,
                }),
                &dated,
            ));
            for w in [
                piece("lab-writing-undated", "A sample paper", Some("in-development")),
                piece("lab-writing-long", "A long sample title for a paper that has no date yet, so its stage wraps as one piece", Some("in-development")),
                piece("lab-writing-nostage", "A sample paper with no stage", None),
            ] {
                h.push_str(&self.writing_item(None, &w));
            }
            h.push_str("</ul>\n</section>\n");
        }
        sec(
            &mut h,
            "Tags",
            "A label, a link with a count, and the quieter folder-row tag.",
        );
        if let Some(id) = in_use.first() {
            let f = self.d.class_facet(id).unwrap_or("concept");
            let label = self.d.label(f, id);
            h.push_str(&format!(
                "<p class=\"chips\">{}{}</p>\n<p class=\"rtags chips\">{}</p>\n",
                self.chip(id, &label, "", false, None),
                self.chip(id, &label, "", true, Some(2)),
                self.chip(id, &label, "", false, None)
            ));
        }
        h.push_str("</section>\n");
        sec(
            &mut h,
            "Indexes and documents",
            "From the data file; open any of them.",
        );
        h.push_str(&self.documents());
        h.push_str("</section>\n");
        if let Some(w) = lab_work(self.d) {
            sec(
                &mut h,
                "A work's own page",
                &format!("Every part of a work's page, in phone order, for the work with the most entries: {}. Its approval (release 1, 4 December 2026) is a sample; the fingerprint is real. The title is shown here as text, not as a heading.", w.title),
            );
            let body = self
                .work_body(w, "", &format!("w/{}/", w.id))
                .replacen("<h1 class=\"wtitle\"", "<p class=\"wtitle\"", 1)
                .replacen("</h1>", "</p>", 1);
            h.push_str(&format!("<div class=\"wp\">\n{body}</div>\n"));
            h.push_str("</section>\n");
        }
        let rels = self.d.facet("relation");
        if let (Some(a), Some(b), Some(r1), Some(r2)) = (
            self.d.works.first(),
            self.d.works.get(1),
            rels.first(),
            rels.get(1),
        ) {
            sec(&mut h, "Related works", "Samples: one relationship from this work, one to it. Only the title is a link; the whole row is its tap area.");
            h.push_str(&format!(
                "<ul class=\"wl-list\">\n{}{}</ul>\n</section>\n",
                self.work_link(a, &self.relation_line(&r1.id, true), "", ""),
                self.work_link(b, &self.relation_line(&r2.id, false), "", "")
            ));
        }
        if let Some(e) = self.d.events.iter().find(|e| e.when.is_some()) {
            sec(&mut h, "The author's account and receipts", "Samples: an entry that is the author's own account, then an entry whose evidence carries a verification receipt.");
            let mut said = e.clone();
            said.attested_by = Some("owner".into());
            said.evidence.clear();
            let mut checked = e.clone();
            checked.attested_by = None;
            checked.evidence = vec![crate::data::Evidence {
                kind: "page".into(),
                label: None,
                url: Some(self.d.site.url.clone()),
                chain: None,
                address: None,
                target: None,
                check: Some(crate::data::Check {
                    date: "2026-12-04".into(),
                    method: self
                        .d
                        .facet("check_method")
                        .first()
                        .map(|t| t.id.clone())
                        .unwrap_or_default(),
                    how: "A sample receipt.".into(),
                    scope: None,
                    result: None,
                }),
            }];
            h.push_str("<ol class=\"rail done\">\n");
            for x in [&said, &checked] {
                h.push_str(&format!(
                    "<li class=\"rec entry\">{}</li>\n",
                    Self::entry(
                        &esc(&Self::entry_date_long(x)),
                        "",
                        &self.said(x, &x.text),
                        &self.evidence(x, "")
                    )
                ));
            }
            h.push_str("</ol>\n</section>\n");
        }
        h.push_str("</main>\n");
        self.close(&mut h, "");
        h
    }
}

/// A month of the Log: its label, and its entries, newest first.
pub type LogMonth<'e> = (String, Vec<&'e Event>);

/// A row of the Log's older entries: its newest year, its oldest, its months.
pub type LogRow<'m, 'e> = (i64, i64, Vec<&'m LogMonth<'e>>);

/// Fewer entries than this, and a year shares its row in the Log with the
/// years before it (0100).
pub const LOG_ROW_MIN: usize = 3;

/// The Log's older months grouped into rows (0100), newest first: each row
/// is (newest year, oldest year, its months). The newest year's row stands
/// alone whatever its size. Another year with fewer than LOG_ROW_MIN entries
/// takes in the years before it until the row holds enough; a last row
/// still too small joins the one before it, unless that is the newest
/// year's.
pub fn log_years<'m, 'e>(older: &[&'m LogMonth<'e>], newest_year: i64) -> Vec<LogRow<'m, 'e>> {
    let year_of = |m: &(String, Vec<&Event>)| {
        m.1.first()
            .and_then(|e| e.when)
            .map(|w| w.y as i64)
            .unwrap_or(0)
    };
    let size = |g: &Vec<&(String, Vec<&Event>)>| g.iter().map(|m| m.1.len()).sum::<usize>();
    let mut rows: Vec<LogRow> = vec![];
    for m in older {
        let y = year_of(m);
        match rows.last_mut() {
            Some((hi, lo, g)) if *lo == y || (*hi != newest_year && size(g) < LOG_ROW_MIN) => {
                *lo = y;
                g.push(m);
            }
            _ => rows.push((y, y, vec![*m])),
        }
    }
    if rows.len() >= 2 {
        let small = rows
            .last()
            .map(|r| size(&r.2) < LOG_ROW_MIN)
            .unwrap_or(false);
        if small && rows[rows.len() - 2].0 != newest_year {
            let (_, lo, g) = rows.pop().unwrap_or_default();
            if let Some(last) = rows.last_mut() {
                last.1 = lo;
                last.2.extend(g);
            }
        }
    }
    rows
}

/// The id of the one element on each page that describes a link to another
/// website ("(opens in a new tab)", 0140).
pub const NEW_TAB: &str = "new-tab";

/// Whether an address is another website's (0140): an http or https address
/// outside this site. Addresses inside the site, relative ones (its pages and
/// machine-readable files) and email are not.
pub fn outside(href: &str, site: &str) -> bool {
    let site = site.trim_end_matches('/');
    (href.starts_with("https://") || href.starts_with("http://"))
        && href != site
        && !href.starts_with(&format!("{site}/"))
        && !href.starts_with(&format!("{site}#"))
}
