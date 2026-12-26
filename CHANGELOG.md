# Changelog

All notable changes to **RustCV Examples** are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-26

### Added
- Standalone cross-platform desktop application (`eframe` / `egui`) targeting `rustcv 0.3.1` from crates.io.
- Live **English (`RustCV Examples`, default) / Chinese (`RustCV示例`)** UI language switcher with automatic cross-platform system CJK font discovery.
- Three live input sources: hardware camera (dedicated background capture thread with resolution & `max_fps()` negotiation), local image loader (`imread` + drag-and-drop), and built-in animated synthetic CV test scenes (zero hardware required).
- Thread-local scoped global allocator telemetry proving **0 steady-state heap allocations** across `*_into` zero-allocation `imgproc` pipelines.
- Six interactive showcase modules covering every `rustcv 0.3.x` capability:
  1. **Core Model & ROI**: Multi-type `Mat` (`U8`/`U16`/`F32`, 1/3/4ch), `ColorSpace`/`ColorRange` metadata, interactive mouse-drag zero-copy `MatView`/`MatViewMut` ROI, `ScratchBuf` reuse telemetry, and `RustCvError` zero-panic sandbox.
  2. **Color & Geometry**: `cvt_color` (7 modes), `flip`, `rotate`, `resize` (Nearest/Bilinear), `letterbox` (with live hover `map_point_to_src` inverse coordinate mapping), `warp_affine` (`Constant`/`Replicate` borders), `warp_perspective` (draggable 4-corner handles), and `remap` (`F32` wave/barrel LUTs).
  3. **Filter & Edges**: `gaussian_blur` (3x3/5x5), `box_blur`, `sharpen`, `sobel`, `canny`, `threshold` (`Binary`/`Mean`/`Otsu` with live threshold readout), `clahe`, and `apply_color_map` (`Jet`/`Inferno`).
  4. **Drawing & Fonts**: `rectangle`, `line`, `circle`, `polylines` (outlined & filled `thickness < 0`), built-in 5x7 bitmap font (`put_text`), and optional `ttf-font` (`ab_glyph` via `put_text_with_font`).
  5. **Codecs & Safety**: In-memory `imencode`/`imdecode` (JPEG/PNG/BMP) round-trip metrics, `ImageDecodeLimits` decompression-bomb defense demo, and EXIF Orientation (`1`–`8`) auto-correction comparison lab.
  6. **HighGUI & Feature Gates**: Process-isolated native `rustcv::highgui` window launcher (`--highgui-demo`, safe on macOS AppKit main thread) and interactive feature-gate comparison matrix.
- Interactive canvas with **Result**, **Split Slider**, and **Side-by-Side** comparison modes plus PNG export.
