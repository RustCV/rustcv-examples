//! Module 4: 2D Raster Drawing Primitives (`rectangle`, `line`, `circle`, `polylines`,
//! outlined & filled `thickness < 0`), built-in 5x7 ASCII bitmap font (`put_text`), and
//! optional TrueType/OpenType rendering (`put_text_with_font` via `ab_glyph`).

use std::path::Path;
use std::time::Instant;

use eframe::egui;
use rustcv::imgproc::{self, Font, Point, Rect, Scalar};
use rustcv::Mat;

use crate::alloc_tracker::measure_allocations;
use crate::demos::{
    copy_mat_into, ensure_display_bgr, format_mat_summary, DemoBuffers, FrameMetrics,
};
use crate::i18n::{find_system_ttf_font, Strings};

/// Interactive state for Module 4 (2D Drawing & Fonts).
pub struct DrawingFontState {
    /// Overlay geometric primitives (`rectangle`, `line`, `circle`, `polylines`).
    pub draw_shapes: bool,
    /// Fill shapes (`thickness = -1`) instead of stroking outlines.
    pub filled: bool,
    /// Stroke thickness when `filled == false`.
    pub thickness: i32,
    /// User-editable overlay text string.
    pub text: String,
    /// Show zero-payload built-in 5x7 ASCII bitmap font (`put_text`).
    pub show_bitmap_font: bool,
    /// Bitmap font scale multiplier.
    pub bitmap_scale: f32,
    /// Show TrueType/OpenType font (`put_text_with_font` via `ab_glyph`).
    pub show_ttf_font: bool,
    /// TTF font scale factor (maps to pixel size).
    pub ttf_scale: f32,
    /// Loaded `rustcv::imgproc::Font` (auto-discovered from system TTF at startup if available).
    loaded_font: Option<Font>,
    /// Display name of the loaded font file.
    pub font_status: String,
}

impl Default for DrawingFontState {
    fn default() -> Self {
        let mut state = Self {
            draw_shapes: true,
            filled: false,
            thickness: 3,
            text: "RustCV 0.3.1 Drawing & ab_glyph TTF".to_owned(),
            show_bitmap_font: true,
            bitmap_scale: 2.0,
            show_ttf_font: true,
            ttf_scale: 1.4,
            loaded_font: None,
            font_status: "No TTF font loaded".to_owned(),
        };
        if let Some(path) = find_system_ttf_font() {
            state.load_font_from_path(&path);
        }
        state
    }
}

impl DrawingFontState {
    /// Load a `.ttf` or `.otf` font file via `rustcv::imgproc::Font::from_file`.
    pub fn load_font_from_path(&mut self, path: &Path) {
        match Font::from_file(path) {
            Ok(font) => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("font.ttf")
                    .to_owned();
                self.loaded_font = Some(font);
                self.font_status = format!("Loaded: {name}");
            }
            Err(e) => {
                self.font_status = format!("Load failed: {e}");
            }
        }
    }

    /// Execute the 2D drawing & font rendering pipeline and update `bufs.display_bgr` + `metrics`.
    pub fn process(&mut self, src: &Mat, bufs: &mut DemoBuffers, metrics: &mut FrameMetrics) {
        if src.is_empty() {
            return;
        }
        copy_mat_into(src, &mut bufs.dst);

        let w = bufs.dst.cols;
        let h = bufs.dst.rows;
        let thick = if self.filled {
            -1
        } else {
            self.thickness.max(1)
        };

        let t0 = Instant::now();
        let (_, allocs) = measure_allocations(|| {
            if self.draw_shapes {
                imgproc::rectangle(
                    &mut bufs.dst,
                    Rect::new(w / 12, h / 5, w / 4, h / 3),
                    Scalar::new(60, 230, 120),
                    thick,
                );
                imgproc::circle(
                    &mut bufs.dst,
                    Point::new((w * 3) / 4, h / 2),
                    (w.min(h) / 6).max(12),
                    Scalar::new(70, 170, 255),
                    thick,
                );
                imgproc::line(
                    &mut bufs.dst,
                    Point::new(w / 10, (h * 4) / 5),
                    Point::new((w * 9) / 10, (h * 4) / 5),
                    Scalar::new(255, 220, 60),
                    self.thickness.max(1),
                );
                let star = [
                    Point::new(w / 2, h / 5),
                    Point::new(w / 2 + 55, h / 2),
                    Point::new(w / 2, (h * 7) / 10),
                    Point::new(w / 2 - 55, h / 2),
                ];
                imgproc::polylines(
                    &mut bufs.dst,
                    &star,
                    true,
                    Scalar::new(220, 90, 255),
                    self.thickness.max(1),
                );
            }

            if self.show_bitmap_font {
                imgproc::put_text(
                    &mut bufs.dst,
                    &self.text,
                    Point::new(20, 42),
                    self.bitmap_scale,
                    Scalar::new(255, 255, 255),
                );
            }

            if self.show_ttf_font {
                if let Some(ref font) = self.loaded_font {
                    imgproc::put_text_with_font(
                        &mut bufs.dst,
                        &self.text,
                        Point::new(20, 96),
                        self.ttf_scale,
                        Scalar::new(90, 245, 255),
                        font,
                    );
                }
            }
        });

        metrics.op_time_us = t0.elapsed().as_micros() as u64;
        metrics.op_allocs = allocs;
        metrics.output_summary = format_mat_summary(&bufs.dst);
        ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
    }

    /// Render the right-hand inspector controls for Module 4.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &Strings) {
        ui.label(s.drawing_desc);
        ui.separator();

        ui.checkbox(&mut self.draw_shapes, s.draw_shapes_label);
        if self.draw_shapes {
            ui.checkbox(&mut self.filled, s.draw_filled_label);
            if !self.filled {
                ui.add(egui::Slider::new(&mut self.thickness, 1..=12).text(s.thickness_label));
            }
        }

        ui.separator();
        ui.label(s.text_input_label);
        ui.text_edit_singleline(&mut self.text);
        ui.add_space(4.0);

        ui.checkbox(&mut self.show_bitmap_font, s.show_bitmap_font_label);
        if self.show_bitmap_font {
            ui.add(egui::Slider::new(&mut self.bitmap_scale, 1.0..=4.0).text(s.bitmap_scale_label));
        }

        ui.separator();
        ui.checkbox(&mut self.show_ttf_font, s.show_ttf_font_label);
        if self.show_ttf_font {
            ui.add(egui::Slider::new(&mut self.ttf_scale, 0.5..=3.0).text(s.ttf_scale_label));
            ui.small(&self.font_status);
            if ui.button(s.load_ttf_btn).clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("TrueType / OpenType Font", &["ttf", "otf"])
                    .pick_file()
                {
                    self.load_font_from_path(&path);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{render_synthetic_frame, SyntheticScene};

    #[test]
    fn drawing_primitives_and_bitmap_font_are_zero_alloc() {
        let mut src = Mat::empty();
        render_synthetic_frame(&mut src, SyntheticScene::GeometricGrid, 0.0);
        let mut state = DrawingFontState {
            show_ttf_font: false,
            ..Default::default()
        };
        let mut bufs = DemoBuffers::default();
        let mut metrics = FrameMetrics::default();

        state.process(&src, &mut bufs, &mut metrics); // warm-up
        state.process(&src, &mut bufs, &mut metrics); // steady state
        assert_eq!(metrics.op_allocs.count, 0);
        assert!(!bufs.display_bgr.is_empty());
    }
}
