//! Module 3: Spatial Filtering, Edge Detection, Thresholding, CLAHE & False-Color Colormaps
//! (`gaussian_blur_into`, `box_blur_into`, `sharpen_into`, `sobel_into`, `canny_into`,
//! `threshold_into`, `clahe_into`, and `apply_color_map_into`).

use std::time::Instant;

use eframe::egui;
use rustcv::imgproc::{self, BlurKernel, ColorConversionCode, ColorMap, ThresholdType};
use rustcv::Mat;

use crate::alloc_tracker::measure_allocations;
use crate::demos::{ensure_display_bgr, format_mat_summary, DemoBuffers, FrameMetrics};
use crate::i18n::Strings;

/// Active operator in Module 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FilterOp {
    /// Separable 3×3 or 5×5 Gaussian blur.
    GaussianBlur,
    /// Separable box blur (`ksize` odd).
    BoxBlur,
    /// 3×3 unsharp-mask sharpen filter.
    Sharpen,
    /// 3×3 Sobel gradient magnitude.
    Sobel,
    /// Full 4-stage Canny edge detector in `ScratchBuf`.
    #[default]
    Canny,
    /// Binary / Mean / Otsu thresholding.
    Threshold,
    /// Contrast-Limited Adaptive Histogram Equalization (CLAHE).
    Clahe,
    /// False-color LUT mapping (`Jet` / `Inferno`).
    ColorMap,
}

impl FilterOp {
    /// All Module 3 operators.
    pub const ALL: [Self; 8] = [
        Self::GaussianBlur,
        Self::BoxBlur,
        Self::Sharpen,
        Self::Sobel,
        Self::Canny,
        Self::Threshold,
        Self::Clahe,
        Self::ColorMap,
    ];

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::GaussianBlur => "gaussian_blur_into",
            Self::BoxBlur => "box_blur_into",
            Self::Sharpen => "sharpen_into",
            Self::Sobel => "sobel_into",
            Self::Canny => "canny_into",
            Self::Threshold => "threshold_into",
            Self::Clahe => "clahe_into",
            Self::ColorMap => "apply_color_map_into",
        }
    }
}

/// UI selection for [`ThresholdType`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ThreshMode {
    /// Fixed binary threshold.
    Binary,
    /// Global mean adaptive threshold.
    Mean,
    /// Automatic Otsu threshold maximizing between-class variance.
    #[default]
    Otsu,
}

/// Interactive state for Module 3 (Filter & Edges).
pub struct FilterEdgeState {
    /// Active operator.
    pub op: FilterOp,
    /// Gaussian kernel size.
    pub gaussian_kernel: BlurKernel,
    /// Box blur kernel size (forced odd in `3..=15`).
    pub box_ksize: i32,
    /// Canny low hysteresis threshold.
    pub canny_low: u8,
    /// Canny high hysteresis threshold.
    pub canny_high: u8,
    /// Threshold strategy.
    pub thresh_mode: ThreshMode,
    /// Fixed threshold value for `ThreshMode::Binary`.
    pub binary_thresh: u8,
    /// Last threshold computed by `threshold_into` (especially useful for `Otsu` and `Mean`).
    pub computed_thresh: u8,
    /// CLAHE clip limit (`1.0..=10.0`).
    pub clahe_clip: f32,
    /// CLAHE tile grid dimension (`N × N`).
    pub clahe_tile: i32,
    /// Colormap palette (`Jet` / `Inferno`).
    pub colormap: ColorMap,
}

impl Default for FilterEdgeState {
    fn default() -> Self {
        Self {
            op: FilterOp::Canny,
            gaussian_kernel: BlurKernel::Size5,
            box_ksize: 5,
            canny_low: 45,
            canny_high: 130,
            thresh_mode: ThreshMode::Otsu,
            binary_thresh: 128,
            computed_thresh: 0,
            clahe_clip: 2.5,
            clahe_tile: 8,
            colormap: ColorMap::Inferno,
        }
    }
}

impl FilterEdgeState {
    /// Execute the active spatial filter / edge operator and update `bufs.display_bgr` + `metrics`.
    pub fn process(&mut self, src: &Mat, bufs: &mut DemoBuffers, metrics: &mut FrameMetrics) {
        if src.is_empty() {
            return;
        }

        // Convert to grayscale outside the measured operator scope for single-channel operators.
        let needs_gray = matches!(
            self.op,
            FilterOp::Sobel
                | FilterOp::Canny
                | FilterOp::Threshold
                | FilterOp::Clahe
                | FilterOp::ColorMap
        );
        if needs_gray {
            let _ = imgproc::cvt_color_into(src, &mut bufs.gray, ColorConversionCode::BgrToGray);
        }

        match self.op {
            FilterOp::GaussianBlur => {
                let k = self.gaussian_kernel;
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::gaussian_blur_into(src, &mut bufs.dst, k, &mut bufs.scratch);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::BoxBlur => {
                let ksize = if self.box_ksize % 2 == 0 {
                    self.box_ksize + 1
                } else {
                    self.box_ksize
                }
                .clamp(3, 15);
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::box_blur_into(src, &mut bufs.dst, ksize, &mut bufs.scratch);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::Sharpen => {
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::sharpen_into(src, &mut bufs.dst);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::Sobel => {
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::sobel_into(&bufs.gray, &mut bufs.dst);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::Canny => {
                let low = self.canny_low.min(self.canny_high);
                let high = self.canny_high.max(low);
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::canny_into(
                        &bufs.gray,
                        &mut bufs.dst,
                        low,
                        high,
                        &mut bufs.scratch,
                    );
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::Threshold => {
                let kind = match self.thresh_mode {
                    ThreshMode::Binary => ThresholdType::Binary(self.binary_thresh),
                    ThreshMode::Mean => ThresholdType::Mean,
                    ThreshMode::Otsu => ThresholdType::Otsu,
                };
                let t0 = Instant::now();
                let (computed, allocs) = measure_allocations(|| {
                    imgproc::threshold_into(&bufs.gray, &mut bufs.dst, kind).unwrap_or(0)
                });
                self.computed_thresh = computed;
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::Clahe => {
                let clip = self.clahe_clip.clamp(0.5, 12.0);
                let tile = self.clahe_tile.clamp(2, 16);
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::clahe_into(
                        &bufs.gray,
                        &mut bufs.dst,
                        clip,
                        (tile, tile),
                        &mut bufs.scratch,
                    );
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
            FilterOp::ColorMap => {
                let cmap = self.colormap;
                let t0 = Instant::now();
                let (_, allocs) = measure_allocations(|| {
                    let _ = imgproc::apply_color_map_into(&bufs.gray, &mut bufs.dst, cmap);
                });
                metrics.op_time_us = t0.elapsed().as_micros() as u64;
                metrics.op_allocs = allocs;
            }
        }

        metrics.output_summary = format_mat_summary(&bufs.dst);
        ensure_display_bgr(&bufs.dst, &mut bufs.display_bgr);
    }

    /// Render the right-hand inspector controls for Module 3.
    pub fn ui(&mut self, ui: &mut egui::Ui, s: &Strings) {
        ui.label(s.filter_desc);
        ui.separator();

        ui.label(s.operator_label);
        egui::ComboBox::from_id_salt("filter_op")
            .selected_text(self.op.label())
            .show_ui(ui, |ui| {
                for op in FilterOp::ALL {
                    ui.selectable_value(&mut self.op, op, op.label());
                }
            });
        ui.add_space(6.0);

        match self.op {
            FilterOp::GaussianBlur => {
                ui.label(s.gaussian_kernel_label);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.gaussian_kernel, BlurKernel::Size3, "3x3");
                    ui.radio_value(&mut self.gaussian_kernel, BlurKernel::Size5, "5x5");
                });
            }
            FilterOp::BoxBlur => {
                ui.add(
                    egui::Slider::new(&mut self.box_ksize, 3..=15)
                        .step_by(2.0)
                        .text(s.box_ksize_label),
                );
            }
            FilterOp::Sharpen | FilterOp::Sobel => {}
            FilterOp::Canny => {
                ui.add(egui::Slider::new(&mut self.canny_low, 0..=255).text(s.canny_low_label));
                ui.add(egui::Slider::new(&mut self.canny_high, 0..=255).text(s.canny_high_label));
                if self.canny_low > self.canny_high {
                    self.canny_high = self.canny_low;
                }
            }
            FilterOp::Threshold => {
                ui.label(s.thresh_mode_label);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.thresh_mode, ThreshMode::Binary, "Binary");
                    ui.radio_value(&mut self.thresh_mode, ThreshMode::Mean, "Mean");
                    ui.radio_value(&mut self.thresh_mode, ThreshMode::Otsu, "Otsu");
                });
                if self.thresh_mode == ThreshMode::Binary {
                    ui.add(
                        egui::Slider::new(&mut self.binary_thresh, 0..=255)
                            .text(s.thresh_value_label),
                    );
                }
                ui.monospace(format!(
                    "{}: {}",
                    s.thresh_computed_label, self.computed_thresh
                ));
            }
            FilterOp::Clahe => {
                ui.add(
                    egui::Slider::new(&mut self.clahe_clip, 0.5..=10.0).text(s.clahe_clip_label),
                );
                ui.add(egui::Slider::new(&mut self.clahe_tile, 2..=16).text(s.clahe_tile_label));
            }
            FilterOp::ColorMap => {
                ui.label(s.colormap_label);
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.colormap, ColorMap::Jet, "Jet");
                    ui.radio_value(&mut self.colormap, ColorMap::Inferno, "Inferno");
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sources::{render_synthetic_frame, SyntheticScene};

    #[test]
    fn all_filter_ops_are_zero_alloc_in_steady_state() {
        let mut src = Mat::empty();
        render_synthetic_frame(&mut src, SyntheticScene::LowContrast, 0.0);
        let mut state = FilterEdgeState::default();
        let mut bufs = DemoBuffers::default();
        let mut metrics = FrameMetrics::default();

        for op in FilterOp::ALL {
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
