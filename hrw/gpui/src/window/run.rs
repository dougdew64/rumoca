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
                        |this: &mut Self, value| this.session.t_end = value,
                        &self.t_end_slider,
                        cx,
                    ))
                    .child(
                        div()
                            .debug_selector(|| "t-end-value".into())
                            .w(theme::size(44.0))
                            .child(format!("{:.1}", self.session.t_end)),
                    ),
            )
            .child(together().child("tolerance").child(self.dropdown(
                Menu::Tolerance,
                button("tolerance", format!("{tolerance} \u{25be}"), true).tooltip(tip(
                    "Overrides the model, as Rumoca's own --rtol/--atol do. Re-run to apply.",
                )),
                choices,
                cx,
            )))
    }
}
