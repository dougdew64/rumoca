//! **The guide: "How Rumoca Works", written in Markdown and read in VS Code.**
//!
//! `hrw --guide [chapter] [--open]` renders each chapter in `docs/guide/*.md` to a page
//! in `.hrw-bridge/guide/`, beside the compilation reports its examples open. Doug's
//! vision, `docs/ideas.md` #94: a living guide to Rumoca, as the ila project is a living
//! linear-algebra textbook, whose figures are compilation reports and whose answers
//! accumulate where they were asked.
//!
//! # Markdown in, checked HTML out
//!
//! Chapters are Markdown (Doug, 2026-12-03): easy to write, to diff, and to link to code.
//! Rendering them here, rather than in VS Code's own preview, is what lets a chapter be
//! **refused**: the build writes a page only if every claim it can check holds.
//!
//! - **A code link** is `[text](code:<repo path>#<text to find>)`. The build finds the
//!   first line of the file containing the text, so the link names a symbol rather than
//!   a line number that rots, and a link whose file or text has gone is a problem.
//! - **An example** is a fenced block marked `example` holding a walk's name
//!   (`docs/guide/examples/<name>.json`). The build compiles the walk's specimen, checks
//!   every stop ([`crate::compile_report::attach_walk`]) and writes the walk's report;
//!   the page shows a card that opens it.
//! - **Math** is `$…$` (inline) or `$$…$$` (display), typeset by KaTeX, vendored in
//!   `vendor/katex/` and inlined, fonts included, so a page is one self-contained file.
//! - **Disclosure triangles** for accumulated answers are Markdown's own HTML blocks,
//!   `<details><summary>…</summary>…</details>`, which pass through unchanged.
//!
//! **After a Rumoca rebase, rebuilding the guide is the check that every example still
//! says something true**: a stop whose node moved is a refusal, not a stale page.
//!
//! # Asking from a chapter
//!
//! The page carries the report's tray ([`crate::compile_report::GATHER_JS`]): select
//! prose, *Add to question*, and ask in the chat. Each item names its chapter and
//! section, and the hook says it came from the guide.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag, TagEnd};

use crate::compile_report::{self, Walk};
use crate::worker::{FromWorker, StageBundle};

/// Where the chapters and their example walks live.
fn guide_dir() -> PathBuf {
    PathBuf::from(crate::manifest_path!("docs", "guide"))
}

/// The repository root, which code links are relative to.
fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
}

/// Where rendered pages go: beside the reports, under the bridge directory.
fn out_dir() -> PathBuf {
    Path::new(crate::bridge::BRIDGE_DIR).join("guide")
}

/// A parsed `--guide` command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideArgs {
    /// One chapter's file stem (`flatten`), or every chapter.
    pub chapter: Option<String>,
    /// Ask VS Code to open the (first) page once written.
    pub open: bool,
}

const USAGE: &str = "usage: hrw --guide [<chapter>] [--open]";

/// `Ok(None)` when `--guide` is absent, so the caller goes on to `--report` or the app.
pub fn parse_args(args: &[String]) -> Result<Option<GuideArgs>, String> {
    let Some(i) = args.iter().position(|a| a == "--guide") else {
        return Ok(None);
    };
    let chapter = args.get(i + 1).filter(|a| !a.starts_with("--")).cloned();
    if args.iter().any(|a| a == "--report") {
        return Err(format!(
            "--guide and --report are separate commands\n{USAGE}"
        ));
    }
    Ok(Some(GuideArgs {
        chapter,
        open: args.iter().any(|a| a == "--open"),
    }))
}

/// Run `--guide` if asked: `None` when not, else the exit code (0 built, 1 refused, 2 usage).
pub fn run_from_args(args: &[String]) -> Option<i32> {
    let parsed = match parse_args(args) {
        Ok(None) => return None,
        Ok(Some(parsed)) => parsed,
        Err(usage) => {
            eprintln!("{usage}");
            return Some(2);
        }
    };
    match build_guide(parsed.chapter.as_deref()) {
        Ok(pages) => {
            if parsed.open
                && let Some(first) = pages.first()
            {
                match compile_report::open_in_vscode(Path::new(crate::bridge::BRIDGE_DIR), first) {
                    Ok(()) => eprintln!("opened in VS Code"),
                    Err(why) => eprintln!("written, but not opened in VS Code: {why}"),
                }
            }
            for page in &pages {
                println!("{}", page.display());
            }
            Some(0)
        }
        Err(problems) => {
            eprintln!("the guide was not written:\n{problems}");
            Some(1)
        }
    }
}

/// One rendered chapter, before it is written.
#[derive(Debug, Default)]
pub struct RenderedChapter {
    /// The first heading's text.
    pub title: String,
    /// The chapter's body, as HTML.
    pub body: String,
    /// The examples it shows, by walk name, in order.
    pub examples: Vec<String>,
    /// Everything that did not check out. A chapter with any is not written.
    pub problems: Vec<String>,
}

/// What the page needs to know about one example, to draw its card.
pub struct ExampleCard {
    pub title: String,
    pub question_html: Option<String>,
    /// The example's report, which the card opens.
    pub page: PathBuf,
}

/// Render one chapter's Markdown. `example` is asked for each example block's card and
/// may refuse (an unknown walk); code links are checked against files under `root`.
pub fn render_chapter(
    markdown: &str,
    root: &Path,
    example: &mut dyn FnMut(&str) -> Result<ExampleCard, String>,
    figure: &mut dyn FnMut(&str) -> Result<String, String>,
) -> RenderedChapter {
    let mut out = RenderedChapter::default();
    let options = Options::ENABLE_TABLES | Options::ENABLE_MATH | Options::ENABLE_STRIKETHROUGH;
    let mut events: Vec<Event> = Vec::new();
    // A code link's End must become `</a>`; an ordinary link's stays as it was.
    let mut link_is_code: Vec<bool> = Vec::new();
    let mut in_example: Option<String> = None;
    let mut in_figure: Option<String> = None;
    let mut in_title = false;
    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Start(Tag::Heading { level, .. })
                if level == pulldown_cmark::HeadingLevel::H1 && out.title.is_empty() =>
            {
                in_title = true;
                events.push(Event::Start(Tag::Heading {
                    level,
                    id: None,
                    classes: vec![],
                    attrs: vec![],
                }));
            }
            Event::End(TagEnd::Heading(level)) => {
                in_title = false;
                events.push(Event::End(TagEnd::Heading(level)));
            }
            Event::Text(ref text) if in_title => {
                out.title.push_str(text);
                events.push(event.clone());
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(ref lang)))
                if &**lang == "example" =>
            {
                in_example = Some(String::new());
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(ref lang)))
                if &**lang == "figure" =>
            {
                in_figure = Some(String::new());
            }
            Event::Text(ref text) if in_figure.is_some() => {
                if let Some(spec) = in_figure.as_mut() {
                    spec.push_str(text);
                }
            }
            Event::End(TagEnd::CodeBlock) if in_figure.is_some() => {
                let spec = in_figure.take().unwrap_or_default().trim().to_owned();
                match figure(&spec) {
                    Ok(html) => events.push(Event::Html(CowStr::from(html))),
                    Err(why) => out.problems.push(format!("figure `{spec}`: {why}")),
                }
            }
            Event::Text(ref text) if in_example.is_some() => {
                if let Some(name) = in_example.as_mut() {
                    name.push_str(text);
                }
            }
            Event::End(TagEnd::CodeBlock) if in_example.is_some() => {
                let name = in_example.take().unwrap_or_default().trim().to_owned();
                match example(&name) {
                    Ok(card) => {
                        out.examples.push(name.clone());
                        events.push(Event::Html(CowStr::from(card_html(&name, &card))));
                    }
                    Err(why) => out.problems.push(format!("example `{name}`: {why}")),
                }
            }
            Event::Start(Tag::Link { ref dest_url, .. }) if dest_url.starts_with("code:") => {
                link_is_code.push(true);
                match resolve_code_link(&dest_url["code:".len()..], root) {
                    Ok((file, line, shown)) => events.push(Event::Html(CowStr::from(format!(
                        "<a class=\"code\" role=\"link\" tabindex=\"0\" data-path=\"{}\" data-line=\"{line}\" title=\"{}\">",
                        compile_report::escape_html(&file.display().to_string()),
                        compile_report::escape_html(&format!("{shown}:{line}")),
                    )))),
                    Err(why) => {
                        out.problems.push(why);
                        events.push(Event::Html(CowStr::from("<a class=\"code broken\">")));
                    }
                }
            }
            Event::Start(Tag::Link { .. }) => {
                link_is_code.push(false);
                events.push(event);
            }
            Event::End(TagEnd::Link) => {
                if link_is_code.pop() == Some(true) {
                    events.push(Event::Html(CowStr::from("</a>")));
                } else {
                    events.push(event);
                }
            }
            Event::InlineMath(tex) => events.push(Event::Html(CowStr::from(format!(
                "<span class=\"math\" data-tex=\"{0}\">{0}</span>",
                compile_report::escape_html(&tex)
            )))),
            Event::DisplayMath(tex) => events.push(Event::Html(CowStr::from(format!(
                "<div class=\"math display\" data-tex=\"{0}\">{0}</div>",
                compile_report::escape_html(&tex)
            )))),
            other => events.push(other),
        }
    }
    pulldown_cmark::html::push_html(&mut out.body, events.into_iter());
    // A code link Markdown did not parse as a link (a destination with spaces, written
    // without `<…>`) would otherwise reach the page as plain text, checked by nothing.
    for (at, _) in out.body.match_indices("](code:") {
        let start = out.body[..at].rfind('[').unwrap_or(at);
        out.problems.push(format!(
            "`{}` is not a link: write a code link whose text has spaces as `](<code:path#text>)`",
            &out.body[start..(at + 40).min(out.body.len())]
        ));
    }
    out
}

/// Resolve `code:<path>#<text>` against the repository: the file, the 1-based line of
/// the first occurrence of the text, and the path as written. The text is required:
/// a link that names a symbol keeps pointing at it when lines move.
fn resolve_code_link(target: &str, root: &Path) -> Result<(PathBuf, usize, String), String> {
    let Some((path, find)) = target.split_once('#') else {
        return Err(format!(
            "code link `{target}` names no text to find (`path#text`)"
        ));
    };
    let file = root.join(path);
    let text = std::fs::read_to_string(&file)
        .map_err(|e| format!("code link `{path}`: cannot read the file ({e})"))?;
    let line = text
        .lines()
        .position(|l| l.contains(find))
        .ok_or_else(|| format!("code link `{path}`: `{find}` is not in the file"))?;
    Ok((file, line + 1, path.to_owned()))
}

/// The card an example block becomes.
fn card_html(name: &str, card: &ExampleCard) -> String {
    format!(
        "<div class=\"example\" data-example=\"{name}\" data-page=\"{page}\">\
         <div class=\"example-label\">Example</div>\
         <div class=\"example-title\">{title}</div>{question}\
         <button class=\"open-example\">Open the walk-through</button></div>\n",
        name = compile_report::escape_html(name),
        page = compile_report::escape_html(&card.page.display().to_string()),
        title = compile_report::escape_html(&card.title),
        question = card
            .question_html
            .as_deref()
            .map(|q| format!("<div class=\"example-question\">{q}</div>"))
            .unwrap_or_default(),
    )
}

/// The chapter page: the body, KaTeX (inlined), the guide's script and the shared tray.
pub fn render_page(chapter: &RenderedChapter, source: &Path) -> String {
    let data = serde_json::json!({
        "title": chapter.title,
        "source": source.display().to_string(),
    });
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>Guide: {title}</title>\n<style>{katex_css}</style>\n<style>{css}{guide_css}{view_css}{token_css}</style>\n\
         </head>\n<body>\n<main id=\"guide\" class=\"guide\">\n{body}</main>\n\
         <script type=\"application/json\" id=\"guide-data\">{data}</script>\n\
         <script>{katex_js}</script>\n<script>{view_js}</script>\n<script>{guide_js}</script>\n<script>{gather_js}</script>\n\
         </body>\n</html>\n",
        title = compile_report::escape_html(&chapter.title),
        katex_css = katex_css(),
        css = compile_report::CSS,
        guide_css = GUIDE_CSS,
        view_css = crate::flatten_view::FLATTEN_VIEW_CSS,
        token_css = crate::source_tokens::page_css(),
        view_js = crate::flatten_view::FLATTEN_VIEW_JS,
        body = chapter.body,
        data = data.to_string().replace('<', "\\u003c"),
        katex_js = KATEX_JS,
        guide_js = GUIDE_JS,
        gather_js = compile_report::GATHER_JS,
    )
}

/// Build the guide (or one chapter): every example's report, then each chapter page.
/// Returns the pages written, or every problem found, in which case no chapter page is
/// written. Each specimen is compiled once, however many examples use it.
pub fn build_guide(only: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let dir = guide_dir();
    let mut chapters: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(|e| format!("read {}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .filter(|p| only.is_none_or(|c| p.file_stem().is_some_and(|s| s == c)))
        .collect();
    chapters.sort();
    if chapters.is_empty() {
        return Err(format!(
            "no chapter{} in {}",
            only.map(|c| format!(" `{c}`")).unwrap_or_default(),
            dir.display()
        ));
    }
    let out = out_dir();
    let mut compiled: HashMap<PathBuf, CompiledSpecimen> = HashMap::new();
    let mut figures = 0usize;
    let mut problems: Vec<String> = Vec::new();
    let mut ready: Vec<(PathBuf, String)> = Vec::new();
    for chapter_file in &chapters {
        let stem = chapter_file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let markdown = std::fs::read_to_string(chapter_file)
            .map_err(|e| format!("read {}: {e}", chapter_file.display()))?;
        let mut walks: Vec<(String, Walk)> = Vec::new();
        let figure_cache = &mut compiled;
        let figure_count = &mut figures;
        let mut figure = |spec: &str| -> Result<String, String> {
            figure_html(spec, figure_cache, figure_count)
        };
        let rendered = render_chapter(
            &markdown,
            &repo_root(),
            &mut |name| {
                let walk =
                    compile_report::read_walk(&dir.join("examples").join(format!("{name}.json")))?;
                let card = ExampleCard {
                    title: walk.title.clone(),
                    question_html: walk.question.as_deref().map(compile_report::prose_html),
                    page: out.join("examples").join(format!("{name}.html")),
                };
                walks.push((name.to_owned(), walk));
                Ok(card)
            },
            &mut figure,
        );
        let mut chapter_problems: Vec<String> = rendered.problems.clone();
        for (name, walk) in &walks {
            if let Err(why) = build_example(name, walk, &out, &mut compiled) {
                chapter_problems.push(format!("example `{name}`: {why}"));
            }
        }
        if chapter_problems.is_empty() {
            ready.push((
                out.join(format!("{stem}.html")),
                render_page(&rendered, chapter_file),
            ));
        } else {
            problems.extend(chapter_problems.into_iter().map(|p| format!("{stem}: {p}")));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    std::fs::create_dir_all(&out).map_err(|e| format!("create {}: {e}", out.display()))?;
    let mut pages = Vec::new();
    for (page, html) in ready {
        std::fs::write(&page, html).map_err(|e| format!("write {}: {e}", page.display()))?;
        pages.push(page);
    }
    Ok(pages)
}

/// Compile an example's specimen (once per build) and write its report with its walk.
fn build_example(
    name: &str,
    walk: &Walk,
    out: &Path,
    compiled: &mut HashMap<PathBuf, CompiledSpecimen>,
) -> Result<(), String> {
    let specimen = walk
        .specimen
        .as_deref()
        .ok_or("the walk names no `specimen` to compile")?;
    let c = compile_cached(specimen, compiled)?;
    compile_report::export_report_with_walk(
        &c.model,
        &c.source,
        &c.stages,
        &c.names,
        &c.frames,
        &c.references,
        Some(walk),
        Some(out.join("examples").join(format!("{name}.html"))),
    )
    .map(|_| ())
}

/// One specimen compiled for the guide: what its reports and figures are drawn from.
struct CompiledSpecimen {
    model: String,
    source: String,
    stages: StageBundle,
    names: Vec<String>,
    /// Connection expansion as Rumoca recorded it during this compile.
    frames: Vec<rumoca_phase_flatten::connections::trace::ConnectionFrame>,
    /// Name resolution's records for the specimen's file, from this compile.
    references: crate::source_mentions::SourceReferences,
}

/// Compile a specimen (relative to `hrw/`) once per build.
fn compile_cached<'c>(
    specimen: &str,
    compiled: &'c mut HashMap<PathBuf, CompiledSpecimen>,
) -> Result<&'c CompiledSpecimen, String> {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join(specimen);
    if !compiled.contains_key(&file) {
        let FromWorker::Compiled {
            model,
            stages,
            equation_sheet,
            connection_frames,
            resolved_references,
            ..
        } = crate::worker::compile_specimen(&file, crate::msl_roots())?
        else {
            return Err(format!(
                "{specimen}: the worker returned no compilation result"
            ));
        };
        let source = file.display().to_string();
        compiled.insert(
            file.clone(),
            CompiledSpecimen {
                model: model.unwrap_or_else(|| source.clone()),
                source,
                names: compile_report::followable_names(equation_sheet.as_ref()),
                stages,
                frames: connection_frames,
                references: crate::source_mentions::SourceReferences::new(
                    &resolved_references,
                    rumoca_core::source_id_for_name(&file.display().to_string()),
                ),
            },
        );
    }
    Ok(&compiled[&file])
}

/// A ```figure``` block. The one kind so far: `flatten <specimen>`, the model as
/// written beside the equations Flatten made of it (`crate::flatten_view`), from a real
/// compile of the specimen at build time.
fn figure_html(
    spec: &str,
    compiled: &mut HashMap<PathBuf, CompiledSpecimen>,
    count: &mut usize,
) -> Result<String, String> {
    let mut words = spec.split_whitespace();
    let (Some("flatten"), Some(specimen), None) = (words.next(), words.next(), words.next()) else {
        return Err("expected `flatten <specimen path>`".to_owned());
    };
    let c = compile_cached(specimen, compiled)?;
    let flatten = c
        .stages
        .flatten
        .value
        .as_ref()
        .ok_or_else(|| format!("{specimen} did not reach Flatten"))?;
    let text = std::fs::read_to_string(&c.source).ok();
    let view = crate::flatten_view::build(
        flatten,
        &c.frames,
        c.stages.resolve.value.as_ref(),
        text.as_deref(),
    );
    *count += 1;
    let id = *count;
    Ok(format!(
        "<figure class=\"guide-figure\"><figcaption>{model}: the model as written, beside what \
         Flatten makes of it</figcaption><div class=\"flatten-figure\" data-view=\"{id}\"></div>\
         <script type=\"application/json\" id=\"flatten-view-{id}\">{json}</script></figure>\n",
        model = compile_report::escape_html(&c.model),
        json = view.to_json().to_string().replace('<', "\\u003c"),
    ))
}

/// The vendored KaTeX script (MIT; `vendor/katex/`).
const KATEX_JS: &str = include_str!("../vendor/katex/katex.min.js");

/// KaTeX's stylesheet with each `woff2` font inlined as a `data:` URI, so the page
/// needs no file beside it (a VS Code webview cannot load relative files by default).
fn katex_css() -> String {
    let css = include_str!("../vendor/katex/katex.min.css");
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("vendor")
        .join("katex")
        .join("fonts");
    let mut out = String::with_capacity(css.len() * 4);
    let mut rest = css;
    while let Some(at) = rest.find("url(fonts/") {
        out.push_str(&rest[..at]);
        let after = &rest[at + "url(fonts/".len()..];
        let Some(close) = after.find(')') else {
            out.push_str(&rest[at..]);
            rest = "";
            break;
        };
        let font = &after[..close];
        match font
            .strip_suffix(".woff2")
            .and(std::fs::read(fonts.join(font)).ok())
        {
            Some(bytes) => {
                out.push_str("url(data:font/woff2;base64,");
                out.push_str(&base64(&bytes));
                out.push(')');
            }
            // woff and ttf fallbacks are not vendored; the woff2 before them is used.
            None => out.push_str(&rest[at..at + "url(fonts/".len() + close + 1]),
        }
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

/// Standard base64 (RFC 4648, with padding), for inlining fonts. Small enough not to
/// warrant a dependency.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for (i, shift) in [18, 12, 6, 0].into_iter().enumerate() {
            if i <= chunk.len() {
                out.push(ALPHABET[((n >> shift) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

/// The guide page's own styles, on top of the report's.
const GUIDE_CSS: &str = r#"
/* The chapter fills its tab (Doug, 2026-12-03): the figures need the width. */
main.guide { max-width: none; font-size: 15px; line-height: 1.6; }
main.guide h1 { font-size: 1.8rem; }
main.guide h2 { font-size: 1.3rem; margin-top: 2rem; }
main.guide code { font: 0.92em var(--vscode-editor-font-family, ui-monospace, monospace); }
main.guide a.code { text-decoration: underline dotted; cursor: pointer; }
main.guide a.code.broken { color: #d14343; }
main.guide .example { border: 1px solid #c96442; border-radius: 6px; padding: 0.6rem 0.9rem; margin: 1rem 0; }
main.guide .example-label { font-size: 0.8em; text-transform: uppercase; letter-spacing: 0.05em; color: #c96442; }
main.guide .example-title { font-weight: 600; }
main.guide .example-question p { margin: 0.3rem 0; opacity: 0.9; }
main.guide .example button { display: none; margin-top: 0.4rem; }
.gather main.guide .example button { display: inline-block; }
main.guide details { border-left: 3px solid #c9644266; padding-left: 0.75rem; margin: 0.75rem 0; }
main.guide details > summary { cursor: pointer; }
main.guide figure.guide-figure { margin: 1.25rem 0; max-width: none; }
main.guide figure.guide-figure figcaption { font-size: 0.9em; opacity: 0.8; margin-bottom: 0.35rem; }
"#;

/// The guide page's script: typeset math, open examples and code in VS Code, and tell
/// the shared tray what a selection is part of (its chapter and section).
const GUIDE_JS: &str = r#"
(function () {
  'use strict';
  const main = document.getElementById('guide');
  const data = JSON.parse(document.getElementById('guide-data').textContent);
  if (typeof katex !== 'undefined') {
    for (const m of main.querySelectorAll('.math')) {
      katex.render(m.dataset.tex, m, { displayMode: m.classList.contains('display'), throwOnError: false });
    }
  }
  // Figures: each draws a view Rust computed at build time and embedded beside it.
  if (window.hrwDrawFlattenView) {
    for (const f of main.querySelectorAll('.flatten-figure')) {
      const json = document.getElementById('flatten-view-' + f.dataset.view);
      if (json) window.hrwDrawFlattenView(f, JSON.parse(json.textContent), {});
    }
  }
  // Links and example cards ask the HRW extension; the tray script, after this one,
  // acquires the VS Code API and shares it as window.hrwVscode.
  main.addEventListener('click', (e) => {
    const vscode = window.hrwVscode;
    const code = e.target.closest('a.code');
    if (code) {
      e.preventDefault();
      if (vscode && code.dataset.path) {
        vscode.postMessage({ kind: 'open-code', path: code.dataset.path, line: Number(code.dataset.line) });
      }
      return;
    }
    const open = e.target.closest('.example button');
    if (open && vscode) {
      vscode.postMessage({ kind: 'open-page', page: open.closest('.example').dataset.page });
    }
  });
  // The section a passage is in: the nearest heading above it.
  function section(e) {
    let n = e.closest('#guide > *');
    while (n && !/^H[12]$/.test(n.tagName)) n = n.previousElementSibling;
    return n ? n.textContent : '';
  }
  window.hrwGather = {
    root: main,
    locate: (e) => ({ stage_key: null, stage_name: section(e) ? `${data.title} › ${section(e)}` : data.title, path: [] }),
    meta: () => ({ model: data.title, source: data.source, report_id: null, following: null,
      from: `the guide chapter "${data.title}"` }),
  };
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn no_examples(name: &str) -> Result<ExampleCard, String> {
        Err(format!("no walk `{name}` in this test"))
    }

    fn no_figures(spec: &str) -> Result<String, String> {
        Err(format!("no figure `{spec}` in this test"))
    }

    /// **A code link names a symbol and resolves to its line**, or is a problem: a file
    /// that does not exist and text that is not in the file are both refused, so a
    /// chapter cannot point at code that has moved.
    #[test]
    fn code_links_resolve_or_are_refused() {
        let root = repo_root();
        let md = "[render](<code:hrw/src/guide.rs#pub fn render_chapter>) \
                  [gone](code:hrw/src/no_such_file.rs#x) \
                  [moved](<code:hrw/Cargo.toml#fn not in a manifest>) \
                  [bare](code:hrw/src/guide.rs) \
                  [unparsed](code:hrw/src/guide.rs#pub fn render_chapter)";
        let out = render_chapter(md, &root, &mut no_examples, &mut no_figures);
        let line = include_str!("guide.rs")
            .lines()
            .position(|l| l.contains("pub fn render_chapter"))
            .unwrap()
            + 1;
        assert!(
            out.body.contains(&format!("data-line=\"{line}\"")),
            "{}",
            out.body
        );
        assert!(
            out.body.contains("title=\"hrw/src/guide.rs:"),
            "{}",
            out.body
        );
        assert_eq!(out.problems.len(), 4, "{:?}", out.problems);
        assert!(out.problems[0].contains("no_such_file.rs"));
        assert!(out.problems[1].contains("is not in the file"));
        assert!(out.problems[2].contains("names no text"));
        assert!(
            out.problems[3].contains("is not a link"),
            "a code link Markdown did not parse is refused, not left as text"
        );
        assert!(
            out.body.contains("class=\"code broken\""),
            "a refused link is marked"
        );
        assert!(
            !out.body.contains("href=\"#\""),
            "a code link has no href: VS Code's webview scrolls to the top on `#` (Doug, 2026-12-03)"
        );
    }

    /// An example block becomes a card naming its walk and the report it opens; an
    /// unknown walk is a problem. The chapter's title is its first heading; math is
    /// wrapped for KaTeX; HTML blocks such as `<details>` pass through.
    #[test]
    fn examples_math_and_answers_render() {
        let md = "# Flatten\n\nFor $n - 1$ pins.\n\n```example\nwalk-a\n```\n\n```example\nmissing\n```\n\n\
                  <details><summary>Why?</summary>\n\nBecause.\n\n</details>\n";
        let out = render_chapter(
            md,
            &repo_root(),
            &mut |name| {
                if name == "walk-a" {
                    Ok(ExampleCard {
                        title: "A <walk>".to_owned(),
                        question_html: Some("<p>Q?</p>".to_owned()),
                        page: PathBuf::from("/g/examples/walk-a.html"),
                    })
                } else {
                    no_examples(name)
                }
            },
            &mut no_figures,
        );
        assert_eq!(out.title, "Flatten");
        assert_eq!(out.examples, ["walk-a"]);
        assert!(
            out.body.contains("data-page=\"/g/examples/walk-a.html\""),
            "{}",
            out.body
        );
        assert!(
            out.body.contains("A &lt;walk&gt;"),
            "titles are escaped: {}",
            out.body
        );
        assert!(
            out.body
                .contains("<span class=\"math\" data-tex=\"n - 1\">"),
            "{}",
            out.body
        );
        assert!(
            out.body.contains("<details><summary>Why?</summary>"),
            "{}",
            out.body
        );
        assert_eq!(
            out.problems,
            ["example `missing`: no walk `missing` in this test"]
        );
    }

    /// A `figure` block is drawn by its callback, or is a problem naming the block, so a
    /// figure that could not be built is never silently missing from the page.
    #[test]
    fn figures_are_drawn_or_refused() {
        let md = "```figure\nflatten specimens/A.mo\n```\n\n```figure\nflatten\n```\n";
        let out = render_chapter(md, &repo_root(), &mut no_examples, &mut |spec| {
            if spec == "flatten specimens/A.mo" {
                Ok("<div class=\"drawn\"></div>".to_owned())
            } else {
                Err("expected `flatten <specimen path>`".to_owned())
            }
        });
        assert!(
            out.body.contains("<div class=\"drawn\"></div>"),
            "{}",
            out.body
        );
        assert_eq!(
            out.problems,
            ["figure `flatten`: expected `flatten <specimen path>`"]
        );
    }

    /// Fonts are inlined, so the page needs nothing beside it; and nothing inlined can
    /// end a `<script>` element early.
    #[test]
    fn katex_is_inlined_whole() {
        let css = katex_css();
        assert!(
            !css.contains("url(fonts/KaTeX_Main-Regular.woff2)"),
            "the woff2 fonts are inlined"
        );
        assert!(
            css.matches("data:font/woff2;base64,").count() >= 20,
            "all twenty woff2 fonts"
        );
        assert!(
            !KATEX_JS.contains("</script"),
            "the inlined script cannot close its element"
        );
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        assert_eq!(base64(b""), "");
    }

    #[test]
    fn guide_takes_an_optional_chapter_and_open() {
        let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(parse_args(&args(&["--half"])), Ok(None));
        assert_eq!(
            parse_args(&args(&["--guide", "flatten", "--open"])),
            Ok(Some(GuideArgs {
                chapter: Some("flatten".into()),
                open: true
            }))
        );
        assert_eq!(
            parse_args(&args(&["--guide"])),
            Ok(Some(GuideArgs {
                chapter: None,
                open: false
            }))
        );
        assert!(parse_args(&args(&["--guide", "--report"])).is_err());
    }

    /// **The chapter page works**, in real Chromium with a stand-in for VS Code: math is
    /// typeset by KaTeX; an example's button asks for its report; a code link asks for
    /// its file at the resolved line; and a selection gathered into the tray names its
    /// chapter and section and says it came from the guide. Must-fire: any of these
    /// silent would leave its field empty here.
    #[test]
    #[cfg_attr(
        not(target_os = "linux"),
        ignore = "needs headless Chromium, installed on the Linux machine"
    )]
    fn the_chapter_page_works() {
        let md = "# Flatten\n\n## Connections\n\nFor $n - 1$ pins, see \
                  [the rule](<code:hrw/src/guide.rs#pub fn render_chapter>).\n\n\
                  ```example\nwalk-a\n```\n";
        let chapter = render_chapter(
            md,
            &repo_root(),
            &mut |_| {
                Ok(ExampleCard {
                    title: "A walk".to_owned(),
                    question_html: None,
                    page: PathBuf::from("/g/examples/walk-a.html"),
                })
            },
            &mut no_figures,
        );
        assert!(chapter.problems.is_empty(), "{:?}", chapter.problems);
        // The extension marks the page with its own path (`withPageMarker`).
        let page = render_page(&chapter, Path::new("/r/hrw/docs/guide/flatten.md")).replacen(
            "<head>",
            "<head>\n<meta name=\"hrw-page\" content=\"/g/flatten.html\">",
            1,
        );
        let stub = r#"<script>
          window.__posted = [];
          function acquireVsCodeApi() {
            return {
              postMessage: (m) => window.__posted.push(JSON.parse(JSON.stringify(m))),
              setState: (s) => { window.__state = s; },
            };
          }
        </script>"#;
        let driver = r#"<script>
        (async function () {
          const wait = (ms) => new Promise((r) => setTimeout(r, ms));
          const out = {};
          out.state = window.__state || null;
          out.typeset = !!document.querySelector('.math .katex');
          document.querySelector('.example button').click(); await wait(10);
          out.open_page = window.__posted[window.__posted.length - 1];
          document.querySelector('a.code').click(); await wait(10);
          out.open_code = window.__posted[window.__posted.length - 1];
          const p = document.querySelector('#guide p');
          const range = document.createRange();
          range.selectNodeContents(p.firstChild);
          window.getSelection().removeAllRanges();
          window.getSelection().addRange(range);
          p.dispatchEvent(new MouseEvent('mouseup', { bubbles: true })); await wait(20);
          document.querySelector('button.add-text').click(); await wait(10);
          out.items = window.__posted[window.__posted.length - 1];
          document.getElementById('test-result').textContent = JSON.stringify(out);
        })();
        </script>"#;
        let result = crate::compile_report::tests::drive_page(&page, stub, driver);
        let out: serde_json::Value = serde_json::from_str(&result)
            .unwrap_or_else(|e| panic!("driver result {result:?}: {e}"));
        assert_eq!(out["typeset"], true, "KaTeX typeset the math");
        assert_eq!(
            out["state"]["page"], "/g/flatten.html",
            "the page records its own file, so a reload can bring its tab back"
        );
        assert_eq!(out["open_page"]["kind"], "open-page");
        assert_eq!(out["open_page"]["page"], "/g/examples/walk-a.html");
        assert_eq!(out["open_code"]["kind"], "open-code");
        assert!(
            out["open_code"]["path"]
                .as_str()
                .unwrap()
                .ends_with("hrw/src/guide.rs")
        );
        let line = include_str!("guide.rs")
            .lines()
            .position(|l| l.contains("pub fn render_chapter"))
            .unwrap()
            + 1;
        assert_eq!(out["open_code"]["line"], line);
        let items = &out["items"];
        assert_eq!(items["kind"], "items");
        assert_eq!(items["from"], "the guide chapter \"Flatten\"");
        assert_eq!(items["items"][0]["kind"], "text");
        assert_eq!(
            items["items"][0]["stage_name"],
            "Flatten \u{203a} Connections"
        );
    }

    /// **The Flatten chapter builds**: every code link resolves and every example's stops
    /// resolve in a real compile of its specimen. After a Rumoca rebase this is the check
    /// that the chapter still says something true.
    #[test]
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compiles the examples' specimens; run with --features slow-tests"
    )]
    fn the_flatten_chapter_builds() {
        let pages = build_guide(Some("flatten")).unwrap_or_else(|problems| panic!("{problems}"));
        assert_eq!(pages.len(), 1);
        let html = std::fs::read_to_string(&pages[0]).unwrap();
        assert!(html.contains("<title>Guide: Flatten</title>"));
        assert!(
            html.contains("class=\"flatten-figure\""),
            "the Drivetrain figure is drawn from a real compile"
        );
        for example in [
            "drivetrain-r-v",
            "drivetrain-connect",
            "incompatible-connect",
        ] {
            assert!(
                html.contains(&format!("data-example=\"{example}\"")),
                "{example}"
            );
            assert!(
                out_dir()
                    .join("examples")
                    .join(format!("{example}.html"))
                    .exists(),
                "{example}'s report was written"
            );
        }
    }
}
