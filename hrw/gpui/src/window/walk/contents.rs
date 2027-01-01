//! **The Explanations column's contents** (Doug, 2027-01-01): a model's walks, films and pages, grouped
//! by subject in the order suggested for taking them (`hrw::contents`). They fill the column
//! when no walk is open, and cover the open walk when its **Contents** button is pressed; the
//! walk stays open behind them, at its stop.
//!
//! **Topics** (Doug, 2027-01-01) are subjects many plants share. A plant's contents begin with the
//! ones it builds on; the others come last; with no model open they are all there is. A topic opens
//! over the contents, as a page of its own.
//!
//! They replaced a drop-down of titles, which could not say where to start, what belongs
//! together, or what is out of date.

use super::*;
use hrw::contents::{Contents, Entry, Example, Page, Topic};

/// What the contents were read from: each folder and file, and when it last changed.
pub(in crate::window) type ContentsSeen = Vec<(PathBuf, std::time::SystemTime)>;

/// Words in the contents that open something: blue, underlined under the pointer.
fn opens(
    id: impl Into<gpui::ElementId>,
    words: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .cursor_pointer()
        .text_color(rgb(theme::QUOTED))
        .hover(|d| d.underline())
        .child(words.into())
}

impl HrwWindow {
    /// Read the contents of the model on screen again.
    pub(in crate::window) fn read_contents(&mut self, cx: &mut Context<Self>) {
        let bridge = self.bridge_folder();
        self.contents = self.session.compiled.as_ref().map(|compiled| {
            let walks = hrw::walk_writer::written_walks(
                &bridge,
                &compiled.name(),
                self.session.source_text(),
                compiled.unit_key().as_deref(),
            );
            hrw::contents::list(&bridge, &compiled.name(), walks)
        });
        self.topics = hrw::contents::topics(&bridge);
        self.contents_seen = self.what_contents_are_read_from();
        cx.notify();
    }

    fn what_contents_are_read_from(&self) -> ContentsSeen {
        let model = self.session.compiled.as_ref().map(|c| c.name());
        hrw::contents::sources(&self.bridge_folder(), model.as_deref())
            .into_iter()
            .filter_map(|path| {
                let when = std::fs::metadata(&path).ok()?.modified().ok()?;
                Some((path, when))
            })
            .collect()
    }

    /// Whether the contents are what the Explanations column shows.
    fn contents_shown(&self) -> bool {
        self.contents_open || self.walking.is_none()
    }

    /// Read the contents on screen again if a walk or their file has changed since.
    pub(super) fn look_at_contents(&mut self, cx: &mut Context<Self>) {
        if self.contents_shown() && self.contents_seen != self.what_contents_are_read_from() {
            self.read_contents(cx);
        }
    }

    /// Show the contents over the open walk, or the walk again.
    pub fn turn_to_contents(&mut self, open: bool, cx: &mut Context<Self>) {
        self.contents_open = open;
        if open {
            self.read_contents(cx);
        }
        cx.notify();
    }

    /// Show a topic over the contents, or the contents again.
    pub fn turn_to_topic(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        self.topic = name;
        cx.notify();
    }

    /// Open an entry's walk. The one already open is gone back to, at its stop. A topic's walk is
    /// about its example, which opens first if it is not on screen; the way back is to the topic.
    fn choose_walk(&mut self, file: PathBuf, example: Option<&Example>, cx: &mut Context<Self>) {
        let on_screen = |file: &PathBuf| match &self.session.scenario {
            Some(scenario) => scenario == file,
            None => self.session.asked.as_ref() == Some(&Asked::File(file.clone())),
        };
        if let Some(example) = example.filter(|e| !on_screen(&e.file)) {
            let topic = self.topic.clone();
            if example.is_scenario() {
                self.open_scenario(example.file.clone(), cx);
            } else {
                self.open(Asked::File(example.file.clone()), cx);
            }
            self.topic = topic;
            self.open_walk(file, cx);
        } else if self.walking.as_ref().is_some_and(|w| w.file == file) {
            self.turn_to_contents(false, cx);
        } else {
            self.open_walk(file, cx);
        }
    }

    /// The walks listed while the contents are on screen, for tests: `Model: title`.
    pub fn listed_walks(&self) -> Vec<String> {
        self.listed()
            .map(|w| format!("{}: {}", w.kind.label(), w.title))
            .collect()
    }

    /// Their files, in the same order, for tests.
    pub fn listed_walk_files(&self) -> Vec<PathBuf> {
        self.listed().map(|w| w.file.clone()).collect()
    }

    fn listed(&self) -> impl Iterator<Item = &hrw::walk_writer::WrittenWalk> {
        let shown = self.contents.as_ref().filter(|_| self.contents_shown());
        shown
            .into_iter()
            .flat_map(|contents| contents.entries())
            .filter_map(|entry| entry.walk.as_ref())
    }

    /// **The open walk's head**: the way back to Contents, the title, whole however long it is, and
    /// \u{2715}, which closes the walk and deletes nothing.
    pub(super) fn walk_title_row(named: String, cx: &mut Context<Self>) -> gpui::Div {
        // The way back has a line of its own and says where it goes: as one word beside the
        // title, it did not look like a way back (Doug, 2027-01-01).
        let ways_out = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                button("walk-contents", "\u{2190} Back to Contents", true)
                    .tooltip(tip("All the walks, films and pages for this model"))
                    .on_click(cx.listener(|this, _, _, cx| this.turn_to_contents(true, cx))),
            )
            .child(
                // Closing, not deleting (Doug asked, 2026-12-23).
                button("walk-close", "\u{2715}", true)
                    .tooltip(tip("Close this walk (it stays in Contents)"))
                    .on_click(cx.listener(|this, _, _, cx| this.close_walk(cx))),
            );
        div().flex().flex_col().gap_2().child(ways_out).child(
            div()
                .debug_selector(|| "walk-title".into())
                .font_weight(gpui::FontWeight::BOLD)
                .child(named),
        )
    }

    /// A page or a film of an entry, by a name that says what it is.
    fn page_link(&self, page: &Page, at: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let link = page.link();
        opens(("contents-page", at), page.text.clone())
            .debug_selector(move || format!("contents-page:{at}"))
            .tooltip(tip("Opens in VS Code"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.follow_link(&link, cx);
            }))
            .into_any_element()
    }

    /// One entry: its title, its question, and what there is to open.
    fn contents_entry(
        &self,
        entry: &Entry,
        walks: &mut usize,
        pages: &mut usize,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let open = self.walking.as_ref().map(|w| &w.file);
        let is_open = entry.walk.as_ref().is_some_and(|w| open == Some(&w.file));
        // What there is to open, in the order to take it: the film, the walk, the pages.
        let mut parts: Vec<gpui::AnyElement> = Vec::new();
        let mut next_page = |page: &Page, cx: &mut Context<Self>| {
            *pages += 1;
            self.page_link(page, *pages - 1, cx)
        };
        parts.extend(entry.film.as_ref().map(|film| next_page(film, cx)));
        if let Some(walk) = &entry.walk {
            let (file, example) = (walk.file.clone(), entry.example.clone());
            let at = *walks;
            *walks += 1;
            let kind = match walk.kind {
                hrw::walk_writer::WalkKind::CoSimulation => "Walk".to_owned(),
                kind => format!("{} walk", kind.label()),
            };
            let stops = if walk.stops == 1 { "stop" } else { "stops" };
            let words = format!("{kind}, {} {stops}", walk.stops);
            parts.push(
                opens(("contents-walk", at), words)
                    .debug_selector(move || format!("contents-walk:{at}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.choose_walk(file.clone(), example.as_ref(), cx)
                    }))
                    .into_any_element(),
            );
        }
        let pages: Vec<gpui::AnyElement> =
            entry.pages.iter().map(|page| next_page(page, cx)).collect();
        let pages = (!pages.is_empty()).then(|| {
            let word = if pages.len() == 1 { "Page:" } else { "Pages:" };
            div()
                .flex()
                .flex_wrap()
                .gap_x_3()
                .child(weak(word))
                .children(pages)
        });
        let notes = [
            (entry.early, "early version"),
            (is_open, "open now"),
            (
                entry.walk.as_ref().is_some_and(|w| w.draft),
                "draft, not published",
            ),
            (
                entry.walk.as_ref().is_some_and(|w| !w.current),
                "written for an earlier text of the model",
            ),
        ];
        let notes: Vec<&str> = notes.iter().filter(|n| n.0).map(|n| n.1).collect();
        div()
            .flex()
            .flex_col()
            .gap_0p5()
            .child(
                div()
                    .font_weight(gpui::FontWeight::BOLD)
                    // Bright, as what the eye looks for.
                    .text_color(rgb(0xffffff))
                    .child(entry.title.clone()),
            )
            .children(
                entry
                    .asks
                    .clone()
                    .map(|asks| div().text_color(rgb(theme::MUTED)).child(asks)),
            )
            .children(
                (!parts.is_empty()).then(|| div().flex().flex_wrap().gap_x_3().children(parts)),
            )
            .children(pages)
            .children((!notes.is_empty()).then(|| {
                div()
                    .text_size(theme::size(13.0))
                    .text_color(rgb(theme::CODE))
                    .child(notes.join("; "))
            }))
    }

    /// A group's heading, over a line.
    fn group_heading(title: &str) -> gpui::Div {
        div()
            .pb_1()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .text_size(theme::size(13.0))
            .font_weight(gpui::FontWeight::BOLD)
            .text_color(rgb(0xffffff))
            .child(title.to_uppercase())
    }

    /// The groups of a plant or of a topic.
    fn contents_groups(&self, contents: &Contents, cx: &mut Context<Self>) -> Vec<gpui::Div> {
        let (mut walks, mut pages) = (0, 0);
        let mut groups = Vec::new();
        for group in &contents.groups {
            let mut entries = Vec::new();
            for entry in &group.entries {
                entries.push(self.contents_entry(entry, &mut walks, &mut pages, cx));
            }
            groups.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(group.title.as_deref().map(Self::group_heading))
                    .children(entries),
            );
        }
        groups
    }

    /// Topics under a heading, each opened by its title. `None` when there are none.
    fn topic_group(heading: &str, topics: &[&Topic], cx: &mut Context<Self>) -> Option<gpui::Div> {
        let mut entries = Vec::new();
        for topic in topics {
            let name = topic.name.clone();
            let title = topic.contents.title.clone().unwrap_or_else(|| name.clone());
            let selector = format!("contents-topic:{name}");
            let id = SharedString::from(selector.clone());
            let asks = topic.contents.asks.clone();
            entries.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(
                        opens(id, title)
                            .debug_selector(move || selector.clone())
                            .font_weight(gpui::FontWeight::BOLD)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.turn_to_topic(Some(name.clone()), cx)
                            })),
                    )
                    .children(asks.map(|asks| div().text_color(rgb(theme::MUTED)).child(asks))),
            );
        }
        (!entries.is_empty()).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_3()
                .child(Self::group_heading(heading))
                .children(entries)
        })
    }

    /// The contents, or the topic open over them, filling the Explanations column.
    pub(super) fn contents_panel(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let named = |name: &String| self.topics.iter().find(|topic| &topic.name == name);
        let topic = self.topic.as_ref().and_then(named);
        let contents = topic.map(|t| &t.contents).or(self.contents.as_ref());
        let mut groups: Vec<gpui::Div> = Vec::new();
        if topic.is_none() {
            let on = contents.map_or(&[][..], |c| &c.builds_on);
            let first: Vec<&Topic> = on.iter().filter_map(named).collect();
            let others = self.topics.iter().filter(|t| !on.contains(&t.name));
            let others: Vec<&Topic> = others.collect();
            groups.extend(Self::topic_group("Builds on", &first, cx));
            groups.extend(
                contents
                    .into_iter()
                    .flat_map(|c| self.contents_groups(c, cx)),
            );
            let heading = if first.is_empty() {
                "Topics"
            } else {
                "Other topics"
            };
            if contents.is_some_and(|c| c.groups.is_empty()) {
                groups.push(div().child(weak("No walks written for this model yet.")));
            }
            groups.extend(Self::topic_group(heading, &others, cx));
        } else {
            groups.extend(
                contents
                    .into_iter()
                    .flat_map(|c| self.contents_groups(c, cx)),
            );
        }
        let title = contents
            .and_then(|c| c.title.clone())
            .unwrap_or_else(|| "Explanations".to_owned());
        let resume = self.walking.is_some().then(|| {
            button("walk-back", "Resume walk", true)
                .on_click(cx.listener(|this, _, _, cx| this.turn_to_contents(false, cx)))
        });
        // The way back from a topic has a line of its own, as the way back from a walk has.
        let back = topic.map(|_| {
            div().flex().child(
                button("topic-back", "\u{2190} Back to Contents", true)
                    .on_click(cx.listener(|this, _, _, cx| this.turn_to_topic(None, cx))),
            )
        });
        let problem = contents.and_then(|c| c.problem.clone());
        div()
            .id("contents")
            .debug_selector(|| "contents".into())
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(back)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(theme::size(20.0))
                                    .child(title),
                            )
                            .children(resume),
                    )
                    .children(
                        contents
                            .and_then(|c| c.asks.clone())
                            .map(|asks| div().text_color(rgb(theme::MUTED)).child(asks)),
                    ),
            )
            .children(problem.map(|problem| {
                Area::new("contents-problem")
                    .words(problem, cx)
                    .text_color(rgb(theme::ERROR))
            }))
            .when(contents.is_none(), |d| {
                // The column is there before a model is: say what it is for.
                d.child(weak("Open a model to see its own walks, films and pages."))
            })
            .children(groups)
            .into_any_element()
    }
}
