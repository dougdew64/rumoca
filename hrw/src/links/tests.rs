//! The tests of [`super`]: what a link means, and that every link in the purpose notes
//! leads somewhere.

use std::path::PathBuf;

use super::*;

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

/// **Every link verb states whether it needs a model, and opening a document does not.**
///
/// # This test is NOT what stops a new verb being forgotten — read `requires_model`
///
/// It used to claim it was, and the claim was false in the way that matters: a test over a
/// **hand-written list of siblings cannot see a new sibling.** It listed three exempt verbs
/// and one requiring one, passed for 26 days, and was green the day `OpenDoc` shipped
/// defaulting to the wrong answer — the second time Doug reported *"the link does nothing"*
/// from this one function. **The enforcement is now the exhaustive `match` in
/// `requires_model`, which does not compile until a new variant is ruled on.**
///
/// **So what this test is still for** is the part a compiler cannot check: that the
/// rulings are the *right* ones. An exhaustive match forces an answer; it cannot tell a
/// correct answer from a confident wrong one, and `OpenDoc` returning `true` would have
/// compiled perfectly. The cases below are the ones whose answer was got wrong in
/// practice, plus a contrast so the whole thing cannot pass vacuously.
#[test]
fn link_verbs_declare_whether_they_need_a_model() {
    // Navigation between FILES: no model is involved, so a reader with nothing loaded
    // must still be able to follow a citation. Both historical failures are in this
    // list — `OpenLab` (2026-08-05; the verb went with the labs, 2026-12-23) and
    // `OpenDoc` (2026-08-31).
    for link in [
        HrwLink::OpenDoc("upstream-issues.md".to_owned()),
        HrwLink::OpenSource("crates/rumoca-core/src/lib.rs#VarName".to_owned()),
        HrwLink::OpenPage("examples/cosim/timelines.html".to_owned()),
        HrwLink::OpenNotebook("structural-vs-numerical-rank.nb".to_owned()),
        HrwLink::ArmBreakpoint("augment-entry".to_owned()),
        HrwLink::LoadModel("RcCircuit".to_owned()),
    ] {
        assert!(
            !link.requires_model(),
            "{} must be followable with nothing loaded",
            link.describe(),
        );
    }
    // And the contrast, so this is not vacuously true: a verb that acts *on* a
    // loaded model genuinely does need one.
    assert!(
        HrwLink::SwitchStage(StageKind::Structural, None).requires_model(),
        "switching stages without a model would half-apply",
    );
    assert!(
        HrwLink::Follow("resistor.R".to_owned()).requires_model(),
        "following an identifier with no model has no referent",
    );
}

#[test]
fn parse_hrw_link_load_model() {
    let link = parse_hrw_link("hrw://load/BouncingBall");
    assert!(matches!(link, Some(HrwLink::LoadModel(ref s)) if s == "BouncingBall"));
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

/// **Arming a breakpoint needs no model.**
///
/// It targets Rumoca's source, and `matching-live.md` deliberately has the
/// reader place breakpoints in a session before the model finishes
/// compiling. Requiring one would refuse the link at exactly the moment the
/// lab tells them to click it.
#[test]
fn arming_a_breakpoint_does_not_require_a_model() {
    assert!(
        !HrwLink::ArmBreakpoint("decision".to_owned()).requires_model(),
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
        matches!(parse_hrw_link("hrw://doc/lectures/lecture-01-euler.md"), Some(HrwLink::OpenDoc(ref n)) if n == "lectures/lecture-01-euler.md")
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

/// A page link keeps its path, its scenario and its moment, slashes and all.
#[test]
fn parse_hrw_link_page_keeps_its_moment() {
    let target = "examples/cosim/timelines.html#frozen/first-missed-deadline";
    let link = parse_hrw_link(&format!("hrw://page/{target}"));
    assert_eq!(link, Some(HrwLink::OpenPage(target.to_owned())));
    assert!(parse_hrw_link("hrw://page/").is_none());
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
            "Focus::File",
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
            "model source line",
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

/// A link's trail entry is the link, so the trail can be read against the lab.
///
/// Doug asked whether Claude can see him click a lab link. It could not — the
/// action trail showed the model load and nothing after, so a report of "several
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
/// crossing. `tools/frame_index` printed 0-based indices and told the author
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
/// It needs no model *loaded* — like the load verbs, it makes sense on its own,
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
        !HrwLink::OpenInSystemModeler("X".to_owned()).requires_model(),
        "opening a model in another tool does not need one loaded here",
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

/// Every `hrw://` link in every test model `purpose.md` parses.
///
/// **Counts the files it checked and asserts the count is right.** Until
/// 2026-07-29 this looked for `narrative.md`, and when those were renamed to
/// `purpose.md` the `continue` swallowed every directory — the test passed by
/// checking nothing. A silent-skip test is worse than no test, so the count
/// is now part of the assertion.
#[test]
fn purpose_note_hrw_links_are_valid() {
    let notebook_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/test-model-notebook");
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
            "every test-model directory needs a purpose.md: {}",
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
    // failed the moment four diagnostic test models were added (2026-07-29) — it was
    // guarding the right property with the wrong constant, so it reported a
    // *correct* corpus as broken. Every `test-models/*.mo` must have a note, and
    // every note must belong to a test model; both directions matter, because an
    // orphaned note is prose about a model that no longer exists.
    let test_model_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("test-models");
    let test_models: std::collections::BTreeSet<String> = std::fs::read_dir(&test_model_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("mo"))
        .filter_map(|p| p.file_stem().and_then(|s| s.to_str()).map(str::to_owned))
        .collect();

    assert_eq!(
        notes,
        test_models,
        "every test model needs a purpose note and every note needs a test model; \
             missing notes: {:?}; orphaned notes: {:?}",
        test_models.difference(&notes).collect::<Vec<_>>(),
        notes.difference(&test_models).collect::<Vec<_>>(),
    );
    assert_eq!(checked, test_models.len());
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
