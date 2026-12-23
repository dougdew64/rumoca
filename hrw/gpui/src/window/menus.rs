//! The menu bar and its drop-downs.

use super::*;
use hrw::links::FloatingWindow;

/// A recent model as File → Open recent names it: a file's name with its folder's
/// (`Night.mo — models`), so two files of one name can be told apart; a library model's
/// qualified name.
pub fn recent_label(asked: &Asked) -> String {
    match asked {
        Asked::File(path) => {
            let folder = path
                .parent()
                .and_then(|p| p.file_name())
                .map(|f| f.to_string_lossy().into_owned());
            match folder {
                Some(folder) => format!("{} \u{2014} {folder}", asked.name()),
                None => asked.name(),
            }
        }
        Asked::Library(name) => name.clone(),
    }
}

impl HrwWindow {
    /// A button that opens a drop-down under itself.
    pub(super) fn dropdown(
        &self,
        menu: Menu,
        button: gpui::Stateful<gpui::Div>,
        entries: Vec<gpui::AnyElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let open = self.menu == Some(menu);
        let trigger = button.on_click(cx.listener(move |this, _, _, cx| {
            this.menu = if open { None } else { Some(menu) };
            cx.notify();
        }));
        div().child(trigger).when(open, |d| {
            // `deferred` draws it after, and so above, everything else; `anchored`
            // keeps it inside the window.
            d.child(gpui::deferred(
                gpui::anchored().snap_to_window().child(
                    menu_box("menu")
                        .mt_1()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            this.menu = None;
                            cx.notify();
                        }))
                        .children(entries),
                ),
            ))
        })
    }

    /// An entry that does `act` and closes the menu; disabled when `enabled` is false.
    fn entry(
        id: &'static str,
        label: impl Into<SharedString>,
        keys: Option<&'static str>,
        enabled: bool,
        act: fn(&mut Self, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        menu_item(id, label, keys, enabled)
            .when(enabled, |item| {
                item.on_click(cx.listener(move |this, _, window, cx| {
                    this.menu = None;
                    act(this, window, cx);
                    cx.notify();
                }))
            })
            .into_any_element()
    }

    /// **File → Open recent**: a heading, then the models opened most recently
    /// (`Settings::recent`), the latest first, each opened again by a click. A file no
    /// longer there is shown, greyed, rather than dropped without a word. An entry can't be
    /// made with [`Self::entry`], whose action is a plain function: each of these carries
    /// its own model, so its action is a closure that captures it (`move`).
    fn recent_entries(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        // GPUI wants each element's id to live as long as the program.
        const IDS: [&str; crate::settings::RECENT_KEPT] =
            ["recent-0", "recent-1", "recent-2", "recent-3", "recent-4"];
        let mut entries = vec![
            div()
                .debug_selector(|| "menu-heading:recent".into())
                .px_3()
                .pt_1()
                .text_sm()
                .text_color(rgb(theme::WEAK))
                .child("Open recent")
                .into_any_element(),
        ];
        if self.settings.recent.is_empty() {
            entries.push(
                menu_item("recent-none", "\u{2003}No models yet", None, false).into_any_element(),
            );
        }
        for (id, asked) in IDS.iter().zip(&self.settings.recent) {
            let there = match asked {
                Asked::File(path) => path.exists(),
                Asked::Library(_) => true,
            };
            let asked = asked.clone();
            entries.push(
                menu_item(id, format!("\u{2003}{}", recent_label(&asked)), None, there)
                    .tooltip(tip(match &asked {
                        Asked::File(path) if there => path.display().to_string(),
                        Asked::File(path) => format!("{} is no longer there", path.display()),
                        Asked::Library(name) => format!("{name}, from a loaded library"),
                    }))
                    .when(there, |item| {
                        item.on_click(cx.listener(move |this, _, _, cx| {
                            this.menu = None;
                            this.open(asked.clone(), cx);
                        }))
                    })
                    .into_any_element(),
            );
        }
        entries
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
        ];
        file.extend(self.recent_entries(cx));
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
            |this, _, cx| this.point_at(hrw::asking::PointKind::Specimen, None, cx),
            cx,
        ));
        file.push(Self::entry(
            "open-walk",
            "Open walk-through\u{2026}",
            None,
            true,
            |this, _, cx| this.choose_walk(cx),
            cx,
        ));
        file.push(Self::entry(
            "write-walk",
            // The stop time is in the label, so the run a walk will be about is seen
            // before minutes are spent on it.
            if self.writing_walk() {
                "Writing a walk\u{2026}".to_owned()
            } else {
                format!("Write a walk for the run to t = {} s", self.session.t_end)
            },
            None,
            self.session.compiled.is_some() && !self.session.compiling && !self.writing_walk(),
            |this, _, cx| this.write_walk(cx),
            cx,
        ));
        file.push(Self::entry(
            "export-report",
            "Export compilation report",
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
        let view = vec![Self::entry(
            "left-panel",
            if self.show_source {
                "\u{2713} Left panel"
            } else {
                "\u{2003} Left panel"
            },
            Some("Ctrl+B"),
            true,
            |this, _, _| this.show_source = !this.show_source,
            cx,
        )];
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
            .child(self.dropdown(Menu::File, title("file", "File"), file, cx))
            .child(self.dropdown(Menu::View, title("view", "View"), view, cx))
            .child(self.dropdown(Menu::Help, title("help", "Help"), help, cx))
    }
}
