//! The Simulation tab: the run's settings, its summary and its plots.

use super::*;

impl HrwWindow {
    pub(super) fn simulation_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let area = Area::new("page:Simulation");
        let content = match &self.session.run {
            Run::Going => page_of()
                .child(weak("simulating\u{2026}").debug_selector(|| "simulating".into()))
                .into_any_element(),
            Run::None => page_of()
                .child(weak(if self.session.can_simulate() {
                    "Press \u{25b6} to run the model."
                } else {
                    "A model can be run once it has compiled through Solve lowering."
                }))
                .into_any_element(),
            Run::Done(run) => {
                let settings = run["settings"].as_str().map(str::to_owned);
                if let Some(error) = run["error"].as_str() {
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
            .child(content)
            .into_any_element()
    }

    /// Stop time and tolerance. Changing them does not run anything; ▶ does.
    fn run_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
            // The run's walk is asked for beside the run's settings (2026-12-25), which
            // decide the run it will be about.
            .child(self.run_walk_bar(cx).flex_none())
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
