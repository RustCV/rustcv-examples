//! Process-isolated `rustcv::highgui` native window demonstration (`--highgui-demo`).
//!
//! On macOS, AppKit requires all native window creation and event pumping to execute on the
//! process main thread. Launching this mode as a child process lets users interactively test
//! `highgui::imshow`, `highgui::wait_key`, `highgui::is_window_open`, 1/3/4-channel rendering,
//! and window-close handling without conflicting with the parent `eframe` event loop.

use rustcv::highgui::{self, KEY_ESCAPE, KEY_SPACE};
use rustcv::imgproc::{self, ColorConversionCode, Point, Rect, Scalar};
use rustcv::{ElementType, Mat};

use crate::sources::{render_synthetic_frame, SyntheticScene};

/// Display channel mode inside the native HighGUI demo window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HighGuiMode {
    /// 3-channel BGR24 display.
    Bgr24,
    /// 1-channel Grayscale display.
    Gray8,
    /// 4-channel BGRA32 display.
    Bgra32,
}

impl HighGuiMode {
    const fn label(self) -> &'static str {
        match self {
            Self::Bgr24 => "3ch BGR24",
            Self::Gray8 => "1ch GRAY8",
            Self::Bgra32 => "4ch BGRA32",
        }
    }
}

/// Run the standalone native `rustcv::highgui` window loop on the process main thread.
///
/// Returns `0` on clean exit (Escape or window close button), or `1` on fatal window error.
pub fn run_highgui_demo() -> i32 {
    const TITLE: &str = "RustCV HighGUI Native Demo (1/2/3: Channels, Space: Pause, ESC: Quit)";

    let mut bgr = Mat::new_with_type(480, 640, 3, ElementType::U8);
    let mut converted = Mat::empty();
    let mut mode = HighGuiMode::Bgr24;
    let mut paused = false;
    let mut t = 0.0f32;
    let mut frame_count = 0u64;
    let mut last_key = -1i32;

    loop {
        if !paused {
            t += 0.03;
            frame_count += 1;
        }
        render_synthetic_frame(&mut bgr, SyntheticScene::GeometricGrid, t);

        // Draw HUD banner directly onto the BGR frame using zero-dependency 5x7 bitmap font.
        imgproc::rectangle(
            &mut bgr,
            Rect::new(10, 10, 620, 74),
            Scalar::new(20, 20, 26),
            -1,
        );
        imgproc::rectangle(
            &mut bgr,
            Rect::new(10, 10, 620, 74),
            Scalar::new(70, 190, 255),
            2,
        );
        let status = format!(
            "MODE: {} | FRAME: {} | LAST KEY: {}",
            mode.label(),
            frame_count,
            last_key
        );
        imgproc::put_text(
            &mut bgr,
            &status,
            Point::new(22, 34),
            1.5,
            Scalar::new(255, 255, 255),
        );
        imgproc::put_text(
            &mut bgr,
            "KEYS: [1] BGR  [2] GRAY  [3] BGRA  [SPACE] PAUSE  [ESC] QUIT",
            Point::new(22, 62),
            1.3,
            Scalar::new(150, 240, 170),
        );

        let display_mat: &Mat = match mode {
            HighGuiMode::Bgr24 => &bgr,
            HighGuiMode::Gray8 => {
                let _ =
                    imgproc::cvt_color_into(&bgr, &mut converted, ColorConversionCode::BgrToGray);
                &converted
            }
            HighGuiMode::Bgra32 => {
                let _ =
                    imgproc::cvt_color_into(&bgr, &mut converted, ColorConversionCode::BgrToBgra);
                &converted
            }
        };

        if let Err(e) = highgui::imshow(TITLE, display_mat) {
            eprintln!("rustcv::highgui::imshow error: {e}");
            return 1;
        }

        let key = match highgui::wait_key(16) {
            Ok(k) => k,
            Err(e) => {
                eprintln!("rustcv::highgui::wait_key error: {e}");
                return 1;
            }
        };

        if key >= 0 {
            last_key = key;
        }
        match key {
            KEY_ESCAPE | 113 => break, // ESC or 'q'
            KEY_SPACE => paused = !paused,
            49 => mode = HighGuiMode::Bgr24,  // '1'
            50 => mode = HighGuiMode::Gray8,  // '2'
            51 => mode = HighGuiMode::Bgra32, // '3'
            _ => {}
        }

        if !highgui::is_window_open(TITLE).unwrap_or(false) {
            break;
        }
    }

    let _ = highgui::destroy_all_windows();
    0
}
