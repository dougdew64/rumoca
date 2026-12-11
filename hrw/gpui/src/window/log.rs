//! The Log tab: what the compiler reported, as it reported it.

use super::*;

/// One line of the log as drawn. A message of several lines becomes several rows,
/// because the list draws only the rows on screen, and needs them equally high for that.
pub(super) struct LogRow {
    pub(super) level: LogLevel,
    pub(super) text: SharedString,
}

/// The log, as a place text is selected in.
pub(super) const LOG_AREA: &str = "log";

impl HrwWindow {
    /// Turn new log entries into rows, and follow the end of the log unless the reader
    /// has scrolled away from it.
    pub(super) fn take_in_log(&mut self) {
        let new = &self.session.log[self.log_entries_taken.min(self.session.log.len())..];
        if new.is_empty() {
            return;
        }
        let follow = self.log_scroll.is_scrolled_to_end().unwrap_or(true);
        for entry in new {
            let indent = "  ".repeat(entry.depth as usize);
            let mut lead = format!(
                "{:>8.1}ms {} {indent}",
                entry.elapsed_secs * 1000.0,
                level_prefix(entry.level),
            );
            for line in entry.message.split('\n') {
                let text = format!("{lead}{line}");
                let longest = self.log_rows.get(self.log_longest);
                if longest.is_none_or(|row| row.text.len() < text.len()) {
                    self.log_longest = self.log_rows.len();
                }
                self.log_area.push(text.clone().into());
                self.log_rows.push(LogRow {
                    level: entry.level,
                    text: text.into(),
                });
                // A message's later lines sit under its first, without its time.
                lead = " ".repeat(lead.chars().count());
            }
        }
        self.log_entries_taken = self.session.log.len();
        if follow {
            self.log_scroll.scroll_to_bottom();
        }
    }

    /// The log as drawn, one string per row.
    pub fn log_text(&self) -> Vec<String> {
        self.log_rows.iter().map(|r| r.text.to_string()).collect()
    }

    pub(super) fn log_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let tracing = self.session.tracing();
        let toggle = div()
            .id("tracing")
            .debug_selector(|| "button:tracing".into())
            .flex_none()
            .px_3()
            .py_2()
            .cursor_pointer()
            .tooltip(tip(
                "Enable Rumoca\u{2019}s internal tracing (debug-level events from structural \
                 analysis, flatten, DAE construction, solvers). Toggle before compiling a \
                 model to see the trace.",
            ))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.session.set_tracing(!tracing);
                cx.notify();
            }))
            .flex()
            .items_center()
            .gap_2()
            .child(checkbox(tracing))
            .child("Rumoca tracing");
        let rows = if self.log_rows.is_empty() {
            div()
                .p_3()
                .child(weak(match (self.session.compiling, &self.session.asked) {
                    (true, _) => "Waiting for the compiler\u{2026}",
                    (false, None) => "Open a model to see its compilation log.",
                    (false, Some(_)) => "This compile logged nothing.",
                }))
                .into_any_element()
        } else {
            uniform_list(
                "log",
                self.log_rows.len(),
                cx.processor(|this, range: Range<usize>, _, cx| {
                    range
                        .map(|i| {
                            let row = &this.log_rows[i];
                            let marked = this.log_area.marked(i, Vec::new(), cx);
                            let text = StyledText::new(row.text.clone()).with_highlights(marked);
                            this.log_area
                                .holding(i, text.layout().clone())
                                .debug_selector(move || format!("log-row:{i}"))
                                .px_3()
                                .whitespace_nowrap()
                                .text_color(theme::log(row.level))
                                .child(text)
                        })
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.log_scroll)
            .with_width_from_item(Some(self.log_longest))
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .size_full()
            .font_family(theme::MONO)
            .text_size(theme::size(14.0))
            .into_any_element()
        };
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(toggle)
            .child(
                div()
                    .debug_selector(|| "log-body".into())
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .child(rows),
            )
            .into_any_element()
    }
}
