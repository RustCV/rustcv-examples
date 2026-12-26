//! Six interactive showcase modules covering every public capability of `rustcv 0.3.x`.
//!
//! All modules share [`DemoBuffers`] so destination [`Mat`] planes and [`ScratchBuf`] memory
//! are reused across frames, enabling real-time zero-allocation (`0 allocs`) verification.

pub mod codecs_safety;
pub mod color_geo;
pub mod core_mat;
pub mod drawing_font;
pub mod filter_edge;
pub mod highgui_gates;

use rustcv::imgproc::{self, ColorConversionCode};
use rustcv::{ElementType, Mat, ScratchBuf};

use crate::alloc_tracker::AllocStats;

/// Active showcase module tab in the left navigation sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DemoTab {
    /// Tab 1: Multi-type `Mat`, `ColorSpace`/`ColorRange`, zero-copy `MatView` ROI, `ScratchBuf`, `RustCvError`.
    #[default]
    CoreMat,
    /// Tab 2: `cvt_color`, `flip`, `rotate`, `resize`, `letterbox`, `warp_affine`, `warp_perspective`, `remap`.
    ColorGeo,
    /// Tab 3: `gaussian_blur`, `box_blur`, `sharpen`, `sobel`, `canny`, `threshold`, `clahe`, `apply_color_map`.
    FilterEdge,
    /// Tab 4: 2D drawing primitives (`rectangle`, `line`, `circle`, `polylines`) + 5x7 bitmap & `ttf-font`.
    DrawingFont,
    /// Tab 5: `imencode`/`imdecode`, `ImageDecodeLimits` decompression-bomb defense, EXIF Orientation 1-8.
    CodecsSafety,
    /// Tab 6: Process-isolated `rustcv::highgui` native window launcher & Cargo feature-gate matrix.
    HighGuiGates,
}

impl DemoTab {
    /// All tabs in sidebar display order.
    pub const ALL: [Self; 6] = [
        Self::CoreMat,
        Self::ColorGeo,
        Self::FilterEdge,
        Self::DrawingFont,
        Self::CodecsSafety,
        Self::HighGuiGates,
    ];
}

/// Reusable intermediate and output buffers shared across frames to guarantee zero steady-state
/// heap allocations in `*_into` operator calls.
pub struct DemoBuffers {
    /// Primary operator output matrix.
    pub dst: Mat,
    /// Reusable 1-channel grayscale staging matrix.
    pub gray: Mat,
    /// Reusable auxiliary staging matrix (e.g., BGRA conversion or intermediate pass).
    pub aux: Mat,
    /// Reusable `F32` X-coordinate lookup table for `remap_into`.
    pub map_x: Mat,
    /// Reusable `F32` Y-coordinate lookup table for `remap_into`.
    pub map_y: Mat,
    /// Reusable BGR24 display matrix ready for uploading to an `egui` texture.
    pub display_bgr: Mat,
    /// Reusable scratch workspace passed to `*_into` operators requiring temporary planes.
    pub scratch: ScratchBuf,
}

impl Default for DemoBuffers {
    fn default() -> Self {
        Self {
            dst: Mat::empty(),
            gray: Mat::empty(),
            aux: Mat::empty(),
            map_x: Mat::empty(),
            map_y: Mat::empty(),
            display_bgr: Mat::empty(),
            scratch: ScratchBuf::new(),
        }
    }
}

/// Per-frame execution telemetry displayed in the top bar.
#[derive(Debug, Clone, Default)]
pub struct FrameMetrics {
    /// Duration of the measured `rustcv` operator call in microseconds.
    pub op_time_us: u64,
    /// Heap allocations observed *strictly* inside the measured operator scope.
    pub op_allocs: AllocStats,
    /// Current allocated capacity of `ScratchBuf` in bytes (estimated from buffer usage).
    pub scratch_bytes: usize,
    /// Concise output metadata summary (e.g., `640x480 3ch U8 | Srgb / Full`).
    pub output_summary: String,
}

/// Copy `src` into `dst` (reusing `dst`'s backing buffer with zero allocations once sized).
pub fn copy_mat_into(src: &Mat, dst: &mut Mat) {
    if src.is_empty() {
        return;
    }
    if dst
        .ensure_size(src.rows, src.cols, src.channels, src.elem_type)
        .is_err()
    {
        return;
    }
    dst.color_space = src.color_space;
    dst.color_range = src.color_range;

    let row_bytes = src.row_byte_width();
    for r in 0..src.rows {
        if let (Ok(srow), Ok(drow)) = (src.try_row_bytes(r), dst.try_row_bytes_mut(r)) {
            drow[..row_bytes].copy_from_slice(&srow[..row_bytes]);
        }
    }
}

/// Convert any 1-channel, 3-channel, or 4-channel `U8` [`Mat`] into a 3-channel `BGR24` display
/// buffer without altering the source matrix.
pub fn ensure_display_bgr(src: &Mat, display_bgr: &mut Mat) {
    if src.is_empty() || src.elem_type != ElementType::U8 {
        return;
    }
    match src.channels {
        1 => {
            let _ = imgproc::cvt_color_into(src, display_bgr, ColorConversionCode::GrayToBgr);
        }
        3 => copy_mat_into(src, display_bgr),
        4 => {
            let _ = imgproc::cvt_color_into(src, display_bgr, ColorConversionCode::BgraToBgr);
        }
        _ => {}
    }
}

/// Format concise human-readable metadata for a [`Mat`].
#[must_use]
pub fn format_mat_summary(mat: &Mat) -> String {
    format!(
        "{}x{} {}ch {:?} | {:?} / {:?}",
        mat.cols, mat.rows, mat.channels, mat.elem_type, mat.color_space, mat.color_range
    )
}
