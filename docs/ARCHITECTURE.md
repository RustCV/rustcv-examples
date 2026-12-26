# RustCV Examples — Architecture & Design Specification

## 1. Purpose & Non-Goals

**RustCV Examples** (`rustcv-examples`) is an independent, pure-Rust desktop showcase application designed to demonstrate, visually verify, and interactively benchmark every public capability introduced in **RustCV `v0.3.x`**.

### Design Principles
1. **Strict Repository Separation**: Lives in its own repository (`RustCV/rustcv-examples`) and consumes `rustcv` as a standard external crates.io dependency (`rustcv = "0.3.1"`), ensuring the core `rustcv` library remains completely free of heavy GUI dependencies and stays under its `< 200 KiB` crate size budget.
2. **Hardware-Free First, Hardware-Ready Always**: Launches immediately with an animated synthetic CV scene generator tailored to exercise edges, gradients, low-contrast regions, and geometry—while supporting one-click switching to live hardware cameras (`VideoCapture`) and local image files (`imread` / drag-and-drop).
3. **Zero-Allocation Hot-Path Honesty**: Every operator showcase uses `rustcv`'s zero-allocation `*_into` + `ScratchBuf` contract and verifies steady-state heap allocation counts live on every frame.
4. **Pure-English Engineering, Bilingual UI**: All source code, rustdoc comments, architecture docs, tests, and commit history are written in English; the desktop UI defaults to **English (`RustCV Examples`)** and supports instant runtime switching to **Simplified Chinese (`RustCV示例`)**.

---

## 2. High-Level System Architecture

```mermaid
flowchart TB
    subgraph Sources["Input Sources (src/sources.rs)"]
        S1["Synthetic Animated Scene\n(Hardware-Free Default)"]
        S2["Local Image File\n(imread + Drag & Drop)"]
        S3["Hardware Camera Worker Thread\n(VideoCapture + CameraConfig::max_fps)"]
    end

    subgraph Pipeline["Zero-Alloc Demo Pipeline (src/demos/)"]
        D1["1. Core Model & ROI"]
        D2["2. Color & Geometry"]
        D3["3. Filter & Edges"]
        D4["4. Drawing & Fonts"]
        D5["5. Codecs & Safety"]
        D6["6. HighGUI & Feature Gates"]
        AT["Scoped Thread-Local CountingAlloc\n(src/alloc_tracker.rs)"]
    end

    subgraph UI["eframe / egui Desktop Shell (src/app.rs)"]
        TOP["Top Bar: Source, View Mode, Language (EN/ZH), Telemetry"]
        NAV["Left Sidebar: 6 Showcase Modules"]
        CANVAS["Center Interactive Canvas\n(Result / Split Slider / Side-by-Side / ROI Drag / 4-Corner Warp)"]
        INSPECT["Right Inspector: Real-Time Sliders & PNG Export"]
    end

    subgraph Child["Subprocess Isolation (src/highgui_child.rs)"]
        HG["--highgui-demo Process\n(rustcv::highgui::imshow + wait_key)"]
    end

    Sources --> Pipeline
    AT -.->|"measures only *_into scope"| Pipeline
    Pipeline --> CANVAS
    TOP --> Sources
    NAV --> Pipeline
    INSPECT --> Pipeline
    D6 -->|"std::process::Command"| HG
```

---

## 3. Key Architectural Decisions

### 3.1 Scoped Thread-Local Heap Allocation Telemetry (`src/alloc_tracker.rs`)
Because `egui` performs normal UI allocations during frame layout and painting, a naive global allocation counter would report GUI noise instead of `rustcv` operator behavior.

- `rustcv-examples` installs a lightweight `#[global_allocator]` wrapper (`ScopedCountingAlloc`) delegating to `std::alloc::System`.
- A `thread_local!` boolean flag (`TRACKING_ACTIVE`) is enabled *only* inside `measure_allocations(|| ...)` around the target `rustcv::imgproc::*_into` invocation and disabled immediately afterward.
- Result: the top telemetry bar accurately reports **`0 allocs`** during steady-state operator execution while `ScratchBuf` and destination `Mat` buffers are reused across frames.

### 3.2 Dedicated Camera Worker Thread (`src/sources.rs`)
`rustcv::VideoCapture::read()` is intentionally synchronous and blocking. Running it directly inside `eframe::App::update()` would couple UI responsiveness to camera exposure/FPS.

- Hardware capture executes on a dedicated background thread (`CameraWorker`).
- Frames are exchanged with the UI thread via a lock-protected double-buffer (`Arc<Mutex<FrameSlot>>`) that swaps pre-allocated `Mat` instances to avoid repeated buffer allocations.
- Whenever a new frame arrives, the worker calls `egui::Context::request_repaint()`, keeping the UI responsive at 60 Hz even during camera initialization or resolution switches.

### 3.3 Process Isolation for `rustcv::highgui` (`src/highgui_child.rs`)
On macOS, AppKit (`NSApplication`) mandates that native window creation and event pumping occur exclusively on the process main thread. Since `eframe` already owns the main thread's event loop, invoking `rustcv::highgui::imshow` from a background thread is unsafe and rejected by `rustcv`'s GUI-thread affinity guard.

- The `rustcv-examples` binary accepts a `--highgui-demo` CLI flag.
- When the user clicks **Launch Native HighGUI Window** in Module 6, the parent `eframe` process spawns a child copy of itself (`std::process::Command::new(std::env::current_exe()?)`) with `--highgui-demo`.
- The child process owns its own main thread and runs a genuine `rustcv::highgui::imshow` + `wait_key` + `is_window_open` loop across macOS, Windows, and Linux without toolkit conflicts.

### 3.4 Zero-Bloat Bilingual UI (`src/i18n.rs`)
Embedding multi-megabyte CJK fonts directly into the binary would bloat the repository and build times.

- `i18n.rs` defines a compile-time type-safe localization table (`Lang::En` default, `Lang::Zh` Simplified Chinese).
- At startup, `install_cjk_fallback_font` scans standard OS system font paths (macOS `PingFang` / `Hiragino` / `STHeiti`, Windows `msyh` / `simhei`, Linux `NotoSansCJK` / `WenQuanYi`) and registers the first available CJK font as a fallback in `egui::FontDefinitions`.
- Switching `EN / 中文` updates the window title (`RustCV Examples` ↔ `RustCV示例`) and every UI label on the very next frame with zero restart.

---

## 4. Module-to-Feature Coverage Matrix

| Module | Source File | `rustcv 0.3.x` APIs Demonstrated |
| :--- | :--- | :--- |
| **1. Core Model & ROI** | `src/demos/core_mat.rs` | `Mat` (`U8`/`U16`/`F32`, 1/3/4ch), `ColorSpace`, `ColorRange`, `Mat::roi` / `Mat::roi_mut` (`MatView`/`MatViewMut`), `ScratchBuf`, `RustCvError` (`InvalidDimensions`, `InvalidRoi`, `UnsupportedChannels`, `UnsupportedFormat`) |
| **2. Color & Geometry** | `src/demos/color_geo.rs` | `cvt_color_into` (all 7 `ColorConversionCode` variants), `flip_into`, `rotate_into`, `resize_into` (`Nearest`/`Bilinear`), `letterbox_into` + `LetterboxInfo::map_point_to_src`, `get_rotation_matrix_2d`, `warp_affine_into` (`Constant`/`Replicate`), `warp_perspective_into` (4-corner interactive homography), `remap_into` (`F32` LUT) |
| **3. Filter & Edges** | `src/demos/filter_edge.rs` | `gaussian_blur_into` (`Size3`/`Size5`), `box_blur_into`, `sharpen_into`, `sobel_into`, `canny_into`, `threshold_into` (`Binary`/`Mean`/`Otsu`), `clahe_into`, `apply_color_map_into` (`Jet`/`Inferno`) |
| **4. Drawing & Fonts** | `src/demos/drawing_font.rs` | `rectangle`, `line`, `circle`, `polylines` (outlined & filled `thickness < 0`), `put_text` (5×7 bitmap), `Font::from_file` + `put_text_with_font` (`ttf-font` / `ab_glyph`) |
| **5. Codecs & Safety** | `src/demos/codecs_safety.rs` | `imencode` (`Png`/`Jpeg`/`Bmp`), `imdecode`, `imdecode_with_limits`, `ImageDecodeLimits` decompression-bomb defense, EXIF Orientation (`1`–`8`) synthetic JPEG generator & auto-correction comparison, `imwrite` PNG export |
| **6. HighGUI & Gates** | `src/demos/highgui_gates.rs` & `src/highgui_child.rs` | `highgui::imshow`, `highgui::wait_key`, `highgui::is_window_open`, `highgui::destroy_all_windows`, key code constants (`KEY_ESCAPE`, `KEY_SPACE`, arrows), Cargo feature-gate reference |

---

## 5. Quality Standards & Verification

- **Formatting & Linting**: `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings`.
- **Documentation**: `#![warn(missing_docs)]` enforced with `RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`.
- **Automated Testing**: Unit tests verify `ScopedCountingAlloc` accuracy (0-alloc steady state), synthetic scene generation, all 6 demo pipelines, homography solver, EXIF JPEG injection/decoding across orientations `1`–`8`, `ImageDecodeLimits` rejection, and bilingual `i18n` coverage.
