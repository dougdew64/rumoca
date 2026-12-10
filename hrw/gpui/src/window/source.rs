//! The left panel: the model's source, coloured.

use super::*;

/// One source line, ready to draw: its text, and byte ranges with their colours.
pub type ColouredLine = (SharedString, Vec<(Range<usize>, HighlightStyle)>);

/// The source, prepared once when it changes rather than each time it is drawn.
pub(super) struct PreparedSource {
    of: Arc<Value>,
    lines: Arc<Vec<ColouredLine>>,
    longest: usize,
}

impl HrwWindow {
    pub(super) fn prepare_source(&mut self) {
        let Some(Ok(panel)) = &self.session.source else {
            self.source = None;
            return;
        };
        if self
            .source
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(&s.of, panel))
        {
            return;
        }
        let lines: Vec<ColouredLine> = panel["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, line)| coloured(line.as_str().unwrap_or_default(), &panel["colours"][i]))
            .collect();
        self.source = Some(PreparedSource {
            of: panel.clone(),
            longest: (0..lines.len())
                .max_by_key(|i| lines[*i].0.chars().count())
                .unwrap_or(0),
            lines: Arc::new(lines),
        });
    }

    pub(super) fn source_panel(&self) -> impl IntoElement + use<> {
        let name = match &self.session.source {
            Some(Ok(panel)) => panel["file"].as_str().unwrap_or_default().to_owned(),
            _ => "Source".to_owned(),
        };
        let body = match (&self.session.source, &self.source) {
            (Some(Err(problem)), _) => div()
                .p_3()
                .text_color(rgb(theme::ERROR))
                .child(problem.clone())
                .into_any_element(),
            (_, Some(source)) => {
                let lines = source.lines.clone();
                let mark = self.source_mark;
                uniform_list("source", lines.len(), move |range, _, _| {
                    range
                        .map(|i| source_row(i, &lines[i], mark == Some(i as u32 + 1)))
                        .collect()
                })
                .track_scroll(&self.source_scroll)
                .with_width_from_item(Some(source.longest))
                .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                .size_full()
                .font_family(theme::MONO)
                .text_size(px(14.0))
                .into_any_element()
            }
            _ => div()
                .p_3()
                .text_color(rgb(theme::WEAK))
                .child("No model is open. File \u{2192} Open\u{2026} chooses one.")
                .into_any_element(),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(
                div()
                    .debug_selector(|| "source-name".into())
                    .flex_none()
                    .w_full()
                    .truncate()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .text_color(rgb(theme::WEAK))
                    .child(name),
            )
            .child(
                div()
                    .debug_selector(|| "source-body".into())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(body),
            )
    }
}

fn source_row(i: usize, (text, colours): &ColouredLine, marked: bool) -> gpui::Div {
    div()
        .debug_selector(move || format!("source-line:{}", i + 1))
        .min_w_full()
        .when(marked, |row| row.bg(theme::jump_fill()))
        .flex()
        .gap_3()
        .px_2()
        .whitespace_nowrap()
        .child(
            div()
                .w(px(40.0))
                .flex_none()
                .text_right()
                .text_color(rgb(theme::WEAK))
                .child((i + 1).to_string()),
        )
        .child(
            div()
                .flex_none()
                .child(StyledText::new(text.clone()).with_highlights(colours.clone())),
        )
}

/// A source line and its colours. **The page data counts in UTF-16 units** (it is made
/// for a web page, and JavaScript counts that way); GPUI wants bytes. The three agree
/// only on plain ASCII, so a line with `°` or `é` would be coloured askew without this.
pub fn coloured(text: &str, spans: &Value) -> ColouredLine {
    let byte = |units: u64| {
        let mut seen = 0;
        for (at, c) in text.char_indices() {
            if seen >= units {
                return at;
            }
            seen += c.len_utf16() as u64;
        }
        text.len()
    };
    let colours = spans
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|span| {
            let range = byte(span[0].as_u64()?)..byte(span[1].as_u64()?);
            let colour = theme::token(span[2].as_str()?)?;
            (!range.is_empty()).then(|| {
                (
                    range,
                    HighlightStyle {
                        color: Some(colour.into()),
                        ..Default::default()
                    },
                )
            })
        })
        .collect();
    (text.to_owned().into(), colours)
}
