# RustCV Examples

An interactive, pure-Rust desktop showcase application for [**RustCV**](https://github.com/RustCV/RustCV) (`v0.3.1+`), built with [`eframe`](https://github.com/emilk/egui) / `egui`.

> **Language Support:** Launches in **English (`RustCV Examples`)** by default with one-click live switching to **Simplified Chinese (`RustCV示例`)** in the top-right toolbar.

---

## Highlights

- **Standalone & Zero-Config**: Depends directly on published `rustcv` from crates.io and includes a built-in animated synthetic CV scene generator—works immediately even without a physical webcam.
- **Live Camera, Local Images & Synthetic Scenes**: Switch seamlessly between hardware cameras (captured on a dedicated background thread with `CameraConfig::max_fps()` support), local PNG/JPEG/BMP files (with drag-and-drop), and animated synthetic test patterns.
- **Verified Zero-Allocation Telemetry**: A thread-local scoped global allocator measures only the active `rustcv::imgproc::*_into(...)` call on every frame, proving **0 steady-state heap allocations** live in the status bar.
- **Complete `v0.3.x` Feature Coverage**:
  1. **Core Model & ROI**: Multi-type `Mat` (`U8`/`U16`/`F32`, 1/3/4ch), `ColorSpace`/`ColorRange`, mouse-drag zero-copy `MatView`/`MatViewMut` ROI, `ScratchBuf` capacity telemetry, and `RustCvError` zero-panic sandbox.
  2. **Color & Geometry**: `cvt_color` (7 modes), `flip`, `rotate`, `resize` (`Nearest`/`Bilinear`), `letterbox` (with live hover `map_point_to_src` inverse mapping), `warp_affine`, `warp_perspective` (4 draggable corner handles), and `remap` (`F32` LUTs).
  3. **Filter & Edges**: `gaussian_blur` (`Size3`/`Size5`), `box_blur`, `sharpen`, `sobel`, `canny`, `threshold` (`Binary`/`Mean`/`Otsu`), `clahe`, and `apply_color_map` (`Jet`/`Inferno`).
  4. **Drawing & Fonts**: `rectangle`, `line`, `circle`, `polylines` (outlined & filled), built-in 5×7 ASCII bitmap font (`put_text`), and optional TrueType/OpenType rendering (`ttf-font` via `ab_glyph`).
  5. **Codecs & Safety**: In-memory `imencode`/`imdecode` (JPEG/PNG/BMP) round-trip metrics, `ImageDecodeLimits` decompression-bomb defense, and EXIF Orientation (`1`–`8`) auto-correction lab.
  6. **HighGUI & Feature Gates**: Process-isolated native `rustcv::highgui` window launcher (`--highgui-demo`, macOS AppKit main-thread safe) and Cargo feature-gate reference matrix.

---

## Quick Start

### Prerequisites
- Rust `1.88+` (`rustup update stable`)
- On Linux, install GTK3/X11 development headers (required by `rfd` and `eframe`):
  ```bash
  sudo apt-get install -y libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
  ```

### Run

```bash
cargo run --release
```

### Run Standalone HighGUI Demo Directly

```bash
cargo run --release -- --highgui-demo
```

---

## Architecture & Engineering Documentation

See [docs/ARCHITECTURE.md](./docs/ARCHITECTURE.md) for the full design rationale, threading model, allocator isolation, macOS AppKit main-thread subprocess strategy, and internationalization design.

## Verification

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
```

## License

Licensed under the [MIT License](./LICENSE).
