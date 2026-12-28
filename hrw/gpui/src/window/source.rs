//! The source's column, the middle one: the model's source. It is coloured, the names of the model's variables
//! can be clicked to follow them, the followed one is marked, and a line the compiler
//! blames is numbered in red.

use super::*;
use gpui::{FontWeight, InteractiveText, combine_highlights};
use hrw::compiled::Compiled;
use hrw::finding::{mention_hover, source_count_label};
use hrw::source_mentions::{PlacedMention, SOURCE_COUNT_HOVER, place};
use hrw::source_view::SourceHighlight;

/// The source, as a place text is selected in.
pub(super) const SOURCE_AREA: &str = "source";

/// **The name a right click in the source landed on**: its text as written, the variable
/// a left click follows, and every instance the name can mean on its line. While the
/// selection is this name, the selection's menu offers Follow and Add to plot.
#[derive(Debug, Clone, PartialEq)]
pub struct IdentifierMenu {
    pub word: String,
    pub name: String,
    pub instances: Vec<String>,
    /// Where the name was right-clicked: its line, and its first and last byte. The menu
    /// offers the name's entries only while exactly that is selected, never for the same
    /// word selected somewhere else later (sweep, 2026-12-23).
    pub at: (usize, Range<usize>),
}

/// A line's text, and byte ranges with their colours.
pub type ColouredLine = (SharedString, Vec<(Range<usize>, HighlightStyle)>);

/// One source line, ready to draw.
struct SourceLine {
    text: SharedString,
    colours: Vec<(Range<usize>, HighlightStyle)>,
    /// The names that are variables of the model, and which variable each is.
    variables: Vec<(Range<usize>, String)>,
    /// For each of `variables`, every variable that name can mean on this line: the
    /// instances of its declaration (`IdentifierIndex::instances_at`).
    instances: Vec<Vec<String>>,
    /// Why the compiler blames this line, if it does.
    blamed: Option<String>,
}

/// The source, prepared once when it changes rather than each time it is drawn.
pub(super) struct PreparedSource {
    /// What it was prepared from, to notice when that is replaced.
    of: Arc<Value>,
    compiled: Option<Arc<Compiled>>,
    lines: Arc<Vec<SourceLine>>,
    /// The same lines, to select in.
    area: Area,
    longest: usize,
    /// Where the followed variable is mentioned.
    mentions: Arc<Vec<PlacedMention>>,
}

fn same<T>(a: &Option<Arc<T>>, b: &Option<Arc<T>>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        (None, None) => true,
        _ => false,
    }
}

impl HrwWindow {
    pub(super) fn prepare_source(&mut self) {
        let Some(Ok(panel)) = &self.session.source else {
            self.source = None;
            return;
        };
        let compiled = &self.session.compiled;
        if self
            .source
            .as_ref()
            .is_some_and(|s| Arc::ptr_eq(&s.of, panel) && same(&s.compiled, compiled))
        {
            return;
        }
        let identifiers = compiled.as_ref().and_then(|c| c.trees.identifiers());
        let words = self.session.source_text().map(SourceHighlight::lexed);
        let blamed = compiled
            .as_ref()
            .map(|c| hrw::error_blocks::blamed_lines(&c.stages))
            .unwrap_or_default();
        let lines: Vec<SourceLine> = panel["lines"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(i, line)| {
                let line = line.as_str().unwrap_or_default();
                let (text, colours) = coloured(line, &panel["colours"][i]);
                let number = i as u32 + 1;
                let variables = match (identifiers, &words) {
                    (Some(known), Some(words)) => known
                        .clickable_spans(number, line, words.line(i))
                        .into_iter()
                        .map(|(start, end, name)| (start..end, name))
                        .collect(),
                    _ => Vec::new(),
                };
                let instances = match (identifiers, &words) {
                    (Some(known), Some(words)) => {
                        let tokens = words.line(i);
                        variables
                            .iter()
                            .map(|(range, _)| {
                                tokens
                                    .iter()
                                    .position(|t| t.start == range.start)
                                    .map(|k| known.instances_at(number, line, tokens, k))
                                    .unwrap_or_default()
                            })
                            .collect()
                    }
                    _ => Vec::new(),
                };
                let blamed = blamed.iter().find(|(line, _)| *line == number);
                SourceLine {
                    text,
                    colours,
                    variables,
                    instances,
                    blamed: blamed.map(|(_, why)| why.clone()),
                }
            })
            .collect();
        self.source = Some(PreparedSource {
            of: panel.clone(),
            compiled: compiled.clone(),
            longest: (0..lines.len())
                .max_by_key(|i| lines[*i].text.chars().count())
                .unwrap_or(0),
            area: Area::of(SOURCE_AREA, lines.iter().map(|line| line.text.clone())),
            lines: Arc::new(lines),
            mentions: Arc::default(),
        });
        self.prepare_mentions();
    }

    /// The source, as a place text is selected in.
    pub fn source_area(&self) -> Option<Area> {
        self.source.as_ref().map(|source| source.area.clone())
    }

    /// Place the followed variable's mentions on their lines.
    pub(super) fn prepare_mentions(&mut self) {
        let placed = match self.session.source_text() {
            Some(text) if self.followed().is_some() => place(text, &self.find.state.source),
            _ => Vec::new(),
        };
        if let Some(source) = &mut self.source {
            source.mentions = Arc::new(placed);
        }
    }

    pub(super) fn source_panel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let name = match &self.session.source {
            Some(Ok(panel)) => panel["file"].as_str().unwrap_or_default().to_owned(),
            _ => "Source".to_owned(),
        };
        let body = match (&self.session.source, &self.source) {
            _ if self.left_tab == LeftTab::Purpose => self.purpose_body(),
            _ if self.left_tab == LeftTab::Chat => self.chat_body(cx),
            (Some(Err(problem)), _) => div()
                .p_3()
                .text_color(rgb(theme::ERROR))
                .child(problem.clone())
                .into_any_element(),
            (_, Some(source)) => uniform_list(
                "source",
                source.lines.len(),
                cx.processor(|this, range: Range<usize>, _, cx| {
                    range.map(|i| this.source_row(i, cx)).collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.source_scroll)
            .with_width_from_item(Some(source.longest))
            .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
            .size_full()
            .font_family(theme::MONO)
            .text_size(theme::size(14.0))
            .into_any_element(),
            _ => div()
                .p_3()
                .text_color(rgb(theme::WEAK))
                .debug_selector(|| "no-source".into())
                .child(match &self.session.asked {
                    // A library model has no file of its own: the compiler says which
                    // file declares it.
                    Some(Asked::Library(name)) if self.session.compiling => {
                        format!("{name}\u{2019}s source arrives with its compile\u{2026}")
                    }
                    Some(_) => "The compiler gave no source for this model.".to_owned(),
                    None => "No model is open. File \u{2192} Open\u{2026} chooses one.".to_owned(),
                })
                .into_any_element(),
        };
        let state = &self.find.state;
        // Named as the box names it: the variable, or the shared name and how many.
        let label = state.label();
        let found = label.as_deref().filter(|_| state.source_known).map(|name| {
            div()
                .id("found-in-source")
                .debug_selector(|| "found-in-source".into())
                .min_w_0()
                .truncate()
                .text_color(theme::followed())
                .tooltip(tip(SOURCE_COUNT_HOVER))
                .child(source_count_label(name, &state.source))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(self.left_tabs(cx).px_2().pt_1())
            .children((self.left_tab == LeftTab::Source).then(|| {
                div()
                    .debug_selector(|| "source-name".into())
                    .flex_none()
                    .w_full()
                    .flex()
                    .gap_3()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .px_3()
                    .py_1()
                    .border_b_1()
                    .border_color(rgb(theme::LINE))
                    .child(weak(name).flex_none())
                    // A model opened from a scenario says so: its run is the scenario's.
                    .children(self.session.scenario.as_ref().map(|scenario| {
                        let file = scenario
                            .file_name()
                            .map(|f| f.to_string_lossy().into_owned())
                            .unwrap_or_default();
                        weak(format!("from {file}"))
                            .flex_none()
                            .debug_selector(|| "source-scenario".into())
                    }))
                    .children(self.model_chooser(cx))
                    .children(found)
            }))
            // The model walk is asked for where the model is read (2026-12-25).
            .children(
                (self.left_tab == LeftTab::Source && self.session.asked.is_some()).then(|| {
                    self.model_walk_bar(cx)
                        .flex_none()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(rgb(theme::LINE))
                }),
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

    /// **The model chooser** (2026-12-25), beside the file's name when the file declares
    /// more than one model: *Model*, then the model compiled, which a click opens a list
    /// beneath of the file's models, as Rumoca lists them. When Rumoca cannot infer which
    /// model the file means, nothing is compiled and the button says *Choose a model*.
    fn model_chooser(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let choice = self.session.model_choice()?;
        let named = self.model_chooser_label()?;
        let button = div()
            .id("model-chooser")
            .debug_selector(|| "model-chooser".into())
            .relative()
            .flex()
            .gap_1()
            .px_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(theme::LINE))
            .cursor_pointer()
            .hover(|d| d.bg(rgb(theme::SELECTED)))
            .font_weight(FontWeight::BOLD)
            .child(named)
            .child("\u{25be}")
            .child(super::menus::record_bounds(self.model_chooser_at.clone()))
            .on_click(cx.listener(|this, _, _, cx| {
                this.model_choices_open = !this.model_choices_open;
                cx.notify();
            }));
        let list = self.model_choices_open.then(|| {
            let mut rows: Vec<gpui::AnyElement> = Vec::new();
            for (i, model) in choice.candidates.iter().enumerate() {
                let chosen = model.clone();
                // The one Rumoca infers is marked, so the reader sees what it would pick.
                let label = if choice.inferred.as_deref() == Some(model.as_str()) {
                    format!("{model} (inferred)")
                } else {
                    model.clone()
                };
                let row = div()
                    .id(("model-choice", i))
                    .debug_selector(move || format!("model-choice:{i}"))
                    .px_3()
                    .py_0p5()
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(theme::SELECTED)))
                    .on_click(
                        cx.listener(move |this, _, _, cx| this.choose_model(chosen.clone(), cx)),
                    )
                    .child(label);
                rows.push(row.into_any_element());
            }
            let list = menu_box("model-list")
                .mt_1()
                .text_size(theme::size(14.0))
                // A press outside closes the list, unless it is on the chooser, whose
                // click then closes it.
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if !this.model_chooser_at.get().contains(&event.position) {
                        this.model_choices_open = false;
                        cx.notify();
                    }
                }))
                .children(rows);
            gpui::deferred(gpui::anchored().snap_to_window().child(list))
        });
        Some(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .child("Model")
                .child(div().child(button).children(list))
                .into_any_element(),
        )
    }

    /// What the model chooser's button says: the model compiled, or *Choose a model* when
    /// Rumoca could not infer one. `None` when the file offers no choice.
    pub fn model_chooser_label(&self) -> Option<String> {
        self.session.model_choice()?;
        let compiled = self.session.compiled.as_ref().and_then(|c| c.model.clone());
        Some(compiled.unwrap_or_else(|| "Choose a model".to_owned()))
    }

    /// The model chooser's entries while its list is open, for tests.
    pub fn model_choice_labels(&self) -> Option<Vec<String>> {
        let choice = self.session.model_choice()?;
        self.model_choices_open.then(|| choice.candidates.clone())
    }

    fn source_row(&self, i: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(source) = &self.source else {
            return div().into_any_element();
        };
        let line = &source.lines[i];
        let number = i as u32 + 1;

        // Three layers of styling on one piece of text: its colours, an underline under
        // each variable, and a wash behind the followed one.
        let underlined = line.variables.iter().map(|(range, _)| {
            let underline = gpui::UnderlineStyle {
                thickness: px(1.0),
                color: Some(rgb(theme::WEAK).into()),
                wavy: false,
            };
            let style = HighlightStyle {
                underline: Some(underline),
                ..Default::default()
            };
            (range.clone(), style)
        });
        let mentions: Vec<&PlacedMention> = source
            .mentions
            .iter()
            .filter(|m| m.line == number)
            .collect();
        let washed = mentions.iter().map(|m| {
            let mut wash = theme::tracked_fill();
            // Fainter where it names a component the variable belongs to.
            wash.a *= if m.via.is_some() { 1.0 } else { 2.2 };
            let style = HighlightStyle {
                background_color: Some(wash.into()),
                font_weight: m.via.is_none().then_some(FontWeight::BOLD),
                ..Default::default()
            };
            (m.start_byte..m.end_byte, style)
        });
        let styled: Vec<_> = combine_highlights(line.colours.clone(), underlined).collect();
        let styled: Vec<_> = combine_highlights(styled, washed).collect();

        let (ranges, names): (Vec<_>, Vec<_>) = line.variables.iter().cloned().unzip();
        let hovers: Vec<(Range<usize>, String)> = mentions
            .iter()
            .map(|m| {
                // The label, not the first instance: with several followed, a mention may
                // be any of them.
                let name = self.find.state.label().unwrap_or_default();
                let range = m.start_byte..m.end_byte;
                (range, mention_hover(&name, m.via.as_deref()))
            })
            .chain(line.variables.iter().enumerate().map(|(k, (range, name))| {
                let text = match line.instances.get(k).map(Vec::len) {
                    Some(n) if n > 1 => format!(
                        "Click to follow all {n} instances through every stage; right-click \
                         for more"
                    ),
                    _ => {
                        format!("Click to follow {name} through every stage; right-click for more")
                    }
                };
                (range.clone(), text)
            }))
            .collect();
        let this = cx.entity();
        let styled = source.area.marked(i, styled, cx);
        let text = StyledText::new(line.text.clone()).with_highlights(styled);
        let holding = source.area.holding(i, text.layout().clone());
        // **A right click on a variable's name** selects the name and opens the selection's
        // menu with the name's own entries (`identifier_menu`): Follow, and Add to plot for
        // each instance. Heard here, inside the selection's box, so it is heard first, and
        // it stops there; a right click anywhere else is the selection's as before.
        let right = {
            let layout = text.layout().clone();
            let area = source.area.clone();
            let this = cx.entity();
            let spans: Vec<(Range<usize>, String, Vec<String>)> = line
                .variables
                .iter()
                .enumerate()
                .map(|(k, (range, name))| {
                    // Every name has its instances (`SourceLine::instances`, one per name).
                    let all = line.instances.get(k).cloned().unwrap_or_default();
                    (range.clone(), name.clone(), all)
                })
                .collect();
            let words = line.text.clone();
            move |event: &MouseDownEvent, _: &mut Window, cx: &mut App| {
                let at = match layout.index_for_position(event.position) {
                    Ok(at) | Err(at) => at,
                };
                let Some((range, name, all)) = spans
                    .iter()
                    .find(|(range, _, _)| range.start <= at && at < range.end)
                else {
                    return;
                };
                let menu = IdentifierMenu {
                    word: words[range.clone()].to_owned(),
                    name: name.clone(),
                    instances: all.clone(),
                    at: (i, range.clone()),
                };
                this.update(cx, |this, cx| {
                    this.identifier_menu = Some(menu);
                    this.plot_submenu_open = false;
                    cx.notify();
                });
                Selection::select(&area, (i, range.start), (i, range.end), cx);
                Selection::open_menu(event.position, cx);
                cx.stop_propagation();
            }
        };
        // What a left click follows: every instance the name can mean on this line, so a
        // declaration with six instances follows all six (Doug, 2026-12-23), or the name
        // alone where the line's instances are not known.
        let follows: Vec<Vec<String>> = names
            .iter()
            .enumerate()
            .map(|(k, name)| match line.instances.get(k) {
                Some(all) if !all.is_empty() => all.clone(),
                _ => vec![name.clone()],
            })
            .collect();
        let text = InteractiveText::new(("source-text", i), text)
            .on_click(ranges, move |clicked, _, cx| {
                // The end of a drag is not a click.
                if Selection::text(cx).is_empty() {
                    let names = follows[clicked].clone();
                    this.update(cx, |this, cx| this.toggle_follow_all(&names, cx));
                }
            })
            .tooltip(move |at, window, cx| {
                let (_, text) = hovers.iter().find(|(range, _)| range.contains(&at))?;
                Some(tip(text.clone())(window, cx))
            });

        let blamed = line.blamed.clone();
        // A line number that leads into the view on screen, and what it would show there.
        let links = self.view_on_screen().map(|view| view.source_links(cx));
        let link = links.and_then(|l| l.into_iter().find(|(line, _)| *line == number));
        let lit = self.lit_lines().contains(&number);
        div()
            .debug_selector(move || format!("source-line:{number}"))
            .min_w_full()
            .when(lit || self.source_mark == Some(number), |row| {
                row.bg(theme::jump_fill())
            })
            .flex()
            .gap_3()
            .px_2()
            .whitespace_nowrap()
            .child(
                div()
                    .id(("line-number", i))
                    .w(theme::size(40.0))
                    .flex_none()
                    .text_right()
                    .debug_selector(move || format!("line-number:{number}"))
                    .text_color(rgb(match (&blamed, &link) {
                        (Some(_), _) => theme::ERROR,
                        (None, Some(_)) => theme::QUOTED,
                        (None, None) => theme::WEAK,
                    }))
                    .when(link.is_some(), |n| {
                        n.cursor_pointer()
                            .hover(|n| n.underline())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                // Cleared first: the view lights its own lines in answer.
                                this.source_mark = None;
                                let key = (this.stage, this.view(this.stage));
                                if let Some(view) = this.drawn.get(&key) {
                                    view.open_source_line(number, cx);
                                }
                            }))
                    })
                    .when_some(blamed.or(link.map(|(_, title)| title)), |n, why| {
                        n.tooltip(tip(why))
                    })
                    .child(number.to_string()),
            )
            .child(
                holding
                    .flex_none()
                    .child(div().on_mouse_down(MouseButton::Right, right).child(text)),
            )
            .into_any_element()
    }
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
