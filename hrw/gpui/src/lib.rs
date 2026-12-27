//! HRW's native window, drawn with GPUI.
//!
//! **This crate draws; it does not compute** (charter Decision 6, v1.24). Every fact on
//! screen comes from `hrw`: the worker's messages, and the page data
//! (`hrw::compiled::Compiled::page_data`) that the compilation report is drawn from too.
//! So the window and the report cannot disagree about what a compile did.
//!
//! | module | what it holds |
//! |---|---|
//! | [`session`] | the worker, the model, the log, the run. No drawing, no GPUI |
//! | [`window`] | the window: panels, tabs, menus, and what each shows |
//! | [`plots`] | the simulation's three linked plots |
//! | [`tree_view`] | a stage's result as a tree; the best file to read first |
//! | [`text_field`] | a line to type in |
//! | [`views`] | the stage views: equations, transforms, instances… |
//! | [`frame`] | title bar and resize edges, where the desktop draws none |
//! | [`markdown`] | notes, drawn from their Markdown |
//! | [`selection`] | selecting text with the mouse |
//! | [`settings`] | the text size and the libraries, kept between sessions. No drawing |
//! | [`theme`] | colours, all from `hrw::colors`, and fonts |
//! | [`widgets`] | button, menu item, slider, tooltip |
//!
//! How GPUI works, for a reader who knows Qt, is at the top of [`window`]. The GPUI ideas
//! used everywhere (entities, events, long lists, the `.when` helpers, `impl IntoElement +
//! use<>`) are explained in [`tree_view`], and a task (`cx.spawn`) in `HrwWindow::new`.

pub mod frame;
pub mod markdown;
pub mod plots;
pub mod scenario_chooser;
pub mod selection;
pub mod session;
pub mod settings;
pub mod text_field;
pub mod theme;
pub mod tree_view;
pub mod views;
pub mod widgets;
pub mod window;
