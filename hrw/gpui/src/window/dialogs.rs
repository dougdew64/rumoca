//! The dialogs: Settings, the library's models, *Using HRW* and *About HRW*. One at a
//! time, over the window; Esc, × and a click beside it close it.
//!
//! **How one covers the window.** The window's content is a column of panels. A child that
//! is `absolute` is outside that column: `inset_0` pins it to all four edges, and since it
//! is the last child it is drawn over the others. `occlude` keeps the pointer from reaching
//! what it covers.

use super::*;
use crate::settings::{SCALE, Settings};
use hrw::links::FloatingWindow;
use hrw::models;
use hrw::survey::SurveyRow;

pub(super) struct Dialogs {
    open: Option<FloatingWindow>,
    /// It was opened since the last drawing, so its field is to get the focus.
    just_opened: bool,
    /// The library's filter, and what it lets through.
    pub(super) filter: Entity<TextField>,
    hits: Vec<&'static SurveyRow>,
    count: String,
    scroll: UniformListScrollHandle,
    pub(super) library: Entity<TextField>,
}

impl Dialogs {
    pub(super) fn new(cx: &mut Context<HrwWindow>) -> Self {
        let filter = cx.new(|cx| TextField::new("filter", "filter by name or outcome", cx));
        cx.subscribe(&filter, |this, _, event: &FieldEvent, cx| match event {
            FieldEvent::Changed => this.filter_library(cx),
            // Enter opens the model when the filter has left one.
            FieldEvent::Submitted => {
                if let [only] = this.dialogs.hits[..] {
                    this.open_library_model(&only.name, cx);
                }
            }
        })
        .detach();
        let hint = "a library folder or a .mo file \u{2014} Enter adds it";
        let library = cx.new(|cx| TextField::new("library", hint, cx));
        cx.subscribe(&library, |this, field, event: &FieldEvent, cx| {
            if *event == FieldEvent::Submitted {
                let typed = field.read(cx).text().trim().to_owned();
                this.add_library(PathBuf::from(typed), cx);
                field.update(cx, |field, cx| field.set_text("", cx));
            }
        })
        .detach();
        Self {
            open: None,
            just_opened: false,
            filter,
            hits: Vec::new(),
            count: String::new(),
            scroll: UniformListScrollHandle::new(),
            library,
        }
    }
}

impl HrwWindow {
    /// The dialog on screen.
    pub fn dialog(&self) -> Option<FloatingWindow> {
        self.dialogs.open
    }

    /// Open a dialog, or close the one there is.
    pub fn show_dialog(&mut self, which: Option<FloatingWindow>, cx: &mut Context<Self>) {
        self.dialogs.open = which;
        self.dialogs.just_opened = which.is_some();
        self.menu = None;
        if which == Some(FloatingWindow::OpenLibrary) {
            self.filter_library(cx);
        }
        cx.notify();
    }

    /// Give the keyboard to the dialog just opened.
    pub(super) fn focus_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.dialogs.just_opened) {
            return;
        }
        let focus = match self.dialogs.open {
            Some(FloatingWindow::OpenLibrary) => self.dialogs.filter.focus_handle(cx),
            _ => self.focus.clone(),
        };
        window.focus(&focus, cx);
    }

    pub(super) fn dialog_body(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let which = self.dialogs.open?;
        let (width, body) = match which {
            FloatingWindow::Settings => (620.0, self.settings_body(cx)),
            FloatingWindow::OpenLibrary => (720.0, self.library_body(cx)),
            FloatingWindow::UsingHrw => (620.0, using_hrw()),
            FloatingWindow::About => (460.0, about()),
        };
        let title = div()
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(div().text_lg().child(which.title()))
            .child(
                button("close-dialog", "\u{d7}", true)
                    .tooltip(tip("Close (Esc)"))
                    .on_click(cx.listener(|this, _, _, cx| this.show_dialog(None, cx))),
            );
        let panel = div()
            .debug_selector(move || format!("dialog:{}", which.slug()))
            .w(theme::size(width))
            .max_w_full()
            .max_h_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded_lg()
            .border_1()
            .border_color(rgb(theme::HOVER))
            .bg(rgb(theme::PANEL))
            .shadow_lg()
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.show_dialog(None, cx)))
            .child(title)
            .child(body);
        Some(
            div()
                .debug_selector(|| "behind-dialog".into())
                .absolute()
                .inset_0()
                .occlude()
                .bg(gpui::rgba(0x0000_0099))
                .p_4()
                .flex()
                .items_center()
                .justify_center()
                .child(panel),
        )
    }

    // ---- The library's models ----

    fn filter_library(&mut self, cx: &mut Context<Self>) {
        let filter = self.dialogs.filter.read(cx).text().to_owned();
        (self.dialogs.hits, self.dialogs.count) = models::library_matching(&filter);
        self.dialogs.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// Open a model of the library, by its qualified name.
    pub fn open_library_model(&mut self, name: &str, cx: &mut Context<Self>) {
        self.show_dialog(None, cx);
        self.open(Asked::Library(name.to_owned()), cx);
    }

    fn library_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if models::library().is_empty() {
            return div()
                .p_4()
                .child(weak(models::NO_LIBRARY))
                .into_any_element();
        }
        let rows = cx.processor(|this, range: Range<usize>, _, cx| {
            range.map(|i| this.library_row(i, cx)).collect::<Vec<_>>()
        });
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .h(theme::size(560.0))
            .min_h_0()
            .child(self.dialogs.filter.clone())
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "library-count".into())
                    .text_size(theme::size(13.0))
                    .child(weak(self.dialogs.count.clone())),
            )
            .child(if self.dialogs.hits.is_empty() {
                weak("no match").into_any_element()
            } else {
                // Only the rows on screen are made, so all of them can be listed.
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(
                        uniform_list("library", self.dialogs.hits.len(), rows)
                            .track_scroll(&self.dialogs.scroll)
                            .size_full(),
                    )
                    .into_any_element()
            })
            .into_any_element()
    }

    fn library_row(&self, i: usize, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(row) = self.dialogs.hits.get(i).copied() else {
            return div().into_any_element();
        };
        let on_screen = matches!(&self.session.asked, Some(Asked::Library(n)) if *n == row.name);
        div()
            .id(i)
            .debug_selector(move || format!("library-row:{i}"))
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .px_2()
            .py_0p5()
            .rounded_md()
            .cursor_pointer()
            .when(on_screen, |d| d.bg(rgb(theme::SELECTED)))
            .hover(|d| d.bg(rgb(theme::HOVER)))
            .tooltip(tip(format!(
                "{}\nsurvey outcome: {}",
                row.name, row.outcome
            )))
            .on_click(cx.listener(move |this, _, _, cx| this.open_library_model(&row.name, cx)))
            .child(div().flex_1().min_w_0().truncate().child(row.name.clone()))
            .child(
                weak(row.outcome.clone())
                    .flex_none()
                    .text_size(theme::size(13.0)),
            )
            .into_any_element()
    }

    // ---- Settings ----

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// Show and size the columns as `layout` says, for tests and pictures.
    pub fn set_layout(&mut self, layout: crate::settings::Layout, cx: &mut Context<Self>) {
        self.settings.layout = layout;
        cx.notify();
    }

    /// Keep the settings in this file from now on. The window HRW starts keeps them in
    /// [`Settings::file`]; a test's window keeps them in memory unless it says where.
    pub fn keep_settings_in(&mut self, file: PathBuf) {
        self.settings_file = Some(file);
    }

    /// **Read the settings from `file`, and keep them there from now on.** Returns what to
    /// say when the file could not be read; the defaults are then in use, and the file is
    /// left as it is until the reader changes a setting.
    pub fn read_settings_from(&mut self, file: PathBuf) -> Option<String> {
        let (settings, unreadable) = crate::settings::Settings::read(&file);
        self.settings = settings;
        self.settings_file = Some(file);
        self.settings_unreadable = unreadable.is_some();
        unreadable
    }

    /// Write the settings down, after the reader changed one. In a test's window they are
    /// only kept in memory.
    pub(super) fn keep_settings(&mut self) {
        if let Some(file) = &self.settings_file {
            match self.settings.write(file) {
                // The file holds the reader's settings again.
                Ok(()) => self.settings_unreadable = false,
                Err(problem) => {
                    self.notice = Some(format!("The settings were not saved: {problem}"));
                }
            }
        }
    }

    /// Make the text larger or smaller. `None`: normal.
    /// Change the text size by `by`, as View → Larger text does: for tests.
    pub fn change_scale_for_test(&mut self, by: f64, cx: &mut Context<Self>) {
        self.change_scale(Some(by), cx);
    }

    pub(super) fn change_scale(&mut self, by: Option<f64>, cx: &mut Context<Self>) {
        let scale = by.map_or(1.0, |by| self.settings.scale + by);
        self.settings.set_scale(scale);
        self.keep_settings();
        cx.notify();
    }

    /// Set the text size outright.
    pub fn set_scale(&mut self, scale: f64, cx: &mut Context<Self>) {
        self.settings.set_scale(scale);
        cx.notify();
    }

    fn add_library(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if root.as_os_str().is_empty() || self.settings.libraries.contains(&root) {
            return;
        }
        self.settings.libraries.push(root);
        self.keep_settings();
        cx.notify();
    }

    /// Ask the desktop for a folder, and give it to `then`.
    fn choose_folder(
        &mut self,
        prompt: &'static str,
        then: fn(&mut Self, PathBuf, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(prompt.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(answer) = chosen.await else { return };
            let _ = this.update(cx, |this, cx| match answer {
                Ok(paths) => {
                    if let Some(path) = paths.into_iter().flatten().next() {
                        then(this, path, cx);
                    }
                }
                Err(problem) => {
                    this.notice = Some(format!("No folder chooser: {problem}"));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn settings_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let scale = self.settings.scale;
        let heading = |text: &'static str| div().pt_2().text_size(theme::size(16.0)).child(text);
        let small = |text: String| div().text_size(theme::size(13.0)).child(weak(text));
        let row = || div().flex().items_center().gap_2().w_full();
        let step = |id, label, by: f64, can: bool, cx: &mut Context<Self>| {
            button(id, label, can).when(can, |b| {
                b.on_click(cx.listener(move |this, _, _, cx| this.change_scale(Some(by), cx)))
            })
        };
        let text = row()
            .child(step("smaller", "\u{2212}", -0.05, scale > SCALE.0, cx))
            .child(
                div()
                    .debug_selector(|| "scale".into())
                    .w(theme::size(56.0))
                    .flex_none()
                    .text_center()
                    .child(format!("{:.0} %", scale * 100.0)),
            )
            .child(step("larger", "+", 0.05, scale < SCALE.1, cx))
            .child(
                button("normal-size", "Normal", scale != 1.0)
                    .on_click(cx.listener(|this, _, _, cx| this.change_scale(None, cx))),
            )
            .child(small("Ctrl+\u{2212}, Ctrl++, Ctrl+0".to_owned()));
        let libraries = self.settings.libraries.iter().enumerate().map(|(i, root)| {
            let shown = root.to_string_lossy().into_owned();
            row()
                .child(
                    div()
                        .id(("root", i))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_family(theme::MONO)
                        .text_size(theme::size(13.0))
                        .tooltip(tip(shown.clone()))
                        .child(shown),
                )
                .child(
                    crate::widgets::small_button(("remove-root", i), "\u{d7}")
                        .tooltip(tip("Leave this one out"))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.settings.libraries.remove(i);
                            this.keep_settings();
                            cx.notify();
                        })),
                )
        });
        let can_load = !self.session.loading_libraries;
        div()
            .id("settings")
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .min_h_0()
            .overflow_y_scroll()
            .child(heading("Text size"))
            .child(text)
            .child(heading("Modelica libraries"))
            .children(libraries)
            .child(
                row()
                    .child(div().flex_1().min_w_0().child(self.dialogs.library.clone()))
                    .child(
                        button("choose-library", "Choose\u{2026}", true).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.choose_folder("A Modelica library", Self::add_library, cx);
                            },
                        )),
                    ),
            )
            .child(
                row()
                    .child(button("load-libraries", "Load libraries", can_load).when(
                        can_load,
                        |b| {
                            b.on_click(cx.listener(|this, _, _, cx| {
                                let roots = this.settings.libraries.clone();
                                this.session.load_libraries(roots);
                                cx.notify();
                            }))
                        },
                    ))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(small(self.session.libraries.clone())),
                    ),
            )
            .child(small(
                "A model that is open keeps the libraries it was compiled with until it is \
                 reloaded (Ctrl+R)."
                    .to_owned(),
            ))
            .into_any_element()
    }
}

fn about() -> gpui::AnyElement {
    div()
        .p_4()
        .flex()
        .flex_col()
        .gap_2()
        .child("An instrument for studying the Rumoca Modelica compiler.")
        .children(hrw::versions())
        .child(weak(
            "Rumoca is linked as a library. It compiles and simulates on a thread of its own.",
        ))
        .into_any_element()
}

/// What each part of *Using HRW* is about, and its text.
const USING_HRW: [(&str, &str); 8] = [
    (
        "Look",
        "Open a model (File \u{2192} Open\u{2026}) and choose a tab: Source, which says what the \
         model is for and holds its Modelica text, or a stage. Each opens on its \
         Summary; the sub-tabs show the same stage in other ways, and Tree holds everything \
         Rumoca\u{2019}s result has in it. Colours on the stage tabs say how the stage went.",
    ),
    (
        "Find a variable",
        "Click in Find variable and choose a name, or click one in the source. It is marked everywhere, \
         each stage tab shows how often it occurs there, and \u{2190} and \u{2192} (F3) go \
         through the places. Right-click a name in the source to follow it, point at it, \
         or add any instance of it to the plot.",
    ),
    (
        "Ask Claude",
        "Type a question in the box in the left column and press Enter. Claude gets it with what \
         was on screen, and with what you pointed at: a tree row or a matrix cell you clicked, \
         selected text or a plotted curve you right-clicked, or a stretch of time you \
         dragged across a plot with Shift held, which takes the nearest curve. The answer comes above the box and in VS Code. \
         Click what a question was asked about to go back there. If Claude is not listening, \
         type ? in the VS Code chat.",
    ),
    (
        "Explanations",
        "The middle column has this model\u{2019}s walks, films and pages. Contents lists them, and Back to Contents, above a walk, returns to it; \
         a film or a page opens in VS Code. View \u{2192} Explanations shows or hides the column. A \
         new walk is written from the button beside what it is about: the Source tab, Parse\u{2019}s Summary, \
         or a run on the Simulation tab. A model walk opens by itself when the model is opened. \u{25c0} \
         and \u{25b6} step through a walk, and its links light what it talks about.",
    ),
    (
        "See what a stage changed",
        "In the Tree of Resolve and of Typecheck, a green value is one that stage filled in or \
         changed. HRW has no view that compares two stages. Ask Claude instead, who can read \
         every stage\u{2019}s whole result: for example, \u{201c}What did Typecheck change from \
         Instantiate?\u{201d}",
    ),
    (
        "Replay an algorithm",
        "The sub-tabs with \u{25b6} play the steps Rumoca took while it compiled this model: \
         play them, or step with Back and Step.",
    ),
    (
        "Debug",
        "Start HRW from VS Code\u{2019}s debugger. A \u{23fa} link in a walk sets a breakpoint \
         in Rumoca, and the next compile or run stops there. For the place where a field is \
         set, right-click its tree row and choose Show this being set.",
    ),
    (
        "Pictures",
        "In a matrix or a graph, drag to move, scroll to zoom, and double-click to see it \
         whole. Plots work the same way. Their legend lists the curves on the plot; \
         beneath the plot, add one from the variables, grouped by the model's parts, \
         filtered by name, or from Start here. In a plot, a sideways scroll (or Shift with \
         the wheel) moves through time, and Ctrl with the wheel zooms time alone, keeping \
         the height.",
    ),
];

fn using_hrw() -> gpui::AnyElement {
    div()
        .id("using-hrw")
        .p_4()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_3()
        .children(USING_HRW.map(|(heading, text)| {
            div()
                .flex_none()
                .child(div().text_size(theme::size(16.0)).child(heading))
                .child(div().text_size(theme::size(14.0)).child(text))
        }))
        .into_any_element()
}
