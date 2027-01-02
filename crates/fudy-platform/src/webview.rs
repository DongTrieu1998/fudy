//! Watches a WebView2 controller for fatal process failures so the app can rebuild the layer.

use webview2_com::Microsoft::Web::WebView2::Win32::{
    COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED,
    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE, ICoreWebView2,
    ICoreWebView2Controller, ICoreWebView2ProcessFailedEventArgs,
};
use webview2_com::ProcessFailedEventHandler;

use crate::PlatformError;

/// Registers a `ProcessFailed` listener on `controller`. Only fatal kinds call `on_failure`
/// with a fixed short reason; WebView2 recovers from all other kinds by itself.
pub fn watch_failures(
    controller: &ICoreWebView2Controller,
    on_failure: impl Fn(&'static str) + 'static,
) -> Result<(), PlatformError> {
    // SAFETY: `controller` is a live COM interface on the UI thread.
    let webview: ICoreWebView2 =
        unsafe { controller.CoreWebView2() }.map_err(|e| PlatformError::Os(e.to_string()))?;
    let handler = ProcessFailedEventHandler::create(Box::new(
        move |_sender: Option<ICoreWebView2>,
              args: Option<ICoreWebView2ProcessFailedEventArgs>|
              -> windows::core::Result<()> {
            let Some(args) = args else {
                return Ok(());
            };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
            // SAFETY: `args` is a valid COM interface passed by WebView2.
            unsafe { args.ProcessFailedKind(&mut kind)? };
            let reason = match kind {
                COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                    Some("browser_process_exited")
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                    Some("render_process_exited")
                }
                COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE => {
                    Some("render_process_unresponsive")
                }
                _ => None,
            };
            if let Some(reason) = reason {
                on_failure(reason);
            }
            Ok(())
        },
    ));
    let mut token = 0i64;
    // SAFETY: `webview` and `handler` are valid COM objects; `token` is a valid out-pointer.
    unsafe { webview.add_ProcessFailed(&handler, &mut token) }
        .map_err(|e| PlatformError::Os(e.to_string()))?;
    Ok(())
}
