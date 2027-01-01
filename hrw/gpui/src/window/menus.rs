//! The menu bar and its drop-downs.

use super::*;
use hrw::links::FloatingWindow;

/// A recent entry as File → Open Recent names it: a file's name with its folder's
/// (`Night.mo — models`, `rumoca-scenario.toml — tank-level`), so two files of one name can
/// be told apart; a library model's qualified name.
pub fn recent_label(recent: &Recent) -> String {
    let path = match recent {
        Recent::Model(Asked::Library(name)) => return name.clone(),
        Recent::Model(Asked::File(path)) | Recent::Scenario(path) => path,
    };
    let words = |part: &std::ffi::OsStr| part.to_string_lossy().into_owned();
    let name = path.file_name().map(words).unwrap_or_default();
    match path.parent().and_then(|p| p.file_name()).map(words) {
        Some(folder) => format!("{name} \u{2014} {folder}"),
        None => name,
    }
}

/// **Where something was drawn, kept for the next frame.** `Rc<Cell<…>>` is a shared,
/// changeable box (≈ a `std::shared_ptr` to a value the drawing code may overwrite): the
/// element writes its bounds into it as it is drawn, and the window reads them later, so
/// they are always one frame old.
pub(super) type DrawnAt = std::rc::Rc<std::cell::Cell<gpui::Bounds<gpui::Pixels>>>;

/// **An invisible box that writes down where it was drawn**: laid over its parent
/// (`absolute`, `inset_0`; the parent must be `relative`), and a `canvas` whose `prepaint`
/// is told its bounds, which it keeps in `at`. The next drawing reads them; a submenu needs
/// them to open beside its item, and a toggle button to tell its own press from one
/// outside its drop-down.
pub(super) fn record_bounds(at: DrawnAt) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .child(gpui::canvas(move |bounds, _, _| at.set(bounds), |_, _, _, _| {}).size_full())
}

impl HrwWindow {
    /// A button that opens a drop-down under itself. `beside` is a submenu drawn to the
    /// drop-down's right, its top that far below the drop-down's: one row holds both,
    /// so a click in either is inside and only a click outside both closes them.
    pub(super) fn dropdown(
        &self,
        menu: Menu,
        button: gpui::Stateful<gpui::Div>,
        entries: Vec<gpui::AnyElement>,
        beside: Option<(gpui::AnyElement, gpui::Pixels)>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let open = self.menu == Some(menu);
        // The title opens its menu, or closes it when it is open. A press on it is not a
        // press outside the drop-down (`menu_title_at`): that closed the menu, and the
        // click then opened it again (sweep, 2026-12-23).
        let trigger = button
            .relative()
            .when(open, |b| b.child(record_bounds(self.menu_title_at.clone())))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.menu = if this.menu == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
                this.recent_open = false;
                cx.notify();
            }));
        let menu_at = self.menu_at.clone();
        div().child(trigger).when(open, |d| {
            // `deferred` draws it after, and so above, everything else; `anchored`
            // keeps it inside the window.
            d.child(gpui::deferred(
                gpui::anchored().snap_to_window().child(
                    div()
                        .flex()
                        .items_start()
                        .mt_1()
                        .on_mouse_down_out(cx.listener(
                            |this, event: &gpui::MouseDownEvent, _, cx| {
                                if this.menu_title_at.get().contains(&event.position) {
                                    return;
                                }
                                this.menu = None;
                                this.recent_open = false;
                                cx.notify();
                            },
                        ))
                        .child(
                            menu_box("menu")
                                .relative()
                                .child(record_bounds(menu_at))
                                .children(entries),
                        )
                        .children(beside.map(|(submenu, drop)| div().mt(drop).child(submenu))),
                ),
            ))
        })
    }

    /// An entry that does `act` and closes the menu; disabled when `enabled` is false.
    /// The pointer on it closes the Open Recent submenu, as on any desktop's menus.
    fn entry(
        id: &'static str,
        label: impl Into<SharedString>,
        keys: Option<&'static str>,
        enabled: bool,
        act: fn(&mut Self, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        menu_item(id, label, keys, enabled)
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if *hovered && this.recent_open {
                    this.recent_open = false;
                    cx.notify();
                }
            }))
            .when(enabled, |item| {
                item.on_click(cx.listener(move |this, _, window, cx| {
                    this.menu = None;
                    act(this, window, cx);
                    cx.notify();
                }))
            })
            .into_any_element()
    }

    /// **File → Open Recent ▸**: the item that opens the submenu, when the pointer reaches
    /// it or it is clicked. Where it was drawn is kept, so the submenu opens level with it.
    fn recent_item(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        menu_item("open-recent", "Open Recent", Some("\u{25b8}"), true)
            .relative()
            .when(self.recent_open, |item| item.bg(rgb(theme::SELECTED)))
            .child(record_bounds(self.recent_item_at.clone()))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if *hovered && !this.recent_open {
                    this.recent_open = true;
                    cx.notify();
                }
            }))
            // A click opens it, never closes it: the pointer has always just opened it
            // on its way to the click (sweep, 2026-12-23: a click closed what it opened).
            .on_click(cx.listener(|this, _, _, cx| {
                this.recent_open = true;
                cx.notify();
            }))
            .into_any_element()
    }

    /// **The Open Recent submenu**: the models and scenarios opened most recently (`Settings::recent`),
    /// the latest first, each opened again by a click. A file no longer there is shown,
    /// greyed, rather than dropped without a word. An entry can't be made with
    /// [`Self::entry`], whose action is a plain function: each of these carries its own
    /// model, so its action is a closure that captures it (`move`). With its top's offset
    /// below the File menu's, which puts it level with its item.
    fn recent_submenu(&self, cx: &mut Context<Self>) -> (gpui::AnyElement, gpui::Pixels) {
        // GPUI wants each element's id to live as long as the program.
        const IDS: [&str; crate::settings::RECENT_KEPT] =
            ["recent-0", "recent-1", "recent-2", "recent-3", "recent-4"];
        let mut entries = Vec::new();
        if self.settings.recent.is_empty() {
            entries.push(
                menu_item("recent-none", "Nothing opened yet", None, false).into_any_element(),
            );
        }
        for (id, recent) in IDS.iter().zip(&self.settings.recent) {
            // A library model has no file of its own to be missing.
            let (there, about) = match recent {
                Recent::Model(Asked::Library(name)) => {
                    (true, format!("{name}, from a loaded library"))
                }
                Recent::Model(Asked::File(path)) | Recent::Scenario(path) if path.exists() => {
                    (true, path.display().to_string())
                }
                Recent::Model(Asked::File(path)) | Recent::Scenario(path) => {
                    (false, format!("{} is no longer there", path.display()))
                }
            };
            let recent = recent.clone();
            entries.push(
                menu_item(id, recent_label(&recent), None, there)
                    .tooltip(tip(about))
                    .when(there, |item| {
                        item.on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.recent_open = false;
                            match recent.clone() {
                                Recent::Model(asked) => this.open(asked, cx),
                                Recent::Scenario(file) => this.open_scenario(file, cx),
                            }
                        }))
                    })
                    .into_any_element(),
            );
        }
        // The item's top below the menu's, less the submenu's own top padding, so its
        // first entry lines up with the item. Zero before either was drawn.
        let drop =
            (self.recent_item_at.get().top() - self.menu_at.get().top() - px(4.0)).max(px(0.0));
        (
            menu_box("menu-recent").children(entries).into_any_element(),
            drop,
        )
    }

    pub(super) fn menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let can_reload = self.can_reload();
        let mut file = vec![
            Self::entry(
                "open",
                "Open\u{2026}",
                Some("Ctrl+O"),
                true,
                |this, _, cx| this.choose_file(cx),
                cx,
            ),
            Self::entry(
                "open-library",
                "Open library model\u{2026}",
                None,
                true,
                |this, _, cx| this.show_dialog(Some(FloatingWindow::OpenLibrary), cx),
                cx,
            ),
            // A scenario names its model, and its run is a co-simulation
            // (`docs/cosimulation-plan.md`).
            Self::entry(
                "open-scenario",
                "Open scenario\u{2026}",
                None,
                true,
                |this, _, cx| this.choose_scenario(cx),
                cx,
            ),
        ];
        file.push(self.recent_item(cx));
        file.push(Self::entry(
            "reload",
            "Reload",
            Some("Ctrl+R"),
            can_reload,
            |this, _, cx| this.reload(cx),
            cx,
        ));
        file.push(Self::entry(
            "point-at-model",
            "Point at this model",
            None,
            self.session.compiled.is_some() && !self.session.compiling,
            |this, _, cx| this.point_at(hrw::asking::PointKind::File, None, cx),
            cx,
        ));
        file.push(Self::entry(
            "export-report",
            "Export report",
            None,
            self.session.compiled.is_some() && !self.session.compiling,
            |this, _, cx| this.export_report(cx),
            cx,
        ));
        file.push(Self::entry(
            "settings",
            "Settings\u{2026}",
            None,
            true,
            |this, _, cx| this.show_dialog(Some(FloatingWindow::Settings), cx),
            cx,
        ));
        file.push(Self::entry(
            "quit",
            "Quit",
            Some("Ctrl+Q"),
            true,
            |_, _, cx| cx.quit(),
            cx,
        ));
        // A tick before what is shown; an em space keeps the words lined up when not.
        let ticked = |shown: bool, name: &str| {
            format!("{} {name}", if shown { "\u{2713}" } else { "\u{2003}" })
        };
        let layout = self.settings.layout;
        let view = vec![
            Self::entry(
                "chat-column",
                ticked(layout.show_chat, "Chat"),
                Some("Ctrl+B"),
                true,
                |this, _, cx| this.toggle_chat_column(cx),
                cx,
            ),
            Self::entry(
                "walk-column",
                ticked(layout.show_walk, "Explanations"),
                Some("Ctrl+J"),
                true,
                |this, _, cx| this.toggle_walk_column(cx),
                cx,
            ),
        ];
        let help = vec![
            Self::entry(
                "using-hrw",
                "Using HRW\u{2026}",
                None,
                true,
                |this, _, cx| this.show_dialog(Some(FloatingWindow::UsingHrw), cx),
                cx,
            ),
            Self::entry(
                "about",
                "About HRW\u{2026}",
                None,
                true,
                |this, _, cx| this.show_dialog(Some(FloatingWindow::About), cx),
                cx,
            ),
            Self::entry(
                "snapshot",
                "Write diagnostic snapshot",
                None,
                true,
                |this, _, _| {
                    this.notice = Some(match hrw::diagnostics::write_on_demand() {
                        Ok(file) => format!("diagnostic written: {}", file.display()),
                        Err(e) => format!("diagnostic FAILED: {e}"),
                    });
                },
                cx,
            ),
        ];
        // The Open Recent submenu, while it is open.
        let recent = self.recent_open.then(|| self.recent_submenu(cx));
        let title = |id, label: &'static str| {
            div()
                .id(id)
                .debug_selector(move || format!("menu:{label}"))
                .px_2()
                .py_0p5()
                .rounded_md()
                .cursor_pointer()
                .hover(|d| d.bg(rgb(theme::LINE)))
                .child(label)
        };
        div()
            .debug_selector(|| "menu-bar".into())
            .flex_none()
            .w_full()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_1()
            .bg(rgb(theme::PANEL))
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(self.dropdown(Menu::File, title("file", "File"), file, recent, cx))
            .child(self.dropdown(Menu::View, title("view", "View"), view, None, cx))
            .child(self.dropdown(Menu::Help, title("help", "Help"), help, None, cx))
    }
}
