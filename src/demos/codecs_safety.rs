//! Module 5: Hardened Image Codecs (`imencode`, `imdecode`, `imdecode_with_limits`,
//! `ImageDecodeLimits` decompression-bomb defense, and EXIF Orientation `1`–`8` auto-correction).

use std::time::Instant;

use eframe::egui;
use rustcv::imgcodecs::{
    imdecode, imdecode_with_limits, imencode, ImageDecodeLimits, ImageFormat, ImreadMode,
};
use rustcv::imgproc::{self, Point, Rect, Scalar};
use rustcv::{ElementType, Mat};

use crate::alloc_tracker::AllocStats;
use crate::demos::{ensure_display_bgr, format_mat_summary, DemoBuffers, FrameMetrics};
use crate::i18n::Strings;

/// Sub-mode inside Module 5 (Codecs & Safety).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CodecLabMode {
    /// Live in-memory `imencode` + `imdecode` round-trip comparing PNG/JPEG/BMP size and latency.
    #[default]
    RoundTrip,
    /// Interactive `ImageDecodeLimits` decompression-bomb guard sandbox.
    DecodeLimits,
    /// EXIF Orientation (`1`–`8`) synthetic JPEG generator and upright correction comparison.
    ExifOrientation,
}

/// Interactive state for Module 5 (Codecs & Safety).
pub struct CodecsSafetyState {
    /// Active codec lab mode.
    pub mode: CodecLabMode,
    /// Container format for round-trip mode.
    pub format: ImageFormat,
    /// Target channel mode for `imdecode`.
    pub imread_mode: ImreadMode,
    /// Encoded payload size in bytes from the latest round-trip.
    pub last_encoded_bytes: usize,
    /// Raw uncompressed BGR24 byte size for compression ratio calculation.
    pub last_raw_bytes: usize,
    /// Encode latency in microseconds.
    pub last_encode_us: u64,
    /// Decode latency in microseconds.
    pub last_decode_us: u64,

    // --- ImageDecodeLimits sandbox ---
    /// Configured `max_width` limit in pixels.
    pub max_width: u32,
    /// Configured `max_height` limit in pixels.
    pub max_height: u32,
    /// Configured `max_alloc_bytes` limit in KiB.
    pub max_alloc_kib: u64,
    /// Human-readable result of the latest `imdecode_with_limits` test.
    pub limits_report: String,
    /// Whether the latest `imdecode_with_limits` test succeeded (`Ok`) or was blocked (`Err`).
    pub limits_passed: Option<bool>,

    // --- EXIF Orientation 1-8 lab ---
    /// Selected EXIF Orientation tag (`1`..=`8`).
    pub exif_orientation: u8,
    /// Cached `(frame_revision, format, imread_mode)` so RoundTrip avoids re-encoding identical frames.
    roundtrip_cache_key: (u64, ImageFormat, ImreadMode),
    /// Cached orientation value so we only rebuild the comparison card when changed.
    cached_exif_orientation: u8,
    /// Side-by-side comparison canvas (`raw un-oriented | EXIF auto-corrected`).
    exif_canvas: Mat,
}

impl Default for CodecsSafetyState {
    fn default() -> Self {
        Self {
            mode: CodecLabMode::RoundTrip,
            format: ImageFormat::Jpeg,
            imread_mode: ImreadMode::Color,
            last_encoded_bytes: 0,
            last_raw_bytes: 0,
            last_encode_us: 0,
            last_decode_us: 0,
            max_width: 320,
            max_height: 320,
            max_alloc_kib: 512,
            limits_report: "Click 'Decode With Limits' to test against the active frame."
                .to_owned(),
            limits_passed: None,
            exif_orientation: 6,
            roundtrip_cache_key: (u64::MAX, ImageFormat::Jpeg, ImreadMode::Color),
            cached_exif_orientation: 0,
            exif_canvas: Mat::empty(),
        }
    }
}

impl CodecsSafetyState {
    /// Execute the active codec demonstration and update `bufs.display_bgr` + `metrics`.
    pub fn process(
        &mut self,
        src: &Mat,
        frame_revision: u64,
        bufs: &mut DemoBuffers,
        metrics: &mut FrameMetrics,
    ) {
        if src.is_empty() {
            return;
        }

        match self.mode {
            CodecLabMode::RoundTrip => {
                let cache_key = (frame_revision, self.format, self.imread_mode);
                if self.roundtrip_cache_key != cache_key || bufs.dst.is_empty() {
                    self.last_raw_bytes = (src.rows as usize)
                        .saturating_mul(src.cols as usize)
                        .saturating_mul(usize::from(src.channels));

                    let t_enc = Instant::now();
                    let encoded = match imencode(self.format, src) {
                        Ok(bytes) => bytes,
                        Err(_) => return,
                    };
                    self.last_encode_us = t_enc.elapsed().as_micros() as u64;
                    self.last_encoded_bytes = encoded.len();

                    let t_dec = Instant::now();
                    if let Ok(decoded) = imdecode(&encoded, self.imread_mode) {
                        self.last_decode_us = t_dec.elapsed().as_micros() as u64;
                        bufs.dst = decoded;
                    }
                    self.roundtrip_cache_key = cache_key;
                }

                metrics.op_time_us = self.last_encode_us + self.last_decode_us;
                metrics.op_allocs = AllocStats::default();
                metrics.output_summary = format!(
                    "{} | {:?} {:.1} KiB",
                    format_mat_summary(&bufs.dst),
                    self.format,
                    self.last_encoded_bytes as f64 / 1024.0
                );
                ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
            }
            CodecLabMode::DecodeLimits => {
                // Show source frame while user tests `imdecode_with_limits`.
                metrics.op_time_us = 0;
                metrics.op_allocs = AllocStats::default();
                metrics.output_summary = format_mat_summary(src);
                ensure_display_bgr(src, &mut bufs.display_bgr);
            }
            CodecLabMode::ExifOrientation => {
                if self.cached_exif_orientation != self.exif_orientation {
                    self.exif_canvas = build_exif_comparison_canvas(self.exif_orientation);
                    self.cached_exif_orientation = self.exif_orientation;
                }
                metrics.op_time_us = 0;
                metrics.op_allocs = AllocStats::default();
                metrics.output_summary = format!(
                    "{} | EXIF Orientation={}",
                    format_mat_summary(&self.exif_canvas),
                    self.exif_orientation
                );
                ensure_display_bgr(&self.exif_canvas, &mut bufs.display_bgr);
            }
        }
    }

    /// Render the right-hand inspector controls for Module 5.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &Strings, src: &Mat) {
        ui.label(s.codecs_desc);
        ui.separator();

        ui.label(s.codec_mode_label);
        ui.radio_value(
            &mut self.mode,
            CodecLabMode::RoundTrip,
            s.codec_mode_roundtrip,
        );
        ui.radio_value(
            &mut self.mode,
            CodecLabMode::DecodeLimits,
            s.codec_mode_limits,
        );
        ui.radio_value(
            &mut self.mode,
            CodecLabMode::ExifOrientation,
            s.codec_mode_exif,
        );
        ui.separator();

        match self.mode {
            CodecLabMode::RoundTrip => {
                ui.label(s.format_label);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.format, ImageFormat::Jpeg, "JPEG");
                    ui.radio_value(&mut self.format, ImageFormat::Png, "PNG");
                    ui.radio_value(&mut self.format, ImageFormat::Bmp, "BMP");
                });

                ui.label(s.imread_mode_label);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.imread_mode, ImreadMode::Color, "Color");
                    ui.radio_value(&mut self.imread_mode, ImreadMode::Grayscale, "Gray");
                    ui.radio_value(&mut self.imread_mode, ImreadMode::Unchanged, "Unchanged");
                });

                ui.add_space(6.0);
                let ratio = if self.last_encoded_bytes > 0 {
                    self.last_raw_bytes as f64 / self.last_encoded_bytes as f64
                } else {
                    0.0
                };
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.monospace(format!(
                        "Raw BGR24:  {:.1} KiB\nEncoded:    {:.1} KiB ({ratio:.2}x)\nEncode:     {:.2} ms\nDecode:     {:.2} ms",
                        self.last_raw_bytes as f64 / 1024.0,
                        self.last_encoded_bytes as f64 / 1024.0,
                        self.last_encode_us as f64 / 1000.0,
                        self.last_decode_us as f64 / 1000.0,
                    ));
                });
            }
            CodecLabMode::DecodeLimits => {
                ui.add(
                    egui::Slider::new(&mut self.max_width, 64..=2048).text(s.max_width_limit_label),
                );
                ui.add(
                    egui::Slider::new(&mut self.max_height, 64..=2048)
                        .text(s.max_height_limit_label),
                );
                ui.add(
                    egui::Slider::new(&mut self.max_alloc_kib, 16..=8192)
                        .text(s.max_bytes_limit_label),
                );

                if ui.button(s.run_limits_test_btn).clicked() {
                    self.run_limits_test(src);
                }

                ui.add_space(6.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    let color = match self.limits_passed {
                        Some(true) => egui::Color32::from_rgb(100, 230, 140),
                        Some(false) => egui::Color32::from_rgb(255, 110, 110),
                        None => egui::Color32::LIGHT_GRAY,
                    };
                    ui.colored_label(color, &self.limits_report);
                });
            }
            CodecLabMode::ExifOrientation => {
                ui.add(
                    egui::Slider::new(&mut self.exif_orientation, 1..=8)
                        .text(s.exif_orientation_label),
                );
                ui.small(exif_orientation_meaning(self.exif_orientation));
                ui.add_space(4.0);
                ui.small(s.exif_compare_note);
            }
        }
    }

    /// Encode `src` to PNG and decode it back under the currently configured [`ImageDecodeLimits`].
    fn run_limits_test(&mut self, src: &Mat) {
        let Ok(png_bytes) = imencode(ImageFormat::Png, src) else {
            self.limits_passed = Some(false);
            self.limits_report = "Failed to encode source PNG.".to_owned();
            return;
        };

        let limits = ImageDecodeLimits::default()
            .with_max_dimensions(self.max_width, self.max_height)
            .with_max_alloc_bytes(self.max_alloc_kib * 1024);

        match imdecode_with_limits(&png_bytes, ImreadMode::Color, &limits) {
            Ok(decoded) => {
                self.limits_passed = Some(true);
                self.limits_report = format!(
                    "ALLOWED: Decoded {}x{} ({} bytes) within limits ({}x{}, {} KiB).",
                    decoded.cols,
                    decoded.rows,
                    decoded.data.len(),
                    self.max_width,
                    self.max_height,
                    self.max_alloc_kib
                );
            }
            Err(err) => {
                self.limits_passed = Some(false);
                self.limits_report = format!("BLOCKED safely (Zero-Panic):\n{err}");
            }
        }
    }
}

/// Human-readable description of each standard EXIF Orientation tag (`1`–`8`).
#[must_use]
pub const fn exif_orientation_meaning(tag: u8) -> &'static str {
    match tag {
        1 => "1: Normal (0 deg)",
        2 => "2: Flip Horizontal",
        3 => "3: Rotate 180 deg",
        4 => "4: Flip Vertical",
        5 => "5: Transpose (Flip H + Rotate 90 CCW)",
        6 => "6: Rotate 90 deg CW",
        7 => "7: Transverse (Flip H + Rotate 90 CW)",
        8 => "8: Rotate 90 deg CCW",
        _ => "Unknown",
    }
}

/// Inject a minimal big-endian TIFF APP1 EXIF segment carrying `Orientation = orientation` (`1`–`8`)
/// immediately after the JPEG SOI marker (`0xFF 0xD8`).
pub fn inject_exif_orientation_jpeg(jpeg: &[u8], orientation: u8) -> Vec<u8> {
    if jpeg.len() < 2 || jpeg[0] != 0xFF || jpeg[1] != 0xD8 {
        return jpeg.to_vec();
    }

    // APP1 marker (FF E1) + length (34 bytes = 0x0022) + "Exif\0\0" + TIFF header + 1 IFD0 entry.
    let app1: [u8; 36] = [
        0xFF,
        0xE1, // APP1 marker
        0x00,
        0x22, // Segment length (34 bytes incl. length field)
        b'E',
        b'x',
        b'i',
        b'f',
        0x00,
        0x00, // Exif header
        b'M',
        b'M', // Big-endian byte order
        0x00,
        0x2A, // TIFF magic 42
        0x00,
        0x00,
        0x00,
        0x08, // Offset to IFD0 = 8
        0x00,
        0x01, // 1 directory entry
        0x01,
        0x12, // Tag 0x0112 = Orientation
        0x00,
        0x03, // Type 3 = SHORT (u16)
        0x00,
        0x00,
        0x00,
        0x01, // Count = 1
        0x00,
        orientation,
        0x00,
        0x00, // Value (big-endian u16 in first 2 bytes)
        0x00,
        0x00,
        0x00,
        0x00, // Next IFD offset = 0
    ];

    let mut out = Vec::with_capacity(jpeg.len() + app1.len());
    out.extend_from_slice(&jpeg[..2]);
    out.extend_from_slice(&app1);
    out.extend_from_slice(&jpeg[2..]);
    out
}

/// Build an asymmetric directional test card (`280×200`) with a bold letter `F`, top bar, and
/// orientation arrow so rotations and mirror flips are visually unmistakable.
fn build_directional_card(orientation: u8) -> Mat {
    let mut card = Mat::new_with_type(200, 280, 3, ElementType::U8);
    // Fill dark slate background.
    for px in card.data.as_chunks_mut::<3>().0 {
        *px = [42, 34, 28];
    }
    // Bright cyan top banner ("TOP").
    imgproc::rectangle(
        &mut card,
        Rect::new(0, 0, 280, 36),
        Scalar::new(235, 190, 40),
        -1,
    );
    imgproc::put_text(
        &mut card,
        &format!("RAW TAG={orientation}"),
        Point::new(14, 24),
        1.8,
        Scalar::new(20, 20, 25),
    );
    // Asymmetric large 'F' glyph on the left.
    imgproc::rectangle(
        &mut card,
        Rect::new(36, 56, 22, 120),
        Scalar::new(90, 240, 140),
        -1,
    );
    imgproc::rectangle(
        &mut card,
        Rect::new(36, 56, 86, 22),
        Scalar::new(90, 240, 140),
        -1,
    );
    imgproc::rectangle(
        &mut card,
        Rect::new(36, 106, 66, 20),
        Scalar::new(90, 240, 140),
        -1,
    );
    // Red-orange circle marker in bottom-right corner.
    imgproc::circle(
        &mut card,
        Point::new(225, 145),
        28,
        Scalar::new(70, 120, 255),
        -1,
    );
    card
}

/// Generate a `640×340` side-by-side canvas comparing the raw un-oriented JPEG pixels (left)
/// against `rustcv::imgcodecs::imdecode()` after automatic EXIF Orientation correction (right).
fn build_exif_comparison_canvas(orientation: u8) -> Mat {
    let raw_card = build_directional_card(orientation);
    let corrected = imencode(ImageFormat::Jpeg, &raw_card)
        .map(|jpg| inject_exif_orientation_jpeg(&jpg, orientation))
        .and_then(|exif_jpg| imdecode(&exif_jpg, ImreadMode::Color))
        .unwrap_or_else(|_| raw_card.clone());

    let mut canvas = Mat::new_with_type(340, 640, 3, ElementType::U8);
    for px in canvas.data.as_chunks_mut::<3>().0 {
        *px = [24, 22, 20];
    }

    imgproc::put_text(
        &mut canvas,
        "RAW JPEG PIXELS",
        Point::new(62, 28),
        1.6,
        Scalar::new(180, 190, 200),
    );
    imgproc::put_text(
        &mut canvas,
        "RUSTCV EXIF-CORRECTED",
        Point::new(365, 28),
        1.6,
        Scalar::new(100, 240, 150),
    );
    imgproc::line(
        &mut canvas,
        Point::new(320, 10),
        Point::new(320, 330),
        Scalar::new(80, 80, 90),
        2,
    );

    blit_centered(&raw_card, &mut canvas, Rect::new(10, 44, 300, 286));
    blit_centered(&corrected, &mut canvas, Rect::new(330, 44, 300, 286));
    canvas
}

/// Blit `src` centered inside `slot` of `dst` (clipping safely if larger).
fn blit_centered(src: &Mat, dst: &mut Mat, slot: Rect) {
    let dst_rows = dst.rows;
    let dst_cols = dst.cols;
    let off_x = slot.x + (slot.width - src.cols) / 2;
    let off_y = slot.y + (slot.height - src.rows) / 2;
    for r in 0..src.rows {
        let dy = off_y + r;
        if dy < 0 || dy >= dst_rows {
            continue;
        }
        let Ok(srow) = src.try_row_bytes(r) else {
            continue;
        };
        let Ok(drow) = dst.try_row_bytes_mut(dy) else {
            continue;
        };
        for c in 0..src.cols {
            let dx = off_x + c;
            if dx < 0 || dx >= dst_cols {
                continue;
            }
            let si = (c as usize) * 3;
            let di = (dx as usize) * 3;
            drow[di..di + 3].copy_from_slice(&srow[si..si + 3]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exif_orientations_1_through_8_decode_cleanly() {
        let card = build_directional_card(1);
        let base_jpg = imencode(ImageFormat::Jpeg, &card).expect("jpeg encode");

        for orient in 1u8..=8 {
            let exif_jpg = inject_exif_orientation_jpeg(&base_jpg, orient);
            let decoded = imdecode(&exif_jpg, ImreadMode::Color).expect("exif decode");
            if orient >= 5 {
                // Orientations 5..=8 transpose width and height (280x200 -> 200x280).
                assert_eq!((decoded.cols, decoded.rows), (200, 280), "orient={orient}");
            } else {
                assert_eq!((decoded.cols, decoded.rows), (280, 200), "orient={orient}");
            }
        }
    }

    #[test]
    fn decode_limits_blocks_oversized_image() {
        let card = build_directional_card(1);
        let png = imencode(ImageFormat::Png, &card).expect("png encode");
        let tight = ImageDecodeLimits::default().with_max_dimensions(64, 64);
        let err = imdecode_with_limits(&png, ImreadMode::Color, &tight).unwrap_err();
        assert!(matches!(err, rustcv::RustCvError::MemoryLimitExceeded(_)));
    }
}
