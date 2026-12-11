//! The menu bar and its drop-downs.

use super::*;

/// Not ported yet; see `not_yet_item`.
const FILE_NOT_YET: [(&str, &str); 3] = [
    ("open-library", "Open library model\u{2026}"),
    ("export-report", "Export compilation report"),
    ("settings", "Settings\u{2026}"),
];

const HELP_NOT_YET: [(&str, &str); 3] = [
    ("using-hrw", "Using HRW\u{2026}"),
    ("about", "About HRW\u{2026}"),
    ("snapshot", "Write diagnostic snapshot"),
];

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
        label: &'static str,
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

    fn not_yet(entries: &[(&'static str, &'static str)]) -> Vec<gpui::AnyElement> {
        entries
            .iter()
            .map(|(id, label)| not_yet_item(id, *label).into_any_element())
            .collect()
    }

    pub(super) fn menu_bar(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let can_reload = self.session.asked.is_some() && !self.session.compiling;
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
        file.extend(Self::not_yet(&FILE_NOT_YET));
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
            .child(self.dropdown(
                Menu::Help,
                title("help", "Help"),
                Self::not_yet(&HELP_NOT_YET),
                cx,
            ))
    }
}
