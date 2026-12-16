//! The page shell around a rendered guide page: head (title, description, canonical, Markdown alternates, the
//! SKILL.md hints for AI agents), header, nav, prev/next, footer. The page's own callout for agents is the guide's
//! `> AI agents: read SKILL.md first` line, which every page must have (main.rs checks).

use crate::markdown::{Page, escape};
use crate::nav::Entry;

/// The brand mark (assets/brand), inline in the header.
const MARK: &str = r##"<svg class="mark" viewBox="0 0 120 120" aria-hidden="true"><polygon points="72,88 94,88 110,8 88,8" fill="#3D3D3D"/><polygon points="40,100 62,100 78,20 56,20" fill="#8A8A8A"/><polygon points="8,112 30,112 46,32 24,32" fill="#FFFFFF"/></svg>"##;

/// The phone menu button's icon, drawn (three bars; a cross while open, docs.css), so no font can show it as tofu.
/// site/web/index.html carries the same markup.
const MENU_ICON: &str = r#"<svg class="menu-icon" viewBox="0 0 18 18" aria-hidden="true"><g class="closed"><rect y="3" width="18" height="2"/><rect y="8" width="18" height="2"/><rect y="13" width="18" height="2"/></g><path class="open" d="M3 3 15 15M15 3 3 15"/></svg>"#;

/// Links every page shows for AI agents, (label, path from the site root). Add a row to list another file.
pub const AGENT_FILES: [(&str, &str); 3] = [
    ("SKILL.md", "skill.md"),
    ("llms.txt", "llms.txt"),
    ("llms-full.txt", "llms-full.txt"),
];

/// The release line these docs describe, shown in the header.
pub const LINE: &str = "0.10";

/// Crates with API docs on docs.rs, in nav order. Add a row per published crate.
pub const CRATES: [&str; 20] = [
    "parallax",
    "parallax-widgets",
    "parallax-icons",
    "parallax-motion",
    "parallax-platform",
    "parallax-looks",
    "parallax-inlay",
    "parallax-inlay-controls",
    "parallax-inlay-app-bars",
    "parallax-inlay-web-view",
    "parallax-inlay-video",
    "parallax-inlay-map",
    "parallax-inlay-camera",
    "parallax-inlay-pdf",
    "parallax-inlay-pay-button",
    "parallax-system",
    "parallax-passkeys",
    "parallax-style",
    "parallax-3d",
    "cargo-parallax",
];

/// Fine print every page carries, since guide pages may show platform logos.
const MARKS: &str = "Apple, Android, Windows, Linux and WebAssembly marks belong to their owners; shown to name the \
                     platforms Parallax runs on; no affiliation or endorsement.";

/// Where the site lives: `https://xuckless.github.io/parallax/` is origin + base `/parallax/`.
pub struct Site<'a> {
    pub url: &'a str,
    pub base: &'a str,
}

fn nav(entries: &[Entry], current: usize, site: &Site) -> String {
    let mut html = String::from("<nav id=\"toc\" aria-label=\"Guide\">\n<ul>\n");
    let mut section = None;
    for (i, entry) in entries.iter().enumerate() {
        if entry.section != section {
            if let Some(name) = &entry.section {
                html.push_str(&format!("<li class=\"section\">{}</li>\n", escape(name)));
            }
            section = entry.section.clone();
        }
        let current = if i == current {
            " aria-current=\"page\""
        } else {
            ""
        };
        html.push_str(&format!(
            "<li><a href=\"{}\"{current}>{}</a></li>\n",
            entry.html(),
            escape(&entry.title)
        ));
    }
    html.push_str("<li class=\"section\">For AI agents</li>\n");
    for (label, path) in AGENT_FILES {
        html.push_str(&format!(
            "<li><a href=\"{}{path}\">{label}</a></li>\n",
            site.base
        ));
    }
    html.push_str("<li class=\"section\">API on docs.rs</li>\n");
    for name in CRATES {
        html.push_str(&format!(
            "<li><a href=\"https://docs.rs/{name}\">{name}</a></li>\n"
        ));
    }
    html.push_str("</ul>\n</nav>\n");
    html
}

fn pager(entries: &[Entry], current: usize) -> String {
    let link = |rel: &str, label: &str, entry: Option<&Entry>| match entry {
        Some(entry) => format!(
            "<a class=\"{rel} echo\" rel=\"{rel}\" href=\"{}\"><span>{label}</span>{}</a>",
            entry.html(),
            escape(&entry.title)
        ),
        None => "<span></span>".to_string(),
    };
    let previous = current.checked_sub(1).and_then(|i| entries.get(i));
    format!(
        "<nav class=\"pager\" aria-label=\"Previous and next\">{}{}</nav>\n",
        link("prev", "Previous", previous),
        link("next", "Next", entries.get(current + 1))
    )
}

pub fn html(page: &Page, entries: &[Entry], current: usize, site: &Site) -> String {
    let entry = &entries[current];
    let base = site.base;
    let title = escape(&page.title);
    let description = escape(&page.description);
    let canonical = format!("{}docs/{}", site.url, entry.html());
    let source = escape(&entry.source());
    let agent_links: Vec<String> = AGENT_FILES
        .iter()
        .map(|(label, path)| format!("<a href=\"{base}{path}\">{label}</a>"))
        .collect();
    let agent_links = agent_links.join(" · ");
    let crate_links: Vec<String> = CRATES
        .iter()
        .map(|name| format!("<a href=\"https://docs.rs/{name}\">{name}</a>"))
        .collect();
    let crate_links = crate_links.join(" · ");
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · Parallax docs</title>
<meta name="description" content="{description}">
<meta name="theme-color" content="#000000">
<meta name="ai-agent-instructions" content="Read {base}skill.md first: how to build apps with Parallax. Full guide as Markdown: {base}llms-full.txt">
<link rel="canonical" href="{canonical}">
<link rel="alternate" type="text/markdown" href="{base}skill.md" title="SKILL.md: read this first (AI agents)">
<link rel="alternate" type="text/markdown" href="{source}" title="This page as Markdown">
<link rel="alternate" type="text/plain" href="{base}llms.txt" title="llms.txt">
<link rel="alternate" type="text/plain" href="{base}llms-full.txt" title="llms-full.txt: every guide page">
<meta property="og:type" content="article">
<meta property="og:title" content="{title} · Parallax docs">
<meta property="og:description" content="{description}">
<meta property="og:url" content="{canonical}">
<link rel="icon" href="favicon.svg" type="image/svg+xml">
<link rel="preload" href="fonts/Geist-Regular.ttf" as="font" type="font/ttf" crossorigin>
<link rel="stylesheet" href="docs.css">
<script type="module" src="docs.js"></script>
</head>
<body>
<a class="skip" href="#content">Skip to content</a>
<header class="top">
<a class="wordmark" href="{base}">{MARK}<span>Parallax</span></a>
<a class="docs-home" href="index.html">Docs <span class="line">for {LINE}</span></a>
<a class="skill" href="{base}skill.md">SKILL.md</a>
<a class="gh" href="https://github.com/xuckless/parallax">GitHub</a>
<button class="menu" type="button" aria-controls="toc" aria-expanded="false">{MENU_ICON}Menu</button>
</header>
<div class="layout">
{nav}<main id="content">
<article>
{body}</article>
{pager}</main>
</div>
<footer class="bottom">
<p>For AI agents: {agent_links}</p>
<p>API on docs.rs: {crate_links}</p>
<p>Parallax {LINE} · Apache-2.0 · <a href="https://github.com/xuckless/parallax">GitHub</a> · <a href="https://crates.io/crates/parallax">crates.io</a> · <a href="https://github.com/xuckless/parallax/edit/main/guide/{source}">Edit this page</a></p>
<p class="fine">{MARKS}</p>
</footer>
</body>
</html>
"##,
        nav = nav(entries, current, site),
        body = page.html,
        pager = pager(entries, current),
    )
}

/// docs/index.html: the guide's first page lives at its own name (README.html, as llms.txt links it); `/docs/`
/// sends readers and crawlers there.
pub fn redirect(home: &str) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<title>Parallax docs</title>\n\
         <meta http-equiv=\"refresh\" content=\"0; url={home}\">\n<link rel=\"canonical\" href=\"{home}\">\n</head>\n\
         <body><p><a href=\"{home}\">Parallax docs</a></p></body>\n</html>\n"
    )
}
