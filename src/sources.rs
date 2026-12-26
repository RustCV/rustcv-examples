//! Input frame sources: built-in animated synthetic CV scenes, local image files, and a
//! dedicated background hardware camera worker thread.
//!
//! Running [`rustcv::VideoCapture`] on a background thread prevents synchronous OS capture
//! blocking from stalling the 60 Hz `eframe` UI thread.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Instant;

use eframe::egui;
use rustcv::imgcodecs::{imread_with_mode, ImreadMode};
use rustcv::imgproc::{self, Point, Rect, Scalar};
use rustcv::{CameraConfig, ColorRange, ColorSpace, ElementType, Mat, VideoCapture};

/// Active input source mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SourceKind {
    /// Hardware-free animated synthetic CV test scene (default).
    #[default]
    Synthetic,
    /// Static local image loaded via `rustcv::imgcodecs::imread_with_mode`.
    Image,
    /// Live webcam stream captured on a dedicated background thread.
    Camera,
}

/// Built-in synthetic scene presets tailored to exercise distinct CV operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SyntheticScene {
    /// High-contrast geometric shapes, checkerboard grid, and animated targets (edges, warp, ROI).
    #[default]
    GeometricGrid,
    /// Low-contrast fog/gradient scene ideal for demonstrating CLAHE and Otsu thresholding.
    LowContrast,
    /// Rich rainbow spectrum + color bars ideal for `cvt_color` and false-color colormaps.
    ColorSpectrum,
}

impl SyntheticScene {
    /// All scene presets in display order.
    pub const ALL: [Self; 3] = [Self::GeometricGrid, Self::LowContrast, Self::ColorSpectrum];

    /// Short English label for the scene selector.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::GeometricGrid => "Geometric Grid",
            Self::LowContrast => "Low Contrast (CLAHE)",
            Self::ColorSpectrum => "Color Spectrum",
        }
    }
}

/// Resolution preset for hardware camera capture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraResolution {
    /// Standard 640×480 capture.
    #[default]
    Vga640x480,
    /// HD 1280×720 capture.
    Hd1280x720,
}

impl CameraResolution {
    /// Width and height in pixels.
    #[must_use]
    pub const fn dims(self) -> (u32, u32) {
        match self {
            Self::Vga640x480 => (640, 480),
            Self::Hd1280x720 => (1280, 720),
        }
    }

    /// Display label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Vga640x480 => "640x480",
            Self::Hd1280x720 => "1280x720",
        }
    }
}

/// Shared state exchanged between the background camera capture thread and the UI thread.
///
/// Uses separate `latest` (unread frame produced by the worker) and `recycle` (previous buffer
/// returned by the UI thread) slots so the UI never swaps stale frames back into `latest`,
/// while preserving zero-allocation steady-state buffer reuse across both threads.
struct CameraShared {
    /// Most recently captured unread frame waiting to be consumed by the UI thread.
    latest: Option<Mat>,
    /// Previously displayed buffer returned by the UI thread for zero-allocation reuse.
    recycle: Option<Mat>,
    /// Latest camera error message, if any.
    error: Option<String>,
    /// Measured hardware capture rate in the background thread.
    capture_fps: f32,
    /// Monotonically increasing sequence counter incremented on every captured frame.
    frame_seq: u64,
}

impl CameraShared {
    /// Create an empty exchange state.
    fn new() -> Self {
        Self {
            latest: None,
            recycle: None,
            error: None,
            capture_fps: 0.0,
            frame_seq: 0,
        }
    }

    /// Publish a freshly captured `frame` as `latest` and return a reusable buffer to the worker.
    ///
    /// Implements an **Always-Latest** drop policy: if the UI has not yet consumed the previous
    /// `latest` frame, that older frame is reclaimed directly into the worker so capture never
    /// stalls and latency never accumulates.
    fn publish(&mut self, frame: Mat, measured_fps: Option<f32>) -> Mat {
        let superseded = self.latest.replace(frame);
        self.frame_seq = self.frame_seq.wrapping_add(1);
        self.error = None;
        if let Some(fps) = measured_fps {
            self.capture_fps = fps;
        }
        self.recycle
            .take()
            .or(superseded)
            .unwrap_or_else(Mat::empty)
    }

    /// Consume the latest unread frame into `dst`, returning the previous non-empty `dst` buffer
    /// into `recycle` for zero-allocation reuse. Returns `true` if a new frame was consumed.
    fn consume_into(&mut self, dst: &mut Mat) -> bool {
        if let Some(fresh) = self.latest.take() {
            let old = std::mem::replace(dst, fresh);
            if !old.is_empty() {
                self.recycle = Some(old);
            }
            true
        } else {
            false
        }
    }
}

/// Active background hardware camera worker.
struct CameraWorker {
    stop: Arc<AtomicBool>,
    shared: Arc<Mutex<CameraShared>>,
    handle: Option<JoinHandle<()>>,
}

impl CameraWorker {
    /// Spawn a background capture thread for `device_index` with `resolution` and `max_fps`.
    fn spawn(
        device_index: u32,
        resolution: CameraResolution,
        max_fps: bool,
        ctx: egui::Context,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let shared = Arc::new(Mutex::new(CameraShared::new()));

        let stop_clone = Arc::clone(&stop);
        let shared_clone = Arc::clone(&shared);

        let handle = thread::Builder::new()
            .name("rustcv-camera-worker".to_owned())
            .spawn(move || {
                let (w, h) = resolution.dims();
                let mut cfg = CameraConfig::new().resolution(w, h);
                if max_fps {
                    cfg = cfg.max_fps();
                }

                let mut cap = match VideoCapture::with_config(device_index, cfg) {
                    Ok(c) => c,
                    Err(e) => {
                        if let Ok(mut s) = shared_clone.lock() {
                            s.error = Some(format!("Camera {device_index} open failed: {e}"));
                        }
                        ctx.request_repaint();
                        return;
                    }
                };

                let mut local_frame = Mat::empty();
                let mut fps_window_start = Instant::now();
                let mut fps_frames = 0u32;

                while !stop_clone.load(Ordering::Relaxed) {
                    match cap.read(&mut local_frame) {
                        Ok(true) if !local_frame.is_empty() => {
                            fps_frames += 1;
                            let elapsed = fps_window_start.elapsed().as_secs_f32();
                            let measured_fps = if elapsed >= 0.5 {
                                let fps = fps_frames as f32 / elapsed;
                                fps_frames = 0;
                                fps_window_start = Instant::now();
                                Some(fps)
                            } else {
                                None
                            };

                            if let Ok(mut s) = shared_clone.lock() {
                                local_frame = s.publish(local_frame, measured_fps);
                            }
                            ctx.request_repaint();
                        }
                        Ok(_) => {}
                        Err(e) => {
                            if let Ok(mut s) = shared_clone.lock() {
                                s.error = Some(format!("Camera read error: {e}"));
                            }
                            ctx.request_repaint();
                            break;
                        }
                    }
                }
            })
            .ok();

        Self {
            stop,
            shared,
            handle,
        }
    }

    /// Stop the background worker and join its thread cleanly.
    fn stop_and_join(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for CameraWorker {
    fn drop(&mut self) {
        self.stop_and_join();
    }
}

/// Manages the active input source and produces a `BGR24` `U8` [`Mat`] for every UI frame.
pub struct SourceManager {
    /// Currently selected source type.
    pub kind: SourceKind,
    /// Selected synthetic test scene.
    pub synthetic_scene: SyntheticScene,
    /// Whether synthetic animation is paused.
    pub paused: bool,
    /// Camera device index (`0` = default webcam).
    pub camera_index: u32,
    /// Desired camera resolution.
    pub camera_resolution: CameraResolution,
    /// Whether to request `CameraConfig::max_fps()`.
    pub camera_max_fps: bool,
    /// Last loaded image path (for display).
    pub loaded_image_name: Option<String>,
    /// Last non-fatal source status or error message.
    pub status_message: Option<String>,

    /// Reusable synthetic frame buffer (`640x480` BGR24).
    synthetic_frame: Mat,
    /// Static image loaded from disk.
    loaded_image: Option<Mat>,
    /// Latest frame received from the camera worker.
    camera_frame: Mat,
    /// Measured camera capture FPS.
    pub camera_fps: f32,
    /// Active background camera worker (when running).
    camera_worker: Option<CameraWorker>,
    /// Monotonic frame revision incremented whenever the active source frame changes.
    frame_revision: u64,
    /// Monotonic animation phase in seconds.
    anim_time: f32,
    /// Last tick timestamp for synthetic animation.
    last_tick: Instant,
}

impl Default for SourceManager {
    fn default() -> Self {
        let mut mgr = Self {
            kind: SourceKind::Synthetic,
            synthetic_scene: SyntheticScene::GeometricGrid,
            paused: false,
            camera_index: 0,
            camera_resolution: CameraResolution::Vga640x480,
            camera_max_fps: true,
            loaded_image_name: None,
            status_message: None,
            synthetic_frame: Mat::new_with_type(480, 640, 3, ElementType::U8),
            loaded_image: None,
            camera_frame: Mat::empty(),
            camera_fps: 0.0,
            camera_worker: None,
            frame_revision: 1,
            anim_time: 0.0,
            last_tick: Instant::now(),
        };
        render_synthetic_frame(&mut mgr.synthetic_frame, mgr.synthetic_scene, 0.0);
        mgr
    }
}

impl SourceManager {
    /// Returns `true` if the hardware camera worker thread is currently active.
    #[must_use]
    pub fn is_camera_running(&self) -> bool {
        self.camera_worker.is_some()
    }

    /// Start (or restart) the hardware camera capture worker.
    pub fn start_camera(&mut self, ctx: egui::Context) {
        self.stop_camera();
        self.status_message = None;
        self.kind = SourceKind::Camera;
        self.camera_worker = Some(CameraWorker::spawn(
            self.camera_index,
            self.camera_resolution,
            self.camera_max_fps,
            ctx,
        ));
    }

    /// Stop the hardware camera capture worker.
    pub fn stop_camera(&mut self) {
        if let Some(mut worker) = self.camera_worker.take() {
            worker.stop_and_join();
        }
        self.camera_fps = 0.0;
    }

    /// Load a local PNG/JPEG/BMP image via `rustcv::imgcodecs::imread_with_mode` and activate it.
    pub fn load_image_from_path(&mut self, path: &Path) {
        match imread_with_mode(path, ImreadMode::Color) {
            Ok(mat) => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("image")
                    .to_owned();
                self.loaded_image = Some(mat);
                self.loaded_image_name = Some(name);
                self.status_message = None;
                self.kind = SourceKind::Image;
                self.frame_revision = self.frame_revision.wrapping_add(1);
            }
            Err(e) => {
                self.status_message = Some(format!("Failed to load image: {e}"));
            }
        }
    }

    /// Monotonically increasing revision counter that increments whenever the active source
    /// produces a new frame (used to skip redundant re-encoding/uploads on unchanged frames).
    #[must_use]
    pub const fn frame_revision(&self) -> u64 {
        self.frame_revision
    }

    /// Advance synthetic animation or poll the background camera worker without copying the frame.
    ///
    /// Call [`Self::active_mat`] afterwards to borrow the current `BGR24` `U8` [`Mat`] zero-copy.
    pub fn advance(&mut self) {
        let dt = self.last_tick.elapsed().as_secs_f32().min(0.1);
        self.last_tick = Instant::now();

        match self.kind {
            SourceKind::Synthetic => {
                if !self.paused {
                    self.anim_time += dt;
                    render_synthetic_frame(
                        &mut self.synthetic_frame,
                        self.synthetic_scene,
                        self.anim_time,
                    );
                    self.frame_revision = self.frame_revision.wrapping_add(1);
                } else {
                    render_synthetic_frame(
                        &mut self.synthetic_frame,
                        self.synthetic_scene,
                        self.anim_time,
                    );
                }
            }
            SourceKind::Image => {}
            SourceKind::Camera => {
                if let Some(ref worker) = self.camera_worker {
                    if let Ok(mut shared) = worker.shared.lock() {
                        if shared.consume_into(&mut self.camera_frame) {
                            self.frame_revision = self.frame_revision.wrapping_add(1);
                        }
                        self.camera_fps = shared.capture_fps;
                        if let Some(ref err) = shared.error {
                            self.status_message = Some(err.clone());
                        }
                    }
                }
            }
        }
    }

    /// Borrow the active `BGR24` `U8` source [`Mat`] with zero copying.
    #[must_use]
    pub fn active_mat(&self) -> &Mat {
        match self.kind {
            SourceKind::Synthetic => &self.synthetic_frame,
            SourceKind::Image => self.loaded_image.as_ref().unwrap_or(&self.synthetic_frame),
            SourceKind::Camera => {
                if !self.camera_frame.is_empty() {
                    &self.camera_frame
                } else {
                    &self.synthetic_frame
                }
            }
        }
    }
}

/// Render an animated `640×480` `BGR24` synthetic test scene into `dst` with zero steady-state
/// heap allocations.
pub fn render_synthetic_frame(dst: &mut Mat, scene: SyntheticScene, t: f32) {
    let _ = dst.ensure_size(480, 640, 3, ElementType::U8);
    dst.color_space = ColorSpace::Srgb;
    dst.color_range = ColorRange::Full;

    let rows = dst.rows as usize;
    let cols = dst.cols as usize;
    let step = dst.step;

    match scene {
        SyntheticScene::GeometricGrid => {
            // Subtle dark navy-to-slate gradient background with crisp checkerboard corner.
            for r in 0..rows {
                let row = &mut dst.data[r * step..r * step + cols * 3];
                let ry = (r * 255 / rows) as u8;
                for c in 0..cols {
                    let cx = (c * 255 / cols) as u8;
                    let base = if r < 140 && c < 180 {
                        let checker = ((r / 20) + (c / 20)) % 2 == 0;
                        if checker {
                            [225, 225, 225]
                        } else {
                            [35, 35, 45]
                        }
                    } else {
                        [30 + (ry / 4), 24 + (cx / 5), 22 + (ry / 6)]
                    };
                    let idx = c * 3;
                    row[idx] = base[0];
                    row[idx + 1] = base[1];
                    row[idx + 2] = base[2];
                }
            }

            // Orbiting high-contrast shapes for edge/blur/warp verification.
            let cx = 320 + (t.cos() * 140.0) as i32;
            let cy = 240 + ((t * 1.3).sin() * 95.0) as i32;
            imgproc::rectangle(
                dst,
                Rect::new(220, 150, 200, 180),
                Scalar::new(220, 180, 40),
                3,
            );
            imgproc::circle(dst, Point::new(cx, cy), 48, Scalar::new(70, 220, 255), -1);
            imgproc::circle(dst, Point::new(cx, cy), 48, Scalar::new(255, 255, 255), 2);
            imgproc::line(
                dst,
                Point::new(40, 420),
                Point::new(600, 420),
                Scalar::new(90, 255, 130),
                3,
            );
            let tri = [
                Point::new(500, 90),
                Point::new(580, 210),
                Point::new(430, 200),
            ];
            imgproc::polylines(dst, &tri, true, Scalar::new(110, 120, 255), 3);
            imgproc::put_text(
                dst,
                "RUSTCV 0.3.1 SYNTHETIC SCENE",
                Point::new(20, 450),
                2.0,
                Scalar::new(240, 240, 240),
            );
        }
        SyntheticScene::LowContrast => {
            // Compressed mid-gray dynamic range [88..132] to showcase CLAHE & Otsu.
            let phase = (t * 40.0) as i32;
            for r in 0..rows {
                let row = &mut dst.data[r * step..r * step + cols * 3];
                for c in 0..cols {
                    let wave = ((((r as i32 + phase) / 16) ^ ((c as i32 - phase) / 16)) & 15) as u8;
                    let v = 90 + wave * 2 + ((c * 14) / cols) as u8;
                    let idx = c * 3;
                    row[idx] = v;
                    row[idx + 1] = v.saturating_add(2);
                    row[idx + 2] = v.saturating_sub(2);
                }
            }
            let ox = 200 + (t.sin() * 110.0) as i32;
            imgproc::circle(dst, Point::new(ox, 240), 70, Scalar::new(136, 138, 134), -1);
            imgproc::rectangle(
                dst,
                Rect::new(360, 140, 180, 190),
                Scalar::new(76, 78, 76),
                -1,
            );
            imgproc::put_text(
                dst,
                "LOW CONTRAST CLAHE TEST",
                Point::new(120, 50),
                2.0,
                Scalar::new(142, 142, 142),
            );
        }
        SyntheticScene::ColorSpectrum => {
            // Smooth HSV-like RGB rainbow gradient with animated horizontal shift.
            let shift = (t * 0.25).fract();
            for r in 0..rows {
                let row = &mut dst.data[r * step..r * step + cols * 3];
                let v = 1.0 - (r as f32 / rows as f32) * 0.45;
                for c in 0..cols {
                    let h = ((c as f32 / cols as f32) + shift).fract() * 6.0;
                    let sector = h.floor() as i32;
                    let f = h - sector as f32;
                    let (rf, gf, bf) = match sector % 6 {
                        0 => (1.0, f, 0.0),
                        1 => (1.0 - f, 1.0, 0.0),
                        2 => (0.0, 1.0, f),
                        3 => (0.0, 1.0 - f, 1.0),
                        4 => (f, 0.0, 1.0),
                        _ => (1.0, 0.0, 1.0 - f),
                    };
                    let idx = c * 3;
                    row[idx] = (bf * v * 255.0) as u8;
                    row[idx + 1] = (gf * v * 255.0) as u8;
                    row[idx + 2] = (rf * v * 255.0) as u8;
                }
            }
            imgproc::put_text(
                dst,
                "COLOR SPECTRUM BGR24",
                Point::new(150, 240),
                2.0,
                Scalar::new(255, 255, 255),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_scenes_render_valid_bgr24() {
        let mut mat = Mat::empty();
        for scene in SyntheticScene::ALL {
            render_synthetic_frame(&mut mat, scene, 1.25);
            assert_eq!(mat.rows, 480);
            assert_eq!(mat.cols, 640);
            assert_eq!(mat.channels, 3);
            assert_eq!(mat.elem_type, ElementType::U8);
        }
    }

    #[test]
    fn camera_shared_does_not_ping_pong_stale_frames() {
        let mut shared = CameraShared::new();
        let mut ui_frame = Mat::empty();

        let mut f1 = Mat::new_with_type(2, 2, 3, ElementType::U8);
        f1.data.fill(11);
        let _ = shared.publish(f1, Some(30.0));

        // First UI consume retrieves Frame 1.
        assert!(shared.consume_into(&mut ui_frame));
        assert_eq!(ui_frame.data[0], 11);

        // Second UI poll before Frame 2 arrives must NOT revert `ui_frame` to empty or stale data.
        assert!(!shared.consume_into(&mut ui_frame));
        assert_eq!(ui_frame.data[0], 11);

        // Two rapid publishes without a UI consume implement Always-Latest (Frame 3 wins).
        let mut f2 = Mat::new_with_type(2, 2, 3, ElementType::U8);
        f2.data.fill(22);
        let reused_from_f2 = shared.publish(f2, None);
        assert!(reused_from_f2.is_empty());

        let mut f3 = Mat::new_with_type(2, 2, 3, ElementType::U8);
        f3.data.fill(33);
        let superseded = shared.publish(f3, Some(30.0));
        assert_eq!(superseded.data[0], 22);

        assert!(shared.consume_into(&mut ui_frame));
        assert_eq!(ui_frame.data[0], 33);
        // Previous Frame 1 buffer was recycled for the worker to reuse on next publish.
        assert!(shared.recycle.is_some());
    }
}
