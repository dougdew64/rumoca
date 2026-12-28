//! **Following `hrw://` links.** `hrw::links` says what each one means; this file takes the
//! window there. A link comes from a note, or from Claude's request for a look at a view.
//!
//! A link can name something that is not there yet: a tab of a model that has only begun to
//! compile. So it becomes a [`Goal`], which waits for the compile. What turns out not to
//! exist is said in the status line, and the window stays as near to it as it can.

use super::*;
use hrw::bridge::Seg;
use hrw::links::{self, FloatingWindow, HrwLink, SubView};
use hrw::models::{ModelFiles, TEST_MODEL_DIR};

/// Where a link leads, once the model it speaks of has compiled.
pub(super) struct Goal {
    stage: StageKind,
    /// A sub-tab's slug.
    view: Option<String>,
    then: Then,
}

/// What to do there.
pub(super) enum Then {
    Look,
    Equation(usize),
    /// From 0.
    Step(usize),
    Node(Vec<Seg>),
    /// A part of the model's tree, by its instance path (a walk's tree stop).
    Part(String),
}

impl HrwWindow {
    /// Follow a link as it is written, `hrw://…`. `false` when it is not one HRW knows.
    pub fn follow_link(&mut self, link: &str, cx: &mut Context<Self>) -> bool {
        let Some(action) = links::parse_hrw_link(link) else {
            self.notice = Some(format!("{link} is not a link HRW can follow"));
            cx.notify();
            return false;
        };
        hrw::diagnostics::record_action("link", action.describe());
        self.notice = None;
        self.goal = None;
        self.talk.forget_return();
        self.show_dialog(None, cx); // it would cover where the link leads
        if action.requires_model() && self.session.asked.is_none() {
            self.notice = Some(links::NEEDS_A_MODEL.to_owned());
        } else {
            self.carry_out(action, cx);
        }
        cx.notify();
        true
    }

    fn carry_out(&mut self, action: HrwLink, cx: &mut Context<Self>) {
        if matches!(
            action,
            HrwLink::ArmBreakpoint(_) | HrwLink::ArmBreakpointInCode(_)
        ) && self.live.is_waiting()
        {
            // Both are asked for in the same file, so this would replace the other.
            self.notice = Some(
                "a Debug session is still arming \u{2014} wait for it to stop, then click this \
                 again"
                    .to_owned(),
            );
            return;
        }
        if let Some(said) = links::carry_outside(&action, |name| self.file_named(name)) {
            self.notice = said;
            return;
        }
        let slug = |view: SubView| view.slug().to_owned();
        match action {
            HrwLink::LoadModel(name) => {
                self.open_by_name(name, cx);
            }
            HrwLink::LoadAndSwitch(name, stage, view) => {
                if self.open_by_name(name, cx) {
                    self.go(stage, view.map(slug), Then::Look, cx);
                }
            }
            HrwLink::SwitchStage(stage, view) => self.go(stage, view.map(slug), Then::Look, cx),
            HrwLink::AimAtEquation(stage, view, equation) => {
                self.go(stage, Some(slug(view)), Then::Equation(equation), cx);
            }
            HrwLink::SeekFrame(stage, view, step) => {
                self.go(stage, Some(slug(view)), Then::Step(step), cx);
            }
            HrwLink::PointAtNode(stage, _, path) => {
                // A node is in the stage's tree, whatever sub-tab the link was written on.
                self.go(stage, Some("Tree".to_owned()), Then::Node(path), cx);
            }
            HrwLink::ShowSource(line) => match line {
                Some(line) => self.show_source_line(line, cx),
                None => {
                    self.reveal_source();
                    self.left_tab = LeftTab::Source;
                }
            },
            HrwLink::Follow(name) => {
                self.follow(Some(&name), cx);
                let bare = hrw::identifier_index::strip_der(&name);
                let known = self.find.state.names.iter().any(|n| n == bare);
                if !self.session.compiling && !known {
                    self.notice = Some(format!("\"{name}\" is not a variable of this model"));
                }
            }
            HrwLink::Simulate(t_end) => self.simulate_from_link(t_end, cx),
            HrwLink::Plot { names, from, to } => self.plot_from_link(names, from, to, cx),
            HrwLink::OpenWalk(name) => {
                let file = self.bridge_folder().join("walks").join(&name);
                self.open_walk(file, cx);
            }
            HrwLink::OpenWindow(window) => self.open_dialog(window, cx),
            // `carry_outside` has done these.
            HrwLink::ArmBreakpoint(_)
            | HrwLink::ArmBreakpointInCode(_)
            | HrwLink::OpenNotebook(_)
            | HrwLink::OpenDoc(_)
            | HrwLink::OpenSource(_)
            | HrwLink::OpenInSystemModeler(_) => {}
        }
    }

    /// The file of a model, by its model's name. Looks at the folder each time, so one
    /// written a moment ago is found.
    fn file_named(&self, name: &str) -> Option<PathBuf> {
        let found = ModelFiles::scan(TEST_MODEL_DIR);
        found.find(name).map(std::path::Path::to_owned)
    }

    /// Open the model a link names, and say whether there is one.
    fn open_by_name(&mut self, name: String, cx: &mut Context<Self>) -> bool {
        let found = ModelFiles::scan(TEST_MODEL_DIR);
        let asked = match found.find(&name) {
            Some(file) => Asked::File(file.to_owned()),
            // A qualified name has dots, and a model's has none.
            None if name.contains('.') => Asked::Library(name.clone()),
            None => {
                self.notice = Some(links::no_such_model(&name));
                return false;
            }
        };
        self.open_unless_open(asked, cx);
        // Two files have this name, so say which one this is.
        if let Some(warning) = found.shadow_warning(&name) {
            self.notice = Some(warning);
        }
        true
    }

    /// A link to the model on screen is a link to a place in it, not a reason to compile.
    fn open_unless_open(&mut self, asked: Asked, cx: &mut Context<Self>) {
        if self.session.asked.as_ref() != Some(&asked) {
            self.open(asked, cx);
        } else if self.tab == Tab::Log {
            self.select(Tab::Stage(self.stage), cx);
        }
    }

    /// **`hrw://plot`**: these curves alone, over this window, with the height fitted to
    /// them (`Plots::show_stop`, as a walk's plot stop). Refused whole, with the reason in
    /// the status line, when there is no run on screen, a name is not one of the run's, or
    /// the window is empty or misses the run.
    pub(super) fn plot_from_link(
        &mut self,
        names: Vec<String>,
        from: Option<f64>,
        to: Option<f64>,
        cx: &mut Context<Self>,
    ) {
        let Some(plots) = self.plots.clone() else {
            self.notice = Some(
                "nothing was plotted \u{2014} there is no run on screen. Run the model first \
                 (\u{25b6}, or hrw://simulate)."
                    .to_owned(),
            );
            return;
        };
        let (missing, span) = plots.read_with(cx, |p, _| (p.missing(&names), p.full_span()));
        if !missing.is_empty() {
            self.notice = Some(format!(
                "nothing was plotted \u{2014} the run has no variable {}",
                missing.join(", ")
            ));
            return;
        }
        let (from, to) = (from.unwrap_or(span.0), to.unwrap_or(span.1));
        if from >= to || to <= span.0 || from >= span.1 {
            self.notice = Some(format!(
                "nothing was plotted \u{2014} the window {from} to {to} is empty or outside \
                 the run ({} to {})",
                span.0, span.1
            ));
            return;
        }
        self.views.insert(StageKind::Simulation, "Plots".to_owned());
        self.select(Tab::Stage(StageKind::Simulation), cx);
        plots.update(cx, |p, cx| p.show_stop(&names, from, to, cx));
    }

    fn simulate_from_link(&mut self, t_end: Option<f64>, cx: &mut Context<Self>) {
        // Refused before anything changes: the slider must show a time a run used.
        if let Some(why) = t_end.and_then(links::refuse_stop_time) {
            self.notice = Some(why);
        } else if self.session.compiling {
            self.notice = Some(
                "a compile is still running \u{2014} nothing was simulated. Click again when \
                 it finishes."
                    .to_owned(),
            );
        } else if !self.session.can_simulate() {
            self.notice = Some(
                "nothing was simulated \u{2014} a run is going, or this model did not compile \
                 through Solve lowering"
                    .to_owned(),
            );
        } else {
            if let Some(t_end) = t_end {
                self.choose_stop_time(t_end);
            }
            self.simulate(cx);
        }
    }

    /// Go to a stage, now or when the compile has something to show there.
    pub(super) fn go(
        &mut self,
        stage: StageKind,
        view: Option<String>,
        then: Then,
        cx: &mut Context<Self>,
    ) {
        let goal = Goal { stage, view, then };
        self.select(Tab::Stage(stage), cx);
        if self.session.page.is_some() {
            self.arrive(goal, cx);
        } else {
            self.goal = Some(goal);
        }
    }

    /// The page has come, so whatever a link was waiting for can be shown.
    pub(super) fn reach_goal(&mut self, cx: &mut Context<Self>) {
        if let Some(goal) = self.goal.take() {
            self.arrive(goal, cx);
        }
    }

    fn arrive(&mut self, goal: Goal, cx: &mut Context<Self>) {
        let Goal { stage, view, then } = goal;
        self.select(Tab::Stage(stage), cx);
        if let Some(view) = view {
            let offered = self.sub_views(stage);
            if !offered.iter().any(|(slug, ..)| *slug == view) {
                self.notice = Some(format!(
                    "{} has no {view} view for this model \u{2014} the link names one that is \
                     not here",
                    stage.name()
                ));
                return;
            }
            self.views.insert(stage, view.clone());
            self.do_there(stage, &view, then, cx);
        }
    }

    fn do_there(&mut self, stage: StageKind, view: &str, then: Then, cx: &mut Context<Self>) {
        let notice = match then {
            Then::Look => None,
            Then::Equation(equation) => match self.stage_view(stage, view, cx) {
                Some(shown) if shown.aim(equation, cx) => None,
                _ => Some(format!(
                    "no equation {equation} in {}\u{2019}s {view} view",
                    stage.name()
                )),
            },
            Then::Step(step) => {
                let shown = self.stage_view(stage, view, cx);
                match shown.map(|v| (v, v.position(cx))) {
                    Some((view, Some((_, steps, _)))) if step < steps => {
                        view.seek_step(step, cx);
                        None
                    }
                    Some((_, Some((_, steps, _)))) => Some(format!(
                        "no frame {} in this replay \u{2014} it has {steps}",
                        step + 1
                    )),
                    _ => Some(format!("{view} has no frames to go to")),
                }
            }
            // A node of Parse's compile unit: the file's name, then its path in that tree.
            Then::Node(path) if view == hrw::stage_view::UNIT_VIEW => {
                let page = self.session.page.as_ref();
                let unit = page.and_then(|p| p.get("parse_unit"));
                if unit.is_some_and(|v| bridge::node_exists(v, &path)) {
                    if let Some(tree) = self.unit_tree(cx) {
                        tree.update(cx, |tree, cx| tree.reveal(&path, cx));
                    }
                    None
                } else {
                    Some(format!(
                        "no node at {} in the compile unit",
                        bridge::describe_path(&path)
                    ))
                }
            }
            Then::Node(path) => {
                let compiled = self.session.compiled.as_ref();
                let value = compiled.and_then(|c| c.stages.get(stage).value.as_ref());
                if value.is_some_and(|v| bridge::node_exists(v, &path)) {
                    if let Some(tree) = self.tree(stage, cx) {
                        tree.update(cx, |tree, cx| tree.reveal(&path, cx));
                    }
                    None
                } else {
                    Some(format!(
                        "no node at {} in this stage \u{2014} the link names a path that is \
                         not here",
                        bridge::describe_path(&path)
                    ))
                }
            }
            Then::Part(path) => match self.stage_view(stage, view, cx) {
                Some(shown) if shown.reveal_part(&path, cx) => None,
                _ => Some(format!(
                    "no part `{path}` in {}\u{2019}s {view} view",
                    stage.name()
                )),
            },
        };
        if notice.is_some() {
            self.notice = notice;
        }
    }

    /// The dialogs, which links can open too.
    fn open_dialog(&mut self, window: FloatingWindow, cx: &mut Context<Self>) {
        self.show_dialog(Some(window), cx);
    }
}
