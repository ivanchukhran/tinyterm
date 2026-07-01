//! Tier-2 native dialogs for macOS (AppKit via objc2).
//!
//! Every entry point must be called on the GUI main thread — enforced at
//! runtime via `MainThreadMarker`. `runModal` spins a nested modal runloop
//! and blocks the main thread for the dialog's lifetime (accepted for v1;
//! see plan risk "UI-freeze-while-modal").
//!
//! M0 scope: `Confirm` is implemented as the link smoke test; the remaining
//! dialog kinds land in M3.

use anyhow::Result;
use tinyterm_protocol::{DialogRequest, DialogResponse};

/// Show a Tier-2 native dialog and block until answered.
pub fn show_dialog(req: DialogRequest) -> Result<DialogResponse> {
    imp::show_dialog(req)
}

#[cfg(target_os = "macos")]
mod imp {
    use super::*;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn};
    use objc2_foundation::NSString;

    pub fn show_dialog(req: DialogRequest) -> Result<DialogResponse> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| anyhow::anyhow!("dialogs must run on the main thread"))?;
        match req {
            DialogRequest::Confirm { title, message } => {
                Ok(DialogResponse::Confirm {
                    accepted: confirm(mtm, &title, &message),
                })
            }
            DialogRequest::Input { .. }
            | DialogRequest::Select { .. }
            | DialogRequest::File { .. } => {
                anyhow::bail!("this dialog kind lands in M3; only confirm is wired so far")
            }
        }
    }

    fn confirm(mtm: MainThreadMarker, title: &str, message: &str) -> bool {
        let alert = NSAlert::new(mtm);
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(message));
        alert.addButtonWithTitle(&NSString::from_str("OK"));
        alert.addButtonWithTitle(&NSString::from_str("Cancel"));
        alert.runModal() == NSAlertFirstButtonReturn
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub fn show_dialog(_req: DialogRequest) -> Result<DialogResponse> {
        anyhow::bail!("native dialogs are macOS-only in v1")
    }
}
