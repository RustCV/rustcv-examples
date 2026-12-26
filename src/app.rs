//! Main `eframe::App` desktop shell for **RustCV Examples** (`RustCV示例`).
//!
//! Coordinates the top source/telemetry toolbar, left module navigation, right parameter
//! inspector, and center interactive canvas (Result / Split Slider / Side-by-Side, drag ROI,
//! draggable 4-corner perspective handles, letterbox hover mapping, and file drag-and-drop).

use std::time::{Duration, Instant};

use eframe::egui;
use rustcv::imgcodecs::imwrite;
use rustcv::Mat;

use crate::demos::codecs_safety::CodecsSafetyState;
use crate::demos::color_geo::{ColorGeoState, GeoOp};
use crate::demos::core_mat::{CoreMatState, MatTypeMode};
use crate::demos::drawing_font::DrawingFontState;
use crate::demos::filter_edge::FilterEdgeState;
use crate::demos::highgui_gates::HighGuiGatesState;
use crate::demos::{DemoBuffers, DemoTab, FrameMetrics};
use crate::i18n::{install_cjk_fallback_font, strings, Lang, Strings};
use crate::sources::{CameraResolution, SourceKind, SourceManager, SyntheticScene};

/// Canvas display mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum ViewMode {
    /// Processed output only.
    #[default]
    Result,
    /// Interactive split-screen divider (Original on left, Processed on right).
    Split,
    /// Side-by-side comparison (Original | Processed).
    SideBySide,
}

/// Top-level `eframe::App` state for **RustCV Examples**.
pub struct RustCvExamplesApp {
    /// Active UI language (`Lang::En` by default).
    lang: Lang,
    /// Active showcase module tab.
    active_tab: DemoTab,
    /// Active canvas comparison mode.
    view_mode: ViewMode,
    /// Normalized split divider position (`0.05..=0.95`) for [`ViewMode::Split`].
    split_ratio: f32,
    /// Input frame source manager (Synthetic / Image / Camera).
    sources: SourceManager,
    /// Shared zero-allocation intermediate & output buffers.
    buffers: DemoBuffers,
    /// Latest per-frame execution telemetry.
    metrics: FrameMetrics,

    // --- 6 Showcase Module States ---
    core_mat: CoreMatState,
    color_geo: ColorGeoState,
    filter_edge: FilterEdgeState,
    drawing_font: DrawingFontState,
    codecs_safety: CodecsSafetyState,
    highgui_gates: HighGuiGatesState,

    // --- GPU Texture & Canvas State ---
    tex_src: Option<egui::TextureHandle>,
    tex_dst: Option<egui::TextureHandle>,
    /// Revision of the source frame last uploaded to `tex_src` (avoids redundant uploads).
    last_src_tex_rev: u64,
    /// Active perspective corner index being dragged (`0..=3`), if any.
    dragging_corner: Option<usize>,
    /// Drag start position in normalized canvas coordinates for ROI selection.
    roi_drag_origin: Option<[f32; 2]>,

    // --- Smoothed UI FPS ---
    last_frame_instant: Instant,
    smoothed_fps: f32,
    /// Last status banner message (e.g. PNG export result).
    toast_message: Option<String>,
}

impl RustCvExamplesApp {
    /// Construct the application and install a native OS CJK fallback font into `egui`.
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let _ = install_cjk_fallback_font(&cc.egui_ctx);
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        Self {
            lang: Lang::En,
            active_tab: DemoTab::CoreMat,
            view_mode: ViewMode::Result,
            split_ratio: 0.5,
            sources: SourceManager::default(),
            buffers: DemoBuffers::default(),
            metrics: FrameMetrics::default(),
            core_mat: CoreMatState::default(),
            color_geo: ColorGeoState::default(),
            filter_edge: FilterEdgeState::default(),
            drawing_font: DrawingFontState::default(),
            codecs_safety: CodecsSafetyState::default(),
            highgui_gates: HighGuiGatesState::default(),
            tex_src: None,
            tex_dst: None,
            last_src_tex_rev: 0,
            dragging_corner: None,
            roi_drag_origin: None,
            last_frame_instant: Instant::now(),
            smoothed_fps: 60.0,
            toast_message: None,
        }
    }

    /// Upload a `BGR24` `U8` [`Mat`] into an `egui::TextureHandle` with a single pass and
    /// zero extra `Vec::clone()`.
    fn upload_bgr_texture(
        ctx: &egui::Context,
        name: &str,
        mat: &Mat,
        slot: &mut Option<egui::TextureHandle>,
    ) {
        if mat.is_empty() || mat.channels != 3 {
            return;
        }
        let w = mat.cols as usize;
        let h = mat.rows as usize;
        let mut pixels = Vec::with_capacity(w * h);

        for r in 0..mat.rows {
            if let Ok(row) = mat.try_row_bytes(r) {
                let (bgr_row, _) = row.as_chunks::<3>();
                pixels.extend(
                    bgr_row
                        .iter()
                        .map(|px| egui::Color32::from_rgb(px[2], px[1], px[0])),
                );
            }
        }

        let image = egui::ColorImage {
            size: [w, h],
            pixels,
        };

        match slot {
            Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
            None => {
                *slot = Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR));
            }
        }
    }

    /// Handle OS file drag-and-drop anywhere on the window.
    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        for file in dropped {
            if let Some(path) = file.path {
                self.sources.load_image_from_path(&path);
                self.toast_message = self.sources.status_message.clone();
                break;
            }
        }
    }

    /// Render the top control bar and live zero-allocation telemetry strip.
    fn render_top_bar(&mut self, ctx: &egui::Context, s: &Strings) {
        egui::TopBottomPanel::top("top_toolbar").show(ctx, |ui| {
            ui.add_space(3.0);
            ui.horizontal_wrapped(|ui| {
                ui.strong(s.source_label);
                if ui
                    .selectable_label(
                        self.sources.kind == SourceKind::Synthetic,
                        s.source_synthetic,
                    )
                    .clicked()
                {
                    self.sources.stop_camera();
                    self.sources.kind = SourceKind::Synthetic;
                    self.last_src_tex_rev = 0;
                }
                if ui
                    .selectable_label(self.sources.kind == SourceKind::Image, s.source_image)
                    .clicked()
                {
                    self.sources.stop_camera();
                    self.sources.kind = SourceKind::Image;
                    self.last_src_tex_rev = 0;
                }
                if ui
                    .selectable_label(self.sources.kind == SourceKind::Camera, s.source_camera)
                    .clicked()
                {
                    self.sources.kind = SourceKind::Camera;
                    self.last_src_tex_rev = 0;
                }

                ui.separator();

                match self.sources.kind {
                    SourceKind::Synthetic => {
                        let prev_scene = self.sources.synthetic_scene;
                        egui::ComboBox::from_id_salt("synth_scene")
                            .selected_text(self.sources.synthetic_scene.label())
                            .show_ui(ui, |ui| {
                                for sc in SyntheticScene::ALL {
                                    ui.selectable_value(
                                        &mut self.sources.synthetic_scene,
                                        sc,
                                        sc.label(),
                                    );
                                }
                            });
                        if self.sources.synthetic_scene != prev_scene {
                            self.last_src_tex_rev = 0;
                        }
                        let label = if self.sources.paused {
                            s.resume_label
                        } else {
                            s.pause_label
                        };
                        if ui.button(label).clicked() {
                            self.sources.paused = !self.sources.paused;
                        }
                    }
                    SourceKind::Image => {
                        if ui.button(s.open_image_btn).clicked() {
                            if let Some(path) = rfd::FileDialog::new()
                                .add_filter("Images", &["png", "jpg", "jpeg", "bmp"])
                                .pick_file()
                            {
                                self.sources.load_image_from_path(&path);
                                self.toast_message = self.sources.status_message.clone();
                            }
                        }
                        if let Some(ref name) = self.sources.loaded_image_name {
                            ui.small(name);
                        }
                    }
                    SourceKind::Camera => {
                        ui.label(s.camera_index);
                        ui.add(egui::DragValue::new(&mut self.sources.camera_index).range(0..=8));
                        egui::ComboBox::from_id_salt("cam_res")
                            .selected_text(self.sources.camera_resolution.label())
                            .show_ui(ui, |ui| {
                                for res in
                                    [CameraResolution::Vga640x480, CameraResolution::Hd1280x720]
                                {
                                    ui.selectable_value(
                                        &mut self.sources.camera_resolution,
                                        res,
                                        res.label(),
                                    );
                                }
                            });
                        ui.checkbox(&mut self.sources.camera_max_fps, s.camera_max_fps);
                        if self.sources.is_camera_running() {
                            if ui.button(s.camera_stop).clicked() {
                                self.sources.stop_camera();
                            }
                        } else if ui.button(s.camera_start).clicked() {
                            self.sources.start_camera(ctx.clone());
                        }
                    }
                }

                ui.separator();
                ui.strong(s.view_label);
                ui.selectable_value(&mut self.view_mode, ViewMode::Result, s.view_result);
                ui.selectable_value(&mut self.view_mode, ViewMode::Split, s.view_split);
                ui.selectable_value(
                    &mut self.view_mode,
                    ViewMode::SideBySide,
                    s.view_side_by_side,
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(self.lang.switch_button_label()).clicked() {
                        self.lang = self.lang.toggled();
                        let new_title = strings(self.lang).app_title.to_owned();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Title(new_title));
                    }
                    if ui.button(s.export_png_btn).clicked() && !self.buffers.display_bgr.is_empty()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .set_file_name("rustcv_output.png")
                            .add_filter("PNG Image", &["png"])
                            .save_file()
                        {
                            match imwrite(&path, &self.buffers.display_bgr) {
                                Ok(()) => {
                                    self.toast_message = Some(format!("Saved: {}", path.display()));
                                }
                                Err(e) => {
                                    self.toast_message = Some(format!("Save failed: {e}"));
                                }
                            }
                        }
                    }
                });
            });

            ui.separator();

            // Telemetry bar
            ui.horizontal_wrapped(|ui| {
                if self.sources.kind == SourceKind::Camera && self.sources.is_camera_running() {
                    ui.monospace(format!(
                        "{}: {:5.1} | {}: {:5.1}",
                        s.telem_cam_fps, self.sources.camera_fps, s.telem_ui_fps, self.smoothed_fps
                    ));
                } else {
                    ui.monospace(format!("{}: {:5.1}", s.telem_fps, self.smoothed_fps));
                }
                ui.separator();
                ui.monospace(format!(
                    "{}: {:.2} ms",
                    s.telem_op_time,
                    self.metrics.op_time_us as f64 / 1000.0
                ));
                ui.separator();
                let alloc_color = if self.metrics.op_allocs.count == 0 {
                    egui::Color32::from_rgb(90, 235, 140)
                } else {
                    egui::Color32::from_rgb(255, 190, 75)
                };
                ui.colored_label(
                    alloc_color,
                    egui::RichText::new(format!(
                        "{}: {} ({} B)",
                        s.telem_allocs, self.metrics.op_allocs.count, self.metrics.op_allocs.bytes
                    ))
                    .monospace(),
                );
                ui.separator();
                ui.monospace(format!(
                    "{}: {:.1} KiB",
                    s.telem_scratch,
                    self.metrics.scratch_bytes as f64 / 1024.0
                ));
                ui.separator();
                ui.monospace(&self.metrics.output_summary);
            });
            ui.add_space(2.0);
        });
    }

    /// Render the left navigation sidebar with all 6 showcase modules.
    fn render_sidebar(&mut self, ctx: &egui::Context, s: &Strings) {
        egui::SidePanel::left("nav_sidebar")
            .resizable(false)
            .default_width(210.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.heading(s.nav_header);
                ui.separator();

                for tab in DemoTab::ALL {
                    let label = match tab {
                        DemoTab::CoreMat => s.tab_core_mat,
                        DemoTab::ColorGeo => s.tab_color_geo,
                        DemoTab::FilterEdge => s.tab_filter_edge,
                        DemoTab::DrawingFont => s.tab_drawing_font,
                        DemoTab::CodecsSafety => s.tab_codecs_safety,
                        DemoTab::HighGuiGates => s.tab_highgui_gates,
                    };
                    let selected = self.active_tab == tab;
                    if ui
                        .add_sized(
                            [ui.available_width(), 32.0],
                            egui::SelectableLabel::new(selected, label),
                        )
                        .clicked()
                    {
                        self.active_tab = tab;
                    }
                }

                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.add_space(6.0);
                    ui.small(s.drop_hint);
                    if let Some(ref msg) = self.toast_message {
                        ui.separator();
                        ui.small(msg);
                    }
                    if let Some(ref err) = self.sources.status_message {
                        ui.separator();
                        ui.colored_label(egui::Color32::from_rgb(255, 120, 120), err);
                    }
                });
            });
    }

    /// Render the center interactive image canvas.
    fn render_canvas(&mut self, ctx: &egui::Context, s: &Strings) {
        egui::CentralPanel::default().show(ctx, |ui| {
            let Some(dst_tex) = self.tex_dst.clone() else {
                return;
            };
            let src_tex = self.tex_src.clone();

            let avail = ui.available_size();
            match self.view_mode {
                ViewMode::Result => {
                    let img_size = fit_aspect(dst_tex.size_vec2(), avail);
                    let (rect, response) =
                        ui.allocate_exact_size(img_size, egui::Sense::click_and_drag());
                    ui.painter().image(
                        dst_tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        egui::Color32::WHITE,
                    );
                    self.handle_canvas_overlays(ui, rect, &response);
                }
                ViewMode::Split => {
                    let img_size = fit_aspect(dst_tex.size_vec2(), avail);
                    let (rect, response) =
                        ui.allocate_exact_size(img_size, egui::Sense::click_and_drag());

                    if response.dragged() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            self.split_ratio =
                                ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.05, 0.95);
                        }
                    }

                    let split_x = rect.left() + rect.width() * self.split_ratio;
                    let left_rect =
                        egui::Rect::from_min_max(rect.min, egui::pos2(split_x, rect.max.y));
                    let right_rect =
                        egui::Rect::from_min_max(egui::pos2(split_x, rect.min.y), rect.max);

                    if let Some(ref stex) = src_tex {
                        ui.painter().image(
                            stex.id(),
                            left_rect,
                            egui::Rect::from_min_max(
                                egui::pos2(0.0, 0.0),
                                egui::pos2(self.split_ratio, 1.0),
                            ),
                            egui::Color32::WHITE,
                        );
                    }
                    ui.painter().image(
                        dst_tex.id(),
                        right_rect,
                        egui::Rect::from_min_max(
                            egui::pos2(self.split_ratio, 0.0),
                            egui::pos2(1.0, 1.0),
                        ),
                        egui::Color32::WHITE,
                    );

                    // Divider handle line & badges.
                    ui.painter().line_segment(
                        [
                            egui::pos2(split_x, rect.top()),
                            egui::pos2(split_x, rect.bottom()),
                        ],
                        egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(255, 210, 60)),
                    );
                    draw_badge(
                        ui.painter(),
                        rect.left_top() + egui::vec2(8.0, 8.0),
                        s.original_label,
                    );
                    draw_badge(
                        ui.painter(),
                        egui::pos2(rect.right() - 88.0, rect.top() + 8.0),
                        s.processed_label,
                    );
                }
                ViewMode::SideBySide => {
                    let half = egui::vec2((avail.x - 12.0).max(64.0) * 0.5, avail.y);
                    ui.horizontal(|ui| {
                        if let Some(ref stex) = src_tex {
                            let sz = fit_aspect(stex.size_vec2(), half);
                            let (r, _) = ui.allocate_exact_size(sz, egui::Sense::hover());
                            ui.painter().image(
                                stex.id(),
                                r,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                egui::Color32::WHITE,
                            );
                            draw_badge(
                                ui.painter(),
                                r.left_top() + egui::vec2(8.0, 8.0),
                                s.original_label,
                            );
                        }
                        let sz = fit_aspect(dst_tex.size_vec2(), half);
                        let (r, resp) = ui.allocate_exact_size(sz, egui::Sense::click_and_drag());
                        ui.painter().image(
                            dst_tex.id(),
                            r,
                            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                            egui::Color32::WHITE,
                        );
                        draw_badge(
                            ui.painter(),
                            r.left_top() + egui::vec2(8.0, 8.0),
                            s.processed_label,
                        );
                        self.handle_canvas_overlays(ui, r, &resp);
                    });
                }
            }
        });
    }

    /// Interactive overlays on the processed canvas:
    /// - Module 1 (`U8BgrWithRoi`): drag rectangle to move zero-copy `Mat::roi_mut()`.
    /// - Module 2 (`WarpPerspective`): drag 4 orange corner handles.
    /// - Module 2 (`Letterbox`): hover to inspect `LetterboxInfo::map_point_to_src()`.
    fn handle_canvas_overlays(
        &mut self,
        ui: &egui::Ui,
        rect: egui::Rect,
        response: &egui::Response,
    ) {
        // 1. Zero-copy ROI rectangle drag
        if self.active_tab == DemoTab::CoreMat
            && self.core_mat.type_mode == MatTypeMode::U8BgrWithRoi
        {
            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    let nx = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                    let ny = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                    self.roi_drag_origin = Some([nx, ny]);
                }
            }
            if response.dragged() {
                if let (Some(orig), Some(pos)) =
                    (self.roi_drag_origin, response.interact_pointer_pos())
                {
                    let nx = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
                    let ny = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
                    self.core_mat.roi_norm = [orig[0], orig[1], nx, ny];
                }
            }
            if response.drag_stopped() {
                self.roi_drag_origin = None;
            }
        }

        // 2. Perspective 4-corner draggable handles
        if self.active_tab == DemoTab::ColorGeo && self.color_geo.op == GeoOp::WarpPerspective {
            let painter = ui.painter();
            let pts: [egui::Pos2; 4] = std::array::from_fn(|i| {
                egui::pos2(
                    rect.left() + self.color_geo.corners_norm[i][0] * rect.width(),
                    rect.top() + self.color_geo.corners_norm[i][1] * rect.height(),
                )
            });

            if response.drag_started() {
                if let Some(pos) = response.interact_pointer_pos() {
                    self.dragging_corner = pts
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| {
                            a.distance(pos)
                                .partial_cmp(&b.distance(pos))
                                .unwrap_or(std::cmp::Ordering::Equal)
                        })
                        .and_then(|(idx, p)| (p.distance(pos) <= 28.0).then_some(idx));
                }
            }
            if response.dragged() {
                if let (Some(idx), Some(pos)) =
                    (self.dragging_corner, response.interact_pointer_pos())
                {
                    self.color_geo.corners_norm[idx] = [
                        ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.02, 0.98),
                        ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.02, 0.98),
                    ];
                }
            }
            if response.drag_stopped() {
                self.dragging_corner = None;
            }

            // Draw quad outline and corner handles.
            for i in 0..4 {
                painter.line_segment(
                    [pts[i], pts[(i + 1) % 4]],
                    egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(255, 165, 50)),
                );
            }
            for (i, p) in pts.iter().enumerate() {
                painter.circle_filled(*p, 7.0, egui::Color32::from_rgb(255, 130, 30));
                painter.circle_stroke(*p, 7.0, egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                painter.text(
                    *p + egui::vec2(10.0, -10.0),
                    egui::Align2::LEFT_BOTTOM,
                    format!("P{i}"),
                    egui::FontId::monospace(12.0),
                    egui::Color32::WHITE,
                );
            }
        }

        // 3. Letterbox hover coordinate readout
        if self.active_tab == DemoTab::ColorGeo && self.color_geo.op == GeoOp::Letterbox {
            if let Some(pos) = response.hover_pos() {
                if rect.contains(pos) && !self.buffers.dst.is_empty() {
                    let dx = f64::from(pos.x - rect.left()) / f64::from(rect.width().max(1.0))
                        * f64::from(self.buffers.dst.cols);
                    let dy = f64::from(pos.y - rect.top()) / f64::from(rect.height().max(1.0))
                        * f64::from(self.buffers.dst.rows);
                    self.color_geo.hover_dst_px = Some((dx, dy));
                    ui.painter().circle_stroke(
                        pos,
                        6.0,
                        egui::Stroke::new(1.5_f32, egui::Color32::from_rgb(90, 255, 160)),
                    );
                }
            }
        }
    }
}

impl eframe::App for RustCvExamplesApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let dt = self.last_frame_instant.elapsed().as_secs_f32().max(1e-4);
        self.last_frame_instant = Instant::now();
        self.smoothed_fps = self.smoothed_fps * 0.9 + (1.0 / dt) * 0.1;

        self.handle_dropped_files(ctx);

        // Advance active source without copying the frame buffer.
        self.sources.advance();
        let frame_rev = self.sources.frame_revision();
        {
            let src = self.sources.active_mat();
            match self.active_tab {
                DemoTab::CoreMat => {
                    self.core_mat
                        .process(src, &mut self.buffers, &mut self.metrics);
                }
                DemoTab::ColorGeo => {
                    self.color_geo
                        .process(src, &mut self.buffers, &mut self.metrics);
                }
                DemoTab::FilterEdge => {
                    self.filter_edge
                        .process(src, &mut self.buffers, &mut self.metrics);
                }
                DemoTab::DrawingFont => {
                    self.drawing_font
                        .process(src, &mut self.buffers, &mut self.metrics);
                }
                DemoTab::CodecsSafety => {
                    self.codecs_safety.process(
                        src,
                        frame_rev,
                        &mut self.buffers,
                        &mut self.metrics,
                    );
                }
                DemoTab::HighGuiGates => {
                    self.highgui_gates
                        .process(src, &mut self.buffers, &mut self.metrics);
                }
            }
            // Estimate reused buffer footprint from destination capacity.
            self.metrics.scratch_bytes = self.buffers.dst.data.capacity();

            // Skip uploading the original texture in Result-only mode to cut GPU upload work in half.
            if self.view_mode != ViewMode::Result
                && (self.tex_src.is_none() || self.last_src_tex_rev != frame_rev)
            {
                Self::upload_bgr_texture(ctx, "rustcv_src", src, &mut self.tex_src);
                self.last_src_tex_rev = frame_rev;
            }
        }

        Self::upload_bgr_texture(
            ctx,
            "rustcv_dst",
            &self.buffers.display_bgr,
            &mut self.tex_dst,
        );

        let s = strings(self.lang);
        self.render_top_bar(ctx, s);
        self.render_sidebar(ctx, s);

        // Right inspector panel (borrows `sources.active_mat()` zero-copy alongside demo state).
        egui::SidePanel::right("inspector_panel")
            .resizable(true)
            .default_width(300.0)
            .min_width(250.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.heading(s.inspector_header);
                ui.separator();
                let src = self.sources.active_mat();
                egui::ScrollArea::vertical().show(ui, |ui| match self.active_tab {
                    DemoTab::CoreMat => self.core_mat.ui(ui, s, src),
                    DemoTab::ColorGeo => self.color_geo.ui(ui, s),
                    DemoTab::FilterEdge => self.filter_edge.ui(ui, s),
                    DemoTab::DrawingFont => self.drawing_font.ui(ui, s),
                    DemoTab::CodecsSafety => self.codecs_safety.ui(ui, s, src),
                    DemoTab::HighGuiGates => self.highgui_gates.ui(ui, s),
                });
            });

        self.render_canvas(ctx, s);

        // Keep animated synthetic scenes and live hardware cameras repainting smoothly.
        // Relying solely on background-thread `ctx.request_repaint()` can starve in eframe/winit
        // if duplicate UserEvents are coalesced into `EventResult::Wait`.
        if self.sources.kind == SourceKind::Synthetic && !self.sources.paused {
            ctx.request_repaint();
        } else if self.sources.kind == SourceKind::Camera && self.sources.is_camera_running() {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
    }
}

/// Fit `content` aspect ratio cleanly inside `bounds`.
fn fit_aspect(content: egui::Vec2, bounds: egui::Vec2) -> egui::Vec2 {
    if content.x <= 0.0 || content.y <= 0.0 || bounds.x <= 0.0 || bounds.y <= 0.0 {
        return egui::vec2(320.0, 240.0);
    }
    let scale = (bounds.x / content.x).min(bounds.y / content.y);
    egui::vec2((content.x * scale).max(1.0), (content.y * scale).max(1.0))
}

/// Draw a small semi-transparent label badge on top of a canvas corner.
fn draw_badge(painter: &egui::Painter, pos: egui::Pos2, text: &str) {
    let rect = egui::Rect::from_min_size(pos, egui::vec2(80.0, 20.0));
    painter.rect_filled(rect, 4.0, egui::Color32::from_black_alpha(175));
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(12.0),
        egui::Color32::WHITE,
    );
}
