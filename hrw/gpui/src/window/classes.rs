//! **Going to a class**: a tree row that names one leads to that class's own IR, and from
//! there to the next. The classes opened so far are a trail above the tree; *Back* goes up
//! it, and the model's name, any stage tab, or a link goes back to the stages.

use super::*;
use hrw::tree_facts::ClassIr;

#[derive(Default)]
pub(super) struct Classes {
    /// The ones gone to, the last on screen.
    trail: Vec<(Arc<ClassIr>, Entity<TreeView>)>,
    /// Asked for, and not yet here.
    asked: Vec<String>,
    error: Option<String>,
}

impl Classes {
    pub(super) fn on_screen(&self) -> bool {
        !self.trail.is_empty() || self.error.is_some()
    }
}

impl HrwWindow {
    /// Ask the compiler thread for a class by its qualified name.
    pub fn go_to_class(&mut self, name: &str, cx: &mut Context<Self>) {
        hrw::diagnostics::record_action("class", name.to_owned());
        self.classes.error = None;
        self.classes.asked.push(name.to_owned());
        self.session.ask_for_class(name);
        cx.notify();
    }

    /// The names of the classes gone to, the one on screen last.
    pub fn class_trail(&self) -> Vec<String> {
        let trail = self.classes.trail.iter();
        trail.map(|(class, _)| class.name.clone()).collect()
    }

    /// The tree of the class on screen.
    pub fn class_tree(&self) -> Option<Entity<TreeView>> {
        self.classes.trail.last().map(|(_, tree)| tree.clone())
    }

    /// Back to the stages.
    pub(super) fn leave_classes(&mut self) {
        self.classes = Classes::default();
    }

    pub(super) fn class_arrived(
        &mut self,
        name: String,
        result: Result<(Value, std::collections::BTreeMap<u64, hrw::worker::DefInfo>), String>,
        cx: &mut Context<Self>,
    ) {
        // Asked for before the reader went elsewhere: no longer wanted.
        let Some(i) = self.classes.asked.iter().position(|n| *n == name) else {
            return;
        };
        self.classes.asked.remove(i);
        match result {
            Ok((value, definitions)) => {
                let class = Arc::new(ClassIr {
                    name,
                    value,
                    definitions,
                });
                let tree = cx.new(|cx| TreeView::new(tree_view::Of::Class(class.clone()), cx));
                cx.subscribe(&tree, |this, _, event: &TreeEvent, cx| {
                    this.hear_tree(event, cx);
                })
                .detach();
                self.classes.trail.push((class, tree));
            }
            Err(problem) => self.classes.error = Some(format!("{name}: {problem}")),
        }
        cx.notify();
    }

    /// What a click in the class on screen points at; `None` when a stage is on screen.
    pub(super) fn class_point(&self, path: &[bridge::Seg]) -> Option<PointKind> {
        let (class, _) = self.classes.trail.last()?;
        Some(PointKind::ClassNode {
            class: class.clone(),
            path: path.to_vec(),
        })
    }

    pub(super) fn class_body(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let model = self.session.asked.as_ref().map(Asked::name);
        let trail = std::iter::once(model.unwrap_or_default()).chain(self.class_trail());
        let crumbs = trail.collect::<Vec<_>>().join("  \u{25b8}  ");
        let opening = self.classes.asked.last();
        let bar = div()
            .debug_selector(|| "class-trail".into())
            .flex_none()
            .w_full()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_2()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(theme::LINE))
            .child(
                button("to-model", "Model", true)
                    .tooltip(tip("Back to the model\u{2019}s stages"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.leave_classes();
                        cx.notify();
                    })),
            )
            .child(
                button("class-back", "\u{2190} Back", true).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.classes.error = None;
                        this.classes.trail.pop();
                        cx.notify();
                    },
                )),
            )
            .child(
                div()
                    .min_w_0()
                    .font_family(theme::MONO)
                    .text_size(theme::size(13.0))
                    .child(crumbs),
            )
            .children(opening.map(|name| weak(format!("opening {name}\u{2026}"))));
        let error = self.classes.error.clone().map(|error| {
            div()
                .debug_selector(|| "class-error".into())
                .px_3()
                .py_2()
                .text_color(rgb(theme::ERROR))
                .child(error)
        });
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(bar)
            .children(error)
            .children(
                self.class_tree()
                    .map(|tree| div().flex_1().min_h_0().w_full().py_2().child(tree)),
            )
            .into_any_element()
    }
}
