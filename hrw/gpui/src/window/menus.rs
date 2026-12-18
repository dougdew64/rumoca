//! The menu bar and its drop-downs.

use super::*;
use hrw::links::FloatingWindow;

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
            Self::entry(
                "reload",
                "Reload",
                Some("Ctrl+R"),
                can_reload,
                |this, _, cx| this.reload(cx),
                cx,
            ),
        ];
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
