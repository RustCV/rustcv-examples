//! Module 2: Color Space Conversions & Geometric Transformations (`cvt_color_into`,
//! `flip_into`, `rotate_into`, `resize_into`, `letterbox_into`, `warp_affine_into`,
//! `warp_perspective_into`, and `remap_into`).

use std::time::Instant;

use eframe::egui;
use rustcv::imgproc::{
    self, BorderMode, ColorConversionCode, FlipCode, Interpolation, LetterboxInfo, RotateCode,
    Scalar,
};
use rustcv::{ElementType, Mat};

use crate::alloc_tracker::measure_allocations;
use crate::demos::{ensure_display_bgr, format_mat_summary, DemoBuffers, FrameMetrics};
use crate::i18n::Strings;

/// Active operator inside Module 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GeoOp {
    /// `cvt_color_into` (all 7 color conversion codes).
    #[default]
    CvtColor,
    /// `flip_into` (horizontal, vertical, both).
    Flip,
    /// `rotate_into` (90 CW, 180, 90 CCW).
    Rotate,
    /// `resize_into` (`Nearest` vs `Bilinear`).
    Resize,
    /// `letterbox_into` with interactive `LetterboxInfo::map_point_to_src` inspection.
    Letterbox,
    /// `warp_affine_into` driven by `get_rotation_matrix_2d`.
    WarpAffine,
    /// `warp_perspective_into` driven by 4 draggable canvas corners.
    WarpPerspective,
    /// `remap_into` driven by procedural `F32` lookup tables.
    Remap,
}

impl GeoOp {
    /// All Module 2 operators.
    pub const ALL: [Self; 8] = [
        Self::CvtColor,
        Self::Flip,
        Self::Rotate,
        Self::Resize,
        Self::Letterbox,
        Self::WarpAffine,
        Self::WarpPerspective,
        Self::Remap,
    ];

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::CvtColor => "cvt_color_into",
            Self::Flip => "flip_into",
            Self::Rotate => "rotate_into",
            Self::Resize => "resize_into",
            Self::Letterbox => "letterbox_into",
            Self::WarpAffine => "warp_affine_into",
            Self::WarpPerspective => "warp_perspective_into",
            Self::Remap => "remap_into (F32 LUT)",
        }
    }
}

/// Procedural `F32` coordinate lookup pattern for [`GeoOp::Remap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RemapPattern {
    /// Sinusoidal ripple distortion.
    #[default]
    Wave,
    /// Radial barrel lens distortion.
    Barrel,
    /// Radial pincushion lens distortion.
    Pincushion,
}

impl RemapPattern {
    /// All LUT patterns.
    pub const ALL: [Self; 3] = [Self::Wave, Self::Barrel, Self::Pincushion];

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Wave => "Sinusoidal Wave",
            Self::Barrel => "Barrel Lens",
            Self::Pincushion => "Pincushion Lens",
        }
    }
}

/// Interactive state for Module 2 (Color & Geometry).
pub struct ColorGeoState {
    /// Active operator.
    pub op: GeoOp,
    /// Selected color conversion code.
    pub color_code: ColorConversionCode,
    /// Selected flip axis.
    pub flip_code: FlipCode,
    /// Selected 90-degree rotation.
    pub rotate_code: RotateCode,
    /// Interpolation mode for `resize`, `letterbox`, `warp_*`, and `remap`.
    pub interp: Interpolation,
    /// Whether to use `BorderMode::Replicate` (otherwise `Constant(gray)`).
    pub replicate_border: bool,
    /// Target width for `resize` / `letterbox`.
    pub target_w: i32,
    /// Target height for `resize` / `letterbox`.
    pub target_h: i32,
    /// Affine rotation angle in degrees.
    pub angle_deg: f64,
    /// Affine isotropic scale factor.
    pub scale: f64,
    /// Four normalized destination corners `[TL, TR, BR, BL]` in `[0.0..1.0]` for perspective warp.
    pub corners_norm: [[f32; 2]; 4],
    /// Selected `F32` remap pattern.
    pub remap_pattern: RemapPattern,
    /// Remap distortion strength (`0.0..=1.0`).
    pub remap_strength: f32,
    /// Cached key `(rows, cols, pattern, strength_bits)` so `map_x`/`map_y` only rebuild on change.
    remap_cache_key: (i32, i32, RemapPattern, u32),
    /// Latest [`LetterboxInfo`] for hover coordinate mapping.
    pub last_letterbox: Option<LetterboxInfo>,
    /// Latest hovered pixel coordinate in destination space (updated by canvas).
    pub hover_dst_px: Option<(f64, f64)>,
}

impl Default for ColorGeoState {
    fn default() -> Self {
        Self {
            op: GeoOp::CvtColor,
            color_code: ColorConversionCode::BgrToHsv,
            flip_code: FlipCode::Horizontal,
            rotate_code: RotateCode::Rotate90Cw,
            interp: Interpolation::Bilinear,
            replicate_border: false,
            target_w: 640,
            target_h: 640,
            angle_deg: 20.0,
            scale: 0.9,
            corners_norm: [[0.10, 0.08], [0.90, 0.14], [0.95, 0.92], [0.05, 0.88]],
            remap_pattern: RemapPattern::Wave,
            remap_strength: 0.45,
            remap_cache_key: (0, 0, RemapPattern::Wave, 0),
            last_letterbox: None,
            hover_dst_px: None,
        }
    }
}

impl ColorGeoState {
    /// Reset perspective corner handles to a mild trapezoid.
    pub fn reset_corners(&mut self) {
        self.corners_norm = [[0.10, 0.08], [0.90, 0.14], [0.95, 0.92], [0.05, 0.88]];
    }

    /// Active [`BorderMode`].
    #[must_use]
    pub const fn border_mode(&self) -> BorderMode {
        if self.replicate_border {
            BorderMode::Replicate
        } else {
            BorderMode::Constant(Scalar::new(28, 32, 38))
        }
    }

    /// Execute the active operator and update `bufs.display_bgr` + `metrics`.
    pub fn process(&mut self, src: &Mat, bufs: &mut DemoBuffers, metrics: &mut FrameMetrics) {
        if src.is_empty() {
            return;
        }
        self.last_letterbox = None;

        match self.op {
            GeoOp::CvtColor => {
                // Prepare matching source layout for GrayToBgr / BgraToBgr outside measured scope.
                let use_gray = self.color_code == ColorConversionCode::GrayToBgr;
                let use_bgra = self.color_code == ColorConversionCode::BgraToBgr;
                if use_gray {
                    let _ = imgproc::cvt_color_into(
                        src,
                        &mut bufs.gray,
                        ColorConversionCode::BgrToGray,
                    );
                } else if use_bgra {
                    let _ =
                        imgproc::cvt_color_into(src, &mut bufs.aux, ColorConversionCode::BgrToBgra);
                }

                let input = if use_gray {
                    &bufs.gray
                } else if use_bgra {
                    &bufs.aux
                } else {
                    src
                };
                let code = self.color_code;

                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::cvt_color_into(input, &mut bufs.dst, code);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::Flip => {
                let code = self.flip_code;
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::flip_into(src, &mut bufs.dst, code);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::Rotate => {
                let code = self.rotate_code;
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::rotate_into(src, &mut bufs.dst, code);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::Resize => {
                let (w, h, interp) = (self.target_w.max(16), self.target_h.max(16), self.interp);
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::resize_into(src, &mut bufs.dst, w, h, interp);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::Letterbox => {
                let (w, h, interp) = (self.target_w.max(32), self.target_h.max(32), self.interp);
                let pad = Scalar::new(114, 114, 114);
                let t0 = Instant::now();
                let (info, allocs) = measure_allocations(|| {
                    imgproc::letterbox_into(src, &mut bufs.dst, w, h, pad, interp).ok()
                });
                self.last_letterbox = info;
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::WarpAffine => {
                let matrix = imgproc::get_rotation_matrix_2d(
                    f64::from(src.cols) * 0.5,
                    f64::from(src.rows) * 0.5,
                    self.angle_deg,
                    self.scale,
                );
                let border = self.border_mode();
                let interp = self.interp;
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::warp_affine_into(
                        src,
                        &mut bufs.dst,
                        &matrix,
                        src.cols,
                        src.rows,
                        interp,
                        border,
                    );
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::WarpPerspective => {
                let w = f64::from(src.cols);
                let h = f64::from(src.rows);
                let src_pts = [(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)];
                let dst_pts = [
                    (
                        f64::from(self.corners_norm[0][0]) * w,
                        f64::from(self.corners_norm[0][1]) * h,
                    ),
                    (
                        f64::from(self.corners_norm[1][0]) * w,
                        f64::from(self.corners_norm[1][1]) * h,
                    ),
                    (
                        f64::from(self.corners_norm[2][0]) * w,
                        f64::from(self.corners_norm[2][1]) * h,
                    ),
                    (
                        f64::from(self.corners_norm[3][0]) * w,
                        f64::from(self.corners_norm[3][1]) * h,
                    ),
                ];
                let homography = solve_homography(src_pts, dst_pts)
                    .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
                let border = self.border_mode();
                let interp = self.interp;

                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::warp_perspective_into(
                        src,
                        &mut bufs.dst,
                        &homography,
                        src.cols,
                        src.rows,
                        interp,
                        border,
                    );
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            GeoOp::Remap => {
                let cache_key = (
                    src.rows,
                    src.cols,
                    self.remap_pattern,
                    self.remap_strength.to_bits(),
                );
                if self.remap_cache_key != cache_key {
                    build_remap_luts(
                        src.rows,
                        src.cols,
                        self.remap_pattern,
                        self.remap_strength,
                        &mut bufs.map_x,
                        &mut bufs.map_y,
                    );
                    self.remap_cache_key = cache_key;
                }
                let border = self.border_mode();
                let interp = self.interp;

                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::remap_into(
                        src,
                        &mut bufs.dst,
                        &bufs.map_x,
                        &bufs.map_y,
                        interp,
                        border,
                    );
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
        }

        metrics.output_summary = format_mat_summary(&bufs.dst);
        ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
    }

    /// Render the right-hand inspector controls for Module 2.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &Strings) {
        ui.label(s.geo_desc);
        ui.separator();

        ui.label(s.operator_label);
        egui::ComboBox::from_id_salt("geo_op")
            .selected_text(self.op.label())
            .show_ui(ui, |ui| {
                for op in GeoOp::ALL {
                    ui.selectable_value(&mut self.op, op, op.label());
                }
            });
        ui.add_space(6.0);

        match self.op {
            GeoOp::CvtColor => {
                ui.label(s.color_code_label);
                let codes = [
                    ColorConversionCode::BgrToRgb,
                    ColorConversionCode::RgbToBgr,
                    ColorConversionCode::BgrToGray,
                    ColorConversionCode::GrayToBgr,
                    ColorConversionCode::BgrToHsv,
                    ColorConversionCode::BgraToBgr,
                    ColorConversionCode::BgrToBgra,
                ];
                egui::ComboBox::from_id_salt("geo_cvt_code")
                    .selected_text(format!("{:?}", self.color_code))
                    .show_ui(ui, |ui| {
                        for c in codes {
                            ui.selectable_value(&mut self.color_code, c, format!("{c:?}"));
                        }
                    });
            }
            GeoOp::Flip => {
                ui.label(s.flip_code_label);
                for f in [FlipCode::Horizontal, FlipCode::Vertical, FlipCode::Both] {
                    ui.radio_value(&mut self.flip_code, f, format!("{f:?}"));
                }
            }
            GeoOp::Rotate => {
                ui.label(s.rotate_code_label);
                for r in [
                    RotateCode::Rotate90Cw,
                    RotateCode::Rotate180,
                    RotateCode::Rotate90Ccw,
                ] {
                    ui.radio_value(&mut self.rotate_code, r, format!("{r:?}"));
                }
            }
            GeoOp::Resize | GeoOp::Letterbox => {
                ui.add(egui::Slider::new(&mut self.target_w, 64..=1280).text(s.width_label));
                ui.add(egui::Slider::new(&mut self.target_h, 64..=960).text(s.height_label));
                ui.label(s.interp_label);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.interp, Interpolation::Nearest, "Nearest");
                    ui.radio_value(&mut self.interp, Interpolation::Bilinear, "Bilinear");
                });
                if self.op == GeoOp::Letterbox {
                    ui.separator();
                    ui.small(s.letterbox_hover_hint);
                    if let Some(info) = self.last_letterbox {
                        ui.monospace(format!(
                            "scale={:.3}, pad=({}, {}), active={}x{}",
                            info.scale,
                            info.pad_x,
                            info.pad_y,
                            info.resized_width,
                            info.resized_height
                        ));
                        if let Some((dx, dy)) = self.hover_dst_px {
                            let (sx, sy) = info.map_point_to_src(dx, dy);
                            ui.monospace(format!("dst({dx:.1}, {dy:.1}) -> src({sx:.1}, {sy:.1})"));
                        }
                    }
                }
            }
            GeoOp::WarpAffine => {
                ui.add(egui::Slider::new(&mut self.angle_deg, -180.0..=180.0).text(s.angle_label));
                ui.add(egui::Slider::new(&mut self.scale, 0.25..=2.0).text(s.scale_label));
                self.interp_and_border_ui(ui, s);
            }
            GeoOp::WarpPerspective => {
                ui.small(s.perspective_hint);
                if ui.button(s.reset_corners_btn).clicked() {
                    self.reset_corners();
                }
                self.interp_and_border_ui(ui, s);
            }
            GeoOp::Remap => {
                ui.label(s.remap_mode_label);
                for pat in RemapPattern::ALL {
                    ui.radio_value(&mut self.remap_pattern, pat, pat.label());
                }
                ui.add(
                    egui::Slider::new(&mut self.remap_strength, 0.0..=1.0)
                        .text(s.remap_strength_label),
                );
                self.interp_and_border_ui(ui, s);
            }
        }
    }

    /// Shared interpolation and border-mode controls for `warp_*` and `remap`.
    fn interp_and_border_ui(&mut self, ui: &mut egui::Ui, s: &Strings) {
        ui.label(s.interp_label);
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.interp, Interpolation::Nearest, "Nearest");
            ui.radio_value(&mut self.interp, Interpolation::Bilinear, "Bilinear");
        });
        ui.label(s.border_label);
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.replicate_border, false, "Constant");
            ui.radio_value(&mut self.replicate_border, true, "Replicate");
        });
    }
}

/// Build per-pixel `F32` coordinate lookup tables `(map_x, map_y)` for `remap_into`.
fn build_remap_luts(
    rows: i32,
    cols: i32,
    pattern: RemapPattern,
    strength: f32,
    map_x: &mut Mat,
    map_y: &mut Mat,
) {
    let _ = map_x.ensure_size(rows, cols, 1, ElementType::F32);
    let _ = map_y.ensure_size(rows, cols, 1, ElementType::F32);
    let cx = cols as f32 * 0.5;
    let cy = rows as f32 * 0.5;
    let inv_rx = 1.0 / cx.max(1.0);
    let inv_ry = 1.0 / cy.max(1.0);

    for r in 0..rows {
        if let (Ok(rx), Ok(ry)) = (map_x.try_row_bytes_mut(r), map_y.try_row_bytes_mut(r)) {
            let (xs, _) = rx.as_chunks_mut::<4>();
            let (ys, _) = ry.as_chunks_mut::<4>();
            let yf = r as f32;
            let ny = (yf - cy) * inv_ry;
            for c in 0..cols as usize {
                let xf = c as f32;
                let nx = (xf - cx) * inv_rx;
                let (sx, sy) = match pattern {
                    RemapPattern::Wave => (
                        xf + (yf * 0.05).sin() * 24.0 * strength,
                        yf + (xf * 0.05).cos() * 24.0 * strength,
                    ),
                    RemapPattern::Barrel => {
                        let r2 = nx * nx + ny * ny;
                        let factor = 1.0 + 0.45 * strength * r2;
                        (cx + nx * factor * cx, cy + ny * factor * cy)
                    }
                    RemapPattern::Pincushion => {
                        let r2 = nx * nx + ny * ny;
                        let factor = (1.0 - 0.35 * strength * r2).max(0.2);
                        (cx + nx * factor * cx, cy + ny * factor * cy)
                    }
                };
                xs[c] = sx.to_ne_bytes();
                ys[c] = sy.to_ne_bytes();
            }
        }
    }
}

/// Solve a 3×3 projective homography `H` (`h22 = 1`) mapping 4 source points to 4 destination
/// points using partial-pivoting Gaussian elimination over an 8×8 linear system.
pub fn solve_homography(src: [(f64, f64); 4], dst: [(f64, f64); 4]) -> Option<[f64; 9]> {
    let mut a = [[0.0f64; 9]; 8];
    for i in 0..4 {
        let (x, y) = src[i];
        let (u, v) = dst[i];
        a[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
        a[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
    }

    for col in 0..8 {
        let mut pivot = col;
        let mut max_val = a[col][col].abs();
        for (r, row) in a.iter().enumerate().skip(col + 1) {
            if row[col].abs() > max_val {
                max_val = row[col].abs();
                pivot = r;
            }
        }
        if max_val < 1e-12 {
            return None;
        }
        a.swap(col, pivot);

        let diag = a[col][col];
        for v in &mut a[col][col..9] {
            *v /= diag;
        }
        let pivot_row = a[col];
        for (r, row) in a.iter_mut().enumerate() {
            if r != col {
                let factor = row[col];
                for c in col..9 {
                    row[c] -= factor * pivot_row[c];
                }
            }
        }
    }

    Some([
        a[0][8], a[1][8], a[2][8], a[3][8], a[4][8], a[5][8], a[6][8], a[7][8], 1.0,
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{render_synthetic_frame, SyntheticScene};

    #[test]
    fn identity_homography_solves_accurately() {
        let pts = [(0.0, 0.0), (640.0, 0.0), (640.0, 480.0), (0.0, 480.0)];
        let h = solve_homography(pts, pts).expect("identity homography must solve");
        let expected = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
        for (got, exp) in h.iter().zip(expected.iter()) {
            assert!((got - exp).abs() < 1e-9, "got={got}, exp={exp}");
        }
    }

    #[test]
    fn all_color_geo_ops_are_zero_alloc_in_steady_state() {
        let mut src = Mat::empty();
        render_synthetic_frame(&mut src, SyntheticScene::GeometricGrid, 0.2);
        let mut state = ColorGeoState::default();
        let mut bufs = DemoBuffers::default();
        let mut metrics = FrameMetrics::default();

        for op in GeoOp::ALL {
            state.op = op;
            state.process(&src, &mut bufs, &mut metrics); // warm-up
            state.process(&src, &mut bufs, &mut metrics); // steady state
            assert_eq!(
                metrics.op_allocs.count, 0,
                "expected 0 steady-state allocs for {op:?}"
            );
            assert!(!bufs.display_bgr.is_empty());
        }
    }
}
