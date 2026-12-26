//! Module 6: Process-Isolated `rustcv::highgui` Native Window Launcher & Fine-Grained Cargo
//! Feature-Gate Reference Matrix.

use std::process::{Child, Command};

use eframe::egui;
use rustcv::Mat;

use crate::alloc_tracker::AllocStats;
use crate::demos::{ensure_display_bgr, format_mat_summary, DemoBuffers, FrameMetrics};
use crate::i18n::Strings;

/// Interactive state for Module 6 (`highgui` & Feature Gates).
#[derive(Default)]
pub struct HighGuiGatesState {
    /// Handle to the spawned `--highgui-demo` child process (if running).
    child: Option<Child>,
    /// Status message from the latest launch/poll attempt.
    pub launch_status: String,
}

impl HighGuiGatesState {
    /// Keep the canvas displaying the active source frame while polling child process status.
    pub fn process(&mut self, src: &Mat, bufs: &mut DemoBuffers, metrics: &mut FrameMetrics) {
        if let Some(ref mut child) = self.child {
            if let Ok(Some(exit)) = child.try_wait() {
                self.launch_status = format!("HighGUI window closed cleanly ({exit}).");
                self.child = None;
            }
        }
        metrics.op_time_us = 0;
        metrics.op_allocs = AllocStats::default();
        metrics.output_summary = format_mat_summary(src);
        ensure_display_bgr(src, &mut bufs.display_bgr);
    }

    /// Spawn a child instance of this executable in `--highgui-demo` mode.
    fn launch_child(&mut self) {
        if self.child.is_some() {
            self.launch_status = "HighGUI demo window is already open.".to_owned();
            return;
        }
        match std::env::current_exe() {
            Ok(exe) => match Command::new(exe).arg("--highgui-demo").spawn() {
                Ok(child) => {
                    self.launch_status =
                        format!("Launched HighGUI child process (PID {}).", child.id());
                    self.child = Some(child);
                }
                Err(e) => {
                    self.launch_status = format!("Failed to launch child process: {e}");
                }
            },
            Err(e) => {
                self.launch_status = format!("Cannot locate current executable: {e}");
            }
        }
    }

    /// Render the right-hand inspector controls for Module 6.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &Strings) {
        ui.label(s.highgui_desc);
        ui.separator();

        let running = self.child.is_some();
        if ui
            .add_enabled(!running, egui::Button::new(s.launch_highgui_btn))
            .clicked()
        {
            self.launch_child();
        }
        ui.add_space(4.0);
        ui.small(s.highgui_subprocess_note);
        if !self.launch_status.is_empty() {
            ui.add_space(4.0);
            ui.monospace(&self.launch_status);
        }

        ui.separator();
        ui.strong(s.feature_gates_title);
        ui.add_space(4.0);

        let rows = [
            (
                "--no-default-features",
                "core + imgproc only (0 extra deps, wasm32 ~42.5 KiB)",
            ),
            ("camera", "rustcv-camera synchronous zero-copy capture"),
            ("imgcodecs", "PNG/JPEG/BMP + EXIF + ImageDecodeLimits"),
            ("highgui", "minifb native preview window + wait_key"),
            ("ttf-font", "Optional TrueType/OpenType via ab_glyph"),
            ("turbojpeg", "Optional SIMD MJPEG decode via libjpeg-turbo"),
        ];

        egui::Grid::new("feature_gates_grid")
            .striped(true)
            .num_columns(2)
            .show(ui, |ui| {
                for (flag, desc) in rows {
                    ui.monospace(flag);
                    ui.small(desc);
                    ui.end_row();
                }
            });
    }
}

impl Drop for HighGuiGatesState {
    fn drop(&mut self) {
        if let Some(ref mut child) = self.child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
