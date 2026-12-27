//! **The file chooser for File → Open scenario…, showing only `.toml` files.**
//!
//! GPUI 0.3's own chooser (`cx.prompt_for_paths`) cannot filter by file type: its
//! `PathPromptOptions` has no field for it. On Linux GPUI asks the desktop's file chooser
//! portal (through the `ashpd` crate) for the dialog, and the portal *can* filter, so this
//! module asks the portal itself with a `*.toml` filter. Elsewhere it falls back to
//! GPUI's chooser, unfiltered.
//!
//! The filter is by extension only. A scenario is any TOML file `rumoca sim -c` accepts,
//! and nothing in a file name marks one, so the dialog cannot hide a `Cargo.toml`.

use std::path::PathBuf;

/// What the chooser answered: a file, nothing (cancelled), or why there was no dialog.
pub type Chosen = Result<Option<PathBuf>, String>;

/// The filter's label, as the dialog shows it.
pub const FILTER_LABEL: &str = "Rumoca scenarios (*.toml)";

/// The filter's pattern.
pub const FILTER_GLOB: &str = "*.toml";

/// **Ask the desktop for a scenario file**, showing only `.toml` files. The answer comes
/// later, so this returns a future for the window to await.
#[cfg(target_os = "linux")]
pub fn choose(_cx: &mut gpui::App) -> impl Future<Output = Chosen> + use<> {
    ask_the_portal()
}

/// **Ask for a scenario file with GPUI's own chooser**, which cannot filter.
#[cfg(not(target_os = "linux"))]
pub fn choose(cx: &mut gpui::App) -> impl Future<Output = Chosen> + use<> {
    let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Open".into()),
    });
    async move {
        match chosen.await {
            Ok(Ok(Some(paths))) => Ok(paths.into_iter().next()),
            Ok(Ok(None)) => Ok(None),
            Ok(Err(problem)) => Err(problem.to_string()),
            // The chooser went away without answering.
            Err(_) => Ok(None),
        }
    }
}

/// The Linux dialog: the desktop's file chooser portal, with the filter.
#[cfg(target_os = "linux")]
async fn ask_the_portal() -> Chosen {
    use ashpd::desktop::file_chooser::{FileFilter, SelectedFiles};

    let filter = FileFilter::new(FILTER_LABEL).glob(FILTER_GLOB);
    let request = SelectedFiles::open_file()
        .title("Open scenario")
        .accept_label("Open")
        .multiple(false)
        .filter(filter.clone())
        .current_filter(filter)
        .send()
        .await;
    let request = match request {
        Ok(request) => request,
        Err(problem) => return Err(problem.to_string()),
    };
    match request.response() {
        Ok(files) => Ok(first_path(files.uris())),
        // The portal answers a cancelled dialog with a "response" error.
        Err(ashpd::Error::Response(_)) => Ok(None),
        Err(problem) => Err(problem.to_string()),
    }
}

/// The first chosen file as a path. The portal answers with `file://` URIs.
#[cfg(target_os = "linux")]
fn first_path(uris: &[ashpd::Uri]) -> Option<PathBuf> {
    for uri in uris {
        if let Ok(url) = url::Url::parse(uri.as_str())
            && let Ok(path) = url.to_file_path()
        {
            return Some(path);
        }
    }
    None
}
