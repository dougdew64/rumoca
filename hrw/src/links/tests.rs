//! The tests of [`super`]: what a link means, and that every link in the labs and the
//! purpose notes leads somewhere.

use std::path::PathBuf;

use serde_json::Value;

use super::*;
use crate::stage_view::{note_says_singular, structural_view_available_from_stage};

/// Every `hrw://` link in the text, each once.
fn extract_hrw_links(text: &str) -> Vec<String> {
    let mut links = Vec::new();
    for url in hrw_links_in_order(text) {
        if !links.contains(&url) {
            links.push(url);
        }
    }
    links
}

/// **Every link verb states whether it needs a specimen, and opening a document does not.**
///
/// # This test is NOT what stops a new verb being forgotten — read `requires_specimen`
///
/// It used to claim it was, and the claim was false in the way that matters: a test over a
/// **hand-written list of siblings cannot see a new sibling.** It listed three exempt verbs
/// and one requiring one, passed for 26 days, and was green the day `OpenDoc` shipped
/// defaulting to the wrong answer — the second time Doug reported *"the link does nothing"*
/// from this one function. **The enforcement is now the exhaustive `match` in
/// `requires_specimen`, which does not compile until a new variant is ruled on.**
///
/// **So what this test is still for** is the part a compiler cannot check: that the
/// rulings are the *right* ones. An exhaustive match forces an answer; it cannot tell a
/// correct answer from a confident wrong one, and `OpenDoc` returning `true` would have
/// compiled perfectly. The cases below are the ones whose answer was got wrong in
/// practice, plus a contrast so the whole thing cannot pass vacuously.
#[test]
fn link_verbs_declare_whether_they_need_a_specimen() {
    // Navigation between FILES: no model is involved, so a reader with nothing loaded
    // must still be able to follow a citation. Both historical failures are in this
    // list — `OpenLab` (2026-08-05) and `OpenDoc` (2026-08-31).
    for link in [
        HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: None,
        },
        HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: Some("station-1-the-failure-itself".to_owned()),
        },
        HrwLink::OpenDoc("upstream-issues.md".to_owned()),
        HrwLink::OpenSource("crates/rumoca-core/src/lib.rs#VarName".to_owned()),
        HrwLink::OpenNotebook("structural-vs-numerical-rank.nb".to_owned()),
        HrwLink::ArmBreakpoint("augment-entry".to_owned()),
        HrwLink::LoadSpecimen("RcCircuit".to_owned()),
    ] {
        assert!(
            !link.requires_specimen(),
            "{} must be followable with nothing loaded",
            link.describe(),
        );
    }
    // And the contrast, so this is not vacuously true: a verb that acts *on* a
    // loaded model genuinely does need one.
    assert!(
        HrwLink::SwitchStage(StageKind::Structural, None).requires_specimen(),
        "switching stages without a specimen would half-apply",
    );
    assert!(
        HrwLink::Follow("resistor.R".to_owned()).requires_specimen(),
        "following an identifier with no model has no referent",
    );
}

/// **The lab-citation forms parse.** Missing when the form shipped, which is
/// exactly the gap a must-fire test exists to close: `fixture_lab_links_all_resolve`
/// only checks links found in *fixture* labs, and `lab_citations_…` only checks
/// that cited names exist — **neither exercises the parser itself**, so a form that
/// failed to parse would show up as "the link does nothing" with nothing failing.
/// *(Placed with its own `#[test]`, and the one below restored: inserting this
/// between `#[test]` and `fn parse_hrw_link_load_specimen` stole the attribute and
/// silently un-tested that function — the fourth recorded instance of the trap
/// `CLAUDE.md` warns about. **`dead_code = "deny"`, adopted this morning, is what
/// caught it**; without that lint the suite would have gone green one test short.)*
#[test]
fn parse_hrw_link_lab_and_station() {
    assert_eq!(
        parse_hrw_link("hrw://lab/failure-parse"),
        Some(HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: None
        }),
    );
    assert_eq!(
        parse_hrw_link(
            "hrw://lab/failure-parse/station/station-4-the-distinction-this-specimen-anchors"
        ),
        Some(HrwLink::OpenLab {
            lab: "failure-parse".to_owned(),
            stop: Some("station-4-the-distinction-this-specimen-anchors".to_owned()),
        }),
    );
    // An empty name names nothing, as with `notebook/`.
    assert_eq!(parse_hrw_link("hrw://lab/"), None);
}

#[test]
fn parse_hrw_link_load_specimen() {
    let link = parse_hrw_link("hrw://load/BouncingBall");
    assert!(matches!(link, Some(HrwLink::LoadSpecimen(ref s)) if s == "BouncingBall"));
}

/// **An unknown breakpoint anchor must NOT parse** (`docs/ideas.md` #73).
///
/// This is the whole reason the name is validated in the parser rather than
/// at dispatch: `fixture_lab_links_all_resolve` walks every link in every
/// lab, so a typo — or an anchor whose locating fragment was edited away —
/// fails the suite. Accepting the link and reporting the problem at click
/// time would move the discovery into the middle of a run, which is exactly
/// where a lab must not surprise its reader.
#[test]
fn parse_hrw_link_breakpoint_validates_the_anchor_name() {
    assert!(
        matches!(
            parse_hrw_link("hrw://breakpoint/decision"),
            Some(HrwLink::ArmBreakpoint(ref n)) if n == "decision"
        ),
        "`decision` is a real anchor and must parse",
    );
    assert_eq!(
        parse_hrw_link("hrw://breakpoint/desicion"),
        None,
        "a misspelled anchor must fail the link checker, not the walker",
    );
    assert_eq!(parse_hrw_link("hrw://breakpoint/"), None);
}

/// **Arming a breakpoint needs no specimen.**
///
/// It targets Rumoca's source, and `matching-live.md` deliberately has the
/// reader place breakpoints in a session before the model finishes
/// compiling. Requiring one would refuse the link at exactly the moment the
/// lab tells them to click it.
#[test]
fn arming_a_breakpoint_does_not_require_a_specimen() {
    assert!(
        !HrwLink::ArmBreakpoint("decision".to_owned()).requires_specimen(),
        "the anchor is in matching.rs, not in the model",
    );
}

#[test]
fn parse_hrw_link_switch_stage() {
    let link = parse_hrw_link("hrw://stage/Structural");
    assert!(matches!(
        link,
        Some(HrwLink::SwitchStage(StageKind::Structural, None))
    ));
}

#[test]
fn parse_hrw_link_load_and_switch() {
    let link = parse_hrw_link("hrw://load/GearWithBrake/Parse");
    assert!(
        matches!(link, Some(HrwLink::LoadAndSwitch(ref s, StageKind::Parse, None)) if s == "GearWithBrake")
    );
}

#[test]
fn parse_hrw_link_invalid_stage() {
    assert!(parse_hrw_link("hrw://stage/Bogus").is_none());
}

#[test]
fn parse_hrw_link_not_hrw_scheme() {
    assert!(parse_hrw_link("https://example.com").is_none());
}

/// `hrw://doc/` keeps the whole tail, because documents nest.
///
/// The one thing this form does that no other link form does: it **rejoins** the
/// remaining segments instead of matching a fixed count. `splitn(5, '/')` was already
/// raised from 4 once, when `stage/…/node/<n>` silently glommed into one segment and the
/// link did nothing on click — the worst outcome in a lab, since the screen says
/// nothing. A subdirectory path is the same hazard in a new place, so it is pinned here.
#[test]
fn parse_hrw_link_doc_keeps_a_nested_path() {
    assert!(
        matches!(parse_hrw_link("hrw://doc/upstream-issues.md"), Some(HrwLink::OpenDoc(ref n)) if n == "upstream-issues.md")
    );
    assert!(
        matches!(parse_hrw_link("hrw://doc/compiler-phases/the-chain-of-problems.md"), Some(HrwLink::OpenDoc(ref n)) if n == "compiler-phases/the-chain-of-problems.md")
    );
    // A verb with no object is not a link. Resolution is `bridge::resolve_doc`'s job
    // at click time, matching `hrw://notebook/`; only emptiness is refused here.
    assert!(parse_hrw_link("hrw://doc/").is_none());
    assert!(parse_hrw_link("hrw://doc").is_none());
}

/// `hrw://src/` keeps a deep path AND the `#symbol` riding on its tail.
///
/// The tail is where this could quietly break: `splitn(5, '/')` has already been raised
/// from 4 once, when `stage/…/node/<n>` glommed into one segment and the link did nothing
/// on click. A source path is the deepest form in the grammar — six segments before the
/// `#` — so it is the one most likely to hit that cap next.
#[test]
fn parse_hrw_link_src_keeps_a_deep_path_and_its_symbol() {
    let deep = "crates/rumoca-phase-flatten/src/connections/mod.rs";
    assert!(
        matches!(parse_hrw_link(&format!("hrw://src/{deep}")), Some(HrwLink::OpenSource(ref t)) if t == deep)
    );
    assert!(
        matches!(parse_hrw_link(&format!("hrw://src/{deep}#union")), Some(HrwLink::OpenSource(ref t)) if *t == format!("{deep}#union"))
    );
    // Resolution is `bridge::resolve_source`'s job at click time, matching every other
    // Open* verb; only emptiness is refused by the grammar.
    assert!(parse_hrw_link("hrw://src/").is_none());
    assert!(parse_hrw_link("hrw://src").is_none());
}

#[test]
fn extract_hrw_links_from_markdown() {
    let md = "Click [here](hrw://load/Foo) or [there](hrw://stage/Parse) end.";
    let links = extract_hrw_links(md);
    assert_eq!(links, vec!["hrw://load/Foo", "hrw://stage/Parse"]);
}

#[test]
fn extract_hrw_links_deduplicates() {
    let md = "[a](hrw://load/X) and [b](hrw://load/X) again.";
    let links = extract_hrw_links(md);
    assert_eq!(links.len(), 1);
}

/// **A metavariable is not a link, and neither is a bare verb.**
///
/// `hrw://lab/<name>` and `hrw://src/<workspace path>` are prose *describing* a verb;
/// `hrw://tour/` written mid-sentence names nothing. Both extracted as real URLs and
/// failed the reference checkers — loudly, which is better than silently, but for a
/// document that was correct.
///
/// **Bitten three times**: twice on 2026-08-31, and again on 2026-09-01 when a sentence
/// explaining the rename contained `hrw://tour/` and the citation checker reported a lab
/// named `""`. Each time the fix was to reword the prose; this fixes the extractor.
///
/// The positive cases are asserted alongside, so a skip rule that swallowed everything
/// would fail here rather than looking like success.
#[test]
fn extract_hrw_links_skips_placeholders_and_bare_verbs() {
    let md = "Write [it](hrw://lab/<name>) or `hrw://src/<workspace path>`, never a bare \
              hrw://tour/ in prose — but [this](hrw://load/RcCircuit) is real.";
    let links = extract_hrw_links(md);
    assert_eq!(
        links,
        vec!["hrw://load/RcCircuit"],
        "a placeholder or a bare verb must not register a hook that can never fire"
    );
}

/// **Every `hrw://` link in every committed lab survives extraction AND parsing.**
///
/// Doug, 2026-08-16: *"There are two Act 2 links which don't cause any action when
/// clicked."* `fixture_lab_links_all_resolve` was green, because it parses URLs it
/// is handed. Nothing checked the step *before* that — that `extract_hrw_links`,
/// which decides where a URL **ends**, hands over the same string the author wrote.
///
/// A hook is registered under the extracted string and fired by the exact URL in
/// the document, so an extractor that stops one character early registers a hook
/// that can never fire: the link renders, the cursor changes over it, the click
/// lands, and nothing happens. **A link checker that starts from the parser cannot
/// see this**, which is why it went unnoticed while a test claimed the links
/// resolved.
#[test]
fn every_lab_link_survives_extraction_and_parsing() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let mut checked = 0usize;
    let mut broken: Vec<String> = Vec::new();

    for entry in std::fs::read_dir(&dir)
        .expect("fixture-labs exists")
        .flatten()
    {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("readable lab");
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        let extracted = extract_hrw_links(&text);

        // Every URL as it appears in a markdown target, taken independently of
        // the extractor so the two cannot agree on a shared mistake.
        for (i, line) in text.lines().enumerate() {
            // **Outside code spans only, which is not a loosening.** `extract_hrw_links`
            // already ends a URL at a backtick, on the stated ground that
            // `` `hrw://notebook/` `` in a code span is prose *about* the verb. This
            // scanner did not know that, so `fixture-labs/README.md`'s three authoring
            // TEMPLATES — `` `[<load link>](hrw://load/…)` ``, shown so an author can
            // copy the shape — read as three real links.
            //
            // The independence this test buys is against the extractor and the checker
            // agreeing on a *mistake*. Agreeing that a code span is not a link is a fact
            // about markdown, not a shared heuristic, so sharing it costs nothing.
            let outside_spans: String = line.split('`').step_by(2).collect::<Vec<_>>().join(" ");
            let mut rest = outside_spans.as_str();
            while let Some(at) = rest.find("](hrw://") {
                let after = &rest[at + 2..];
                let Some(close) = after.find(')') else { break };
                let url = &after[..close];
                rest = &after[close..];

                checked += 1;
                if !extracted.iter().any(|e| e == url) {
                    broken.push(format!(
                        "{name}:{}: `{url}` is written in the document but \
                             `extract_hrw_links` produced something else, so the hook \
                             registered for it can never fire",
                        i + 1
                    ));
                } else if parse_hrw_link(url).is_none() {
                    broken.push(format!("{name}:{}: `{url}` does not parse", i + 1));
                }
            }
        }
    }

    assert!(
        checked >= 40,
        "only {checked} markdown links were inspected across the labs; the \
             extraction is broken, not the labs",
    );
    assert!(
        broken.is_empty(),
        "{} lab link(s) are clickable but inert:\n  {}",
        broken.len(),
        broken.join("\n  "),
    );
}

/// A link can address a sub-view, on both the load and the switch forms.
///
/// Closes the quiet lab hole logged 2026-07-29: links reached a stage tab and
/// no further, so every animation had to be handed off in prose ("same tab →
/// now click **Incidence**"). The first lab had two working links and four
/// such hand-offs.
#[test]
fn a_link_can_address_a_sub_view() {
    assert_eq!(
        parse_hrw_link("hrw://stage/Structural/MatchingAnim"),
        Some(HrwLink::SwitchStage(
            StageKind::Structural,
            Some(SubView::Structural(StructuralView::MatchingAnim)),
        )),
    );
    assert_eq!(
        parse_hrw_link("hrw://load/MotorWithBrake/IndexReduction/Animate"),
        Some(HrwLink::LoadAndSwitch(
            "MotorWithBrake".to_owned(),
            StageKind::IndexReduction,
            Some(SubView::Structural(StructuralView::Animate)),
        )),
    );
    // The bare forms still work — a sub-view is optional, not required.
    assert_eq!(
        parse_hrw_link("hrw://stage/Flatten"),
        Some(HrwLink::SwitchStage(StageKind::Flatten, None)),
    );
}

/// **The noun/verb parity audit, as a test.**
///
/// #42's design principle is that `hrw://` must express any noun `focus.json` can
/// describe — same vocabulary, opposite directions. `SubView::from_slug`'s doc
/// comment asserted "the slugs are exactly the names the capture emits", and until
/// 2026-07-29 **nothing checked it**: an unverified claim about verification, which
/// is the failure this project keeps finding in its own records.
///
/// Doug asked for the audit to be run "as often as necessary". A manual audit rots;
/// this one runs in the 7-second loop. It fails when a view variant is added to one
/// side only — which is exactly what happens when a new feature introduces a noun.
#[test]
fn every_capture_view_name_round_trips_as_a_link_slug() {
    // (stage the sub-view belongs to, its capture name, the expected parse)
    let mut checked = 0usize;

    for v in StructuralView::ALL {
        // Structural sub-views are reachable under both stages that share the enum.
        for stage in [StageKind::Structural, StageKind::IndexReduction] {
            let name = structural_view_name(*v);
            assert_eq!(
                SubView::from_slug(stage, name),
                Some(SubView::Structural(*v)),
                "capture emits {name:?} for {v:?} under {stage:?}, but hrw:// cannot parse it \
                     back — the two vocabularies have drifted",
            );
            checked += 1;
        }
    }
    for v in FlattenView::ALL {
        let name = flatten_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Flatten, name),
            Some(SubView::Flatten(*v)),
            "Flatten: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in DaeView::ALL {
        let name = dae_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Dae, name),
            Some(SubView::Dae(*v)),
            "DAE: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in EventsView::ALL {
        let name = events_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Events, name),
            Some(SubView::Events(*v)),
            "Events: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in SimplifyView::ALL {
        let name = simplify_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Simplify, name),
            Some(SubView::Simplify(*v)),
            "Simplify: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    for v in InstantiateView::ALL {
        let name = instantiate_view_name(*v);
        assert_eq!(
            SubView::from_slug(StageKind::Instantiate, name),
            Some(SubView::Instantiate(*v)),
            "Instantiate: capture emits {name:?}, hrw:// cannot parse it",
        );
        checked += 1;
    }
    // Initialization was a fourth roster until 2026-11-04. It is tree-only now, and
    // `sub_view_name_for` returns `None` for it, so the capture emits no sub-view name
    // for that stage and there is nothing here to round-trip.

    assert!(
        checked >= 22,
        "expected every view variant covered, checked {checked}"
    );
}

/// **Every noun the capture can describe is reachable by a link.**
///
/// The whole of #42's design principle, in one assertion per noun. Written as an
/// exhaustive match on `Focus` and a field-by-field run of `Tracking`, so *adding a
/// noun to the capture fails this test until a verb exists for it* — which is the
/// only way the principle stays true rather than becoming a paragraph nobody checks.
///
/// Two gaps stood open until 2026-07-29: `Focus::Node` (the capture's richest noun,
/// produced by every left-click) and the follow. Both are closed here.
#[test]
fn every_capture_noun_is_reachable_by_a_link() {
    // `Focus`, exhaustively. The match is the point: a new variant will not compile
    // until it is considered here.
    let unreachable: Vec<&str> = [
        (
            "Focus::Node",
            parse_hrw_link("hrw://stage/Structural/Tree/node/error.unmatched_unknowns[0]")
                .is_some(),
        ),
        (
            "Focus::Stage",
            parse_hrw_link("hrw://stage/Structural").is_some(),
        ),
        (
            "Focus::Specimen",
            parse_hrw_link("hrw://load/CapacitorLoop").is_some(),
        ),
        // `Focus::Nothing` is the absence of a point; there is nothing to navigate
        // to, and a verb for it would mean "un-point", which no lab has wanted.
        (
            "Tracking::name",
            parse_hrw_link("hrw://follow/emf.phi").is_some(),
        ),
        // The rest of `Tracking` is derived from the name (declaring class, source
        // line, per-stage mentions), so setting the name sets all of it.
        (
            "view.stage_view",
            parse_hrw_link("hrw://stage/Structural/MatchingAnim").is_some(),
        ),
        (
            "view.animation.frame",
            parse_hrw_link("hrw://stage/Structural/MatchingAnim/frame/1").is_some(),
        ),
        (
            "specimen source line",
            parse_hrw_link("hrw://source/9").is_some(),
        ),
    ]
    .into_iter()
    .filter_map(|(noun, reachable)| (!reachable).then_some(noun))
    .collect();

    assert!(
        unreachable.is_empty(),
        "the capture can describe these, and no link can reach them: {unreachable:?}",
    );
}

/// Every stage a capture can name is reachable by a link, and back.
///
/// The other half of parity: `focus.json` carries a `stage`, so `hrw://stage/<X>`
/// must accept every one of them. A stage added to `StageKind` without a slug would
/// be describable but not navigable.
#[test]
fn every_stage_round_trips_between_capture_and_link() {
    for kind in StageKind::ALL {
        let slug = kind.slug();
        assert_eq!(
            StageKind::from_slug(slug),
            Some(*kind),
            "{kind:?} emits slug {slug:?} which does not parse back",
        );
        assert_eq!(
            parse_hrw_link(&format!("hrw://stage/{slug}")),
            Some(HrwLink::SwitchStage(*kind, None)),
            "hrw://stage/{slug} must navigate to {kind:?}",
        );
    }
}

/// **The lab catalogue is current.**
///
/// `docs/fixture-labs/CATALOGUE.md` is generated by
/// `cargo run -p hrw --example gen_lab_catalogue` and is **written for Claude** —
/// it is how a question gets answered by citing a lab that already demonstrates
/// the thing, instead of by writing a new one that retells it without its checked
/// expectations (`docs/ideas.md` #63).
///
/// **A stale catalogue is worse than none.** It would send Claude to cite a lab
/// about the wrong specimen with full confidence, and #63 already records that
/// citing a lab makes its claims your own. Every field in it is derived, so
/// "stale" only ever means "not regenerated" — which is exactly what this catches.
///
/// Adding, renaming or re-stopping a lab fails here with the command to run.
#[test]
fn lab_catalogue_is_current() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let path = dir.join("CATALOGUE.md");
    let Ok(on_disk) = std::fs::read_to_string(&path) else {
        panic!("no CATALOGUE.md — run: cargo run -p hrw --example gen_lab_catalogue");
    };
    // The same function the example calls, not a reimplementation of it: a
    // checker that duplicates what it checks is the drift `fidelity-plan.md`
    // warns about, and is why `catalogue` lives in the library.
    let fresh = crate::lab::catalogue();
    assert_eq!(
        on_disk, fresh,
        "CATALOGUE.md is out of date \u{2014} run: \
             cargo run -p hrw --example gen_lab_catalogue",
    );
}

/// **Every `hrw://lab/…` citation names a lab that exists, at a stop that exists.**
///
/// `fixture_lab_links_all_resolve` checks the *grammar* — `lab/x/station/y` parses
/// whether or not `x` or `y` are real. That is the gap this closes, and it is the
/// gap that makes the slug design worth anything: a **renamed heading fails here
/// loudly**, which is the whole reason stops are addressed by slug rather than by
/// ordinal. An ordinal would still resolve after an insertion and point at the
/// wrong stop, exactly as `worker.rs:3434` did in `tech-debt.md` inside a day.
///
/// Added 2026-08-05 with the link form (`docs/ideas.md` #63).
#[test]
fn lab_citations_name_a_real_lab_and_a_real_station() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let labs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("md"))
        .collect();

    let mut checked = 0usize;
    for path in &labs {
        let text = std::fs::read_to_string(path).unwrap();
        for raw in text.split("hrw://lab/").skip(1) {
            let cite: String = raw
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != ')' && *c != '`')
                .collect();
            // **A documented form is not a citation.** `CATALOGUE.md` and any lab
            // explaining the link form write `hrw://lab/<name>/station/<slug>`
            // literally, and the angle brackets are what say "placeholder". Without
            // this the checker demanded a lab called `<name>`.
            if cite.contains('<') {
                continue;
            }
            let mut parts = cite.split('/');
            let name = parts.next().unwrap_or_default();
            let target = dir.join(format!("{name}.md"));
            assert!(
                target.exists(),
                "{} cites lab `{name}`, which does not exist",
                path.display(),
            );
            checked += 1;

            // `stop/<slug>` — the slug must match a heading in the cited lab.
            if parts.next() == Some("station")
                && let Some(slug) = parts.next()
            {
                let cited = std::fs::read_to_string(&target).unwrap();
                let slugs: Vec<String> = crate::autoplay::parse_stations(&cited)
                    .iter()
                    .map(|s| crate::autoplay::station_slug(&s.heading))
                    .collect();
                assert!(
                    slugs.iter().any(|s| s == slug),
                    "{} cites `{name}` stop `{slug}`, which is not a heading there. \
                         Available: {slugs:?}",
                    path.display(),
                );
            }
        }
    }
    // Non-vacuity is NOT asserted: no lab cites another yet. This test exists so
    // that the first one to do so is checked, and it would pass silently on a
    // corpus with no citations at all — which is correct here and would not be if
    // citations were expected. Stated rather than left as an accident.
    let _ = checked;
}

/// Node paths in the **node-pointing** fixture resolve against the real IR.
///
/// `fixture_lab_links_all_resolve` checks only the grammar — a path can parse
/// perfectly and point at nothing. A fixture lab with a made-up path is a broken
/// test that *looks* fine, which is the worst kind, so the paths are checked against
/// the specimen's own trace.
///
/// Station 5 is deliberately unresolvable (it belongs to `CapacitorLoop`, which fails
/// structurally); the lab expects a notice there, so it is excluded by name.
#[test]
fn node_pointing_fixture_paths_exist_in_the_real_ir() {
    let trace = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("docs/specimen-notebook/RcCircuit/trace/structural.json");
    let Ok(text) = std::fs::read_to_string(&trace) else {
        return; // trace not generated in this checkout
    };
    let ir: Value = serde_json::from_str(&text).unwrap();

    let lab = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs/node-pointing.md");
    let Ok(md) = std::fs::read_to_string(&lab) else {
        return;
    };

    // The one path the lab expects to fail, by design.
    const DELIBERATELY_ABSENT: &str = "error.unmatched_unknowns[0]";
    let mut checked = 0usize;
    for link in extract_hrw_links(&md) {
        let Some(raw) = link.split("/node/").nth(1) else {
            continue;
        };
        let path = bridge::parse_path(raw).expect("fixture paths must be well-formed");
        if raw == DELIBERATELY_ABSENT {
            assert!(
                bridge::navigate(&ir, &path).is_none(),
                "Station 5 relies on {raw} being absent from RcCircuit; if it now exists \
                     the lab tests nothing",
            );
            continue;
        }
        assert!(
            bridge::navigate(&ir, &path).is_some(),
            "{raw} is in the fixture lab but not in RcCircuit's structural IR",
        );
        checked += 1;
    }
    assert!(
        checked >= 4,
        "expected the fixture's real paths to be checked, saw {checked}"
    );
}

/// A fixture lab's referenced files exist.
///
/// The cross-platform lab points at a Wolfram notebook, and a stop referencing a
/// file that is not there tests nothing while looking fine — the same failure as a
/// made-up node path. Fixture notebooks are therefore **versioned beside their
/// lab**, not written to the gitignored bridge directory: an *ad hoc* notebook is
/// ephemeral, but a fixture has expected outcomes, and a test
/// that vanishes on a fresh checkout is not a test.
#[test]
fn fixture_labs_reference_files_that_exist() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/fixture-labs");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let mut checked = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("md") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();

        // Relative markdown links, excluding schemes and anchors.
        for target in text.split("](").skip(1).filter_map(|t| t.split(')').next()) {
            if target.starts_with('#') || target.contains("://") {
                continue;
            }
            assert!(
                dir.join(target).exists(),
                "{} references {target}, which does not exist",
                path.display(),
            );
            checked += 1;
        }

        // And `hrw://notebook/<name>` targets, which are references too — the link
        // parses whatever the name, so grammar alone proves nothing about the file.
        for link in extract_hrw_links(&text) {
            let Some(name) = link.strip_prefix("hrw://notebook/") else {
                continue;
            };
            assert!(
                bridge::resolve_notebook(name).is_some(),
                "{} opens notebook {name}, which does not resolve",
                path.display(),
            );
            checked += 1;
        }

        // And `hrw://src/<path>#<symbol>` targets — **the check that makes the
        // code-grounding agreement pay.** A lab claim naming `generate_equality_equations`
        // is worth more than one about "graphs" precisely because this can refute it, so a
        // symbol renamed out of the source breaks the suite instead of Doug's click.
        for link in extract_hrw_links(&text) {
            let Some(target) = link.strip_prefix("hrw://src/") else {
                continue;
            };
            assert!(
                bridge::resolve_source(target).is_some(),
                "{} cites {target}, which does not resolve — either the path is not a \
                 file under the workspace, or the `#symbol` is no longer defined in it",
                path.display(),
            );
            checked += 1;
        }

        // And `hrw://doc/<name>` targets, for the same reason one file type later.
        // The relative-link clause above cannot cover these: a doc link no longer IS a
        // relative link, so converting one moves it out of that clause's reach — the
        // exact way the notebook conversion did in 2026-07-30, which is what the
        // non-vacuity guard below was added for.
        for link in extract_hrw_links(&text) {
            let Some(name) = link.strip_prefix("hrw://doc/") else {
                continue;
            };
            assert!(
                bridge::resolve_doc(name).is_some(),
                "{} opens document {name}, which does not resolve under hrw/docs/",
                path.display(),
            );
            checked += 1;
        }
    }
    // Non-vacuity. The first version of this test asserted only on relative links,
    // and converting the notebook link to `hrw://notebook/` left it with nothing to
    // check — it failed rather than passing empty, which is the behaviour to keep.
    assert!(
        checked > 0,
        "expected at least one file reference across the fixtures"
    );
}

/// Every `hrw://` link in every fixture lab parses.
///
/// **Enumerates through `bridge::fixture_labs`, not its own `read_dir`.** It had
/// a private copy until 2026-08-01, which is a second definition of "what is a
/// fixture lab" — and the two drifted the moment the directory gained a
/// `README.md`: the app correctly stopped offering it as a lab while this test
/// still scanned it and failed on the bare `hrw://` in its prose. *A check that
/// exists twice is a check that drifts*, which is the same lesson F1 and F7 both
/// produced.
#[test]
fn fixture_lab_links_all_resolve() {
    let mut labs = 0usize;
    let mut links = 0usize;
    for path in bridge::fixture_labs() {
        labs += 1;
        let text = std::fs::read_to_string(&path).unwrap();
        let found = extract_hrw_links(&text);
        assert!(
            !found.is_empty(),
            "a fixture lab with no links tests nothing: {}",
            path.display(),
        );
        for link in found {
            assert!(
                parse_hrw_link(&link).is_some(),
                "unresolvable link in {}: {link}",
                path.display(),
            );
            links += 1;
        }
    }
    assert!(
        labs > 0 && links > 0,
        "expected at least one fixture lab with links"
    );
}

/// **Every link form round-trips: `parse` → `describe` → `parse` yields the same link.**
///
/// # Why this is worth a test, and why it could not be written before
///
/// `HrwLink` is four hand-maintained lists over twelve variants — `parse_hrw_link`
/// (17 arms), `describe` (17), `dispatch_hrw_link` (12) and `requires_specimen`. Nothing
/// held them in correspondence. On 2026-08-22 a column read of that cluster found
/// `LoadAndSwitch` and `LoadSpecimen` missing a guard their sibling in the left panel had
/// carried all along, which is the shape this cluster fails in.
///
/// **The round-trip states the correspondence as a property rather than case by case.**
/// It is what makes the two encodings each other's inverse instead of two functions that
/// happen to agree today — and it catches an asymmetry in *either* direction, which no
/// per-URL test can.
///
/// # What it adds over the test that already existed
///
/// [`a_recorded_link_round_trips_to_the_same_link`] makes the same parity claim over
/// **ten hand-picked literals**, and it would catch the `SeekFrame` break below. **The
/// difference is that its coverage is a fixed sample and this one's is the corpus.** A
/// census on 2026-08-22 counted 70 `LoadAndSwitch`, 14 `PointAtNode`, 9 `SeekFrame` and
/// 5 `AimAtEquation` across the labs — real payloads, including quoted node keys, that
/// no literal list contains. **A lab introducing a new form is covered here the day it
/// lands, and never by a literal list.**
///
/// A synthetic companion for the two forms labs do not use — `SwitchStage` with no
/// sub-view, and `ShowSource` with a line — was written and then **deleted**: both are
/// already in that test's literals, and a duplicate makes one defect fail two tests
/// while saying the same thing twice.
///
/// Unparseable links are skipped deliberately — [`fixture_lab_links_all_resolve`] owns
/// that claim, for the same reason.
///
/// **`SeekFrame` is the case it earns its keep on.** `describe` emits `n + 1` and the
/// parser does `checked_sub(1)`, because links are 1-based to match "Frame 3/11" on
/// screen while the value is 0-based. That off-by-one is invisible to every other check
/// and would round-trip wrongly the moment either side changed alone.
#[test]
fn every_lab_link_round_trips_through_describe() {
    let mut checked = 0usize;
    for path in bridge::fixture_labs() {
        let text = std::fs::read_to_string(&path).expect("readable lab");
        for url in extract_hrw_links(&text) {
            // Resolution is `fixture_lab_links_all_resolve`'s claim, not this one.
            let Some(link) = parse_hrw_link(&url) else {
                continue;
            };
            let described = format!("hrw://{}", link.describe());
            let again = parse_hrw_link(&described);
            assert_eq!(
                again.as_ref(),
                Some(&link),
                "a link did not survive parse -> describe -> parse\n  lab:     {}\n  \
                 original: {url}\n  describe: {described}\n  reparsed: {again:?}",
                path.display(),
            );
            checked += 1;
        }
    }
    // Non-vacuity: passing must mean the forms were exercised, never that the extractor
    // returned nothing.
    assert!(
        checked > 20,
        "only {checked} links round-tripped \u{2014} the corpus or the extractor is broken",
    );
}

/// **Every sub-view a lab link names is AVAILABLE for the specimen it names.**
///
/// Doug, 2026-08-12, running `connect-expansion.md`: *"Act 2 … contains a link for
/// RcCircuit → Structural → Summary, and that link actually navigates to RcCircuit
/// → Structural → Incidence."*
///
/// **`fixture_lab_links_all_resolve` passed every one of these, and was right to.**
/// It checks the *grammar* — `Structural/Summary` is a real stage and a real
/// sub-view, so it parses. What it cannot know is that **`Summary` exists on the
/// Structural stage only for a singular system**: on `RcCircuit` the app refuses
/// it, says so in the status bar, and leaves the sub-view wherever it was. The
/// reader sees the stage change and the wrong view, with the explanation in a pane
/// they were not told to look at (`fixture-labs/README.md`'s second rule, which
/// this is the second instance of).
///
/// **Six such links existed across three labs; one run found one of them.**
///
/// # How it checks without compiling
///
/// Singularity comes from the **committed manifest** —
/// `docs/specimen-notebook/<Model>/trace/manifest.json`, whose per-stage `note` is
/// the same string the app reads — and the verdict from
/// `App::structural_view_available_from_stage`, the same function the app calls.
/// Neither is a reimplementation, so neither can drift.
///
/// **`Animate` is settled from the trace; nothing is skipped loudly any more.**
///
/// It used to be, along with `AliasAnim`, because both depended on frames captured at
/// compile time that a committed trace does not carry. **The "loudly" was false**: the
/// skip count appears only inside another assertion's failure message, so a lab link to
/// a skipped view went silently unverified — which is exactly what happened on
/// 2026-11-04, when `index-reduction.md` Station 4 gained an `Animate` link while
/// `App::structural_view_available` still hard-coded `false` for that view.
///
/// `AliasAnim` is gone with its pane, and `Animate`'s availability now reads the stage's
/// published `search`, which `index_reduction.json` carries — so the trace settles it
/// and the arm below checks it.
#[test]
fn every_lab_sub_view_link_is_available_for_its_specimen() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut checked = 0usize;
    let mut skipped_frame_dependent = 0usize;
    let mut skipped_conditional_non_report = 0usize;
    let mut no_manifest: Vec<String> = Vec::new();
    let mut broken: Vec<String> = Vec::new();

    for path in bridge::fixture_labs() {
        let lab = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("?")
            .to_owned();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        for link in extract_hrw_links(&text) {
            // Only the form that names a specimen AND a sub-view can be checked
            // here: a bare `hrw://stage/...` carries no specimen, so which model
            // is loaded when it is clicked depends on the run.
            let Some(HrwLink::LoadAndSwitch(model, stage, Some(sub))) = parse_hrw_link(&link)
            else {
                continue;
            };
            let SubView::Structural(view) = sub else {
                // **NOT "always present" — that is what this comment used to say, and it
                // was false.** Source Map existed only when the equation sheet carried
                // source spans (it went on 2026-12-04), Connections only when the model has `connect()`
                // statements, `pre() lowering` only when a trace was captured, IC plan
                // only when initialization produced one. `sub_view_rows`' three
                // predicates answer all four — but from *live compile state*, and the
                // committed manifest carries none of it: no source-span flag, no
                // connection-frame count. So these are **skipped loudly**, exactly as
                // `Animate` and `AliasAnim` are, rather than assumed to pass.
                //
                // `Tree` and DAE's `EquationSheet` are the ones that could be settled from the
                // manifest today, and both are available on any model that compiles at
                // all, so settling them would assert nothing. What would make this real is
                // a manifest field for each conditional tab — filed as a follow-up in
                // `docs/app-split-plan.md`, not built here.
                if !matches!(
                    sub,
                    SubView::Flatten(FlattenView::Tree)
                        | SubView::Dae(DaeView::Equations | DaeView::Tree)
                        | SubView::Events(EventsView::Tree)
                ) {
                    skipped_conditional_non_report += 1;
                }
                continue;
            };

            let manifest = root
                .join("docs/specimen-notebook")
                .join(&model)
                .join("trace/manifest.json");
            let Ok(raw) = std::fs::read_to_string(&manifest) else {
                no_manifest.push(format!("{lab}: {link} (no trace for {model})"));
                continue;
            };
            let json: serde_json::Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => {
                    no_manifest.push(format!("{lab}: {link} (unreadable manifest: {e})"));
                    continue;
                }
            };
            // The manifest keys stages by the trace's own snake_case names.
            let key = match stage {
                StageKind::Structural => "structural",
                StageKind::IndexReduction => "index_reduction",
                _ => continue,
            };
            let note = json["stages"][key]["note"].as_str();
            let is_singular = note_says_singular(note);
            let is_index_reduction = stage == StageKind::IndexReduction;

            // **`Animate` is settled from the trace since 2026-11-04, not skipped.**
            // Its availability used to depend on frames captured at compile time, which
            // a committed trace cannot carry — so the predicate returned `None` and this
            // test counted it unchecked. It now reads the stage's published `search`,
            // which `index_reduction.json` *does* carry, so the trace can settle it.
            //
            // **That skip was a hole, and this is what fell through it.** The doc above
            // claimed *"if a lab links to either, the count below says so"* — and the
            // count appears only inside another assertion's failure message, so it never
            // fires. `index-reduction.md` Station 4 gained an `Animate` link while
            // `App::structural_view_available` still hard-coded `false` for it, and
            // nothing said a word.
            let settled = match view {
                StructuralView::Animate if is_index_reduction => {
                    let stage_json = root
                        .join("docs/specimen-notebook")
                        .join(&model)
                        .join("trace/index_reduction.json");
                    let Some(value) = std::fs::read_to_string(&stage_json)
                        .ok()
                        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                    else {
                        no_manifest.push(format!("{lab}: {model} has no index_reduction.json"));
                        continue;
                    };
                    // As the report decides it (`compile_report::replays_json`).
                    Some(crate::reduction_anim::ReductionAnimation::from_report(&value).is_some())
                }
                _ => structural_view_available_from_stage(view, is_index_reduction, is_singular),
            };
            match settled {
                None => skipped_frame_dependent += 1,
                Some(true) => checked += 1,
                Some(false) => {
                    checked += 1;
                    broken.push(format!(
                        "{lab}: {link}\n      {model}'s {} note is {} \u{2014} so \
                             {} is not offered there, and the click will land on whichever \
                             sub-view was already showing",
                        key,
                        note.map_or_else(
                            || "absent (not singular)".to_owned(),
                            |n| format!("{:?}", n.chars().take(60).collect::<String>())
                        ),
                        structural_view_name(view),
                    ));
                }
            }
        }
    }

    assert!(
        no_manifest.is_empty(),
        "a lab names a specimen with no committed trace, so its links cannot be \
             checked at all:\n  {}",
        no_manifest.join("\n  "),
    );
    // **Non-vacuity.** Six of these links were broken when the test was written,
    // so a run that checks none of them has stopped working rather than found
    // nothing to complain about.
    assert!(
        checked >= 10,
        "only {checked} sub-view links were checked ({skipped_frame_dependent} skipped as \
             frame-dependent) \u{2014} the extraction is broken, not the labs",
    );
    assert!(
        broken.is_empty(),
        "{} lab link(s) name a sub-view the specimen does not offer:\n  {}",
        broken.len(),
        broken.join("\n  "),
    );
    // **The gap, counted rather than assumed away.** These are the Flatten/Events/Init
    // links whose availability depends on live compile state a committed trace does not
    // carry — the same treatment `Animate` and `AliasAnim` get above. It was an unchecked
    // `continue` under a comment claiming they are "always present" until 2026-08-21.
    //
    // A bound rather than an equality: a new lab link of this shape should not fail a
    // test about the checker, but a *sweep* of them means the blind spot has grown enough
    // to be worth the manifest field. `RcCircuit/Flatten/Connections` is the one today.
    assert!(
        skipped_conditional_non_report <= 4,
        "{skipped_conditional_non_report} lab links name a conditional non-report \
         sub-view, and nothing checks any of them \u{2014} the manifest needs a field per \
         conditional tab before this grows further (docs/app-split-plan.md)",
    );
}

/// A link's trail entry is the link, so the trail can be read against the lab.
///
/// Doug asked whether Claude can see him click a lab link. It could not — the
/// action trail showed the specimen load and nothing after, so a report of "several
/// bugs in the node-pointing lab" had to be reconstructed by asking. Now every
/// followed link is recorded, and recorded as its **canonical URL** rather than a
/// `Debug` dump, so it lines up with the lab's own text at a glance.
///
/// Round-tripped rather than pinned to literals: `describe` and `parse_hrw_link`
/// must agree, which is the same parity rule as everywhere else.
#[test]
fn a_recorded_link_round_trips_to_the_same_link() {
    for url in [
        "hrw://load/CapacitorLoop",
        "hrw://stage/Structural",
        "hrw://stage/Structural/Incidence",
        "hrw://load/RcCircuit/Structural/Tree",
        "hrw://source",
        "hrw://source/9",
        "hrw://stage/Structural/TarjanAnim/equation/13",
        "hrw://stage/Structural/MatchingAnim/frame/41",
        "hrw://stage/Structural/Tree/node/incidence.rows[0].equation_text",
        "hrw://follow/C.v",
    ] {
        let link = parse_hrw_link(url).unwrap_or_else(|| panic!("{url} should parse"));
        assert_eq!(
            format!("hrw://{}", link.describe()),
            url,
            "a recorded link must read back as the link that was clicked",
        );
    }
}

/// `SubView::slug` is `from_slug`'s inverse, for every variant.
///
/// The missing-inverse gap again: `from_slug` existed alone, which is exactly how
/// the stage vocabulary drifted into four copies. `slug` dispatches to the same
/// functions the capture uses, so the two vocabularies are equal by construction.
#[test]
fn every_sub_view_slug_round_trips() {
    let cases: Vec<(StageKind, SubView)> = StructuralView::ALL
        .iter()
        .map(|v| (StageKind::Structural, SubView::Structural(*v)))
        .chain(
            FlattenView::ALL
                .iter()
                .map(|v| (StageKind::Flatten, SubView::Flatten(*v))),
        )
        .chain(
            DaeView::ALL
                .iter()
                .map(|v| (StageKind::Dae, SubView::Dae(*v))),
        )
        .chain(
            EventsView::ALL
                .iter()
                .map(|v| (StageKind::Events, SubView::Events(*v))),
        )
        .chain(
            InstantiateView::ALL
                .iter()
                .map(|v| (StageKind::Instantiate, SubView::Instantiate(*v))),
        )
        .chain(
            SimplifyView::ALL
                .iter()
                .map(|v| (StageKind::Simplify, SubView::Simplify(*v))),
        )
        .collect();

    for (stage, sub) in cases {
        assert_eq!(
            SubView::from_slug(stage, sub.slug()),
            Some(sub),
            "{sub:?} writes slug {:?} which does not parse back under {stage:?}",
            sub.slug(),
        );
    }
}

/// **A frame link built by `frame_link` seeks the frame it names.**
///
/// Binds the formatter to the parser so the 0-based/1-based seam has exactly one
/// crossing. `examples/frame_index` printed 0-based indices and told the author
/// they worked verbatim in `hrw://…/frame/<n>`; the parser subtracts one, so
/// every link written from that output pointed one step early. **Nothing could
/// have caught it** — the link parses, resolves, and lands on a real frame that
/// is simply the wrong one, which is the whole failure mode `frame_index` was
/// built to remove.
#[test]
fn a_frame_link_round_trips_through_the_parser() {
    for index in [0usize, 1, 6, 15, 40] {
        let uri = frame_link("Structural", "MatchingAnim", index);
        assert_eq!(
            parse_hrw_link(&uri),
            Some(HrwLink::SeekFrame(
                StageKind::Structural,
                SubView::Structural(StructuralView::MatchingAnim),
                index,
            )),
            "{uri} must seek frame {index}, not its neighbour",
        );
    }
    // Frame 0 is reachable — as `frame/1`. The `checked_sub` rejects `frame/0`,
    // which under 1-based numbering names no frame at all.
    assert_eq!(
        frame_link("Structural", "MatchingAnim", 0),
        "hrw://stage/Structural/MatchingAnim/frame/1"
    );
}

/// **Non-vacuity for the test above**: the scenario is real, not hypothetical.
///
/// A lab with no mode-switching stop would make the round trip untestable and
/// the fix unnecessary. `matching.md` has one, near its end, which is why the bug
/// showed up as "at the completion of the lab".
#[test]
fn a_fixture_lab_really_does_contain_a_mode_switching_station() {
    let found = bridge::fixture_labs().into_iter().any(|p| {
        std::fs::read_to_string(&p)
            .map(|t| t.contains("hrw://source/"))
            .unwrap_or(false)
    });
    assert!(
        found,
        "no fixture lab contains a `hrw://source/` stop, so nothing exercises \
             the mode round trip — either a lab lost one or this guard is stale",
    );
}

/// **Every stage can be pointed into, including the five with no sub-views.**
///
/// Parse, Resolve, Instantiate, Typecheck and DAE render one generic tree and have
/// no `SubView` variants, so the four-segment `node` form cannot name a node in any
/// of them — the richest noun in the link vocabulary was unavailable on the stages
/// with the least else to point at. Found 2026-08-03 when the DAE lab's
/// `hrw://stage/Dae/Tree/node/x` links all failed to parse.
///
/// **Checks the property, not the five known names**: a tree-only stage added later
/// fails here rather than quietly inheriting the hole.
#[test]
fn a_node_link_reaches_every_stage_including_the_tree_only_ones() {
    let mut tree_only = 0usize;
    for &kind in StageKind::ALL {
        let uri = format!("hrw://stage/{}/node/x", kind.slug());
        let parsed = parse_hrw_link(&uri);
        assert!(
            matches!(&parsed, Some(HrwLink::PointAtNode(k, None, _)) if *k == kind),
            "{uri} must point into {}, got {parsed:?}",
            kind.name(),
        );

        // Round-trip, so the form a capture *writes* is one a lab can read back.
        let Some(link) = parsed else { unreachable!() };
        assert_eq!(link.describe(), format!("stage/{}/node/x", kind.slug()));

        if SubView::from_slug(kind, "Tree").is_none() {
            tree_only += 1;
            // And the four-segment form is still refused for these — a link
            // naming a sub-view the stage does not have is malformed, not
            // silently downgraded to "somewhere in the stage".
            assert!(
                parse_hrw_link(&format!("hrw://stage/{}/Tree/node/x", kind.slug())).is_none(),
                "{} has no Tree sub-view; naming one must fail",
                kind.name(),
            );
        }
    }
    assert!(
        tree_only >= 5,
        "expected at least the five tree-only stages, found {tree_only} — if a stage \
             gained sub-views that is fine, but check this test still covers the case",
    );
}

/// The System Modeler verb parses, needs a name, and stands alone.
///
/// It needs no specimen *loaded* — like the load verbs, it makes sense on its own,
/// which matters because the adjudicator case is often "open this in SM and see that
/// it refuses", reached without running a lab first.
#[test]
fn the_system_modeler_verb_stands_alone() {
    assert_eq!(
        parse_hrw_link("hrw://systemmodeler/IncompatibleConnect"),
        Some(HrwLink::OpenInSystemModeler(
            "IncompatibleConnect".to_owned()
        )),
    );
    assert!(
        parse_hrw_link("hrw://systemmodeler/").is_none(),
        "a bare verb names nothing"
    );
    assert!(
        !HrwLink::OpenInSystemModeler("X".to_owned()).requires_specimen(),
        "opening a specimen in another tool does not need one loaded here",
    );
    // Round-trips into the action trail like every other verb.
    let link = parse_hrw_link("hrw://systemmodeler/CapacitorLoop").unwrap();
    assert_eq!(
        format!("hrw://{}", link.describe()),
        "hrw://systemmodeler/CapacitorLoop"
    );
}

/// The notebook verb parses a real name and refuses an empty one.
///
/// `hrw://notebook/` alone names nothing. Accepting it meant a **prose mention** of
/// the verb inside a code span parsed as a link to an unnamed file — which the
/// fixture reference test duly reported as a missing notebook called "". Two small
/// faults met there: the extractor did not stop at a backtick, and the grammar
/// accepted an empty name.
#[test]
fn the_notebook_verb_needs_a_name() {
    assert_eq!(
        parse_hrw_link("hrw://notebook/structural-vs-numerical-rank.nb"),
        Some(HrwLink::OpenNotebook(
            "structural-vs-numerical-rank.nb".to_owned()
        )),
    );
    assert!(
        parse_hrw_link("hrw://notebook/").is_none(),
        "a bare verb names nothing"
    );
    assert!(parse_hrw_link("hrw://notebook").is_none());
}

/// A backtick ends a URL, and a bare verb written in prose is not a link.
///
/// Documentation about `hrw://` belongs in labs and doc comments, and writing it in
/// backticks is how one writes it. The extractor must not turn that into a hook.
///
/// **This test was previously misnamed against its own assertion** *(corrected
/// 2026-09-01)*. It was called *"a code span mention is not extracted"* and then asserted
/// that `hrw://notebook/` **was** extracted — proving only the backtick terminator, while
/// its name claimed the stronger property. The extractor now skips bare verbs, so the
/// name is finally true, and both facts are asserted separately.
///
/// **The extractor still cannot see code spans**, and the name must not be read as
/// claiming otherwise: `` `hrw://notebook/x.nb` `` in backticks *is* extracted, because
/// it names a real target and stopping at the backtick is all the extractor does.
#[test]
fn a_code_span_mention_is_not_extracted_as_a_link() {
    let md = "Use the [notebook verb](hrw://notebook/x.nb). \
                  Writing `hrw://notebook/` in prose must not register a hook.";
    let links = extract_hrw_links(md);
    assert_eq!(
        links,
        vec!["hrw://notebook/x.nb"],
        "the bare verb is skipped, and the real link is unaffected by the backtick",
    );
    // ...and the truncated mention does not parse, so nothing acts on it.
    assert!(parse_hrw_link("hrw://notebook/").is_none());
}

/// `hrw://simulate` parses both forms and round-trips through `describe`.
///
/// The trail is read alongside the lab that produced the click, so a link's description
/// has to be the link — `describe` reconstructing `simulate/2` is what makes "Doug ran it for
/// two seconds" legible without cross-referencing anything.
#[test]
fn a_simulate_link_parses_with_and_without_a_stop_time() {
    assert_eq!(
        parse_hrw_link("hrw://simulate"),
        Some(HrwLink::Simulate(None)),
    );
    assert_eq!(
        parse_hrw_link("hrw://simulate/2.5"),
        Some(HrwLink::Simulate(Some(2.5))),
    );
    assert_eq!(
        parse_hrw_link("hrw://simulate/soon"),
        None,
        "a non-numeric tail is not a link, so it reports as unknown rather than as a \
         refused stop time",
    );

    assert_eq!(HrwLink::Simulate(None).describe(), "simulate");
    assert_eq!(HrwLink::Simulate(Some(2.0)).describe(), "simulate/2");
}

/// **`hrw://plot` names the curves and, if it likes, the window**, and round-trips through
/// `describe`. A malformed one does not parse at all, so nothing half-applies it.
#[test]
fn a_plot_link_names_its_curves_and_window() {
    let link = parse_hrw_link("hrw://plot/soviet.P_MW,grs.P_MW?from=40&to=45.5");
    assert_eq!(
        link,
        Some(HrwLink::Plot {
            names: vec!["soviet.P_MW".to_owned(), "grs.P_MW".to_owned()],
            from: Some(40.0),
            to: Some(45.5),
        })
    );
    assert_eq!(
        link.unwrap().describe(),
        "plot/soviet.P_MW,grs.P_MW?from=40&to=45.5"
    );
    let whole = parse_hrw_link("hrw://plot/a.c[2]").unwrap();
    assert_eq!(
        whole,
        HrwLink::Plot {
            names: vec!["a.c[2]".to_owned()],
            from: None,
            to: None
        }
    );
    assert_eq!(whole.describe(), "plot/a.c[2]");
    for bad in [
        "hrw://plot/",
        "hrw://plot/a,,b",
        "hrw://plot/a?from=soon",
        "hrw://plot/a?zoom=2",
        "hrw://plot/a?from",
        "hrw://plot/a?from=NaN",
        "hrw://plot/a?from=-inf&to=inf",
    ] {
        assert_eq!(parse_hrw_link(bad), None, "{bad}");
    }
}

/// A sub-view slug is resolved **against its stage**, so the same word means
/// different things in different stages and a wrong pairing does not navigate.
#[test]
fn sub_view_slugs_are_stage_scoped() {
    // `Tree` exists under four stages and means a different enum in each.
    assert_eq!(
        SubView::from_slug(StageKind::Flatten, "Tree"),
        Some(SubView::Flatten(FlattenView::Tree)),
    );
    assert_eq!(
        SubView::from_slug(StageKind::Events, "Tree"),
        Some(SubView::Events(EventsView::Tree)),
    );

    // A slug from the wrong stage must not resolve — better a dead link than
    // one that navigates somewhere the author did not mean.
    assert!(SubView::from_slug(StageKind::Flatten, "MatchingAnim").is_none());
    assert!(SubView::from_slug(StageKind::Events, "IcPlan").is_none());
    // Stages with no sub-views reject every slug.
    assert!(SubView::from_slug(StageKind::Parse, "Tree").is_none());
    // And a malformed link is None rather than a partial navigation.
    assert!(parse_hrw_link("hrw://stage/Structural/NoSuchView").is_none());
}

/// **Every sub-view name the capture emits is addressable by a link, and vice
/// versa.** This is #42's design principle as an assertion: `hrw://` should
/// express any noun `focus.json` can describe, so the two directions share one
/// vocabulary. Without this test the two lists drift, and a lab would point at
/// a view whose capture name had been renamed.
#[test]
fn link_slugs_and_capture_names_are_the_same_vocabulary() {
    let cases: &[(StageKind, &[&str])] = &[
        (
            StageKind::Structural,
            &[
                structural_view_name(StructuralView::Summary),
                structural_view_name(StructuralView::SpyPlot),
                structural_view_name(StructuralView::Incidence),
                structural_view_name(StructuralView::MatchingAnim),
                structural_view_name(StructuralView::TarjanAnim),
                structural_view_name(StructuralView::TearingAnim),
                structural_view_name(StructuralView::Animate),
                structural_view_name(StructuralView::Tree),
            ],
        ),
        (
            StageKind::Flatten,
            &[
                flatten_view_name(FlattenView::FlatEquations),
                flatten_view_name(FlattenView::Connections),
                flatten_view_name(FlattenView::Tree),
            ],
        ),
        (
            StageKind::Dae,
            &[
                dae_view_name(DaeView::Equations),
                dae_view_name(DaeView::Tree),
            ],
        ),
        (
            StageKind::Events,
            &[
                events_view_name(EventsView::Tree),
                events_view_name(EventsView::PreLowering),
            ],
        ),
        // Initialization was a fourth case until 2026-11-04. It is tree-only now, so
        // it emits no sub-view name at all.
    ];
    for (stage, names) in cases {
        for name in *names {
            assert!(
                SubView::from_slug(*stage, name).is_some(),
                "capture emits {name:?} for {stage:?} but no link can address it",
            );
        }
    }
}

/// Every `hrw://` link in every specimen `purpose.md` parses.
///
/// **Counts the files it checked and asserts the count is right.** Until
/// 2026-07-29 this looked for `narrative.md`, and when those were renamed to
/// `purpose.md` the `continue` swallowed every directory — the test passed by
/// checking nothing. A silent-skip test is worse than no test, so the count
/// is now part of the assertion.
#[test]
fn purpose_note_hrw_links_are_valid() {
    let notebook_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/specimen-notebook");
    let mut checked = 0usize;
    let mut notes = std::collections::BTreeSet::new();
    for entry in std::fs::read_dir(&notebook_dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.is_dir() {
            continue;
        }
        let purpose = path.join("purpose.md");
        assert!(
            purpose.exists(),
            "every specimen dir needs a purpose.md: {}",
            path.display()
        );
        notes.insert(
            path.file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default()
                .to_owned(),
        );
        checked += 1;
        let text = std::fs::read_to_string(&purpose).unwrap();
        for link in extract_hrw_links(&text) {
            assert!(
                parse_hrw_link(&link).is_some(),
                "invalid hrw link in {}: {link}",
                purpose.display()
            );
        }
    }
    // Tied to the corpus rather than to a magic number. The literal `14` here
    // failed the moment four diagnostic specimens were added (2026-07-29) — it was
    // guarding the right property with the wrong constant, so it reported a
    // *correct* corpus as broken. Every `specimens/*.mo` must have a note, and
    // every note must belong to a specimen; both directions matter, because an
    // orphaned note is prose about a model that no longer exists.
    let specimen_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("specimens");
    let specimens: std::collections::BTreeSet<String> = std::fs::read_dir(&specimen_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("mo"))
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();

    assert_eq!(
        notes,
        specimens,
        "every specimen needs a purpose note and every note needs a specimen; \
             missing notes: {:?}; orphaned notes: {:?}",
        specimens.difference(&notes).collect::<Vec<_>>(),
        notes.difference(&specimens).collect::<Vec<_>>(),
    );
    assert_eq!(checked, specimens.len());
}

/// **A `Simulation/Summary` link is refused** rather than left pending, where it would
/// fire on the next stage visited (the Simulation pane applies no pending sub-view).
#[test]
fn a_simulation_summary_link_is_refused() {
    assert!(SubView::from_slug(StageKind::Simulation, "Summary").is_none());
    assert!(matches!(
        SubView::from_slug(StageKind::Parse, "Summary"),
        Some(SubView::Summary)
    ));
}

/// **A walk link names one file in `walks/`, never a path** (Doug, 2026-12-23): the window
/// has no file chooser for walks, so a walk Claude writes in the chat is opened by link,
/// and the link can reach nothing outside that folder.
#[test]
fn a_walk_link_names_one_file_in_the_walks_folder() {
    let link = parse_hrw_link("hrw://walk/why-h-is-a-state.json");
    assert_eq!(
        link,
        Some(HrwLink::OpenWalk("why-h-is-a-state.json".to_owned()))
    );
    assert_eq!(link.unwrap().describe(), "walk/why-h-is-a-state.json");
    for bad in [
        "hrw://walk/",
        "hrw://walk/.json",
        "hrw://walk/notes.txt",
        "hrw://walk/../secrets.json",
        "hrw://walk/written/Night-model/walk.json",
        "hrw://walk/a\\b.json",
        // On Windows `C:x.json` would leave the walks folder.
        "hrw://walk/C:x.json",
    ] {
        assert_eq!(parse_hrw_link(bad), None, "{bad}");
    }
}
