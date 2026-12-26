//! **RustCV Examples** (`RustCV示例`) — Interactive cross-platform desktop showcase for RustCV.
//!
//! Launches the `eframe` / `egui` desktop UI by default, or runs the process-isolated native
//! `rustcv::highgui` window demo when invoked with `--highgui-demo`.

#![warn(missing_docs)]

mod alloc_tracker;
mod app;
mod demos;
mod highgui_child;
mod i18n;
mod sources;

use alloc_tracker::ScopedCountingAlloc;
use app::RustCvExamplesApp;
use i18n::{strings, Lang};

/// Process-wide scoped allocator used to measure zero-allocation `rustcv::imgproc::*_into`
/// calls live on every frame without counting `egui` layout allocations.
#[global_allocator]
static ALLOCATOR: ScopedCountingAlloc = ScopedCountingAlloc;

fn main() -> eframe::Result<()> {
    // Subprocess entry point for native `rustcv::highgui` demo (macOS AppKit main-thread safe).
    if std::env::args().any(|arg| arg == "--highgui-demo") {
        std::process::exit(highgui_child::run_highgui_demo());
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title(strings(Lang::En).app_title)
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 620.0]),
        ..Default::default()
    };

    eframe::run_native(
        strings(Lang::En).app_title,
        options,
        Box::new(|cc| Ok(Box::new(RustCvExamplesApp::new(cc)))),
    )
}
