//! Module 1: Core Data Model & Zero-Copy ROI (`Mat`, `MatView`/`MatViewMut`, `ScratchBuf`,
//! `ColorSpace`/`ColorRange`, and `RustCvError` zero-panic sandbox).

use std::time::Instant;

use eframe::egui;
use rustcv::imgproc::{self, ColorMap, Rect, Scalar};
use rustcv::{ColorRange, ColorSpace, ElementType, Mat, RustCvError};

use crate::alloc_tracker::measure_allocations;
use crate::demos::{
    copy_mat_into, ensure_display_bgr, format_mat_summary, DemoBuffers, FrameMetrics,
};
use crate::i18n::Strings;

/// In-place effect applied strictly inside the zero-copy `Mat::roi_mut()` rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RoiEffect {
    /// Invert BGR pixel values in-place inside the ROI.
    #[default]
    Invert,
    /// Desaturate to luma in-place inside the ROI.
    Desaturate,
    /// Boost brightness (+60 saturating) in-place inside the ROI.
    Brighten,
}

impl RoiEffect {
    /// All ROI effects.
    pub const ALL: [Self; 3] = [Self::Invert, Self::Desaturate, Self::Brighten];

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Invert => "Invert (Zero-Copy)",
            Self::Desaturate => "Desaturate (Zero-Copy)",
            Self::Brighten => "Brighten +60 (Zero-Copy)",
        }
    }
}

/// Multi-type `Mat` visualization mode demonstrating `U8`, `U16`, `F32`, and 4-channel `BGRA32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatTypeMode {
    /// Standard 3-channel `U8` BGR24 with interactive zero-copy `MatViewMut` ROI.
    #[default]
    U8BgrWithRoi,
    /// Real 1-channel `U16` (16-bit synthetic depth ramp) mapped to `Jet` false color.
    U16Depth,
    /// Real 1-channel `F32` normalized horizontal gradient magnitude mapped to `Inferno`.
    F32Gradient,
    /// 4-channel `U8` `BGRA32` matrix with alpha channel metadata.
    U8Bgra4Ch,
}

impl MatTypeMode {
    /// All preview modes.
    pub const ALL: [Self; 4] = [
        Self::U8BgrWithRoi,
        Self::U16Depth,
        Self::F32Gradient,
        Self::U8Bgra4Ch,
    ];

    /// Short display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::U8BgrWithRoi => "U8 3ch BGR + ROI",
            Self::U16Depth => "U16 1ch Depth (Jet)",
            Self::F32Gradient => "F32 1ch Gradient (Inferno)",
            Self::U8Bgra4Ch => "U8 4ch BGRA32",
        }
    }
}

/// Interactive state for Module 1 (Core Model & ROI).
pub struct CoreMatState {
    /// Selected `Mat` element type demonstration.
    pub type_mode: MatTypeMode,
    /// Selected in-place ROI effect.
    pub roi_effect: RoiEffect,
    /// Normalized ROI rectangle `[x0, y0, x1, y1]` in `[0.0, 1.0]`.
    pub roi_norm: [f32; 4],
    /// Selected `ColorSpace` metadata tag attached to output `Mat`.
    pub color_space: ColorSpace,
    /// Selected `ColorRange` metadata tag attached to output `Mat`.
    pub color_range: ColorRange,
    /// Last structured `RustCvError` captured in the Zero-Panic Error Sandbox.
    pub last_error_report: String,
    /// Reusable `U16` matrix for zero-alloc depth demo.
    u16_mat: Mat,
    /// Reusable `F32` matrix for zero-alloc gradient demo.
    f32_mat: Mat,
}

impl Default for CoreMatState {
    fn default() -> Self {
        Self {
            type_mode: MatTypeMode::U8BgrWithRoi,
            roi_effect: RoiEffect::Invert,
            roi_norm: [0.22, 0.22, 0.78, 0.78],
            color_space: ColorSpace::Srgb,
            color_range: ColorRange::Full,
            last_error_report: String::new(),
            u16_mat: Mat::empty(),
            f32_mat: Mat::empty(),
        }
    }
}

impl CoreMatState {
    /// Reset the interactive ROI to the centered default box.
    pub fn reset_roi(&mut self) {
        self.roi_norm = [0.22, 0.22, 0.78, 0.78];
    }

    /// Compute the pixel-space [`Rect`] clamped safely within `(cols, rows)`.
    #[must_use]
    pub fn roi_rect(&self, cols: i32, rows: i32) -> Rect {
        let x0 = (self.roi_norm[0].min(self.roi_norm[2]).clamp(0.0, 0.98) * cols as f32) as i32;
        let y0 = (self.roi_norm[1].min(self.roi_norm[3]).clamp(0.0, 0.98) * rows as f32) as i32;
        let x1 = (self.roi_norm[0].max(self.roi_norm[2]).clamp(0.02, 1.0) * cols as f32) as i32;
        let y1 = (self.roi_norm[1].max(self.roi_norm[3]).clamp(0.02, 1.0) * rows as f32) as i32;
        Rect::new(
            x0,
            y0,
            (x1 - x0).max(4).min(cols - x0),
            (y1 - y0).max(4).min(rows - y0),
        )
    }

    /// Execute the active Core Model / ROI showcase and populate `bufs.display_bgr` + `metrics`.
    pub fn process(&mut self, src: &Mat, bufs: &mut DemoBuffers, metrics: &mut FrameMetrics) {
        if src.is_empty() {
            return;
        }

        match self.type_mode {
            MatTypeMode::U8BgrWithRoi => {
                copy_mat_into(src, &mut bufs.dst);
                bufs.dst.color_space = self.color_space;
                bufs.dst.color_range = self.color_range;
                let roi_rect = self.roi_rect(bufs.dst.cols, bufs.dst.rows);

                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    if let Ok(mut view) = bufs.dst.roi_mut(roi_rect) {
                        for r in 0..view.rows() {
                            let row = view.row_bytes_mut(r);
                            let (pixels, _) = row.as_chunks_mut::<3>();
                            match self.roi_effect {
                                RoiEffect::Invert => {
                                    for px in pixels {
                                        px[0] = 255 - px[0];
                                        px[1] = 255 - px[1];
                                        px[2] = 255 - px[2];
                                    }
                                }
                                RoiEffect::Desaturate => {
                                    for px in pixels {
                                        let y = ((29u32 * u32::from(px[0])
                                            + 150 * u32::from(px[1])
                                            + 77 * u32::from(px[2])
                                            + 128)
                                            >> 8)
                                            as u8;
                                        *px = [y, y, y];
                                    }
                                }
                                RoiEffect::Brighten => {
                                    for px in pixels {
                                        px[0] = px[0].saturating_add(60);
                                        px[1] = px[1].saturating_add(60);
                                        px[2] = px[2].saturating_add(60);
                                    }
                                }
                            }
                        }
                    }
                    // Outline the active ROI in-place (zero allocations).
                    imgproc::rectangle(&mut bufs.dst, roi_rect, Scalar::new(0, 220, 255), 2);
                });

                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
                metrics.output_summary = format!(
                    "{} | ROI {}x{}@({},{})",
                    format_mat_summary(&bufs.dst),
                    roi_rect.width,
                    roi_rect.height,
                    roi_rect.x,
                    roi_rect.y
                );
                ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
            }
            MatTypeMode::U16Depth => {
                // Build a real ElementType::U16 single-channel depth matrix (0..65535 mm),
                // then normalize to U8 and apply the Jet colormap using zero-alloc *_into.
                let _ = self
                    .u16_mat
                    .ensure_size(src.rows, src.cols, 1, ElementType::U16);
                let _ = bufs
                    .gray
                    .ensure_size(src.rows, src.cols, 1, ElementType::U8);

                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    for r in 0..src.rows {
                        if let (Ok(srow), Ok(u16_row), Ok(grow)) = (
                            src.try_row_bytes(r),
                            self.u16_mat.try_row_bytes_mut(r),
                            bufs.gray.try_row_bytes_mut(r),
                        ) {
                            let (spx, _) = srow.as_chunks::<3>();
                            let (d16, _) = u16_row.as_chunks_mut::<2>();
                            for (c, (px, out16)) in spx.iter().zip(d16.iter_mut()).enumerate() {
                                let luma = ((29u32 * u32::from(px[0])
                                    + 150 * u32::from(px[1])
                                    + 77 * u32::from(px[2]))
                                    >> 8) as u16;
                                // Combine radial distance + luma into a 16-bit depth value.
                                let depth_mm =
                                    luma.saturating_mul(200).saturating_add((c as u16) * 20);
                                *out16 = depth_mm.to_ne_bytes();
                                grow[c] = (depth_mm >> 8) as u8;
                            }
                        }
                    }
                    let _ = imgproc::apply_color_map_into(&bufs.gray, &mut bufs.dst, ColorMap::Jet);
                });

                self.u16_mat.color_space = self.color_space;
                self.u16_mat.color_range = self.color_range;
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
                metrics.output_summary = format_mat_summary(&self.u16_mat);
                ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
            }
            MatTypeMode::F32Gradient => {
                // Compute a real ElementType::F32 normalized horizontal gradient magnitude matrix,
                // then visualize it with the Inferno colormap.
                let _ = self
                    .f32_mat
                    .ensure_size(src.rows, src.cols, 1, ElementType::F32);
                let _ = bufs
                    .gray
                    .ensure_size(src.rows, src.cols, 1, ElementType::U8);

                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    for r in 0..src.rows {
                        if let (Ok(srow), Ok(f32_row), Ok(grow)) = (
                            src.try_row_bytes(r),
                            self.f32_mat.try_row_bytes_mut(r),
                            bufs.gray.try_row_bytes_mut(r),
                        ) {
                            let (spx, _) = srow.as_chunks::<3>();
                            let (df32, _) = f32_row.as_chunks_mut::<4>();
                            for c in 0..spx.len() {
                                let left = spx[c.saturating_sub(1)];
                                let right = spx[(c + 1).min(spx.len() - 1)];
                                let gx = (f32::from(right[1]) - f32::from(left[1])).abs() / 255.0;
                                let mag = (gx * 2.5).min(1.0);
                                df32[c] = mag.to_ne_bytes();
                                grow[c] = (mag * 255.0) as u8;
                            }
                        }
                    }
                    let _ =
                        imgproc::apply_color_map_into(&bufs.gray, &mut bufs.dst, ColorMap::Inferno);
                });

                self.f32_mat.color_space = self.color_space;
                self.f32_mat.color_range = self.color_range;
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
                metrics.output_summary = format_mat_summary(&self.f32_mat);
                ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
            }
            MatTypeMode::U8Bgra4Ch => {
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::cvt_color_into(
                        src,
                        &mut bufs.dst,
                        imgproc::ColorConversionCode::BgrToBgra,
                    );
                });
                bufs.dst.color_space = self.color_space;
                bufs.dst.color_range = self.color_range;
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
                metrics.output_summary = format_mat_summary(&bufs.dst);
                ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
            }
        }
    }

    /// Render the right-hand inspector controls for Module 1.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &Strings, src: &Mat) {
        ui.label(s.core_desc);
        ui.separator();

        ui.label(s.mat_type_mode_label);
        egui::ComboBox::from_id_salt("core_mat_type")
            .selected_text(self.type_mode.label())
            .show_ui(ui, |ui| {
                for mode in MatTypeMode::ALL {
                    ui.selectable_value(&mut self.type_mode, mode, mode.label());
                }
            });

        if self.type_mode == MatTypeMode::U8BgrWithRoi {
            ui.add_space(6.0);
            ui.small(s.roi_hint);
            ui.label(s.roi_op_label);
            egui::ComboBox::from_id_salt("core_roi_effect")
                .selected_text(self.roi_effect.label())
                .show_ui(ui, |ui| {
                    for eff in RoiEffect::ALL {
                        ui.selectable_value(&mut self.roi_effect, eff, eff.label());
                    }
                });
            if ui.button(s.reset_roi_btn).clicked() {
                self.reset_roi();
            }
        }

        ui.separator();
        ui.label(s.color_space_label);
        egui::ComboBox::from_id_salt("core_color_space")
            .selected_text(format!("{:?}", self.color_space))
            .show_ui(ui, |ui| {
                for cs in [ColorSpace::Srgb, ColorSpace::Bt601, ColorSpace::Bt709] {
                    ui.selectable_value(&mut self.color_space, cs, format!("{cs:?}"));
                }
            });

        ui.label(s.color_range_label);
        egui::ComboBox::from_id_salt("core_color_range")
            .selected_text(format!("{:?}", self.color_range))
            .show_ui(ui, |ui| {
                for cr in [ColorRange::Full, ColorRange::Limited] {
                    ui.selectable_value(&mut self.color_range, cr, format!("{cr:?}"));
                }
            });

        ui.separator();
        ui.strong(s.error_sandbox_title);
        ui.add_space(4.0);

        if ui.button(s.err_invalid_dims_btn).clicked() {
            let err = Mat::try_new_with_type(-16, 640, 3, ElementType::U8).unwrap_err();
            self.last_error_report = format_error(&err);
        }
        if ui.button(s.err_invalid_roi_btn).clicked() {
            let err = src.roi(Rect::new(99_999, 99_999, 100, 100)).unwrap_err();
            self.last_error_report = format_error(&err);
        }
        if ui.button(s.err_bad_channels_btn).clicked() {
            let gray = Mat::new_with_type(16, 16, 1, ElementType::U8);
            let err =
                imgproc::cvt_color(&gray, imgproc::ColorConversionCode::BgrToRgb).unwrap_err();
            self.last_error_report = format_error(&err);
        }
        if ui.button(s.err_bad_format_btn).clicked() {
            let f32_m = Mat::new_with_type(16, 16, 1, ElementType::F32);
            let err = imgproc::gaussian_blur(&f32_m, imgproc::BlurKernel::Size3).unwrap_err();
            self.last_error_report = format_error(&err);
        }

        if !self.last_error_report.is_empty() {
            ui.add_space(6.0);
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.monospace(&self.last_error_report);
            });
        }
    }
}

/// Format a structured [`RustCvError`] cleanly for display in the sandbox.
fn format_error(err: &RustCvError) -> String {
    format!("Variant: {err:?}\nDisplay: {err}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{render_synthetic_frame, SyntheticScene};

    #[test]
    fn core_mat_modes_execute_without_panic() {
        let mut src = Mat::empty();
        render_synthetic_frame(&mut src, SyntheticScene::GeometricGrid, 0.5);
        let mut state = CoreMatState::default();
        let mut bufs = DemoBuffers::default();
        let mut metrics = FrameMetrics::default();

        for mode in MatTypeMode::ALL {
            state.type_mode = mode;
            // Warm-up pass allocates reusable buffers.
            state.process(&src, &mut bufs, &mut metrics);
            // Steady-state pass must perform zero heap allocations.
            state.process(&src, &mut bufs, &mut metrics);
            assert_eq!(
                metrics.op_allocs.count, 0,
                "expected 0 steady-state allocs for {mode:?}"
            );
            assert!(!bufs.display_bgr.is_empty());
        }
    }
}
