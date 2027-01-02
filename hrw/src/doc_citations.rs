//! Do the documentation's source citations still point at real files?
//!
//! HRW's documents are read by Claude as a map of the code, and their value depends on
//! being trustworthy on re-read. *(Written for `docs/compiler-phases/`, Claude's teaching
//! database, `docs/ideas.md` #41, deleted 2026-12-23; the checks now cover what remains.)*
//! Prose rots silently; a *citation* does not have to. A path is checkable, so it gets checked — mechanically, on every
//! test run.
//!
//! This is #41 stage B, built as a **test rather than the example binary the idea
//! sketched**: an example has to be remembered and a test does not, and "remembered" is
//! exactly the property that failed for every stale record this project has found.
//!
//! What it cannot check is whether the prose *around* a citation is still true. That is
//! stage C's job (provenance tags), and the reason untagged text is a lead, not a fact.

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    /// Workspace root — one level above this crate.
    fn workspace_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_path_buf()
    }

    /// Every documentation file worth scanning.
    fn doc_files() -> Vec<PathBuf> {
        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut out = vec![
            hrw.join("CLAUDE.md"),
            hrw.join("README.md"),
            hrw.join("DECISIONS.md"),
        ];
        collect_markdown(&hrw.join("docs"), &mut out);
        out.retain(|p| p.is_file());
        out
    }

    fn collect_markdown(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect_markdown(&path, out);
            } else if path.extension().and_then(|e| e.to_str()) == Some("md") {
                out.push(path);
            }
        }
    }

    /// Characters that may precede a citation. Anything else means the `src/` sits
    /// inside a longer path.
    fn is_boundary(c: char) -> bool {
        matches!(c, ' ' | '\n' | '\t' | '`' | '(' | '[' | '*' | '"')
    }

    /// `prefix` is `<crate>/` for a crate that really exists in this workspace.
    ///
    /// **This form was invisible to the extractor until 2026-11-03, and that is how
    /// eight dead paths survived the v0.10.0 rebase unreported.** The documents write
    /// a path both ways — `crates/rumoca-phase-structural/src/matching.rs` and the
    /// shorter `rumoca-phase-structural/src/matching.rs` — and only the first was
    /// recognised, so `dae_construction.md`'s whole table of `dae_prepare/` files read
    /// as prose. **Found by reading rather than by a check**, which is the
    /// *who caught it* trigger: the second spelling lived somewhere nothing resolved.
    ///
    /// Membership is decided by the filesystem, never by the shape of the name, so a
    /// renamed crate stops matching instead of being guessed at.
    fn names_a_crate(prefix: &str) -> bool {
        let Some(name) = prefix.strip_suffix('/') else {
            return false;
        };
        // `..` would otherwise qualify: `crates/..` is a directory, so a relative
        // link like `[app.rs](../src/app.rs)` read as a crate citation and was
        // reported as a dead path. Those links are the markdown checker's job.
        !name.is_empty()
            && !name.contains('/')
            && !name.starts_with('.')
            && workspace_root().join("crates").join(name).is_dir()
    }

    /// Pull Rust source citations out of a document.
    ///
    /// **Boundary-sensitive**, which is the whole difficulty. Without it `src/renderer.rs`
    /// matches inside a quoted third-party panic (`egui-wgpu-0.35.0/src/renderer.rs:981`)
    /// and the checker reports a dependency's file as a broken citation of ours. The
    /// first version did precisely that, and with over-broad matching claimed **98 of
    /// 116** citations broken when the true number was 5.
    fn citations(text: &str) -> BTreeSet<String> {
        let mut found = BTreeSet::new();
        for (idx, _) in text.match_indices("src/") {
            // Walk back over an optional `crates/<name>/` or `hrw/` prefix.
            let start = text[..idx]
                .rfind(|c: char| is_boundary(c))
                .map_or(0, |b| b + c_len(text, b));
            let prefix = &text[start..idx];
            if !(prefix.is_empty()
                || prefix == "hrw/"
                || (prefix.starts_with("crates/") && prefix.ends_with('/'))
                || names_a_crate(prefix))
            {
                continue; // `src/` is embedded in something longer
            }
            let rest = &text[start..];
            let end = rest
                .find(|c: char| !(c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | '.')))
                .unwrap_or(rest.len());
            let cite = &rest[..end];
            if cite.ends_with(".rs") {
                found.insert(cite.to_owned());
            }
        }
        found
    }

    /// Byte length of the char at `i`, so the slice after a boundary stays on a char
    /// boundary — the docs are full of em dashes.
    fn c_len(text: &str, i: usize) -> usize {
        text[i..].chars().next().map_or(1, char::len_utf8)
    }

    /// A citation resolves if the path exists — from the workspace root when qualified,
    /// and from **any crate** for a bare `src/...`.
    ///
    /// Bare paths are *crate-relative*: a phase document citing `src/contents.rs` means
    /// that phase's own crate. Resolving them against `hrw/` alone was the first
    /// version's other mistake, and the larger half of that false 98.
    fn resolves(cite: &str) -> bool {
        let root = workspace_root();
        if cite.starts_with("crates/") || cite.starts_with("hrw/") {
            return root.join(cite).exists();
        }
        // A `<crate>/src/...` citation is the same path with `crates/` left off.
        if cite.split('/').next().is_some_and(|c| {
            names_a_crate(&format!("{c}/")) && root.join("crates").join(cite).exists()
        }) {
            return true;
        }
        let mut bases: Vec<PathBuf> = std::fs::read_dir(root.join("crates"))
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect()
            })
            .unwrap_or_default();
        bases.push(PathBuf::from(env!("CARGO_MANIFEST_DIR")));
        bases.iter().any(|b| b.join(cite).exists())
    }

    /// The paths one document has tagged `<!-- historical: PATH -->`.
    ///
    /// **A reference document may legitimately cite a file that is gone**, because
    /// a document may describe how Rumoca worked (as `docs/compiler-phases/` did until it
    /// was deleted on 2026-12-23), and a version bump can
    /// *rewrite* a pass rather than move it. The v0.10.0 rebase did exactly that:
    /// `dae_prepare/` became `dae_transform/`, and six of the seven functions those
    /// documents name do not exist anywhere in the new tree. **Repointing those
    /// citations at the nearest new filename would have been the worst outcome** —
    /// every path would resolve, the checker would go green, and the prose beside
    /// each one would still describe an algorithm that is gone.
    ///
    /// So the tag says *this names 0.9.20*. Until 2026-11-08 a test,
    /// `historical_citations_are_really_gone`, failed if the path came back; it was retired
    /// with the cost rules, and the tag is now a reader's note only.
    fn historical_paths(text: &str, file: &str) -> std::collections::HashSet<String> {
        tags_named(text, file, "historical")
            .into_iter()
            .map(|t| t.target)
            .collect()
    }

    /// Every source file the documentation cites still exists.
    ///
    /// Reports **all** failures at once: a checker that stops at the first turns fixing a
    /// batch into a sequence of rebuilds.
    #[test]
    fn every_documented_source_path_exists() {
        let mut broken: Vec<String> = Vec::new();
        let mut checked = 0usize;

        for doc in doc_files() {
            let text = std::fs::read_to_string(&doc).unwrap_or_default();
            let name = doc
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("")
                .to_owned();
            let historical = historical_paths(&text, &name);
            for cite in citations(&text) {
                if historical.contains(&cite) {
                    continue; // tagged as naming a version that is gone
                }
                checked += 1;
                if !resolves(&cite) {
                    broken.push(format!("{}: {cite}", doc.display()));
                }
            }
        }

        assert!(
            checked > 20,
            "expected the docs to cite source freely; found only {checked}, which means \
             the extractor stopped matching rather than the docs stopped citing",
        );
        assert!(
            broken.is_empty(),
            "documentation cites files that do not exist:\n  {}",
            broken.join("\n  "),
        );
    }

    /// **Every relative markdown link in a governing document resolves.**
    ///
    /// The sibling above checks *backtick citations* — `` `src/app.rs` `` — and nothing
    /// checked `[text](path)`. That gap let the tour → lab rename move
    /// `docs/fixture-tours/` and leave **five broken links in `CLAUDE.md`** while the FULL
    /// gate reported 915 tests green. It was found by grep, days later, and only because
    /// someone happened to look.
    ///
    /// **`fixture_lab_links_all_resolve` covered the labs (deleted with them, 2026-12-23);
    /// the governing documents had no equivalent** — which is exactly the asymmetry that makes a green run misleading:
    /// the confidence a gate produces does not know what it failed to measure.
    ///
    /// **Skipped deliberately**, each because it is not a claim about a file in this repo:
    /// `hrw://` links (the app resolves those, and `no_lab_links_to_a_bare_file_path`
    /// governs their form), absolute URLs, bare `#anchor` fragments, and any target
    /// containing a `<` placeholder such as `hrw://lab/<name>` — the metavariable trap that
    /// has bitten this repository three times.
    ///
    /// **A link inside a code span is an EXAMPLE, not a link**, and is skipped. `DECISIONS.md`
    /// quotes `` `[the-mathematics.md](the-mathematics.md)` `` while explaining why that form
    /// was wrong; the file has since been renamed, and "fixing" the example would destroy the
    /// account. Same family as the metavariable trap — text that *looks* like a live reference
    /// because it is demonstrating one.
    ///
    /// **Non-vacuity is asserted**, because a link extractor that silently stops matching
    /// would otherwise pass forever.
    #[test]
    fn every_markdown_link_in_a_governing_document_resolves() {
        let mut broken: Vec<String> = Vec::new();
        let mut checked = 0usize;

        for doc in doc_files() {
            let text = std::fs::read_to_string(&doc).unwrap_or_default();
            let dir = doc.parent().unwrap_or(Path::new("."));
            // **Fenced code is code, not prose, and a link inside it is not a link.**
            //
            // Inline spans were already stripped below; fences were not, and on
            // 2026-11-06 `test-model-notebook/ArrayFamily/purpose.md` became the first
            // document to show the Modelica array-with-modifier idiom —
            // `Real x[8](each start = 1.0);` — which reads to the extractor as a markdown
            // link `[8](each start = 1.0)` and was reported as pointing at a file that
            // does not exist. The idiom is ordinary Modelica, so every doc quoting an
            // array declaration would have tripped this.
            //
            // Tracked rather than stripped, so a fence's *content* is skipped while the
            // line numbering and the rest of the document are untouched.
            let mut in_fence = false;
            for line in text.lines() {
                if line.trim_start().starts_with("```") {
                    in_fence = !in_fence;
                    continue;
                }
                if in_fence {
                    continue;
                }
                // A line whose links are all inside code spans is demonstrating markdown,
                // not using it. Cheap test: strip `...` spans before extracting.
                let mut outside = String::with_capacity(line.len());
                let mut in_span = false;
                for ch in line.chars() {
                    if ch == '`' {
                        in_span = !in_span;
                    } else if !in_span {
                        outside.push(ch);
                    }
                }
                for target in markdown_link_targets(&outside) {
                    // Not a claim about a file in this repository.
                    if target.starts_with("hrw://")
                        || target.starts_with("http://")
                        || target.starts_with("https://")
                        || target.starts_with("mailto:")
                        || target.starts_with('#')
                        || target.contains('<')
                        || target.is_empty()
                    {
                        continue;
                    }
                    // A trailing `#anchor` names a heading, not a file.
                    let path_part = target.split('#').next().unwrap_or(target);
                    if path_part.is_empty() {
                        continue;
                    }
                    checked += 1;
                    if !dir.join(path_part).exists() {
                        broken.push(format!(
                            "{}: [..]({target})",
                            doc.file_name().unwrap_or_default().to_string_lossy()
                        ));
                    }
                }
            }
        }

        assert!(
            checked > 50,
            "expected the governing documents to link freely; found only {checked} \
             relative links, which means the extractor stopped matching rather than the \
             documents stopped linking",
        );
        assert!(
            broken.is_empty(),
            "markdown links point at files that do not exist \u{2014} a rename moved the \
             target and nothing said so:\n  {}",
            broken.join("\n  "),
        );
    }

    /// A path that is part of a longer path is not a citation.
    ///
    /// Guards the false positive that made the first version unusable: a quoted panic
    /// from a dependency is not a citation of this workspace.
    #[test]
    fn a_path_inside_another_path_is_not_a_citation() {
        let quoted = "panicked at egui-wgpu-0.35.0/src/renderer.rs:981";
        assert!(
            citations(quoted).is_empty(),
            "a third-party path in a quoted panic is not our citation: {:?}",
            citations(quoted),
        );

        // ...while every real form is found.
        let real = "see `crates/rumoca-phase-structural/src/tearing.rs` and src/lib.rs \
                    and [x](hrw/src/app.rs)";
        let found = citations(real);
        assert!(
            found.contains("crates/rumoca-phase-structural/src/tearing.rs"),
            "{found:?}"
        );
        assert!(found.contains("src/lib.rs"), "{found:?}");
        assert!(found.contains("hrw/src/app.rs"), "{found:?}");
    }

    /// A citation that does not exist is caught.
    ///
    /// A checker reporting zero problems is exactly when to prove it can still report
    /// one.
    #[test]
    fn a_missing_file_is_reported() {
        assert!(!resolves(
            "crates/rumoca-phase-structural/src/no_such_file.rs"
        ));
        assert!(!resolves("src/definitely_not_here.rs"));
        assert!(resolves("crates/rumoca-phase-structural/src/tearing.rs"));
        assert!(
            resolves("src/tearing.rs"),
            "bare paths resolve against any crate"
        );
    }

    /// Control characters injected by an interpreted backslash escape.
    ///
    /// **A runbook is copy-pasted, so a byte nobody can see is a broken command.**
    /// `docs/long-runs.md` carried `C:\tmp\all-models.txt` written through something
    /// that interpreted the escapes, eating three characters at once — `\t` → TAB,
    /// `\a` → BEL, `\f` → FORMFEED — leaving `C:<TAB>mp<BEL>ll-models.txt`. It rendered
    /// close enough to right in a terminal to read past, and **survived six commits**
    /// (introduced 2026-08-01 in `1c2e3472`, found 2026-08-01 while grouping the
    /// scripts) because nothing checked.
    ///
    /// BEL and FORMFEED have no legitimate use in our markdown. **TAB is deliberately
    /// not checked** — tabs are ordinary in code blocks, so flagging them would produce
    /// noise, and the two that are unambiguous are enough to catch this class.
    /// The predicate, factored out so a must-fire test can drive it with text
    /// rather than with the corpus. Returns `(line number, character name)`.
    fn control_chars_in(text: &str) -> Vec<(usize, &'static str)> {
        let mut out = Vec::new();
        for (n, line) in text.lines().enumerate() {
            for (ch, name) in [('\u{7}', "BEL"), ('\u{c}', "FORMFEED"), ('\u{b}', "VTAB")] {
                if line.contains(ch) {
                    out.push((n + 1, name));
                }
            }
        }
        out
    }

    #[test]
    fn documents_contain_no_stray_control_characters() {
        let mut offences = Vec::new();
        let mut scanned = 0usize;
        for path in doc_files() {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            scanned += 1;
            for (line, name) in control_chars_in(&text) {
                offences.push(format!("{}:{line} contains {name}", path.display()));
            }
        }
        // Non-vacuity: a clean scan of nothing is not a clean scan.
        assert!(
            scanned > 20,
            "only scanned {scanned} documents — the run is broken"
        );
        assert!(
            offences.is_empty(),
            "control characters in documentation (a backslash escape was interpreted \
             somewhere — check how the text was written, not just the text):\n  {}",
            offences.join("\n  "),
        );
    }

    /// The control-character check catches one, and leaves ordinary text alone.
    ///
    /// **Added 2026-08-01 during the must-fire audit** (`verification-plan.md`
    /// item 0). The corpus check above was verified when written by injecting a
    /// BEL into `provenance.md` by hand and watching it fail — which proved it
    /// worked *that day* and proves nothing on any later day. **A manual proof is
    /// not a must-fire test**, and this was the only checker in the codebase
    /// without an automated one.
    ///
    /// **TAB is deliberately absent from the checked set** and this pins that
    /// too: tabs are ordinary inside code blocks, so flagging them would be noise.
    /// The real bug that motivated the checker ate a tab *and* a BEL *and* a
    /// FORMFEED out of `C:\tmp\all-models.txt`; the two unambiguous ones are
    /// enough to catch it.
    #[test]
    fn a_stray_control_character_is_reported() {
        let bel = format!("fine line\nbroken {} line\n", '\u{7}');
        let hits = control_chars_in(&bel);
        assert_eq!(
            hits,
            vec![(2, "BEL")],
            "the BEL on line 2, and nothing else"
        );

        let ff = format!("C:{}tmp{}id-full.csv\n", '\t', '\u{c}');
        assert_eq!(
            control_chars_in(&ff),
            vec![(1, "FORMFEED")],
            "a formfeed is caught; the tab beside it is deliberately not",
        );

        assert!(
            control_chars_in("ordinary prose\n\twith a tab\nand `code`\n").is_empty(),
            "clean text, including tabs, must report nothing",
        );
    }

    /// Characters from writing systems this repository has no use for.
    ///
    /// **Deliberately narrow.** Em dashes, `§`, `✅`, `⟶`, `λ` and `µ` are all in
    /// legitimate use here, so a blanket non-ASCII rule would be pure noise. These
    /// four ranges are different: nothing in an English repository about a Modelica
    /// compiler produces them, so any occurrence is a **generation slip**.
    fn foreign_script_chars(text: &str) -> Vec<(usize, char)> {
        let mut out = Vec::new();
        for (i, line) in text.lines().enumerate() {
            for c in line.chars() {
                let o = c as u32;
                let foreign = (0x2E80..=0xA4CF).contains(&o)      // CJK
                    || (0xAC00..=0xD7AF).contains(&o)             // Hangul
                    || (0x0400..=0x04FF).contains(&o)             // Cyrillic
                    || (0x0600..=0x06FF).contains(&o); // Arabic
                if foreign {
                    out.push((i + 1, c));
                }
            }
        }
        out
    }

    /// **No document or comment carries a character from a foreign script.**
    ///
    /// # The failure this catches, which happened while writing the file below it
    ///
    /// On 2026-08-22 Claude wrote `docs/unattended-runs.md` with two CJK characters
    /// spliced into the middle of the word *"verifies"* — the sentence still read as
    /// English either side of them. It was caught by re-reading, which is exactly the
    /// check that is **absent overnight**. (The characters are not reproduced here;
    /// this test would flag them, which is the point.)
    ///
    /// **`documents_contain_no_stray_control_characters` does not cover it**: these are
    /// printable, well-formed UTF-8, and survive every existing check. They are also
    /// invisible in a diff unless you are looking, and they corrupt *meaning* rather
    /// than encoding — the word simply becomes a different word.
    ///
    /// # Why it starts green with no exemption list
    ///
    /// Measured over every `.md` and `.rs` in `hrw/` before the check was written:
    /// **zero occurrences.** A checker that needs an exemption list on day one is a
    /// checker someone will switch off; this one does not.
    ///
    /// # Scope, narrowed on the v0.10.0 rebase — and it was the SCOPE that broke
    ///
    /// The rebase made this fail on sixteen hits in `rumoca-tool-lsp`: a two-character
    /// CJK identifier (U+6E29 U+5EA6, "temperature") in completion, semantic-token and
    /// helper tests. **That is upstream's deliberate test data** — Modelica permits
    /// non-ASCII identifiers, and exercising one is the whole point of those tests.
    /// The message below says "not something anyone typed", and for that code it is
    /// false. **The rule was right and its reach was wrong.**
    ///
    /// **So the scan is HRW's tree only**: every `.md` under `hrw/docs`, the three
    /// governing files, and every `.rs` under `hrw/src`.
    ///
    /// ## What this deliberately does NOT cover
    ///
    /// **The instrumentation Claude writes into `crates/rumoca-*` is not scanned.**
    /// Comment-only scanning of those crates was tried first and does not work:
    /// upstream writes the same identifier in the *comments* explaining its tests
    /// (`semantic_tokens.rs`, `helpers.rs`), so there is no part of a Rumoca crate
    /// where a foreign-script character is reliably a defect.
    ///
    /// Naming the instrumentation files instead would be an exemption list wearing
    /// the opposite coat, and it would rot the first time one is renamed. What
    /// covers that code instead: it is written in-session and read back, it is small
    /// per commit, and `cargo clippy -p <crate>` runs on it. **Weaker than a check,
    /// and stated rather than implied.**
    #[test]
    fn no_document_carries_a_foreign_script_character() {
        let mut bad: Vec<String> = Vec::new();
        let mut scanned = 0usize;

        for path in doc_files() {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            scanned += 1;
            for (line, c) in foreign_script_chars(&text) {
                bad.push(format!("{}:{line}: U+{:04X} {c}", path.display(), c as u32));
            }
        }
        // HRW's tree only — a Rumoca crate has no part where a foreign-script
        // character is reliably a defect. See the doc comment above.
        let hrw_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut hrw_rust = 0usize;
        for (path, text) in rust_source_texts() {
            if !path.starts_with(&hrw_root) {
                continue;
            }
            scanned += 1;
            hrw_rust += 1;
            for (line, c) in foreign_script_chars(text) {
                bad.push(format!("{}:{line}: U+{:04X} {c}", path.display(), c as u32));
            }
        }

        assert!(
            scanned > 100,
            "only {scanned} files scanned — the run is broken"
        );
        assert!(
            hrw_rust > 20,
            "only {hrw_rust} of HRW's own Rust files were scanned — narrowing this \
             check to `hrw/` must not become narrowing it to nothing",
        );
        assert!(
            bad.is_empty(),
            "a character from a foreign script reached the tree \u{2014} this is a \
             generation slip, not something anyone typed, and it changes the word it \
             lands in:\n  {}",
            bad.join("\n  "),
        );
    }

    /// The must-fire half: the detector reports, and does not report what is fine.
    #[test]
    fn a_foreign_script_character_is_reported() {
        let hits = foreign_script_chars("fine line\nno test here\u{9A8C}\u{8BC1}s for meaning\n");
        assert_eq!(hits.len(), 2, "both CJK characters on line 2: {hits:?}");
        assert_eq!(hits[0].0, 2, "and the line number is reported");
        assert!(
            foreign_script_chars(
                "em dash \u{2014}, section \u{A7}, tick \u{2705}, lambda \u{3BB}, micro \u{B5}\n"
            )
            .is_empty(),
            "the punctuation and symbols this repository actually uses must not report",
        );
    }

    /// No function carries two `#[test]` attributes.
    ///
    /// **The signature of an insertion that landed between another test's
    /// attributes and its `fn`** — which silently un-tests that function while
    /// double-registering the new one. Nothing fails: the suite goes green, the
    /// harness just lists one name twice and one function stops being a test.
    ///
    /// **This has now happened three times.** On 2026-07-31 a misplaced
    /// `#[cfg(test)]` let two helpers compile into `--bin hrw` and broke Doug's
    /// debugger launch. On 2026-08-01 it silently disabled
    /// `a_broken_test_model_does_not_poison_the_next_compile` — the regression
    /// guard for upstream issue 1 — twice in one session, by the same author
    /// making the same edit.
    ///
    /// **The rule it encodes: insert a test AFTER a function's closing brace,
    /// never before its `fn` line.** A doc comment and its attributes sit above
    /// the item, so anything placed between them is adopted by the wrong one.
    #[test]
    fn no_function_has_two_test_attributes() {
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        collect_rust(&src, &mut files);
        assert!(
            files.len() > 10,
            "only found {} sources — the run is broken",
            files.len()
        );

        let mut offences = Vec::new();
        for path in &files {
            let Ok(text) = std::fs::read_to_string(path) else {
                continue;
            };
            let lines: Vec<&str> = text.lines().collect();
            for (i, line) in lines.iter().enumerate() {
                if line.trim() != "#[test]" {
                    continue;
                }
                // Walk forward over attributes and doc comments. A second
                // `#[test]` before reaching an item means both attach to it.
                for l in lines.iter().skip(i + 1) {
                    let s = l.trim();
                    if s == "#[test]" {
                        offences.push(format!("{}:{}", path.display(), i + 1));
                        break;
                    }
                    if !(s.starts_with("#[") || s.starts_with("///") || s.is_empty()) {
                        break;
                    }
                }
            }
        }
        assert!(
            offences.is_empty(),
            "a function carries two `#[test]` attributes, which means a test was inserted \
             between another test's attributes and its `fn` — that other function is no \
             longer a test and nothing else will tell you:\n  {}",
            offences.join("\n  "),
        );
    }

    /// **No Rust escape may appear literally in comment text.**
    ///
    /// A comment is prose, so an escape sequence in one is not the character it
    /// names — it is six literal characters a reader has to decode:
    ///
    /// ```text
    /// // the offset that would centre it is negative \u{2014} egui clamps to 0     ESCAPE-OK
    /// ```
    ///
    /// It also means the comment was *generated* rather than written: Rust source
    /// produced from another language's string literals, where the escape survived
    /// one layer too many.
    ///
    /// **This exists because a manual sweep did not hold.** Ten such lines were
    /// cleaned out of `app.rs` and `worker.rs` on 2026-08-01, and three more
    /// appeared in `ui_tests.rs` **the same evening**, written by the scripts that
    /// added that day's tests. Doug, 2026-08-02: *"That problem was disruptive and
    /// annoying yesterday."* A rule with nothing checking it rots like any other
    /// claim, which is the must-fire rule pointed at Claude's own working habits.
    ///
    /// String *literals* are untouched: an escape is doing real work there.
    #[test]
    fn no_rust_escape_leaks_into_comment_text() {
        let mut files = Vec::new();
        collect_rust(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("src").as_path(),
            &mut files,
        );
        assert!(
            !files.is_empty(),
            "found no sources to scan — the check would pass vacuously"
        );

        let mut offences = Vec::new();
        let mut scanned = 0usize;
        for f in &files {
            let Ok(text) = std::fs::read_to_string(f) else {
                continue;
            };
            for (i, line) in text.lines().enumerate() {
                let s = line.trim_start();
                if !s.starts_with("//") {
                    continue;
                }
                scanned += 1;
                // **The opt-out.** A comment explaining this very bug has to be
                // able to show one. Marking it is cheap and keeps the check
                // absolute rather than heuristic.
                if line.contains("ESCAPE-OK") {
                    continue;
                }
                if line.contains("\\u{") {
                    offences.push(format!(
                        "{}:{}: {}",
                        f.file_name().and_then(|n| n.to_str()).unwrap_or("?"),
                        i + 1,
                        s.trim(),
                    ));
                }
            }
        }

        assert!(
            scanned > 500,
            "only {scanned} comment lines scanned — too few to have exercised anything",
        );
        assert!(
            offences.is_empty(),
            "Rust escapes are sitting in comment text, where they are not escapes at all \
             but literal characters a reader must decode. Write the character itself, or \
             mark the line ESCAPE-OK if it is demonstrating the bug:\n  {}",
            offences.join("\n  "),
        );
    }

    /// **No recorded animation re-runs a phase algorithm.**
    ///
    /// The acceptance criterion for a whole arc of work (2026-08-04). HRW used to
    /// populate its views by **re-executing** the compiler: connection expansion,
    /// `pre()` lowering, matching, Tarjan, tearing, and instantiate+typecheck were
    /// all run a second time so their intermediate steps could be seen. Doug: *"I
    /// very much want to measure the compilation as it actually happened rather than
    /// make use of replays."*
    ///
    /// Every one now reads frames captured **during the compile that produced the IR
    /// on screen**, through the capture scopes added to `rumoca-phase-{flatten,dae,
    /// structural}` and `rumoca-compile`.
    ///
    /// # Why a source-level test
    ///
    /// "We eliminated the replays" is a claim about **absence**, and this project's
    /// standing rule is that a claim of absence rots unnoticed unless something fails
    /// when it stops being true. Twice in one day I recorded work as outstanding that
    /// was already done, and once as done what was not — reasoning about which
    /// animation re-derives is exactly the thing to stop doing by hand.
    ///
    /// # What is deliberately allowed
    ///
    /// Tests may re-run a phase.
    ///
    /// What must not happen is a **default path** that re-derives: that is what makes
    /// the picture describe a run nobody saw.
    ///
    /// # This test is no longer the primary guarantee
    ///
    /// *(2026-08-04.)* It checks a **string** — that `app.rs` does not contain
    /// `from_incidence`. That works and is fragile in the way this project forbids
    /// everywhere else: a re-export, an alias, a wrapper, or moving the call into
    /// another module defeats it in silence, and nothing here decides identity by
    /// substring (`docs/identity-and-provenance.md`).
    ///
    /// All three re-deriving constructors are now `#[cfg(test)]`, so **the UI cannot
    /// call them because in a non-test build they do not exist.** What this test
    /// still adds is the *other* half, which a `cfg` cannot express: that the
    /// captured constructors **are** reached from the UI. A world where nothing
    /// re-derives because nothing is animated at all would satisfy the compiler and
    /// fail here.
    ///
    /// An earlier version of this comment described `record`/`from_incidence` as a
    /// permitted **fallback** for an absent capture. That was true until the same
    /// day, when the fallbacks were removed for drawing blocks the compiler never
    /// built; the captured constructors return `None` and the panes state the
    /// absence.
    #[test]
    fn no_animation_re_runs_a_phase_by_default() {
        // What the window shows of a replay is built in `compile_report`; the window draws
        // it and constructs no animation of its own.
        let hrw = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut app = std::fs::read_to_string(hrw.join("src/compile_report.rs"))
            .expect("compile_report.rs must be readable");
        let mut window = Vec::new();
        collect_rust(&hrw.join("gpui/src"), &mut window);
        for path in window {
            app.push_str(&std::fs::read_to_string(path).unwrap_or_default());
        }

        // **The re-deriving constructor is unreachable from the UI.**
        //
        // `from_incidence` runs matching from scratch (and, for Tarjan, matching then
        // Tarjan). It survives inside the animation modules as the fallback a
        // captured constructor delegates to when no capture exists — but the UI must
        // never name it, because reaching it directly is exactly what made an
        // animation replay a search that produced nothing.
        //
        // Checked against the report and the window rather than the animation sources,
        // because the question is which path the UI *takes*, not which paths exist. A first
        // version of this test read the animation modules and duly flagged the
        // fallbacks it was written to permit.
        // **Neither re-deriving constructor may be named.** `record` went the same
        // way as `from_incidence` on 2026-08-04: both build their own matching and
        // BLT, so on a singular model they draw a decomposition of blocks the
        // compiler never created. Measured on `CapacitorLoop` — the Tarjan tab
        // rendered a *non-empty* SCC animation for a system that produced none.
        //
        // The captured constructors now return `None` instead of re-deriving, and
        // the panes say why (`App::structural_unavailable`). Nothing may reintroduce
        // the fabrication by calling these from the UI.
        for ctor in ["from_incidence", "TearingAnimation::record"] {
            assert!(
                !app.contains(ctor),
                "the report or the window constructs an animation with `{ctor}`, which re-derives. On a \
                 model whose compile stopped early that draws an algorithm run that \
                 never happened \u{2014} say the capture is absent instead",
            );
        }

        // And every animation that can be fed from a capture is.
        for ctor in [
            "from_captured_frames",
            "from_captured",
            "from_frames",
            "from_report",
        ] {
            assert!(
                app.contains(ctor),
                "no animation is constructed with `{ctor}` \u{2014} the capture path is \
                 not reached from the UI at all",
            );
        }

        // Non-vacuity: this really is reading the code that builds the animations.
        let sites = app.matches("Animation::").count();
        assert!(
            sites >= 5,
            "expected the animation construction sites, found {sites} \u{2014} this test \
             is looking at the wrong file",
        );
    }

    /// **The working tree is checked out with LF line endings.**
    ///
    /// Several tests read repository files as *exact text*:
    /// `arch_doc::tests::architecture_regions_are_current` diffs `architecture.md`'s
    /// generated regions against fresh output, and `app_does_not_regrow_its_field_count`
    /// directly above splits `app.rs` on `"\n}\n"`. Under CRLF both fail — and
    /// the field-count one fails claiming *"the App struct must be closed by a
    /// `}` at column 0"*, **which is false**. The struct is closed correctly;
    /// the line is `"}\r"`. A session that believes that message goes hunting
    /// for an `app.rs` defect that does not exist.
    ///
    /// **So this test exists to fail truthfully, naming the real cause.** It
    /// cannot guarantee running first, but it turns one confusing failure into
    /// two of which one is actionable.
    ///
    /// `hrw/.gitattributes` is the guard. Git for Windows ships
    /// `core.autocrlf=true` in its *system* config, so a fresh clone on a stock
    /// Windows box arrives in CRLF without anyone choosing it — found
    /// 2026-08-07 on the second Windows machine.
    #[test]
    fn the_working_tree_is_checked_out_with_lf_endings() {
        let hrw = Path::new(env!("CARGO_MANIFEST_DIR"));

        // Check the guard itself, so deleting it is a failure rather than a
        // silent return to the hazard.
        let attrs = std::fs::read_to_string(hrw.join(".gitattributes"))
            .expect("hrw/.gitattributes must exist — it is what pins LF on a Windows clone");
        assert!(
            attrs.contains("* text=auto eol=lf"),
            "hrw/.gitattributes must pin `* text=auto eol=lf`",
        );

        // Then the condition it is meant to produce, on the two files whose
        // exact text other tests depend on.
        for rel in ["src/lib.rs", "docs/architecture.md"] {
            let text = std::fs::read_to_string(hrw.join(rel))
                .unwrap_or_else(|e| panic!("{rel} must be readable: {e}"));

            // **Non-vacuity.** An empty read contains no CRLF and would pass.
            let len = text.len();
            assert!(
                len > 1_000,
                "{rel} read as only {len} bytes — this check would pass vacuously",
            );

            assert!(
                !text.contains("\r\n"),
                "{rel} is checked out with CRLF line endings, which breaks the tests that \
                 read it as exact text. This is a CLONE problem, not a defect in that file: \
                 Git for Windows sets core.autocrlf=true in its system config. Fix with \
                 `git config core.autocrlf false`, then `git rm --cached -r -q .` and \
                 `git reset --hard`. See hrw/.gitattributes.",
            );
        }
    }

    fn collect_rust(dir: &Path, out: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                collect_rust(&p, out);
            } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }

    // ----------------------------------------------------------------------
    // Stale-negative checking — `verification-plan.md` item 0b.
    //
    // The mirror of the citation check above. That one asserts every cited path
    // EXISTS; this one asserts that everything a document claims does NOT exist
    // still does not.
    //
    // **A wrong negative is the one error nobody catches.** A wrong *positive*
    // claim gets caught the moment someone acts on it — you go to use the thing
    // and it is not there. Acting on a wrong *negative* means NOT LOOKING, and
    // the natural response to "that is not possible yet" is to build it. On
    // 2026-08-01 `ideas.md` #42 was two days from having its link vocabulary
    // re-implemented on top of itself.
    // ----------------------------------------------------------------------

    /// One `<!-- unbuilt: TARGET -->` tag, with where it was written.
    struct Unbuilt {
        file: String,
        line: usize,
        target: String,
    }

    /// **Fenced code blocks are skipped**, and finding that out was the point of
    /// running this. `verification-plan.md` documents the tag with two worked
    /// examples, and both were deliberately chosen from real stale claims — so the
    /// first run reported the *documentation of the mechanism* as a defect. An
    /// example is not an assertion.
    fn unbuilt_tags(text: &str, file: &str) -> Vec<Unbuilt> {
        tags_named(text, file, "unbuilt")
    }

    /// Every `<!-- KEYWORD: TARGET -->` tag in `text`, skipping fenced blocks.
    ///
    /// **Shared by `unbuilt:` and `historical:` because the two tags are the same
    /// inversion aimed at different things** — one claims a symbol does not exist
    /// yet, the other that a file no longer does, and both fail when the target
    /// *resolves*. A second copy of this loop would have been a second place for
    /// the fence rule to be forgotten.
    fn tags_named(text: &str, file: &str, keyword: &str) -> Vec<Unbuilt> {
        let open = format!("<!-- {keyword}:");
        let mut out = Vec::new();
        let mut in_fence = false;
        for (i, line) in text.lines().enumerate() {
            if line.trim_start().starts_with("```") {
                in_fence = !in_fence;
                continue;
            }
            if in_fence {
                continue;
            }
            let mut rest = line;
            while let Some(at) = rest.find(&open) {
                let after = &rest[at + open.len()..];
                let Some(close) = after.find("-->") else {
                    break;
                };
                let target = after[..close].trim();
                if !target.is_empty() {
                    out.push(Unbuilt {
                        file: file.to_owned(),
                        line: i + 1,
                        target: target.to_owned(),
                    });
                }
                rest = &after[close..];
            }
        }
        out
    }

    /// Every `.rs` file in the workspace, for symbol resolution.
    fn rust_sources() -> Vec<PathBuf> {
        fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return;
            };
            for e in entries.flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if p.is_dir() {
                    if !matches!(name, "target" | "node_modules" | "vendor" | ".git") {
                        walk(&p, out);
                    }
                } else if p.extension().and_then(|x| x.to_str()) == Some("rs") {
                    out.push(p);
                }
            }
        }
        let mut out = Vec::new();
        walk(&workspace_root().join("crates"), &mut out);
        walk(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut out,
        );
        walk(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("gpui")
                .join("src"),
            &mut out,
        );
        walk(
            &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools"),
            &mut out,
        );
        out
    }

    /// **No string literal carries a lost line continuation.**
    ///
    /// Found 2026-11-07 on screen: the status line read *"… ask about it in the chat"*,
    /// a gap of twenty spaces, then *"(right-click …"*. The rebase port `b2f75914` had
    /// turned `\`-newline continuations into plain line joins, so each became a run of the
    /// next line's indentation inside the string. Thirty-two literals had it, including
    /// two on screen, three `note` fields and a `guidance` field emitted to Claude, and the
    /// failure messages of a dozen tests. A Rust compiler accepts
    /// all of them, and no test reads the text, so nothing else would ever object.
    ///
    /// **The shape:** inside an ordinary (non-raw) string literal, a run of eight or more
    /// spaces between two non-space characters on one source line, where **either** that
    /// line is longer than rustfmt's 100 columns **or** the literal spans several lines.
    /// Either condition is what a lost continuation produces: joining a wrapped string
    /// makes an over-width line, and a literal that still spans lines shows a lost
    /// continuation in its middle. A short single-line literal is exempt, because that is
    /// where deliberate column alignment lives (`solver_steps.rs` prints an aligned
    /// table). Not counted either: a line's leading indentation inside a multi-line
    /// literal, a run after a `\n` escape, comments, and raw strings (which cannot hold a
    /// `\` continuation at all). HRW's own files only: the `crates/` are upstream's, and
    /// were not surveyed.
    ///
    /// **Two versions before this one each missed some.** A line-at-a-time search found
    /// 25. The first form of this test, reading from a line's first quote, found 7 more
    /// in strings spanning several lines. Then a sweep found `playback.rs`'s, which sat
    /// mid-literal on a line too short for the column rule, in a line with no opening
    /// quote. Hence the small lexer: string state is tracked across lines, as the
    /// compiler does.
    #[test]
    fn no_string_literal_has_a_lost_line_continuation() {
        /// One physical line's share of an ordinary string literal.
        struct Segment {
            line: usize,
            text: String,
        }
        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let run = " ".repeat(8);
        let mut found: Vec<String> = Vec::new();
        for path in rust_sources().into_iter().filter(|p| p.starts_with(&hrw)) {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let line_len: Vec<usize> = text.lines().map(|l| l.chars().count()).collect();
            let chars: Vec<char> = text.chars().collect();
            let rel = path
                .strip_prefix(&hrw)
                .unwrap_or(&path)
                .display()
                .to_string();
            let (mut i, mut line) = (0usize, 0usize);
            while i < chars.len() {
                let c = chars[i];
                let next = chars.get(i + 1).copied();
                match c {
                    '\n' => {
                        line += 1;
                        i += 1;
                    }
                    '/' if next == Some('/') => {
                        while i < chars.len() && chars[i] != '\n' {
                            i += 1;
                        }
                    }
                    '/' if next == Some('*') => {
                        let mut depth = 0usize;
                        while i < chars.len() {
                            if chars[i] == '/' && chars.get(i + 1) == Some(&'*') {
                                depth += 1;
                                i += 2;
                            } else if chars[i] == '*' && chars.get(i + 1) == Some(&'/') {
                                depth -= 1;
                                i += 2;
                                if depth == 0 {
                                    break;
                                }
                            } else {
                                if chars[i] == '\n' {
                                    line += 1;
                                }
                                i += 1;
                            }
                        }
                    }
                    // A char literal, or a lifetime (which has no closing quote).
                    '\'' => {
                        if next == Some('\\') {
                            i += 2;
                            while i < chars.len() && chars[i] != '\'' {
                                i += 1;
                            }
                            i += 1;
                        } else if chars.get(i + 2) == Some(&'\'') {
                            i += 3;
                        } else {
                            i += 1;
                        }
                    }
                    // A raw string: skipped whole, newlines counted.
                    'r' if (next == Some('"') || next == Some('#'))
                        && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) =>
                    {
                        let mut j = i + 1;
                        let mut hashes = 0usize;
                        while chars.get(j) == Some(&'#') {
                            hashes += 1;
                            j += 1;
                        }
                        if chars.get(j) != Some(&'"') {
                            i += 1;
                            continue;
                        }
                        j += 1;
                        loop {
                            match chars.get(j) {
                                None => break,
                                Some('\n') => line += 1,
                                Some('"')
                                    if (1..=hashes).all(|k| chars.get(j + k) == Some(&'#')) =>
                                {
                                    j += 1 + hashes;
                                    break;
                                }
                                _ => {}
                            }
                            j += 1;
                        }
                        i = j;
                    }
                    '"' => {
                        let start_line = line;
                        let mut segments = vec![Segment {
                            line,
                            text: String::new(),
                        }];
                        i += 1;
                        while i < chars.len() && chars[i] != '"' {
                            match chars[i] {
                                '\\' => {
                                    let escaped = chars.get(i + 1).copied().unwrap_or(' ');
                                    let seg = segments.last_mut().expect("one segment at least");
                                    seg.text.push('\\');
                                    if escaped == '\n' {
                                        line += 1;
                                        segments.push(Segment {
                                            line,
                                            text: String::new(),
                                        });
                                    } else {
                                        seg.text.push(escaped);
                                    }
                                    i += 2;
                                }
                                '\n' => {
                                    line += 1;
                                    segments.push(Segment {
                                        line,
                                        text: String::new(),
                                    });
                                    i += 1;
                                }
                                other => {
                                    segments
                                        .last_mut()
                                        .expect("one segment at least")
                                        .text
                                        .push(other);
                                    i += 1;
                                }
                            }
                        }
                        i += 1;
                        let multi_line = line != start_line;
                        for seg in &segments {
                            let wide = line_len.get(seg.line).copied().unwrap_or(0) > 100;
                            if !(multi_line || wide) {
                                continue;
                            }
                            let body = seg.text.trim_start_matches([' ', '\t']);
                            let mut from = 0;
                            while let Some(at) = body[from..].find(&run) {
                                let start = from + at;
                                let before = &body[..start];
                                let after = body[start..].trim_start_matches(' ');
                                if !before.is_empty()
                                    && !before.ends_with("\\n")
                                    && !before.ends_with(' ')
                                    && !after.is_empty()
                                {
                                    found.push(format!("{rel}:{}", seg.line + 1));
                                    break;
                                }
                                from = start + run.len();
                            }
                        }
                    }
                    _ => i += 1,
                }
            }
        }
        assert!(
            found.is_empty(),
            "string literals with a run of spaces where a `\\` continuation was lost \
             (restore the `\\` and the line break): {found:#?}",
        );
    }

    /// **Every stage's emitted `phase_source` names a function that exists.**
    ///
    /// `phase_source` tells Claude which Rumoca function to read for a stage's
    /// algorithm. Six of its twelve entries named functions the v0.10.0 rebase had
    /// removed, and nothing noticed for five days: the entries are strings, so the
    /// compiler cannot see them. Found by the 2026-11-07 post-rebase sweep. The first
    /// word of each entry, before any space or parenthesis, is the function, and its
    /// last `::` segment must be defined somewhere in the workspace.
    #[test]
    fn every_phase_source_names_a_defined_function() {
        let missing: Vec<String> = crate::worker::StageKind::ALL
            .iter()
            .filter_map(|&stage| {
                let doc = crate::bridge::phase_source(stage);
                let entry = doc["entry"].as_str().unwrap_or_default().to_owned();
                let head = entry
                    .split([' ', '('])
                    .next()
                    .unwrap_or_default()
                    .to_owned();
                (!symbol_is_defined(&head)).then(|| format!("{stage:?}: {entry}"))
            })
            .collect();
        assert!(
            missing.is_empty(),
            "phase_source sends Claude to functions that do not exist: {missing:#?}",
        );
    }

    /// **Every `phase_source` entry is called from where it says, outside test code.**
    ///
    /// The test above checks that each named function *exists*, and on the 0.11.0
    /// rebase it passed three stale entries: `Session::resolved` (a mode the
    /// worker avoids), `Session::compile_model_strict_reachable_with_recovery` (the
    /// cached compile; HRW runs the uncached one) and `to_dae_with_evidence` (the
    /// session had moved to `to_dae_with_options`). All three still existed, and
    /// the first two were still called elsewhere in Rumoca, so only a check of
    /// *who* calls an entry could have caught them.
    ///
    /// Each entry carries `called_from`: `hrw/src` for a call HRW makes, or the
    /// crate whose code makes it inside one of HRW's calls. The function's last
    /// `::` segment must appear there as a call, in a file that is not a test
    /// file, above the file's first `#[cfg(test)]` line, and not in a comment.
    ///
    /// **What this does not prove**: that the call is on the run that simulates.
    /// A crate can call a function on a path the session never takes. Step 3d of
    /// `docs/updating-rumoca.md` and the real-path tests in `worker::tests` carry
    /// that; this catches the cheaper drift, a roster name the named caller no
    /// longer uses.
    #[test]
    fn every_phase_source_entry_is_called_where_it_says() {
        let root = workspace_root();
        let uncalled: Vec<String> = crate::worker::StageKind::ALL
            .iter()
            .filter_map(|&stage| {
                let doc = crate::bridge::phase_source(stage);
                let entry = doc["entry"].as_str().unwrap_or_default();
                let called_from = doc["called_from"].as_str().unwrap_or_default();
                let head = entry.split([' ', '(']).next().unwrap_or_default();
                let leaf = head.rsplit("::").next().unwrap_or(head);
                let scope = root.join(called_from);
                let called = !called_from.is_empty()
                    && rust_source_texts().iter().any(|(path, text)| {
                        path.starts_with(&scope)
                            && !is_test_source(path)
                            && text.contains(leaf)
                            && production_lines(text).any(|line| calls_function(line, leaf))
                    });
                (!called).then(|| format!("{stage:?}: `{leaf}` from `{called_from}`"))
            })
            .collect();
        assert!(
            uncalled.is_empty(),
            "phase_source names entries their stated caller does not call outside tests \
             (fix the entry, or its called_from): {uncalled:#?}",
        );
    }

    /// A file that holds only tests: one under a `tests/` directory, or named
    /// `tests.rs`, `*_tests.rs` or `tests_*.rs`.
    fn is_test_source(path: &Path) -> bool {
        let in_tests_dir = path.components().any(|c| c.as_os_str() == "tests");
        let name = path.file_stem().and_then(|n| n.to_str()).unwrap_or("");
        in_tests_dir || name == "tests" || name.ends_with("_tests") || name.starts_with("tests_")
    }

    /// A file's lines above its first inline `#[cfg(test)] mod … {`, without
    /// comment lines.
    ///
    /// Any other `#[cfg(test)]` item drops only its next line. That covers the
    /// common declaration `#[cfg(test)] mod tests;`, which sits near the top of a
    /// file and holds no code here: cutting there dropped all of
    /// `state_selection.rs` on the first run. Cutting at the inline module can
    /// drop production code written below it, which errs toward reporting an
    /// entry as uncalled and failing loudly, never toward passing a stale one.
    fn production_lines(text: &str) -> impl Iterator<Item = &str> {
        let mut lines = text.lines();
        std::iter::from_fn(move || {
            loop {
                let line = lines.next()?;
                if line.trim() == "#[cfg(test)]" {
                    let next = lines.next().unwrap_or_default().trim();
                    if next.starts_with("mod ") && next.ends_with('{') {
                        return None;
                    }
                    continue;
                }
                if !line.trim_start().starts_with("//") {
                    return Some(line);
                }
            }
        })
    }

    /// `line` calls `name`: the name starts a word, is followed by `(`, and is
    /// not the name of the function being defined.
    fn calls_function(line: &str, name: &str) -> bool {
        let pattern = format!("{name}(");
        line.match_indices(&pattern).any(|(at, _)| {
            let before = &line[..at];
            let starts_word = !before
                .chars()
                .next_back()
                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            starts_word && !before.trim_end().ends_with("fn")
        })
    }

    /// Does a Rust symbol exist, as a **definition** rather than a mention?
    ///
    /// **Deliberately conservative, and the direction matters.** This test *fails
    /// the build*, so a false positive is expensive and a false negative merely
    /// leaves a stale claim for the companion lint to surface. Matching a bare
    /// identifier anywhere would count a mention in a comment — including the very
    /// sentence claiming the thing does not exist — so only definition-shaped
    /// occurrences count. When in doubt this reports "still absent", which lets the
    /// claim stand.
    fn symbol_is_defined(symbol: &str) -> bool {
        // `App::scratch_models` -> `scratch_models`; a bare name is used as is.
        let leaf = symbol.rsplit("::").next().unwrap_or(symbol).trim();
        if leaf.is_empty() {
            return false;
        }
        let forms = [
            format!("fn {leaf}"),
            format!("struct {leaf}"),
            format!("enum {leaf}"),
            format!("trait {leaf}"),
            format!("const {leaf}"),
            format!("static {leaf}"),
            format!("type {leaf}"),
            format!("mod {leaf}"),
            format!("{leaf}:"), // a struct field
        ];
        rust_source_texts().iter().any(|(_, text)| {
            // **Cheap prefilter, and it is exact rather than approximate.** Every
            // form above contains `leaf`, so a file that does not contain `leaf`
            // anywhere cannot match any form — skipping it changes no verdict.
            //
            // It matters because of what this check is *for*: proving a symbol is
            // **absent**. An absent symbol matches nothing, so the scan cannot
            // short-circuit and pays the full corpus every time — 1,218 files and
            // 24.7 MB, times nine substring forms per line. One `contains` per file
            // rejects almost all of them before any line is split.
            if !text.contains(leaf) {
                return false;
            }
            text.lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .any(|l| forms.iter().any(|f| contains_whole_ident(l, f.as_str())))
        }) || is_enum_variant(symbol)
    }

    /// `line` contains `needle`, and what follows cannot continue a Rust
    /// identifier.
    ///
    /// **Found 2026-08-23 by a false positive that had been reachable all along.**
    /// Adding a module named `pantelides_ladder` made
    /// `<!-- unbuilt: rumoca_phase_structural::pantelides -->` resolve, because
    /// the form `mod pantelides` is a plain substring of `pub mod
    /// pantelides_ladder;`. The claim of absence was retired by a module in a
    /// different crate that merely *starts with* the same letters.
    ///
    /// That is the expensive direction, and [`symbol_is_defined`]'s own doc
    /// comment already said so: a false positive fails the build, and worse, this
    /// particular one **silently un-marks a claim of absence** — the wrong
    /// negative `CLAUDE.md` calls the error nobody catches, because acting on it
    /// means not looking. `identity-and-provenance.md`'s rule is the general form:
    /// no substring search ever decides identity.
    ///
    /// Only the trailing side needs guarding. Every keyword form begins with
    /// `fn `/`mod `/`struct `… so the leading boundary is already a space, and the
    /// struct-field form ends in `:`, which no identifier can contain.
    fn contains_whole_ident(line: &str, needle: &str) -> bool {
        let mut from = 0;
        while let Some(i) = line[from..].find(needle) {
            let end = from + i + needle.len();
            let next = line[end..].chars().next();
            if !next.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                return true;
            }
            from = end;
        }
        false
    }

    /// **A longer identifier must not satisfy a shorter claim.**
    ///
    /// The regression guard for the false positive above, and it fails by name
    /// against the real case rather than a synthetic one: `pantelides_ladder` is
    /// a module in this crate, and `rumoca_phase_structural::pantelides` is a
    /// module that does not exist in any crate.
    ///
    /// The second half matters as much as the first — a boundary check that also
    /// rejected the *genuine* definition would turn every true positive into a
    /// stale claim nobody could retire.
    #[test]
    fn a_longer_identifier_does_not_satisfy_a_shorter_claim() {
        // **Assembled, never spelled.** This file is itself scanned, and a string
        // literal is not a comment — so writing the definition form here would
        // define the very symbol the last assertion proves absent. Fourth
        // instance in this repository of a source check matching its own text,
        // and the first where the trap was inside a test's fixtures.
        let form = format!("{} pantelides", "mod");
        let real = format!("pub {form};");
        let prefixed = format!("pub {form}_ladder;");

        assert!(
            !contains_whole_ident(&prefixed, &form),
            "a module whose name merely starts with the claimed one must not count"
        );
        assert!(
            contains_whole_ident(&real, &form),
            "the genuine definition must still count, or no claim could ever be retired"
        );
        assert!(contains_whole_ident(&format!("{form} {{"), &form));
        assert!(!contains_whole_ident(
            &format!("{} pantelides2()", "fn"),
            &format!("{} pantelides", "fn")
        ));
        // The name occurring twice, the first as a prefix: the scan must keep
        // looking rather than answering from the first hit.
        assert!(contains_whole_ident(&format!("{prefixed} {real}"), &form));

        // End to end, through the resolver the absence tags actually use.
        assert!(
            !symbol_is_defined("rumoca_phase_structural::pantelides"),
            "general Pantelides is not implemented (docs/ideas.md #83); if this now \
             resolves, either it landed or the resolver has gone permissive again"
        );
    }

    /// `A::B` where `B` is a variant of `enum A` — the one definition shape the
    /// `forms` list above cannot express.
    ///
    /// # Why this is worth the parsing
    ///
    /// A variant is declared as bare `Stdout,` or `CompileProgress { .. }` inside an
    /// enum body, matching none of `fn`/`struct`/`enum`/`const`/… — so before this,
    /// **every enum variant read as undefined.** Adding a loose `"{leaf},"` form
    /// instead would have matched the name followed by a comma *anywhere*, including
    /// an argument list, making the resolver over-permissive; and over-permissive is
    /// the dangerous direction for [`claims_of_absence_are_still_true`], whose whole
    /// job is proving a symbol **absent**.
    ///
    /// So it uses the qualifier the citation already carries, which the leaf-only path
    /// throws away: find `enum A`, run to its matching brace, and look for the variant
    /// at the start of a line inside. Precise in both directions.
    ///
    /// Found by extending the citation checker to `architecture.md`, where **five of
    /// six failures were enum variants or external crates** rather than real drift.
    fn is_enum_variant(symbol: &str) -> bool {
        let mut segs: Vec<&str> = symbol.split("::").map(str::trim).collect();
        let (Some(variant), Some(enum_name)) = (segs.pop(), segs.pop()) else {
            return false;
        };
        if variant.is_empty() || enum_name.is_empty() {
            return false;
        }
        let header = format!("enum {enum_name}");
        rust_source_texts().iter().any(|(_, text)| {
            let Some(at) = text.find(&header) else {
                return false;
            };
            let rest = &text[at..];
            let Some(open) = rest.find('{') else {
                return false;
            };
            // Walk to the brace that closes the enum body.
            let mut depth = 0usize;
            let mut end = None;
            for (i, c) in rest[open..].char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = Some(open + i);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end else {
                return false;
            };
            rest[open + 1..end].lines().any(|l| {
                // A variant starts a line; what follows it says which kind it is —
                // `Stdout,` unit, `Compiled {` struct-like, `Frame(` tuple-like.
                matches!(l.trim().strip_prefix(variant),
                    Some(after) if after.is_empty()
                        || after.starts_with([',', '(', '{', ' ', '=']))
            })
        })
    }

    /// Every Rust source in the workspace, run and read **once**.
    ///
    /// **Memoised because [`symbol_is_defined`] is called once per `unbuilt:` tag**,
    /// and each call used to re-run `crates/` — 56 crates — and re-read every file
    /// it found. Nine tags therefore paid for nine full-workspace reads.
    ///
    /// **Measured 2026-08-13**, after Doug reported answer latency as friction:
    /// `claims_of_absence_are_still_true` took **10,427 ms** while every other test
    /// in this module took under 900 ms, so one test was **~85 %** of the module's
    /// cost and most of what a prose edit had to wait for. Reading once removes it.
    ///
    /// A `OnceLock` rather than a parameter thread-through: the callers are tests
    /// that run in one process against a tree that does not change mid-run, and the
    /// alternative is passing a corpus through predicates that read better without
    /// one.
    fn rust_source_texts() -> &'static [(PathBuf, String)] {
        static CACHE: std::sync::OnceLock<Vec<(PathBuf, String)>> = std::sync::OnceLock::new();
        CACHE.get_or_init(|| {
            rust_sources()
                .into_iter()
                .filter_map(|p| std::fs::read_to_string(&p).ok().map(|text| (p, text)))
                .collect()
        })
    }

    fn still_absent(target: &str) -> bool {
        if target.starts_with("hrw://") {
            // The fixture labs were the corpus a link form was checked against; they went
            // on 2026-12-23. No tag named a link form then, so fail loudly rather than
            // check nothing: name the parser symbol instead (`links::parse_hrw_link`).
            panic!(
                "`unbuilt: {target}` names an hrw:// link form, which has no corpus to check since the labs were deleted; tag the parser symbol instead"
            )
        } else if target.contains("::") || !target.contains('/') {
            !symbol_is_defined(target)
        } else {
            !resolves(target) && !workspace_root().join(target).exists()
        }
    }

    /// Everything a document claims does not exist still does not.
    ///
    /// Tag a claim of absence so it can be checked:
    ///
    /// ```markdown
    /// Frame addressing is not built yet. <!-- unbuilt: links::frame_link -->
    /// ```
    ///
    /// **Coverage is expected to be low, and that is fine** — the tag is added when
    /// a claim of absence is written, the way a provenance tag is added when a
    /// claim of fact is. A *wrong* tag fails, because a tag is a claim.
    #[test]
    fn claims_of_absence_are_still_true() {
        let mut tags = Vec::new();
        for path in doc_files() {
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let name = path
                .strip_prefix(workspace_root())
                .unwrap_or(&path)
                .display()
                .to_string();
            tags.extend(unbuilt_tags(&text, &name));
        }

        let stale: Vec<String> = tags
            .iter()
            .filter(|t| !still_absent(&t.target))
            .map(|t| {
                format!(
                    "{}:{} claims `{}` is unbuilt — it exists",
                    t.file, t.line, t.target
                )
            })
            .collect();

        println!(
            "stale-negative check: {} `unbuilt:` tag(s) verified",
            tags.len()
        );
        assert!(
            stale.is_empty(),
            "documents claim something is unbuilt, but it exists. **Acting on a wrong \
             claim of absence means not looking**, so this is the error whose cost is \
             duplicated work rather than a failed build:\n  {}",
            stale.join("\n  "),
        );
    }

    /// **No path under the manifest directory is spelled with a foreign separator.**
    ///
    /// `concat!(env!("CARGO_MANIFEST_DIR"), "/…")` is mixed on Windows — the manifest dir
    /// is native, the literal is not. Doug found one in the Settings dialog on 2026-11-05
    /// and the two editable values were fixed; **the other twenty were left, counted, and
    /// had grown to 32 by the post-rebase sweep of 2026-11-07** (its open item 10), which
    /// is what a count with no mechanism behind it does. Every site now uses
    /// `crate::manifest_path!`, and this keeps it that way.
    ///
    /// **`hrw/` only** — `crates/` is upstream code. Comment lines are skipped so the
    /// accounts of the defect (this one, `lib.rs`'s) do not trip it, and the needle is
    /// assembled so this function's own source cannot either.
    ///
    /// **Matched with whitespace removed, and its first draft was line-by-line.** That
    /// draft passed while seven sites survived in `bridge.rs`, each `concat!(` that
    /// rustfmt had wrapped so the literal sat on the line below the `env!` — the blind
    /// spot `the_hook_matches_real_action_kinds` had on the same day. The value check
    /// `the_default_paths_use_one_kind_of_separator` caught it, on `QUESTION_FILE`.
    ///
    /// **What it does not cover**: `Path::join("a/b")`, the runtime form of the same
    /// mixing. On 2026-11-07 the five in production code and the tools were fixed with
    /// it (`arch_doc`, `specimen_purpose`, `doc_report`, `gate`, `promote_run`); **74
    /// remain, all in tests**, where the path is opened and never shown. Recorded in
    /// `docs/tech-debt.md`.
    #[test]
    fn no_manifest_path_mixes_separators() {
        // No spaces: the code is compared with all whitespace removed.
        let needle = format!("{}\"CARGO_MANIFEST_DIR\"),\"", "env!(");
        let mut found = Vec::new();
        let mut scanned = 0;
        for (path, text) in rust_source_texts() {
            let rel = path.to_string_lossy().replace('\\', "/");
            if !rel.contains("/hrw/") {
                continue;
            }
            scanned += 1;
            // Non-comment code, whitespace stripped, so a wrapped call is one string.
            let code: String = text
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .flat_map(|l| l.chars().filter(|c| !c.is_whitespace()))
                .collect();
            let hits = code.matches(needle.as_str()).count();
            if hits > 0 {
                found.push(format!("{rel}: {hits}"));
            }
        }
        // Non-vacuity: the walk must have reached HRW's sources at all.
        assert!(
            scanned > 50,
            "only {scanned} hrw files scanned; the walk is broken"
        );
        assert!(
            found.is_empty(),
            "{} path(s) append a literal to CARGO_MANIFEST_DIR, which mixes separators on \
             Windows -- use `crate::manifest_path!(\"seg\", \"seg\")` (or \
             `hrw::manifest_path!` in an example):\n  {}",
            found.len(),
            found.join("\n  "),
        );
    }

    /// **"Not reached" is worded in one place, because a checker depends on the words.**
    ///
    /// `fidelity::tests::a_stage_that_says_it_never_ran_shows_no_ir` finds a stage that
    /// never ran by matching the substrings **`"not reached"`** and **`"produced no
    /// result"`**. Its coverage is therefore only as wide as the agreement between every
    /// site that writes those notes — and on 2026-08-24 there were **five**, three of them
    /// rebuilding the same format string by hand.
    ///
    /// They agreed by coincidence. Reword the helper and the copies keep the old text;
    /// reword a copy and the checker silently stops seeing that stage. **A guard whose
    /// premise is maintained by hand in five places is a guard with a slow leak**, and the
    /// leak is invisible: the checker still passes, over less.
    ///
    /// This closes it from the other side. `not_reached_note` and `no_result_note` own the
    /// wording; anywhere else spelling it is a second source, and the next reword splits
    /// them apart again.
    ///
    /// # Scope
    ///
    /// Prose is exempt — a comment *describing* the note is not a second source of it, and
    /// `worker.rs` carries one such comment deliberately. Only code that builds the string
    /// counts, which is why the scan skips `//` lines.
    #[test]
    fn the_not_reached_note_has_exactly_one_author() {
        let worker =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("src/worker.rs"))
                .expect("worker.rs must be readable");

        // Assembled, so this file's own prose is not a second source either.
        let needles = [
            format!("\"{} (", "not reached"),
            format!("\"{}", "the reachable-closure pipeline produced no result"),
        ];

        let authors: Vec<String> = worker
            .lines()
            .enumerate()
            .filter(|(_, line)| !line.trim_start().starts_with("//"))
            .filter(|(_, line)| needles.iter().any(|n| line.contains(n.as_str())))
            .map(|(i, line)| {
                format!(
                    "worker.rs:{}  {}",
                    i + 1,
                    line.trim_start().chars().take(72).collect::<String>()
                )
            })
            .collect();

        assert_eq!(
            authors.len(),
            2,
            "the not-run wording is written in {} place(s), not the two helpers that own \
             it:\n  {}\n\n`a_stage_that_says_it_never_ran_shows_no_ir` matches on these \
             words. A second author does not break it — it narrows it, silently, the next \
             time the two are reworded apart. Route the site through `not_reached_note` \
             or `no_result_note`.",
            authors.len(),
            authors.join("\n  "),
        );
    }

    /// **An `ALL` roster must list every variant of its enum.**
    ///
    /// From the 2026-08-23 column read of the tab rosters. No roster was wrong — and
    /// the finding is the sentence above them. `stage_view.rs` tells the next author:
    /// *"**Add new variants here** — that is what makes the omission loud instead of
    /// silent."*
    ///
    /// **It was not loud.** Nothing compared a roster against its enum, so adding a
    /// variant and forgetting the list compiled cleanly and simply went untested:
    /// `every_sub_view_slug_round_trips` iterates `ALL`, so a missing variant is a
    /// variant the round-trip never sees. A doc comment promising a guarantee the
    /// mechanism does not provide is this repository's most-repeated defect — night 1
    /// found the identical shape in a tab roster, and a test named `…shows_every_fixture…`
    /// that checked nine of twenty-two.
    ///
    /// Both sides are read from the source, so a seventh roster is covered the day it
    /// is written.
    ///
    /// # Scope
    ///
    /// It checks rosters whose name **starts with `ALL`**, which is what makes
    /// `StageKind::COMPILATION` correctly exempt: that one is a deliberate subset —
    /// every stage except `Simulation` — and asserting it exhaustive would be wrong.
    /// A future deliberate subset must therefore not be named `ALL…`.
    #[test]
    fn an_all_roster_lists_every_variant_of_its_enum() {
        let sources = rust_source_texts();

        // Every `enum Name { … }` in the crate, as name -> variants.
        let mut variants: std::collections::BTreeMap<String, BTreeSet<String>> =
            std::collections::BTreeMap::new();
        for (path, text) in sources {
            if !path
                .to_string_lossy()
                .replace('\\', "/")
                .contains("hrw/src")
            {
                continue;
            }
            let mut open: Option<(String, usize)> = None;
            for line in text.lines() {
                if let Some((name, indent)) = open.as_ref() {
                    if line.trim_end() == format!("{}}}", " ".repeat(*indent)) {
                        open = None;
                        continue;
                    }
                    let t = line.trim();
                    if t.is_empty() || t.starts_with("//") || t.starts_with('#') {
                        continue;
                    }
                    // A variant is an identifier ending in `,`, `{` or `(`.
                    let ident: String = t
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    if !ident.is_empty() && ident.starts_with(|c: char| c.is_ascii_uppercase()) {
                        variants
                            .entry(name.clone())
                            .or_default()
                            .insert(ident.clone());
                    }
                    continue;
                }
                if let Some(rest) = line.split_once("enum ").map(|(_, r)| r)
                    && let Some(name) = rest.split_once(' ').map(|(n, _)| n)
                    && rest.trim_end().ends_with('{')
                    && !line.trim_start().starts_with("//")
                {
                    let indent = line.len() - line.trim_start().len();
                    open = Some((name.to_owned(), indent));
                }
            }
        }
        assert!(
            variants.len() > 10,
            "the enum scan found only {} enums, so it has stopped reading the source",
            variants.len(),
        );

        // Every `const ALL…: &[…Type] = &[ … ];` roster.
        let mut checked = 0usize;
        let mut findings = Vec::new();
        for (path, text) in sources {
            for (i, line) in text.lines().enumerate() {
                let t = line.trim();
                let Some(rest) = t.split_once("const ALL").map(|(_, r)| r) else {
                    continue;
                };
                let Some((_, after)) = rest.split_once('[') else {
                    continue;
                };
                let Some((ty, _)) = after.split_once(']') else {
                    continue;
                };
                let ty = ty.trim();
                let Some(expected) = variants.get(ty) else {
                    continue; // Not an enum defined here — nothing to compare against.
                };

                // The roster body runs to the closing `];`, which may be on this
                // same line for a short one. Written as a plain loop rather than an
                // iterator chain: the terminator must be *included*, and every
                // combinator spelling of "take until and including" reads worse than
                // this does.
                let mut body = String::new();
                for l in text.lines().skip(i) {
                    body.push_str(l);
                    body.push('\n');
                    if l.trim_end().ends_with("];") {
                        break;
                    }
                }

                let marker = format!("{ty}::");
                let listed: BTreeSet<String> = body
                    .match_indices(marker.as_str())
                    .map(|(at, _)| {
                        body[at + marker.len()..]
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect()
                    })
                    .collect();

                checked += 1;
                let missing: Vec<&String> = expected.difference(&listed).collect();
                if !missing.is_empty() {
                    findings.push(format!(
                        "{}: `{ty}`'s ALL roster omits {missing:?}. Its own comment \
                         promises that adding a variant here is what makes the omission \
                         loud \u{2014} anything iterating the roster silently skips these.",
                        path.display(),
                    ));
                }
            }
        }

        assert!(
            checked >= 6,
            "only {checked} ALL rosters were compared; there were six on 2026-08-23, so \
             the scan has stopped finding them",
        );
        assert!(findings.is_empty(), "{}", findings.join("\n\n  "));
    }

    /// Backticked `module::item` spans in `text` — the unambiguous code citations.
    pub(super) fn qualified_code_citations(text: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('`') {
            let after = &rest[open + 1..];
            let Some(close) = after.find('`') else { break };
            let span = &after[..close];
            rest = &after[close + 1..];
            // A path, not prose: segments of identifier characters joined by `::`.
            // Anything with whitespace, a slash or parentheses is a phrase or a file
            // path, and a code fence's contents fail the same way.
            if span.contains("::")
                && span.split("::").all(|s| {
                    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                })
            {
                out.push(span.to_owned());
            }
        }
        out
    }

    /// **A pointer at a checker must resolve — that is what makes "shrink to a
    /// pointer" safe.**
    ///
    /// Step 4 of the 2026-08-22 document-wall plan: when a rule becomes a test, the
    /// prose in `CLAUDE.md` shrinks to a sentence and a pointer, and the reasoning
    /// lives on the test's own doc comment. **That trade is only safe if the pointer
    /// cannot rot** — a renamed test would leave the mandatory documents citing
    /// something that does not exist, and a reader following it finds nothing.
    ///
    /// # Why module-qualified citations, and only those
    ///
    /// Measured before building this. The mandatory docs hold **27** backticked
    /// snake_case identifiers, of which **9 are not code items at all**: JSON fields
    /// (`differentiated_rows`, `n_differentiations`, `zero_crossing_condition`), a
    /// crate (`egui_commonmark`), examples (`gen_lab_catalogue`), an event name
    /// (`ide_opened_file`). **A checker over all of them would be a third false
    /// positives, and a checker that cries wolf gets switched off.**
    ///
    /// `module::item` is unambiguous. There were **14, and all 14 resolve** once
    /// modules count as items — `playback::tests_layout` is a `mod`, not a
    /// `fn`, which is the single case that made the naive form look broken (it was
    /// `connection_anim`'s until that check was generalised). **It
    /// starts green with no exemption list**, which is the only shape of this check
    /// worth having.
    ///
    /// # What it does not claim
    ///
    /// Resolution is by **name**, via [`symbol_is_defined`] — the same resolver the
    /// `unbuilt:` tags use. It proves the name exists somewhere in the workspace, not
    /// that the citation points at the right thing. A rename is what this catches.
    #[test]
    fn qualified_citations_resolve() {
        const DOCS: &[&str] = &[
            "CLAUDE.md",
            "docs/working-with-doug.md",
            "docs/CHARTER.md",
            "docs/README.md",
            // Added 2026-08-23. It is the project's insurance document — read by
            // nobody, so its prose had no correction loop at all, and one paragraph
            // had been describing a *deleted* re-run for weeks.
            "docs/architecture.md",
            // Its detail moved here when `architecture.md` became a map (2026-12-23),
            // and the insurance argument above moved with it.
            "docs/architecture-reference.md",
            // **`docs/tech-debt.md` and `docs/unattended-run-log.md` are deliberately
            // NOT here, and this was measured rather than assumed** (2026-11-06).
            // Adding both produced 11 failures, every one in `tech-debt.md` and every
            // one *correct as history*: `PendingLiveDebug::PreLowering`,
            // `reduction_view::ReductionView::from_search`, `Stage::ok_with_note` and
            // the rest name things this project deliberately deleted, and the entries
            // exist to record that they were deleted.
            //
            // **This checker cannot tell a deliberate reference to a deleted symbol
            // from an accidental reference to a renamed one**, so pointing it at a
            // history document converts the document's content into failures and
            // pressures the next session to falsify the record to get green. Same
            // ruling as `DECISIONS.md`, which is also absent: *a proper noun naming
            // something in the past does not move when the vocabulary does.*
            //
            // The cost is real and is logged in `docs/tech-debt.md` — on 2026-11-06 a
            // rename left dead pointers in both files behind a green gate. What is
            // missing is a narrower check (a citation of a **test** name, which is
            // always meant to resolve), not this one aimed wider.
        ];

        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

        // **Citations into other people's crates are not ours to resolve.**
        // `rust_source_texts()` walks `crates/`, `hrw/src` and `hrw/tools`, so a
        // workspace symbol resolves and `egui_plot::Plot::link_axis` never can.
        // Taken from `Cargo.toml` rather than a hand-written list so it cannot rot:
        // a dependency added later is skipped without anyone remembering to.
        let manifest = std::fs::read_to_string(hrw.join("Cargo.toml")).expect("hrw/Cargo.toml");
        let mut external: Vec<String> = vec!["std".into(), "core".into(), "alloc".into()];
        let mut in_deps = false;
        for line in manifest.lines() {
            let t = line.trim();
            if t.starts_with('[') {
                in_deps = t.contains("dependencies");
                continue;
            }
            if in_deps && let Some((name, _)) = t.split_once('=') {
                let name = name.trim().trim_matches('"');
                if !name.is_empty() && !name.starts_with('#') {
                    external.push(name.replace('-', "_"));
                }
            }
        }

        let mut checked = 0usize;
        let mut skipped = 0usize;
        let mut broken: Vec<String> = Vec::new();
        for rel in DOCS {
            let text =
                std::fs::read_to_string(hrw.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
            for cite in qualified_code_citations(&text) {
                let root = cite.split("::").next().unwrap_or("");
                if external.iter().any(|e| e == root) {
                    skipped += 1;
                    continue;
                }
                checked += 1;
                if !symbol_is_defined(&cite) {
                    broken.push(format!("{rel}: `{cite}`"));
                }
            }
        }
        let _ = skipped;

        // Non-vacuity: an extractor that silently matched nothing would pass forever.
        assert!(
            checked >= 10,
            "only {checked} qualified citations found \u{2014} the extractor is broken, \
             not the documents"
        );
        assert!(
            broken.is_empty(),
            "a document cites code that does not exist:\n  {}\n\nThese are pointers a \
             reader follows instead of prose that was deleted, so a dead one is worse \
             than the paragraph it replaced. Fix the citation, or restore what it \
             pointed at.",
            broken.join("\n  "),
        );
    }

    /// **The context hook may only match action kinds the code actually records.**
    ///
    /// `context_hook` resolves what Doug pointed at by filtering the action trail on
    /// `POINT_KINDS`, and cross-checks `focus.json` against `EMIT_KINDS`. Those strings
    /// are a contract with `record_action`, which takes literals, so even in Rust no
    /// compiler connects the two. (The hook was a PowerShell script until 2026-11-26,
    /// and this test parsed its `$<name>Kinds = @(…)` lines; it now reads the constants.)
    ///
    /// # The defect this is built from, which was mine and was silent
    ///
    /// The first draft matched `kind -eq 'capture'`. **No such kind is ever recorded**:
    /// the word appears only inside a doc comment at `app.rs:2569`, and I read a grep
    /// hit in prose as a code fact — the repository's own *filtered grep* failure, one
    /// layer out. The hook would then have reported *"NO capture in the action trail"*
    /// **forever**, which is strictly worse than the unreliable file age it replaced: a
    /// confident claim of absence rather than a weak claim of presence. Nothing would
    /// have failed, and the line would have read as reassurance.
    ///
    /// So this test exists because **a string shared between a filter and a literal has
    /// no compiler**, and the cheapest substitute is to assert the overlap.
    #[test]
    fn the_hook_matches_real_action_kinds() {
        // EVERY list the hook filters on. This read only the point list until
        // 2026-11-07, when the hook gained a second (the emission kinds) for its
        // freshness cross-check — a list this guard would otherwise not have looked
        // at, which is the exact gap it exists to close. A third list belongs here too.
        let lists = [
            crate::context_hook::POINT_KINDS,
            crate::context_hook::EMIT_KINDS,
        ];
        let kinds: Vec<&str> = lists.iter().flat_map(|l| l.iter().copied()).collect();

        // And the other way: every point gesture the window records is one the hook counts,
        // or it reports the age of an older gesture (`point-at-curve`, 2026-12-30).
        let question = include_str!("../gpui/src/window/question.rs");
        let recorded: Vec<&str> = question
            .split("record_action(\"")
            .skip(1)
            .filter_map(|rest| rest.split('"').next())
            .filter(|kind| kind.starts_with("point-"))
            .collect();
        assert!(recorded.len() >= 4, "{recorded:?}");
        for kind in recorded {
            assert!(
                crate::context_hook::POINT_KINDS.contains(&kind),
                "the window records {kind:?}, which the hook does not count as pointing"
            );
        }

        // Non-vacuity: an empty list would satisfy the loop below and prove nothing,
        // which is the shape of guard this repository keeps catching itself writing.
        assert!(
            lists.iter().all(|l| !l.is_empty()),
            "every kind list the hook filters on has entries: {lists:?}",
        );
        assert!(
            kinds.len() >= 3,
            "expected several kinds across the hook's lists, found {kinds:?}",
        );

        // **Match regardless of line breaks.** A call written across lines —
        // `record_action(\n    "follow",` in `set_tracked_identifier` — does not contain
        // the one-line needle, and on 2026-11-07 that same blind spot led Claude to tell
        // Doug the function recorded nothing when it records `"follow"`. Stripping all
        // whitespace from both sides compares the call, not its layout.
        let squash = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
        let sources: Vec<String> = rust_source_texts()
            .iter()
            .map(|(_, src)| squash(src))
            .collect();
        let mut missing: Vec<&str> = kinds
            .iter()
            .copied()
            .filter(|kind| {
                let needle = squash(&format!("record_action(\"{kind}\""));
                !sources.iter().any(|src| src.contains(&needle))
            })
            .collect();
        missing.sort_unstable();

        assert!(
            missing.is_empty(),
            "the hook filters the action trail on kinds that `record_action` never \
             emits: {missing:?}\nIt will silently report an absence rather than fail. \
             Either the kind was renamed in `src/`, or the hook invented it — the \
             recorded instance was `'capture'`, which only ever existed in a doc comment.",
        );
    }

    /// **No user-facing string calls pointing a "capture".**
    ///
    /// # Why the word was retired
    ///
    /// Doug, 2026-09-22: *"'capture' is a low-level plumbing detail which is not as helpful for
    /// me as the more general high-level concept of 'Pointing at'."* CHARTER Decision 8's
    /// noun/verb formulation says the noun is assembled by mouse and the verb is an unbounded
    /// utterance — *"point at"* **is** the assembling verb, and *"capture"* was a second
    /// word for the same act, named after its implementation (a clipboard round trip).
    ///
    /// The plumbing is unchanged and its internal names are deliberately kept: `copy_sink`,
    /// `CopyCatcher`, `last_selection`. **This checks only what a reader sees** — button
    /// labels, hover text, notices, and the instructions written into `focus.json`, which is
    /// the one string here that Claude itself reads back.
    #[test]
    fn no_user_facing_string_says_capture() {
        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut bad: Vec<String> = Vec::new();
        let mut checked = 0usize;

        let mut sources = Vec::new();
        collect_rust(&hrw.join("src"), &mut sources);
        collect_rust(&hrw.join("gpui").join("src"), &mut sources);
        for path in sources {
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            // Test assertion messages are not user-facing, and they legitimately describe the
            // mechanism by its internal names.
            if name.ends_with("tests.rs") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            for (n, line) in text.lines().enumerate() {
                let trimmed = line.trim_start();
                if trimmed.starts_with("//") {
                    continue;
                }
                // The window's ways of saying something: a tooltip, a button, a menu
                // item, the notice line.
                let user_facing = trimmed.contains("tip(")
                    || trimmed.contains("button(")
                    || trimmed.contains("menu_item(")
                    || trimmed.contains("notice = Some(");
                if user_facing {
                    checked += 1;
                }
                if user_facing && line.to_lowercase().contains("captur") {
                    bad.push(format!("{name}:{}: {}", n + 1, trimmed.trim()));
                }
            }
        }

        assert!(
            checked > 40,
            "only {checked} user-facing strings were inspected, so the scan is broken rather \
             than the vocabulary being clean",
        );
        assert!(
            bad.is_empty(),
            "{} user-facing string(s) still call pointing a capture. The verb is point-at; \
             capture names the clipboard round trip, which is plumbing the reader never \
             sees:\n  {}",
            bad.len(),
            bad.join("\n  "),
        );
    }

    /// **Every `PointOrigin` variant is constructed somewhere, or is listed as not yet
    /// adopted — and the list must shrink to empty.**
    ///
    /// # Why a source scan and not an exhaustive match
    ///
    /// A `match` proves every variant is *handled*; nothing proves one is ever *produced*. The
    /// failure this guards is a pane added without a `pointing::region` wrapper — the region
    /// renders, the text selects, and it simply cannot be pointed at. **Nothing observable goes
    /// wrong**, which is the shape of defect this repository keeps finding late.
    ///
    /// # The pending list is `docs/pointing-plan.md` step 4, made executable
    ///
    /// The helper landed before the regions adopted it, so a plain "all constructed" assertion
    /// could not pass on the day it was written. Rather than ignore the test — a test nobody
    /// runs is worse than none — the not-yet-adopted variants are named here, and the check
    /// **cuts both ways**: a variant that IS constructed may not stay on the list. So the list
    /// cannot quietly describe a world that has moved on, and step 4 finishes when it is empty.
    #[test]
    fn every_point_origin_is_reachable() {
        // Adopt a region, delete its line. Empty means step 4 is done.
        // **Empty: step 4 is done.** Every region a selection can be made in either carries
        // the wrapper or carries the menu item.
        const NOT_YET_ADOPTED: &[&str] = &[];

        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mut sources = Vec::new();
        collect_rust(&hrw.join("src"), &mut sources);
        collect_rust(&hrw.join("gpui").join("src"), &mut sources);
        let texts: Vec<String> = sources
            .iter()
            .filter(|p| !p.ends_with("pointing.rs"))
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect();

        let constructed = |v: &str| -> bool {
            let needle = format!("PointOrigin::{v}");
            texts.iter().any(|t| t.contains(&needle))
        };

        // `Answer` left this list on 2026-11-07, with the variant (charter Decision 19).
        let missing: Vec<&str> = ["StagePane", "Log"]
            .into_iter()
            .filter(|v| !constructed(v) && !NOT_YET_ADOPTED.contains(v))
            .collect();
        assert!(
            missing.is_empty(),
            "{missing:?} are never constructed outside pointing.rs, so the regions they name \
             cannot be pointed at and nothing else would say so. Either make the region \
             pointable or delete the variant.",
        );

        let stale: Vec<&&str> = NOT_YET_ADOPTED.iter().filter(|v| constructed(v)).collect();
        assert!(
            stale.is_empty(),
            "{stale:?} are listed as not yet adopted but ARE constructed. Remove them from \
             NOT_YET_ADOPTED -- a pending list that outlives the work it describes is how a \
             checklist stops being read.",
        );
    }

    /// **`index-reduction.md` Station 1's Incidence `Expected`, against a real compile.**
    ///
    /// # Why this station and not the introduction
    ///
    /// The claim — `f_x[4]`'s row is empty, `lambda` is marked in exactly two rows — spent
    /// weeks in that lab's **overview**, where it was performed as an observation: two
    /// `hrw://` links, a pane to open, and nothing that could fail. It moved into a station
    /// on 2026-09-22 under the redistribution half of `fixture-labs/README.md` rule 4, and
    /// this test is what the move bought. **A number in an overview is unpinned by
    /// construction; the same number in a station can be checked**, which is the whole
    /// content of that rule.
    ///
    /// It landed in Station 5 first and became **Station 1** later the same day, when the
    /// derivation it belongs to was promoted out of the overview into a station of its own:
    /// the reader now works the pendulum out by hand at Station 1 and meets the compiler's
    /// own verdict at Station 6.
    ///
    /// The station's reasoning depends on both halves, so both are asserted: an empty row
    /// is an equation that can pair with nothing, and a `lambda` reachable only from two
    /// already-spoken-for equations is an unknown nothing is left to determine. Together
    /// they are why the matching reports `4 matched out of 5`, which Station 5 also pins.
    ///
    /// # What it does not check
    ///
    /// That the Incidence view *draws* the row as empty. Content, never pixels.
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    #[test]
    fn the_pendulum_constraint_row_is_empty_and_strands_lambda() {
        let crate::worker::FromWorker::Compiled { stages, .. } =
            crate::worker::test_msl::compile_test_model_shared("CartesianPendulum")
        else {
            panic!("expected Compiled");
        };
        let value = stages
            .structural
            .value
            .as_ref()
            .expect("structural analysis produces IR even when it reports singular");
        let incidence = &value["incidence"];
        let names = incidence["unknown_names"]
            .as_array()
            .expect("the incidence table names its unknowns");
        let rows = incidence["rows"].as_array().expect("one row per equation");

        assert_eq!(rows.len(), 5, "the pendulum has five equations");
        assert_eq!(names.len(), 5, "and five unknowns");

        // The constraint is the last row, and the lab cites it by that id.
        let constraint = rows
            .iter()
            .find(|r| r["id"] == "f_x[4]")
            .expect("the lab points at f_x[4] by name");
        assert_eq!(
            constraint["unknowns"].as_array().map(Vec::len),
            Some(0),
            "Station 5 expects f_x[4]'s row to be EMPTY -- x^2 + y^2 - L^2 mentions only \
             quantities already known when the step begins, which is what makes this high \
             index rather than merely constrained",
        );

        let lambda = names
            .iter()
            .position(|n| n == "lambda")
            .expect("lambda is one of the five unknowns");
        let holding: Vec<&str> = rows
            .iter()
            .filter(|r| {
                r["unknowns"]
                    .as_array()
                    .is_some_and(|u| u.iter().any(|i| i.as_u64() == Some(lambda as u64)))
            })
            .filter_map(|r| r["id"].as_str())
            .collect();
        assert_eq!(
            holding,
            vec!["f_x[2]", "f_x[3]"],
            "Station 5 expects lambda in exactly two rows, and names them -- both are the \
             force equations, already needed for der(vx) and der(vy), which is why nothing \
             is left to determine lambda",
        );
    }

    /// **`f_x[N]` names the same equation in the equation sheet and in the incidence
    /// matrix.**
    ///
    /// # What rests on this
    ///
    /// Doug's deixis requirement — *"I will want to… ask you questions such as 'why is
    /// **this** partial derivative value so high', with the hope that you would be able
    /// to leverage our point-at context scheme and relieve me of the friction of having
    /// to invent a name."* Every published pane carries an `id` per row so that *"this
    /// equation"* resolves to one object across panes. **If the two panes number their
    /// equations differently, that resolution is silently wrong** — a question about
    /// `f_x[19]` would be answered from a different equation than the one under his
    /// cursor, with nothing on either side to reveal it.
    ///
    /// # Why a test rather than an argument
    ///
    /// Both panes derive their ids from the same DAE ordering *today*, which is exactly
    /// the kind of shared assumption that holds until one of them starts sorting for
    /// display. The failure would be invisible: both panes stay well-formed, both look
    /// right, and only a cross-reference disagrees.
    ///
    /// Checked on a real compile, since the ids exist only after one.
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    #[test]
    fn an_equation_id_names_the_same_equation_in_every_pane() {
        let crate::worker::FromWorker::Compiled {
            equation_sheet,
            stages,
            ..
        } = crate::worker::test_msl::compile_test_model_shared("RcCircuit")
        else {
            panic!("expected Compiled");
        };
        let sheet = equation_sheet.expect("RcCircuit has an equation sheet");
        let report = stages
            .get(crate::worker::StageKind::Structural)
            .value
            .clone()
            .expect("structural report");
        let matrix = crate::incidence_view::IncidenceMatrix::from_report(&report)
            .expect("RcCircuit has an incidence matrix");

        // The sheet's ids, as `to_bridge_json` spells them.
        let sheet_ids: Vec<String> = sheet
            .groups
            .iter()
            .flat_map(|(_, eqs)| eqs.iter().map(|e| format!("f_x[{}]", e.index)))
            .collect();
        let matrix_ids: Vec<String> = matrix.to_bridge_json()["equations"]
            .as_array()
            .expect("equations array")
            .iter()
            .filter_map(|e| e["id"].as_str().map(str::to_owned))
            .collect();

        assert!(
            !sheet_ids.is_empty() && !matrix_ids.is_empty(),
            "both panes must produce ids, or this compares nothing",
        );

        // Every id the sheet publishes must name a row the matrix also knows. The
        // reverse is not required: the matrix is built from the *continuous* system
        // and the sheet groups every equation the model gained.
        let known: std::collections::BTreeSet<&str> =
            matrix_ids.iter().map(String::as_str).collect();
        let orphans: Vec<&String> = sheet_ids
            .iter()
            .filter(|id| !known.contains(id.as_str()))
            .collect();
        assert!(
            orphans.is_empty(),
            "these ids exist in the equation sheet and name nothing in the incidence \
             matrix, so \"this equation\" would resolve to different things in the two \
             panes: {orphans:?}",
        );

        // **And the STAGE JSON carries it too, which is the surface deixis uses.**
        //
        // The first version of this test checked only `to_bridge_json`, so it passed
        // while the bug it was written for was still live. `focus.json` — what a
        // point-at capture writes, and what Claude actually reads to resolve "this
        // equation" — carries the raw stage node, not the published view. Doug pointed
        // at an incidence cell on 2026-08-15 *after rebuilding* and the capture still
        // read `"f_x[4] (equation from R)"`.
        //
        // **A test that covers one of two writers is a test that certifies half a
        // fix.** The two rows below are the two writers.
        let rows = report["incidence"]["rows"]
            .as_array()
            .expect("the stage JSON has incidence rows");
        // The AUTHORITATIVE ids: these come from `Incidence::equation_refs`, the bare
        // reference Rumoca kept. Everything below is checked against them.
        let mut authoritative: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
        for (i, row) in rows.iter().enumerate() {
            let id = row["id"].as_str().unwrap_or_else(|| {
                panic!("stage row {i} has no `id`; a capture of it resolves to nothing")
            });
            assert!(
                known.contains(id),
                "stage row {i} publishes id {id:?}, which names nothing the sheet knows",
            );
            assert!(
                !id.contains(" ("),
                "the stage `id` must be the bare reference, not the decorated label \
                 ({id:?}) \u{2014} the label is `equation`, beside it",
            );
            authoritative.insert(id);
        }

        // **Every array that names an equation must carry an id, and the derived ones
        // must agree with the authoritative set.**
        //
        // `matching` and `blocks` cannot carry the true reference — `StructuralReport`
        // keeps labels only — so their ids come from `equation_id_from_label`. That is
        // a *derivation* where the incidence path has a *value*, and this is what makes
        // it safe rather than assumed: the derivation is required to land inside the
        // set the authoritative path produced, on real data.
        //
        // Written after fixing `incidence.rows` alone and being asked whether the other
        // panes were fixed too. They were not: each equation is named in **three**
        // places and one had been done. A test that covers one writer certifies a
        // fraction of a fix.
        let mut derived = 0usize;
        let mut check = |id: &str, what: &str| {
            assert!(
                !id.contains(" ("),
                "{what} publishes a decorated label as its id ({id:?})",
            );
            assert!(
                authoritative.contains(id),
                "{what} publishes id {id:?}, which is not one of the incidence rows' \
                 ids \u{2014} so the derivation from the label disagrees with the \
                 reference Rumoca kept",
            );
            derived += 1;
        };

        for (i, m) in report["matching"]
            .as_array()
            .expect("matching array")
            .iter()
            .enumerate()
        {
            check(
                m["id"].as_str().unwrap_or_else(|| {
                    panic!("matching[{i}] has no `id`; pointing at it resolves to nothing")
                }),
                &format!("matching[{i}]"),
            );
        }

        for (i, b) in report["blocks"]
            .as_array()
            .expect("blocks array")
            .iter()
            .enumerate()
        {
            match b["kind"].as_str() {
                Some("scalar") => check(
                    b["id"].as_str().unwrap_or_else(|| {
                        panic!("blocks[{i}] (scalar) has no `id` \u{2014} the spy-plot's capture")
                    }),
                    &format!("blocks[{i}]"),
                ),
                Some("coupled") => {
                    let ids = b["ids"]
                        .as_array()
                        .unwrap_or_else(|| panic!("blocks[{i}] (coupled) has no `ids`"));
                    let n_eq = b["equations"].as_array().map_or(0, Vec::len);
                    assert_eq!(
                        ids.len(),
                        n_eq,
                        "blocks[{i}] must give one id per equation in the block",
                    );
                    for id in ids {
                        check(
                            id.as_str().expect("id is a string"),
                            &format!("blocks[{i}].ids"),
                        );
                    }
                }
                other => panic!("blocks[{i}] has an unknown kind {other:?}"),
            }
        }

        assert!(
            derived >= 20,
            "only {derived} derived ids were checked; RcCircuit has 23 equations \
             matched and blocked, so this is not exercising what it claims",
        );
    }

    /// **A live compile of a COUPLED model publishes no equation it cannot identify.**
    ///
    /// # Why a second test model, and why this one
    ///
    /// The test above runs on `RcCircuit`, whose `coupled_block_count` is **0**. Every
    /// one of its 23 blocks is scalar, so the assertions covering `blocks[].ids` and
    /// the tearing report were code that **never executed** — asserted, and vacuous.
    /// Doug, 2026-08-15: *"Do we have an evidence-based reason to conclude that we have
    /// fixed all id bugs?"* For the coupled path the answer was no, and the reason was
    /// not a missing check but a test model that could not reach it.
    ///
    /// `TwoLoops` has two coupled blocks, each with a tearing report — the only shape
    /// that reaches `residual_equations` and `causal_sequence`, which were **unidentified
    /// until this test was written**.
    ///
    /// # Why it runs the general walker rather than naming fields
    ///
    /// [`crate::unidentified_equation_labels`] finds every decorated label in the tree
    /// and demands its identity be recoverable from the same object, so a stage that
    /// grows a new equation-naming field fails here on arrival. Enumerating the sites by
    /// hand is what produced five separate half-fixes; the point of this test is that
    /// nobody has to enumerate them again.
    ///
    /// The committed-trace counterpart is
    /// `crate::tests_equation_identity::every_committed_trace_identifies_every_equation_it_names`,
    /// which is fast and covers every test model. This one guards against the traces going
    /// stale relative to the writers — which they had, for seven test models.
    #[cfg_attr(
        not(feature = "slow-tests"),
        ignore = "compile-heavy; run with --features slow-tests"
    )]
    #[test]
    fn a_coupled_model_identifies_every_equation_it_publishes() {
        let crate::worker::FromWorker::Compiled { stages, .. } =
            crate::worker::test_msl::compile_test_model_shared("TwoLoops")
        else {
            panic!("expected Compiled");
        };

        let structural = stages
            .get(crate::worker::StageKind::Structural)
            .value
            .clone()
            .expect("structural report");

        // **Non-vacuity, stated as a precondition rather than assumed.** If TwoLoops
        // ever stops producing coupled blocks, this test must fail loudly rather than
        // quietly go back to covering only the scalar path.
        let coupled = structural["blocks"]
            .as_array()
            .expect("blocks array")
            .iter()
            .filter(|b| b["kind"].as_str() == Some("coupled"))
            .count();
        assert!(
            coupled >= 2,
            "TwoLoops must produce coupled blocks or this test covers the same \
             scalar-only path RcCircuit already covers; found {coupled}",
        );
        let torn = structural["blocks"]
            .as_array()
            .expect("blocks array")
            .iter()
            .filter(|b| b["tearing"].is_object())
            .count();
        assert!(
            torn >= 1,
            "no block carried a tearing report, so the two sites that were broken \
             when this test was written are not being reached",
        );

        for stage in [
            crate::worker::StageKind::Structural,
            crate::worker::StageKind::IndexReduction,
        ] {
            let Some(value) = stages.get(stage).value.clone() else {
                continue;
            };
            let orphans = crate::unidentified_equation_labels(&value);
            assert!(
                orphans.is_empty(),
                "{} equation labels in the live {stage:?} stage carry no identity, so \
                 pointing at them resolves to nothing:\n  {}",
                orphans.len(),
                orphans
                    .iter()
                    .map(|u| format!("{} = {:?}", u.path, u.label))
                    .collect::<Vec<_>>()
                    .join("\n  "),
            );
        }
    }

    // **RETIRED 2026-09-24: `every_lab_the_overview_links_to_links_back`.**
    //
    // It required every lab the hub links into to carry `hrw://lab/the-concepts`
    // back. Doug removed those links so the phase labs can be reused by the
    // specimen ladder's rungs (`docs/specimen-ladder.md`) without being hard-wired
    // to one parent, and renamed the hub to `the-pipeline`. The property is now
    // false by design, so the checker had to go rather than be adjusted.
    //
    // **What it protected is delivered by a feature instead, and already was.** It
    // was written for Doug's 2026-08-17 report — *"I really want to be able to
    // navigate backward from a subordinate lab to the top-level lab"* — and on
    // **2026-08-19, two days later**, he reported the same friction in its general
    // form: *"while in the index reduction lab, I can click a link to navigate to
    // the blt-ordering lab, but then I cannot navigate back."* That produced the
    // lab panel's **Back button** (`lab_panel.rs`, `TransportRequest::Back`), which
    // pops `lab.history` for *any* cross-lab link and restores the scroll offset —
    // covered by `app::tests::back_returns_to_the_previous_lab_where_it_was_left`.
    //
    // **So the ten hard-coded links had been redundant for five weeks** and nobody
    // removed them: the mechanism superseded the prose copy and the copy stayed.
    // That is this repository's most frequent failure shape, recorded in
    // `CLAUDE.md` as *a duplicate is most often born while removing one* — here it
    // simply outlived its reason.
    //
    // **The account is kept and not merely deleted** because the checker's
    // reasoning is still true about a real class of defect: a missing back-link is
    // invisible from inside the lab that lacks it, so the property had to be stated
    // across two files, which is what nothing checked before. Should the rungs ever
    // want an "up" link again, it should be generated from the rung rather than
    // written into the lab, and the checker's shape is the one to copy.

    /// Every `[text](target)` on one line, as the targets alone.
    ///
    /// Deliberately not a markdown parse: a lab's links are authored one per pair of
    /// brackets and this is the whole grammar in play. It does mean an inline-code span
    /// containing the sequence would be read as a link — which has not happened, and would
    /// fail loudly rather than silently if it did.
    fn markdown_link_targets(line: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut rest = line;
        while let Some(open) = rest.find("](") {
            let after = &rest[open + 2..];
            match after.find(')') {
                Some(close) => {
                    out.push(&after[..close]);
                    rest = &after[close + 1..];
                }
                None => break,
            }
        }
        out
    }

    /// **Every test target runs in the gate the documentation names.**
    ///
    /// # The gap this closes
    ///
    /// Doug, 2026-08-16: *"Do all of the checkers which you have implemented run when
    /// you execute the full gate testing prior to commits?"* The answer was **no**, and
    /// one of the two reasons was an accident: the gate command said `--lib`, which is
    /// a **filter**, and `tests/msl_resolve.rs` had therefore not run in any pre-commit
    /// gate since at least 2026-08-05. Its two tests prove the MSL dependency-loading
    /// path resolves `Modelica.*` references end to end. They passed when finally run,
    /// and cost 6.3 s.
    ///
    /// **Nothing was broken, and nothing would have said so either** — which is the
    /// whole problem. A filter is silent about what it removes, so an unrun test is
    /// indistinguishable from a passing one in every report anyone looks at.
    ///
    /// # Why this is a documentation check rather than a build check
    ///
    /// Cargo cannot be asked "is this target in someone's habitual command line". The
    /// gate lives in `CLAUDE.md` as text, so the text is what has to be checked: every
    /// file in `tests/` must be named by the gate command, or the command must select
    /// all targets. Adding `tests/foo.rs` and not updating the gate now fails here
    /// rather than in six weeks.
    ///
    /// It deliberately does **not** check the reverse — that everything named still
    /// exists — because `fixture_lab_links_all_resolve` and the citation checks
    /// already fail loudly on a path that has moved.
    #[test]
    fn every_test_target_runs_in_the_documented_gate() {
        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));

        let mut targets: Vec<String> = Vec::new();
        if let Ok(entries) = std::fs::read_dir(hrw.join("tests")) {
            for e in entries.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) == Some("rs")
                    && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                {
                    targets.push(stem.to_owned());
                }
            }
        }

        // **`docs/running-things.md`, not `CLAUDE.md`** — the gate commands moved there on
        // 2026-09-01 under charter Decision 11, which puts procedure in its own file. This
        // test caught the move by failing, which is what it is for.
        let procedures = std::fs::read_to_string(hrw.join("docs/running-things.md"))
            .expect("docs/running-things.md");
        // The gate line, as the file spells it. Located rather than assumed, so a
        // reworded section fails here instead of silently matching nothing.
        // **Not merely "contains slow-tests"** — the ITERATE line does too, and the
        // first draft of this test found *that* one and reported a failure about the
        // wrong command. The gate is the unfiltered invocation, so the placeholder is
        // what distinguishes them.
        let gate = procedures
            .lines()
            .find(|l| {
                l.starts_with("cargo test -p hrw")
                    && l.contains("--features slow-tests")
                    && !l.contains("<name-filter>")
            })
            .unwrap_or_else(|| {
                panic!(
                    "CLAUDE.md no longer contains an unfiltered `cargo test -p hrw … \
                     --features slow-tests` line, so the gate this test checks against \
                     cannot be found"
                )
            });

        assert!(
            !targets.is_empty(),
            "no integration test targets were found; if `tests/` was deleted this test \
             should go with it, and if it was moved this check is now inspecting nothing",
        );

        let selects_everything = !gate.contains("--lib");
        let missing: Vec<&String> = targets
            .iter()
            .filter(|t| !selects_everything && !gate.contains(&format!("--test {t}")))
            .collect();

        assert!(
            missing.is_empty(),
            "these integration test targets exist but the documented gate does not run \
             them, so they pass or fail unobserved: {missing:?}\n  gate: {gate}",
        );
    }

    /// **Every structural feature a checker depends on is exhibited by some test model,
    /// and this names which.**
    ///
    /// # The failure this exists to stop, which happened three times
    ///
    /// A check can only exercise what its test model contains. When the corpus lacks a
    /// feature, an assertion about that feature **runs zero times and reports
    /// success** — indistinguishable from coverage in every report anyone reads.
    ///
    /// Measured 2026-08-16, and the shape was stark: the ten test models with
    /// derivative equations had **zero** coupled blocks, and the four with coupled
    /// blocks had **zero** derivative equations. No model had both. So a check needing
    /// both found one absent whichever test model it chose. It cost:
    ///
    /// - the coupled-block branch of `an_equation_id_names_the_same_equation_in_every_pane`,
    ///   asserted on `RcCircuit` (0 coupled blocks) and never executed;
    /// - check 3 of `an_equation_id_a_lab_cites_names_the_equation_the_prose_claims`,
    ///   vacuous because `RcCircuit` has one derivative equation;
    /// - the 2026-08-02 corpus sweep, whose F-checks "found nothing because there was
    ///   nothing there".
    ///
    /// `LoopWithInertia` was authored to close it — a servo loop closed around a real
    /// inertia, so one model carries a torn coupled block *and* a state.
    ///
    /// # What this checks, and what it deliberately does not
    ///
    /// For each feature: at least one test model exhibits it, **and the test model is
    /// named in the failure message**, so the next person writing a check knows where
    /// to point rather than discovering the gap by writing a test that passes.
    ///
    /// It does **not** assert exact counts. Counts are the notebook's job and change
    /// whenever a test model is edited; this asserts only that the *capability* exists,
    /// which is the property a check author needs.
    ///
    /// Fast — reads committed traces, compiles nothing.
    #[test]
    fn the_corpus_covers_every_feature_the_checkers_need() {
        let notebook = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");

        struct Seen {
            der_equations: Vec<String>,
            multi_der: Vec<String>,
            coupled: Vec<String>,
            tearing: Vec<String>,
            both: Vec<String>,
            failures: Vec<String>,
        }
        let mut seen = Seen {
            der_equations: Vec::new(),
            multi_der: Vec::new(),
            coupled: Vec::new(),
            tearing: Vec::new(),
            both: Vec::new(),
            failures: Vec::new(),
        };
        let mut test_models = 0usize;

        for entry in std::fs::read_dir(&notebook)
            .expect("the notebook exists")
            .flatten()
        {
            let name = entry.file_name().to_string_lossy().to_string();
            let dir = entry.path();

            // A test model that fails to compile is a feature too — `#46` is built on
            // them, and F10's absence clause has nothing to act on without one.
            if let Ok(m) = std::fs::read_to_string(dir.join("trace/manifest.json"))
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&m)
                && v["stages"]
                    .as_object()
                    .is_some_and(|s| s.values().any(|st| st["has_ir"] == false))
            {
                seen.failures.push(name.clone());
            }

            let Ok(text) = std::fs::read_to_string(dir.join("trace/structural.json")) else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) else {
                continue;
            };
            test_models += 1;

            let ders = v["incidence"]["rows"].as_array().map_or(0, |rows| {
                rows.iter()
                    .filter(|r| {
                        r["equation_text"]
                            .as_str()
                            .is_some_and(|t| t.contains("der("))
                    })
                    .count()
            });
            let blocks = v["blocks"].as_array();
            let coupled = blocks.map_or(0, |b| b.iter().filter(|x| x["kind"] == "coupled").count());
            let torn = blocks.map_or(0, |b| b.iter().filter(|x| x["tearing"].is_object()).count());

            if ders > 0 {
                seen.der_equations.push(name.clone());
            }
            if ders > 1 {
                seen.multi_der.push(name.clone());
            }
            if coupled > 0 {
                seen.coupled.push(name.clone());
            }
            if torn > 0 {
                seen.tearing.push(name.clone());
            }
            if ders > 0 && coupled > 0 {
                seen.both.push(name.clone());
            }
        }

        assert!(
            test_models >= 15,
            "only {test_models} test models had a structural trace; the notebook shrank or \
             the trace shape changed, and this check is inspecting almost nothing",
        );

        // (feature, test models exhibiting it, why a checker needs it)
        let required: [(&str, &Vec<String>, &str); 5] = [
            (
                "a derivative equation",
                &seen.der_equations,
                "anything about states, integration, or the Why column",
            ),
            (
                "TWO OR MORE derivative equations",
                &seen.multi_der,
                "distinguishing which variable an equation differentiates \u{2014} with \
                 one der equation a wrong citation is caught by luck, not by the check",
            ),
            (
                "a coupled BLT block",
                &seen.coupled,
                "simultaneous-solve rendering, and every `blocks[].ids` assertion",
            ),
            (
                "a tearing report",
                &seen.tearing,
                "`residual_equations` and `causal_sequence`, which had no identity at \
                 all until 2026-08-15",
            ),
            (
                "a coupled block AND a derivative in ONE model",
                &seen.both,
                "any check that needs to see tearing and integration interact; its \
                 absence silently disabled three separate assertions",
            ),
        ];

        let mut missing: Vec<String> = Vec::new();
        for (feature, test_models, why) in required {
            if test_models.is_empty() {
                missing.push(format!("{feature} \u{2014} needed for: {why}"));
            }
        }
        assert!(
            missing.is_empty(),
            "the corpus no longer exhibits {} structural feature(s), so any check \
             relying on them now passes without running:\n  {}",
            missing.len(),
            missing.join("\n  "),
        );

        // Printed, not asserted: the map is for whoever writes the next check.
        println!("corpus feature map ({test_models} test models with a structural trace):");
        for (feature, test_models, _) in required {
            println!("  {feature}: {}", test_models.join(", "));
        }
        println!("  a failing stage: {}", seen.failures.join(", "));
    }

    /// **Every field of a published struct reaches the JSON that claims to serialize it.**
    ///
    /// # The defect this would have caught, hours before Doug did
    ///
    /// `EquationSheet::to_bridge_json` promises in its own doc comment that a field
    /// the renderer draws cannot be missing from `view.json`, *"because the renderer
    /// has no other source"*. Adding `ClassifiedVariable::derivative_evidence` on
    /// 2026-08-16 made that false within the hour: the Why column was drawn from it,
    /// and the bridge published `kind`, `start` and `unit` only. `view.json` described
    /// a pane that no longer existed.
    ///
    /// It was found because Doug asked whether the labs needed updating — that is,
    /// **by a question, not by the toolchain.** `tech-debt.md`'s backward sweep trigger
    /// fires on exactly that.
    ///
    /// # Why a source-text check, and why that is uncomfortable
    ///
    /// Rust has no reflection, so "did every field get serialized" cannot be asked of
    /// the type. The alternative — a hand-maintained list — is the second roster that
    /// `gen_trace`'s `const STAGES` already proved rots.
    ///
    /// **Source-text checks are the ones that keep matching their own prose**: three
    /// separate near-misses in two days, including one that searched for a symbol its
    /// own comment mentioned. So this one is deliberately narrow: it reads the field
    /// names out of a `struct` block and asks whether each appears as a **JSON key**
    /// (`"name":`) inside the function body, which is a shape prose does not have.
    ///
    /// # What it cannot see
    ///
    /// A field published under a *different* key, and a key whose value is wrong. It
    /// answers "was this field considered", not "was it serialized correctly" —
    /// `the_published_variables_carry_the_evidence_the_pane_draws` owns the latter for
    /// the field that matters. Stated because a check that looks broader than it is
    /// will be trusted for the wider claim.
    #[test]
    fn every_published_struct_field_appears_in_its_bridge_json() {
        let src = std::fs::read_to_string(
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/equation_sheet.rs"),
        )
        .expect("equation_sheet.rs");

        // Fields of `pub struct ClassifiedVariable { … }`, taken from the source.
        let start = src
            .find("pub struct ClassifiedVariable {")
            .expect("ClassifiedVariable is still declared here");
        let body = &src[start..];
        let end = body.find("\n}").expect("struct closes");
        let fields: Vec<String> = body[..end]
            .lines()
            .filter_map(|l| {
                let t = l.trim();
                // `pub name: String,` — declarations only, never doc comments.
                let rest = t.strip_prefix("pub ")?;
                let (name, _) = rest.split_once(':')?;
                let name = name.trim();
                name.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_')
                    .then(|| name.to_owned())
            })
            .collect();

        assert!(
            fields.len() >= 5,
            "only {} fields were extracted from ClassifiedVariable; the struct was \
             reshaped and this check is now inspecting almost nothing: {fields:?}",
            fields.len(),
        );

        // The body of `to_bridge_json`, where the variable rows are built.
        let f_start = src
            .find("pub fn to_bridge_json")
            .expect("to_bridge_json is still here");
        let json_body = &src[f_start..];
        let f_end = json_body.find("\n    }\n").expect("to_bridge_json closes");
        let json_body = &json_body[..f_end];

        // `name` is published as `id`, deliberately: every bridge row spells its
        // identity `id` so that "this variable" resolves across panes the same way
        // `f_x[N]` does for equations. Named here rather than special-cased silently.
        const PUBLISHED_AS: [(&str, &str); 1] = [("name", "id")];
        // Fields with no place in a published view. Each needs a reason, and the
        // reason is what a future reader will check rather than re-derive.
        const NOT_PUBLISHED: [(&str, &str); 1] = [(
            "description",
            "shown in the pane's tooltip only; never a row field",
        )];

        let mut missing: Vec<String> = Vec::new();
        for field in &fields {
            if let Some((_, why)) = NOT_PUBLISHED.iter().find(|(f, _)| f == field) {
                let _ = why;
                continue;
            }
            let key = PUBLISHED_AS
                .iter()
                .find(|(f, _)| f == field)
                .map_or(field.as_str(), |(_, k)| k);
            if !json_body.contains(&format!("\"{key}\":")) {
                missing.push(format!("`{field}` (expected JSON key `{key}`)"));
            }
        }

        assert!(
            missing.is_empty(),
            "{} field(s) of ClassifiedVariable never reach `to_bridge_json`, so \
             `view.json` describes a pane that is not the pane on screen: {}\n\
             If a field genuinely should not be published, add it to NOT_PUBLISHED \
             with the reason.",
            missing.len(),
            missing.join(", "),
        );
    }
}

#[cfg(test)]
mod tests_orphaned_docs {
    use std::path::PathBuf;

    /// The name an item line declares, ignoring visibility and modifiers.
    ///
    /// Returns `None` for anything that is not an item declaration, which is most
    /// lines — the first meaningful token has to be a kind keyword, so `impl`, `let`,
    /// `use`, `//` and a closing brace all fall out immediately.
    ///
    /// `mod` is deliberately absent from the kinds: `pub mod x;` is never documented
    /// in this tree, so including it would add sixty-odd permanently-undocumented
    /// names to every comparison without ever changing an answer.
    fn item_name(line: &str) -> Option<String> {
        const KINDS: &[&str] = &[
            "fn", "struct", "enum", "trait", "const", "static", "type", "union",
        ];
        const MODIFIERS: &[&str] = &["async", "unsafe", "extern", "default"];

        let mut it = line.split_whitespace().peekable();
        let kind = loop {
            let tok = it.next()?;
            // `pub`, `pub(crate)`, `pub(super)`, `pub(in path)` — all start the same.
            if tok.starts_with("pub") || MODIFIERS.contains(&tok) {
                continue;
            }
            if KINDS.contains(&tok) {
                // `const fn` is a fn; the name is one token further along.
                if tok == "const" && it.peek() == Some(&"fn") {
                    it.next();
                }
                break tok;
            }
            return None;
        };
        let _ = kind;

        let name: String = it
            .next()?
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        (!name.is_empty()).then_some(name)
    }

    /// Does the item on line `i` carry a doc comment, looking past its attributes?
    fn is_documented(lines: &[&str], i: usize) -> bool {
        /// How far back a multi-line attribute's opening `#[` may be.
        ///
        /// Bounded on purpose. The walk below steps over a line that merely
        /// *looks* like an attribute's tail, and the dangerous direction for
        /// this check is claiming an item is documented when it is not — a
        /// `///` further up belongs to something else. A bound means an
        /// unrecognised shape reads as undocumented, which fails loudly, rather
        /// than as documented, which is silent.
        const ATTRIBUTE_SPAN: usize = 12;

        let mut j = i;
        while j > 0 {
            let prev = lines[j - 1].trim();
            if prev.starts_with("///") {
                return true;
            }
            if prev.starts_with("#[") || prev.starts_with("#!") {
                j -= 1;
                continue;
            }
            // **A multi-line attribute's closing line, and it was a blind spot
            // until 2026-11-03.** `#[cfg_attr(\n    not(feature = "x"),\n    …\n)]`
            // puts `)]` directly above the item, which starts with neither `#[`
            // nor `///`, so the scan stopped there and reported a documented
            // item as undocumented. Every such item was invisible to this
            // check — and it is the one that watches for a *lost* doc comment,
            // so the blind spot hid exactly what it exists to catch.
            if prev.ends_with(']') {
                let mut back = j - 1;
                let floor = back.saturating_sub(ATTRIBUTE_SPAN);
                while back > floor && !lines[back].trim_start().starts_with("#[") {
                    back -= 1;
                }
                if lines[back].trim_start().starts_with("#[") {
                    j = back;
                    continue;
                }
                return false;
            }
            return false;
        }
        false
    }

    /// Per item name: how many of its definitions are documented, and how many exist.
    ///
    /// Counted rather than flagged because a name can legitimately appear more than
    /// once in a file — `fn build` in two modules, a test helper repeated per module.
    /// Comparing counts keeps those cases from reading as a loss.
    fn doc_counts(text: &str) -> std::collections::HashMap<String, (usize, usize)> {
        let lines: Vec<&str> = text.lines().collect();
        let mut counts: std::collections::HashMap<String, (usize, usize)> =
            std::collections::HashMap::new();
        for (i, line) in lines.iter().enumerate() {
            if let Some(name) = item_name(line) {
                let entry = counts.entry(name).or_insert((0, 0));
                entry.1 += 1;
                if is_documented(&lines, i) {
                    entry.0 += 1;
                }
            }
        }
        counts
    }

    /// Items documented in `before` that are still present in `after` but no longer
    /// documented.
    ///
    /// **The `after_total >= before_documented` clause is what keeps this quiet.**
    /// Without it, deleting a documented item or renaming one would fire — and both
    /// are ordinary work. The check is about a doc comment coming *off* an item that
    /// is still there, which is the only shape the insertion defect produces.
    fn items_that_lost_their_doc(before: &str, after: &str) -> Vec<String> {
        let (b, a) = (doc_counts(before), doc_counts(after));
        let mut lost: Vec<String> = b
            .iter()
            .filter(|(name, (before_doc, _))| {
                let (after_doc, after_total) = a.get(*name).copied().unwrap_or((0, 0));
                after_doc < *before_doc && after_total >= *before_doc
            })
            .map(|(name, _)| name.clone())
            .collect();
        lost.sort();
        lost
    }

    /// **No item may lose the doc comment it had at `HEAD`** — the insertion defect,
    /// caught by its other half.
    ///
    /// # Why this existed beside `no_doc_block_gains_a_second_summary` (retired 2026-11-08)
    ///
    /// That check watches the **merged block**; this one watches the **stranded
    /// item**. One event, two symptoms, and the reason to have both is that the first
    /// is a *budget*: its shape is only ~29 % precise, so prose-heavy files carry an
    /// allowance, and a new orphan in a file under its ceiling is invisible. That is
    /// not hypothetical — on 2026-08-25 the defect happened a **fourth** time and was
    /// caught only because `worker.rs` sat at exactly 20 of 20. One under and
    /// `not_reached_stage` would have silently kept the helper's documentation.
    ///
    /// **A ratchet counts; it does not detect.**
    ///
    /// # Why a diff against `HEAD` rather than a population ratchet
    ///
    /// The obvious alternative — assert every item is documented — was measured
    /// first: **264 undocumented column-0 items across 56 files.** A budget over that
    /// has precisely the blind spot being fixed. But an item losing its doc is a
    /// **transition**, and a transition is exact: `git` holds the before-state, so
    /// there is no heuristic, no allowance, and nothing to triage.
    ///
    /// # What this does NOT cover
    ///
    /// **Only what changed since `HEAD`.** A defect that was committed and never
    /// touched again is invisible here — that stock is what the budgeted check covers.
    /// Together: one watches the flow exactly, the other watches the stock loosely.
    /// **On a clean tree this test is inert**, which is
    /// why its must-fire half is [`the_stranded_item_is_detected`] over literals
    /// rather than anything requiring a checkout.
    ///
    /// **Removing a doc comment on purpose fails here, and that is intended.** It is
    /// rare enough to be worth answering for, and there is no budget to hide it in.
    #[test]
    fn no_item_loses_its_doc_comment() {
        let hrw = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(&hrw)
                .args(args)
                .output()
                .ok()
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        };

        let Some(changed) = git(&["diff", "--name-only", "HEAD", "--", "src"]) else {
            eprintln!("note: no git HEAD \u{2014} the lost-doc check is inert here");
            return;
        };

        let mut lost: Vec<String> = Vec::new();
        for rel in changed
            .lines()
            .map(str::trim)
            .filter(|l| l.ends_with(".rs"))
        {
            // `git diff` reports repo-relative paths; the blob spelling needs the same.
            let Some(before) = git(&[
                "show",
                &format!("HEAD:./{}", rel.trim_start_matches("hrw/")),
            ]) else {
                continue; // Added since HEAD: it had no doc comments to lose.
            };
            let path = hrw.join(rel.trim_start_matches("hrw/"));
            let Ok(after) = std::fs::read_to_string(&path) else {
                continue; // Deleted in the working tree.
            };
            for name in items_that_lost_their_doc(&before, &after) {
                lost.push(format!("{rel}: `{name}`"));
            }
        }

        assert!(
            lost.is_empty(),
            "an item that was documented at HEAD no longer is. The usual cause is an \
             item inserted ABOVE another item's doc comment, which makes the new item \
             adopt it and strands the old one \u{2014} anchor the edit on a CLOSING \
             BRACE, never on a `fn` line or a doc line. If you removed the doc \
             deliberately, say so in the commit:\n  {}",
            lost.join("\n  "),
        );
    }

    /// **The must-fire half**, over literals, because the test above is inert on a
    /// clean tree.
    ///
    /// The first case is the real 2026-08-25 defect in miniature: a helper inserted
    /// above `not_reached_stage` adopts its doc comment and strands it.
    #[test]
    fn the_stranded_item_is_detected() {
        let before = "/// Placeholder for a stage that did not run.\n\
                      fn not_reached_stage() {}\n";
        let after = "/// Placeholder for a stage that did not run.\n\
                     /// The one place the not-run sentence is worded.\n\
                     fn not_reached_note() {}\n\
                     fn not_reached_stage() {}\n";
        assert_eq!(
            items_that_lost_their_doc(before, after),
            vec!["not_reached_stage".to_string()],
            "the stranded item must be named"
        );

        // Adding a documented helper without disturbing anything is ordinary work.
        let clean = "/// Placeholder for a stage that did not run.\n\
                     fn not_reached_stage() {}\n\
                     /// The one place the not-run sentence is worded.\n\
                     fn not_reached_note() {}\n";
        assert!(
            items_that_lost_their_doc(before, clean).is_empty(),
            "a helper added below the closing brace is not a loss"
        );

        // Deleting or renaming a documented item must stay quiet.
        assert!(
            items_that_lost_their_doc(before, "fn something_else() {}\n").is_empty(),
            "a rename is not a lost doc comment"
        );
        assert!(
            items_that_lost_their_doc(before, "").is_empty(),
            "a deletion is not a lost doc comment"
        );

        // An attribute between the doc and its item is still documented.
        let attributed = "/// A test.\n#[test]\nfn a_test() {}\n";
        assert!(
            items_that_lost_their_doc(attributed, attributed).is_empty(),
            "attributes must not hide a doc comment"
        );

        // **A MULTI-LINE attribute, which was the blind spot until 2026-11-03.**
        // `)]` sits directly above the item and starts with neither `#[` nor
        // `///`, so the scan stopped there and read a documented item as
        // undocumented. Both directions are asserted, because the bug made the
        // second one pass vacuously: an item that already reads as undocumented
        // cannot then be seen to lose anything.
        let multiline = "/// A gated test.\n#[test]\n#[cfg_attr(\n    not(feature = \"slow\"),\n    ignore = \"slow\"\n)]\nfn gated() {}\n";
        assert_eq!(
            doc_counts(multiline).get("gated"),
            Some(&(1, 1)),
            "a doc comment above a multi-line attribute still documents its item",
        );
        let stripped = "#[test]\n#[cfg_attr(\n    not(feature = \"slow\"),\n    ignore = \"slow\"\n)]\nfn gated() {}\n";
        assert_eq!(
            items_that_lost_their_doc(multiline, stripped),
            vec!["gated".to_owned()],
            "and removing it must be detected \u{2014} the whole point of the check",
        );

        // The bound matters: an unrecognised shape must read as UNDOCUMENTED,
        // which fails loudly, rather than walking back far enough to adopt a
        // `///` belonging to something else.
        let filler = "// filler\n".repeat(20);
        let distant =
            format!("/// Not this item's doc.\nfn other() {{}}\n{filler}]\nfn adopted() {{}}\n");
        assert_eq!(
            doc_counts(&distant).get("adopted"),
            Some(&(0, 1)),
            "a stray `]` must not let an item adopt a distant doc comment",
        );

        // Non-vacuity: the parser finds items at all, and reads visibility forms.
        let counts = doc_counts(
            "/// A.\npub fn a() {}\n/// B.\npub(crate) const B: u8 = 1;\nfn c() {}\nimpl D {}\n",
        );
        assert_eq!(counts.get("a"), Some(&(1, 1)));
        assert_eq!(counts.get("B"), Some(&(1, 1)));
        assert_eq!(counts.get("c"), Some(&(0, 1)), "undocumented, but counted");
        assert_eq!(counts.get("D"), None, "`impl` is not an item declaration");
    }

    fn cosim_page(name: &str) -> String {
        let page = PathBuf::from(crate::manifest_path!("examples", "cosim")).join(name);
        std::fs::read_to_string(page).unwrap()
    }

    /// One of the JSON blocks of a page in `examples/cosim`.
    fn cosim_block(page: &str, block: &str) -> serde_json::Value {
        let page = cosim_page(page);
        let opening = format!(r#"<script type="application/json" id="{block}">"#);
        let (_, rest) = page.split_once(&opening).unwrap();
        serde_json::from_str(rest.split_once("</script>").unwrap().0).unwrap()
    }

    /// One of the JSON blocks of `examples/cosim/timelines.html`.
    fn timelines(block: &str) -> serde_json::Value {
        cosim_block("timelines.html", block)
    }

    /// The links to a moment of a page of recorded runs (`timelines.html#scenario/moment`) in
    /// `text` that lead to no moment the page has. `name` is the page's file name.
    fn lost_moments(text: &str, name: &str, page: &str) -> Vec<String> {
        text.split(&format!("{name}#"))
            .skip(1)
            .filter_map(|rest| {
                let end = rest.find(|c: char| !(c.is_alphanumeric() || "/-_".contains(c)));
                let link = &rest[..end.unwrap_or(rest.len())];
                let named = link.contains('/');
                (named && !crate::bridge::page_has(page, link)).then(|| link.to_owned())
            })
            .collect()
    }

    /// **A link to a moment of the timelines page, or of a block it opens, or of the
    /// lateness page, leads there**, in every document, walk and example. A new recording that
    /// lost a moment fails here, with the link that named it.
    #[test]
    fn links_to_a_moment_of_the_timelines_resolve() {
        let page = cosim_page("timelines.html");
        let good = "see (timelines.html#frozen/first-missed-deadline), timelines.html#frozen.";
        assert!(lost_moments(good, "timelines.html", &page).is_empty());
        let bad = "timelines.html#frozen/tenth-missed-deadline timelines.html#nowhere/reads-S8";
        assert_eq!(
            lost_moments(bad, "timelines.html", &page).len(),
            2,
            "both lead nowhere"
        );

        fn check(dir: &std::path::Path, pages: &[(&str, String)], lost: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    // Neither is source, and a kernel recording is a gigabyte of text.
                    if !path.ends_with("build") && !path.ends_with("recordings") {
                        check(&path, pages, lost);
                    }
                } else if let Ok(text) = std::fs::read_to_string(&path) {
                    for (name, page) in pages {
                        let here = lost_moments(&text, name, page);
                        lost.extend(here.iter().map(|l| format!("{}: {l}", path.display())));
                    }
                }
            }
        }
        let mut lost = Vec::new();
        let pages = [
            "timelines.html",
            "deadline_wait.html",
            "lateness.html",
            "lateness_film.html",
            "talking_film.html",
            "crossing.html",
            "lockstep_wait.html",
            "realtime_wait.html",
            "lost_order.html",
            "late_message.html",
            "sent_twice.html",
            "out_of_turn.html",
        ]
        .map(|name| (name, cosim_page(name)));
        for dir in ["docs", "walks", "examples"] {
            check(
                &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(dir),
                &pages,
                &mut lost,
            );
        }
        assert!(lost.is_empty(), "no such moment: {lost:#?}");
    }

    /// **The loop the timelines page shows is `tank-level`'s loop**, with its line numbers.
    #[test]
    fn the_timelines_show_the_loop_as_it_is() {
        let shown = timelines("loop");
        let source =
            crate::manifest_path!("examples", "cosim", "tank-level", "controller", "main.cpp");
        let source = std::fs::read_to_string(source).unwrap();
        let first = shown["first"].as_u64().unwrap() as usize;
        let lines = shown["lines"].as_array().unwrap();
        assert!(lines.len() > 50, "{}", lines.len());
        for (n, (line, now)) in lines.iter().zip(source.lines().skip(first - 1)).enumerate() {
            assert_eq!(
                line.as_str(),
                Some(now),
                "line {}: main.cpp changed; in examples/cosim run `python3 record_timelines.py \
                 --loop`, and record the scenarios again if the loop now behaves differently",
                first + n
            );
        }
    }

    /// **The film of the letters draws the runs of the timelines page**: recorded again there,
    /// they must be copied again.
    #[test]
    fn the_talking_film_draws_the_timelines_runs() {
        let (film, from) = (cosim_block("talking_film.html", "data"), timelines("runs"));
        let runs = film.as_object().unwrap();
        assert_eq!(runs.len(), 3);
        for (name, run) in runs {
            let recorded = &from[name];
            let orders = recorded["messages"].as_array().unwrap();
            let zero = orders.iter().find(|m| m["from"] == "ctl").unwrap()["at"].as_f64();
            for who in ["ctl", "plant"] {
                let (kept, all) = (run[who].as_array(), recorded[who].as_array());
                let (kept, all) = (kept.unwrap(), all.unwrap());
                assert_eq!(
                    kept.len(),
                    all.len(),
                    "{name}: run `python3 -B talking_film.py`"
                );
                for (a, b) in kept.iter().zip(all) {
                    let began = b[0].as_f64().unwrap() - zero.unwrap();
                    let same = (a[0].as_f64().unwrap() - began).abs() < 0.001 && a[2] == b[2];
                    assert!(same, "{name}: run `python3 -B talking_film.py`");
                }
            }
        }
    }

    /// **A page that shows code shows it as it is**, with its line numbers: the wait for a deadline,
    /// a message crossing between both programs, and the two programs' waits. A line that lights up must still be one the page
    /// was told about.
    #[test]
    fn a_page_shows_the_code_as_it_is() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        for (page, folder, count, again) in [
            (
                "deadline_wait.html",
                "examples/cosim/tank-level/controller",
                2,
                "record_wakeup.py",
            ),
            ("crossing.html", "..", 13, "-B record_crossing.py --code"),
            ("lockstep_wait.html", "..", 12, "-B record_waits.py --code"),
            ("realtime_wait.html", "..", 10, "-B record_waits.py --code"),
            ("lost_order.html", "..", 15, "-B record_relay.py --code"),
            ("late_message.html", "..", 12, "-B record_faults.py --code"),
            ("sent_twice.html", "..", 12, "-B record_faults.py --code"),
            ("out_of_turn.html", "..", 10, "-B record_faults.py --code"),
        ] {
            let blocks = cosim_block(page, "code");
            let blocks = blocks.as_array().unwrap();
            assert_eq!(blocks.len(), count, "{page}");
            for block in blocks {
                let file = block["file"].as_str().unwrap();
                let source = std::fs::read_to_string(root.join(folder).join(file)).unwrap();
                let first = block["first"].as_u64().unwrap() as usize;
                let lines = block["lines"].as_array().unwrap();
                let shown: Vec<&str> = lines.iter().map(|l| l.as_str().unwrap()).collect();
                let now: Vec<&str> = source.lines().skip(first - 1).take(shown.len()).collect();
                assert!(shown.len() > 1, "{file}: {shown:?}");
                assert_eq!(
                    shown, now,
                    "{file} changed; in examples/cosim run `python3 {again}`"
                );
                assert_eq!(block["parts"].as_array().unwrap().len(), shown.len());
            }
        }
    }

    /// **The timelines page quotes lines that are in the tank controller.** Its pictures are
    /// recorded, but the code beside them is copied, so a changed loop must fail here. `…`
    /// stands for what a quotation leaves out; spaces do not count. The page is about
    /// `tank-level` only (Doug, 2027-01-01).
    #[test]
    fn the_timelines_quote_the_controller() {
        let cosim = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/cosim");
        let quoted: std::collections::BTreeMap<String, [String; 2]> =
            serde_json::from_value(timelines("code")).unwrap();
        assert!(quoted.len() > 10, "{}", quoted.len());
        let bare = |text: &str| text.split_whitespace().collect::<String>();
        let source = cosim.join("tank-level/controller/main.cpp");
        let source = bare(&std::fs::read_to_string(source).unwrap());
        assert!(
            source.contains("timelines.html"),
            "the controller links the page"
        );
        for (name, [line, _]) in &quoted {
            let mut from = 0;
            for piece in line.split('…').map(bare) {
                let at = source[from..].find(&piece);
                from += at.unwrap_or_else(|| panic!("the controller has no {name}: {piece}"));
            }
        }
    }
}
