//! M0 AppKit link smoke test: `cargo run -p tinyterm-macos --example nsalert_smoke`
//! pops a native confirm dialog and prints the answer. Building this example
//! at all proves objc2-app-kit links cleanly alongside wezterm's objc/cocoa.

fn main() -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    {
        use objc2::MainThreadMarker;
        use objc2_app_kit::NSApplication;
        // A bare binary has no NSApp yet; runModal needs one. Inside
        // wezterm-gui the app instance already exists.
        let mtm = MainThreadMarker::new().expect("main thread");
        let _app = NSApplication::sharedApplication(mtm);
    }

    let response = tinyterm_macos::show_dialog(tinyterm_protocol::DialogRequest::Confirm {
        title: "tinyterm M0 smoke test".to_string(),
        message: "AppKit linked from the tinyterm workspace. OK to confirm.".to_string(),
    })?;
    println!("{response:?}");
    Ok(())
}
