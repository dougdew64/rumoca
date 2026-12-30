//! The Simulation tab: the run's settings, its summary and its plots.

use std::time::Duration;

use gpui::Task;

use super::*;

/// How many seconds without a pass before the window says so. A controller that paces
/// itself (10 times a second, for the tank) never leaves a gap this long.
const QUIET_AFTER: u64 = 2;

/// How long the co-simulation on screen has made no pass.
#[derive(Default)]
pub(super) struct Quiet {
    /// Whole seconds since the last pass arrived.
    seconds: u64,
    /// The counting. Putting another in its place ends it.
    task: Option<Task<()>>,
}

impl HrwWindow {
    /// Count the seconds from now, when a pass has just arrived, for as long as the run is
    /// one that can wait for its controller for ever ([`Session::cosim_can_wait`]).
    pub(super) fn watch_for_quiet(&mut self, cx: &mut Context<Self>) {
        self.quiet = Quiet::default();
        if !self.session.cosim_can_wait() {
            return;
        }
        self.quiet.task = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let waiting = this.update(cx, |this, cx| {
                    this.quiet.seconds += 1;
                    cx.notify();
                    this.session.cosim_can_wait()
                });
                if !waiting.unwrap_or(false) {
                    return;
                }
            }
        }));
    }

    /// What to say of a co-simulation that has made no pass for a while: Rumoca goes on
    /// waiting for a controller that has finished, so only the reader can end the run.
    fn quiet_note(&self) -> Option<String> {
        let seconds = self.quiet.seconds;
        (seconds >= QUIET_AFTER && self.session.cosim_can_wait()).then(|| {
            format!("none in the last {seconds} s. If the controller has finished, press Stop.")
        })
    }

    pub(super) fn simulation_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let area = Area::new("page:Simulation");
        // With this on screen, nothing below it may say to start the controller.
        let no_controller = self.session.no_controller_note();
        let content = match (&self.session.run, self.session.run_shown()) {
            (Run::Going, None) => page_of()
                .child(
                    weak(if self.session.can_stop_simulation() {
                        "simulating\u{2026}"
                    } else {
                        "stopping\u{2026}"
                    })
                    .debug_selector(|| "simulating".into()),
                )
                .into_any_element(),
            (_, None) => page_of()
                .child(weak(
                    if self.session.can_cosimulate() && no_controller.is_some() {
                        "Choose a pacing and press Start co-simulation."
                    } else if self.session.can_cosimulate() {
                        "Choose a pacing and press Start co-simulation, then start the controller."
                    } else if self.session.scenario.is_some() {
                        "A scenario can be co-simulated once its model has compiled through Solve \
                     lowering."
                    } else if self.session.can_simulate() {
                        "Choose a stop time and press Start simulation."
                    } else {
                        "A model can be run once it has compiled through Solve lowering."
                    },
                ))
                .into_any_element(),
            (_, Some(run)) => {
                let settings = run["settings"].as_str().map(str::to_owned);
                if let Some(waiting) = run["not_run"].as_str() {
                    // A co-simulation with no pass yet, or a run stopped before it had a result.
                    let waiting = if no_controller.is_some() && self.session.cosim_running() {
                        "The co-simulation is running and has made no pass yet."
                    } else {
                        waiting
                    };
                    page_of()
                        .child(
                            area.words(waiting.to_owned(), cx)
                                .debug_selector(|| "run-not-yet".into()),
                        )
                        .into_any_element()
                } else if let Some(error) = run["error"].as_str() {
                    page_of()
                        .children(settings.map(|s| area.words(s, cx)))
                        .child(
                            area.words(error.to_owned(), cx)
                                .debug_selector(|| "run-error".into())
                                .text_color(rgb(theme::ERROR)),
                        )
                        .into_any_element()
                } else if self.view(StageKind::Simulation) == "Plots"
                    && let Some(plots) = &self.plots
                {
                    div()
                        .flex_1()
                        .min_h_0()
                        .w_full()
                        .p_3()
                        .child(plots.clone())
                        .into_any_element()
                } else if self.view(StageKind::Simulation) == "Plots" {
                    page_of()
                        .child(weak("This run has nothing to plot."))
                        .into_any_element()
                } else {
                    page_of()
                        .children(settings.map(|s| area.words(s, cx)))
                        .children(paragraphs(strings(&run["summary"]), &area, cx))
                        .into_any_element()
                }
            }
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(self.run_controls(cx))
            .children(no_controller.map(|note| {
                div()
                    .debug_selector(|| "no-controller".into())
                    .flex_none()
                    .w_full()
                    .px_3()
                    .pb_2()
                    .text_color(rgb(hrw::colors::rgb24(hrw::colors::WARN_AMBER)))
                    .child(area.words(note, cx))
            }))
            .child(content)
            .into_any_element()
    }

    /// **A scenario's controls**: Rumoca's pacing, *Start co-simulation*, *Stop*, and how
    /// far the run has got. A scenario has no stop time (the run goes until stopped) and
    /// no tolerance of HRW's (the scenario's own applies).
    fn cosim_controls(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let pacing = self.session.pacing;
        let choices = hrw::cosim::PACINGS
            .into_iter()
            .map(|mode| {
                let selector = format!("pacing:{}", mode.label());
                div()
                    .id(SharedString::from(selector.clone()))
                    .debug_selector(move || selector)
                    .px_3()
                    .py_1()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::SELECTED)))
                    .child(mode.label())
                    .tooltip(tip(hrw::cosim::pacing_note(mode)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session.pacing = mode;
                        this.menu = None;
                        cx.notify();
                    }))
                    .into_any_element()
            })
            .collect();
        let running = self.session.cosim_running();
        let together = || div().flex().flex_none().items_center().gap_3();
        div()
            .debug_selector(|| "cosim-controls".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                together().child("Pacing").child(
                    self.dropdown(
                        Menu::Pacing,
                        button("pacing", format!("{} \u{25be}", pacing.label()), !running)
                            .tooltip(tip(hrw::cosim::pacing_note(pacing))),
                        choices,
                        None,
                        cx,
                    ),
                ),
            )
            .child(
                button(
                    "cosimulate",
                    "Start co-simulation",
                    self.session.can_cosimulate(),
                )
                .tooltip(tip(
                    "Run the scenario as rumoca sim -c runs it, inside HRW (F5). Start the \
                     controller too: in lockstep the plant waits for its first command.",
                ))
                .on_click(cx.listener(|this, _, _, cx| this.cosimulate(cx))),
            )
            .child(
                together()
                    .child({
                        let can_debug = self.can_debug_cosimulation(cx);
                        button("cosim-debug", "Debug", can_debug)
                            .tooltip(tip(
                                "Run it, stopping in VS Code after each step the solver takes, \
                                 inside Rumoca. The step is drawn first; Continue (F5 in VS \
                                 Code) goes to the next. Start HRW from VS Code, and the \
                                 controller with no timeout. Switch the breakpoint off to run \
                                 on at full speed.",
                            ))
                            .when(can_debug, |b| {
                                b.on_click(cx.listener(|this, _, _, cx| {
                                    this.debug_cosimulation(cx);
                                }))
                            })
                    })
                    .child("from t =")
                    .child(div().w(theme::size(56.0)).child(self.live.from.clone()))
                    .child("s"),
            )
            .child(
                button("cosim-stop", "Stop", running).on_click(cx.listener(|this, _, _, cx| {
                    this.session.stop_cosimulation();
                    cx.notify();
                })),
            )
            .children((self.session.cosim_passes() > 0 || running).then(|| {
                weak(format!("{} passes", self.session.cosim_passes()))
                    .debug_selector(|| "cosim-passes".into())
            }))
            .children(
                self.quiet_note()
                    .map(|note| weak(note).debug_selector(|| "cosim-quiet".into())),
            )
            // Where the solver is, inside the pass that has not ended.
            .children(self.session.cosim_step().map(|live| {
                weak(format!(
                    "solver at t = {:.6}, step {:.3e} s, order {}",
                    live.step.t, live.step.h, live.step.order
                ))
                .debug_selector(|| "cosim-step".into())
            }))
            // The co-simulation's walk is asked for beside the run it will be about.
            .child(self.cosim_walk_bar(cx).flex_none())
            .into_any_element()
    }

    /// **A model's controls**: the stop time and tolerance, *Start simulation* and *Stop*,
    /// in the places a scenario's row ([`Self::cosim_controls`]) has its own (Doug,
    /// 2026-12-29). Changing a setting does not run anything.
    fn run_controls(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.session.scenario.is_some() {
            return self.cosim_controls(cx);
        }
        let tolerance = self
            .session
            .tolerance
            .map_or_else(|| "from model".to_owned(), |t| format!("{t:e}"));
        let mut choices = vec![
            menu_item("tolerance-model", "from model", None, true)
                .tooltip(tip(
                    "Use the model's experiment(Tolerance = \u{2026}), or the solver default when it \
                     declares none. The Log pane reports which applied.",
                ))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.session.tolerance = None;
                    this.menu = None;
                    cx.notify();
                }))
                .into_any_element(),
        ];
        choices.extend(
            SIM_TOLERANCE_DECADES
                .into_iter()
                .enumerate()
                .map(|(i, exp)| {
                    let selector = format!("tolerance:1e{exp}");
                    div()
                        .id(("tolerance", i))
                        .debug_selector(move || selector)
                        .px_3()
                        .py_1()
                        .cursor_pointer()
                        .hover(|d| d.bg(rgb(theme::SELECTED)))
                        .child(format!("1e{exp}"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.session.tolerance = Some(10_f64.powi(exp));
                            this.menu = None;
                            cx.notify();
                        }))
                        .into_any_element()
                }),
        );
        // A label stays beside its control when the row wraps.
        let together = || div().flex().flex_none().items_center().gap_3();
        div()
            .debug_selector(|| "run-controls".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .px_3()
            .py_2()
            .child(
                together()
                    .child("stop time")
                    .child(slider(
                        "t-end",
                        self.session.t_end,
                        (*SIM_T_END_RANGE.start(), *SIM_T_END_RANGE.end()),
                        0.1,
                        |this: &mut Self| &mut this.t_end_slider,
                        |this: &mut Self, value| this.choose_stop_time(value),
                        &self.t_end_slider,
                        cx,
                    ))
                    .child(
                        div()
                            .debug_selector(|| "t-end-value".into())
                            .w(theme::size(44.0))
                            .child(format!("{:.1}", self.session.t_end)),
                    )
                    .children((self.t_end_from == StopTimeFrom::Model).then(|| {
                        weak("from the model\u{2019}s experiment(StopTime)")
                            .debug_selector(|| "t-end-from".into())
                    })),
            )
            .child(together().child("tolerance").child(self.dropdown(
                Menu::Tolerance,
                button("tolerance", format!("{tolerance} \u{25be}"), true).tooltip(tip(
                    "Overrides the model, as Rumoca's own --rtol/--atol do. Re-run to apply.",
                )),
                choices,
                None,
                cx,
            )))
            .child({
                let can_run = self.session.can_simulate();
                button("run", "Start simulation", can_run)
                    .tooltip(tip("Run the model to the stop time (F5)"))
                    .when(can_run, |b| {
                        b.on_click(cx.listener(|this, _, _, cx| this.simulate(cx)))
                    })
            })
            .child({
                let can_stop = self.session.can_stop_simulation();
                button("run-stop", "Stop", can_stop)
                    .tooltip(tip(
                        "End the run now, and keep what it has computed so far.",
                    ))
                    .when(can_stop, |b| {
                        b.on_click(cx.listener(|this, _, _, cx| this.stop_simulation(cx)))
                    })
            })
            // How far a run going has got, where a co-simulation's passes are.
            .children(self.session.so_far.as_ref().and_then(|run| {
                let reached = run["times"].as_array()?.last()?.as_f64()?;
                Some(
                    weak(format!(
                        "t = {reached:.1} of {:.1}",
                        self.session.run_stop_time()
                    ))
                    .debug_selector(|| "run-reached".into()),
                )
            }))
            // The run's walk is asked for beside the run's settings (2026-12-25), which
            // decide the run it will be about.
            .child(self.run_walk_bar(cx).flex_none())
            .into_any_element()
    }
}

/// Where the stop time on the slider came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopTimeFrom {
    /// HRW's default, `DEFAULT_SIM_T_END`, or the last model's value kept.
    Default,
    /// The model's `experiment(StopTime = …)`, as Rumoca read it (2026-12-18).
    Model,
    /// The reader: the slider, a `simulate/<t>` link, or a walk's `t_end`.
    Reader,
}

impl HrwWindow {
    /// The reader set the stop time: a later compile of this model does not change it.
    pub(super) fn choose_stop_time(&mut self, t_end: f64) {
        self.session.t_end = t_end;
        self.t_end_from = StopTimeFrom::Reader;
    }

    /// Where the stop time on the slider came from, for tests.
    pub fn stop_time_from(&self) -> StopTimeFrom {
        self.t_end_from
    }

    /// **A compile arrived: the stop time starts at the model's declared one**, unless
    /// the reader chose one for this model. Before 2026-12-18 the slider ignored the
    /// annotation, and Doug spent a walk on a 2 s run of a model meant to run for 50.
    /// The run still takes the slider's value, which shows where it came from, so the
    /// annotation never silently decides a run (`worker`'s reason for not reading it).
    pub fn take_model_stop_time(&mut self, declared: Option<f64>) {
        if self.t_end_from == StopTimeFrom::Reader {
            return;
        }
        match declared {
            Some(t) => match hrw::links::refuse_stop_time(t) {
                Some(_) => {
                    // The last model's declared stop time does not carry over, labelled as
                    // this model's (sweep, 2026-12-23).
                    if self.t_end_from == StopTimeFrom::Model {
                        self.session.t_end = hrw::worker::DEFAULT_SIM_T_END;
                        self.t_end_from = StopTimeFrom::Default;
                    }
                    let range = hrw::simulation_view::SIM_T_END_RANGE;
                    self.notice = Some(format!(
                        "The model declares experiment(StopTime = {t}), outside the {} to {} s \
                         HRW can run, so the stop time stays at {} s",
                        range.start(),
                        range.end(),
                        self.session.t_end
                    ));
                }
                None => {
                    self.session.t_end = t;
                    self.t_end_from = StopTimeFrom::Model;
                }
            },
            // The last model's annotation does not carry over to one that declares none.
            None if self.t_end_from == StopTimeFrom::Model => {
                self.session.t_end = hrw::worker::DEFAULT_SIM_T_END;
                self.t_end_from = StopTimeFrom::Default;
            }
            None => {}
        }
    }
}
