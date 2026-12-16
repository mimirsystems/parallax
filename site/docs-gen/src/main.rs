//! docs-gen: guide/*.md → the docs section of the GitHub Pages site (docs/docs-site.md).
//!
//! `cargo run -p docs-gen -- --guide guide --skill skills/parallax/SKILL.md --out <site>
//! --site-url https://parallaxrs.dev/` writes `<site>/docs/` (one HTML page and its Markdown per guide
//! page, in guide/llms.txt's order, plus CSS, JS, fonts) and, at `<site>/`, the static homepage (site/web),
//! `llms.txt`, `llms-full.txt`, `skill.md` and the notes it links to in `skill/`. The demos' wasm (`guide-demos`'s pkg/) is copied to `<site>/docs/pkg/` by the Pages workflow.

mod markdown;
mod nav;
mod page;
mod skill;

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use syntect::parsing::SyntaxSet;

/// The flags, all required, in usage order. Add a row and a field of [`Args`] for another.
const FLAGS: [&str; 4] = ["--guide", "--skill", "--out", "--site-url"];

/// Files written as they are, (path under the site root, bytes): the site's shared files (site/web; the homepage
/// itself is the owner's design, built from site/home by scripts/docs-site.sh; docs/site.md), then the docs' own.
/// Add a row to ship another asset.
const ASSETS: [(&str, &[u8]); 20] = [
    ("home.css", include_bytes!("../../web/home.css")),
    ("px/flicker.js", include_bytes!("../../web/px/flicker.js")),
    ("px/fx.js", include_bytes!("../../web/px/fx.js")),
    ("px/page.js", include_bytes!("../../web/px/page.js")),
    ("px/hero.js", include_bytes!("../../web/px/hero.js")),
    ("px/brand.js", include_bytes!("../../web/px/brand.js")),
    ("px/logos.js", include_bytes!("../../web/px/logos.js")),
    ("manifest.json", include_bytes!("../../web/manifest.json")),
    ("og.png", include_bytes!("../../web/og.png")),
    (
        "apple-touch-icon.png",
        include_bytes!("../../web/apple-touch-icon.png"),
    ),
    (
        "favicon.svg",
        include_bytes!("../../../assets/brand/parallax-app-icon.svg"),
    ),
    ("docs/docs.css", include_bytes!("../assets/docs.css")),
    ("docs/docs.js", include_bytes!("../assets/docs.js")),
    ("docs/islands.js", include_bytes!("../assets/islands.js")),
    (
        "docs/favicon.svg",
        include_bytes!("../../../assets/brand/parallax-app-icon.svg"),
    ),
    (
        "docs/fonts/Geist-Regular.ttf",
        include_bytes!("../../fonts/Geist-Regular.ttf"),
    ),
    (
        "docs/fonts/Geist-Medium.ttf",
        include_bytes!("../../fonts/Geist-Medium.ttf"),
    ),
    (
        "docs/fonts/Geist-ExtraBold.ttf",
        include_bytes!("../../fonts/Geist-ExtraBold.ttf"),
    ),
    (
        "docs/fonts/GeistMono-Regular.ttf",
        include_bytes!("../../fonts/GeistMono-Regular.ttf"),
    ),
    ("docs/fonts/OFL.txt", include_bytes!("../../fonts/OFL.txt")),
];

/// Every guide page carries this line near its top (the guide's agents callout, AGENTS.md owner rule).
const AGENTS_LINE: &str = "read SKILL.md first";

struct Args {
    guide: PathBuf,
    skill: PathBuf,
    out: PathBuf,
    site_url: String,
}

fn args() -> Result<Args> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let value = |flag: &str| -> Result<String> {
        let at = given.iter().position(|arg| arg == flag);
        at.and_then(|at| given.get(at + 1))
            .cloned()
            .with_context(|| {
                format!(
                    "usage: docs-gen {}",
                    FLAGS.map(|f| format!("{f} <…>")).join(" ")
                )
            })
    };
    let site_url = value("--site-url")?;
    if !site_url.ends_with('/') {
        bail!("--site-url ends with `/`: {site_url}");
    }
    Ok(Args {
        guide: value("--guide")?.into(),
        skill: value("--skill")?.into(),
        out: value("--out")?.into(),
        site_url,
    })
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    fs::write(path, bytes).with_context(|| format!("cannot write {}", path.display()))
}

/// The guide's `*.md` file stems, sorted.
fn guide_pages(guide: &Path) -> Result<Vec<String>> {
    let mut stems: Vec<String> = fs::read_dir(guide)
        .with_context(|| format!("cannot list {}", guide.display()))?
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .filter_map(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
        })
        .collect();
    stems.sort();
    Ok(stems)
}

fn main() -> Result<()> {
    let args = args()?;
    // The path part of the site's URL: `https://host/parallax/` → `/parallax/`.
    let base = args
        .site_url
        .split_once("://")
        .and_then(|(_, rest)| rest.find('/').map(|at| &rest[at..]))
        .with_context(|| format!("--site-url is an absolute URL: {}", args.site_url))?;
    let site = page::Site {
        url: &args.site_url,
        base,
    };
    let llms = read(&args.guide.join("llms.txt"))?;
    let entries = nav::parse(&llms, &format!("{}docs/", args.site_url))?;
    let unlisted: Vec<String> = guide_pages(&args.guide)?
        .into_iter()
        .filter(|stem| !entries.iter().any(|entry| &entry.stem == stem))
        .collect();
    if !unlisted.is_empty() {
        bail!("guide pages missing from guide/llms.txt (the nav): {unlisted:?}");
    }
    let syntaxes = SyntaxSet::load_defaults_newlines();
    // A local SVG image, inlined: its file without the licence comment before `<svg`.
    let svg = |path: &str| -> Result<String> {
        let file = read(&args.guide.join(path))?;
        let start = file
            .find("<svg")
            .with_context(|| format!("{path} has no <svg"))?;
        Ok(file[start..].trim_end().to_string())
    };
    let docs = args.out.join("docs");
    let mut full = format!(
        "# Parallax guide (for {}), every page\n\nAI agents: {AGENTS_LINE}: {}skill.md\n",
        page::LINE,
        args.site_url
    );
    for (i, entry) in entries.iter().enumerate() {
        let source = entry.source();
        let markdown = read(&args.guide.join(&source))?;
        if !markdown.contains(AGENTS_LINE) {
            bail!("guide/{source}: no `> **AI agents: {AGENTS_LINE}**` line near its top");
        }
        let rendered = markdown::render(&markdown, &syntaxes, &svg)
            .with_context(|| format!("guide/{source}"))?;
        write(
            &docs.join(entry.html()),
            page::html(&rendered, &entries, i, &site).as_bytes(),
        )?;
        write(&docs.join(&source), markdown.as_bytes())?;
        full.push_str(&format!(
            "\n---\n\n<!-- {}docs/{source} -->\n\n{markdown}",
            args.site_url
        ));
    }
    let home = entries
        .first()
        .context("guide/llms.txt lists no guide pages")?;
    write(
        &docs.join("index.html"),
        page::redirect(&home.html()).as_bytes(),
    )?;
    write(&args.out.join("llms-full.txt"), full.as_bytes())?;
    write(&args.out.join("llms.txt"), llms.as_bytes())?;
    let skill_dir = args.skill.parent().context("--skill names a file")?;
    let skill_files =
        skill::files(skill_dir).with_context(|| format!("cannot list {}", skill_dir.display()))?;
    for (inside, on_site) in &skill_files {
        let markdown = read(&skill_dir.join(inside))?;
        let linked = skill::absolute_links(&markdown, skill_dir, inside, &args.site_url);
        write(&args.out.join(on_site), linked.as_bytes())?;
    }
    for (path, bytes) in ASSETS {
        write(&args.out.join(path), bytes)?;
    }
    println!("docs-gen: {} pages into {}", entries.len(), docs.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ASSETS;

    /// Every module the homepage imports from site/web/px ships: a missing row breaks every script after it.
    #[test]
    fn every_px_module_ships() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../web/px");
        let files = std::fs::read_dir(&dir).expect("site/web/px exists");
        for file in files {
            let name = file.expect("a readable entry").file_name();
            let path = format!("px/{}", name.to_string_lossy());
            assert!(
                ASSETS.iter().any(|(shipped, _)| *shipped == path),
                "{path} has no ASSETS row"
            );
        }
    }
}
