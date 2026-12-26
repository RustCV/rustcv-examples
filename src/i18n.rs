//! Bilingual UI localization (`Lang::En` default, `Lang::Zh` Simplified Chinese) and
//! cross-platform system font discovery for CJK UI rendering and `rustcv::imgproc::Font`
//! (`ttf-font` / `ab_glyph`) demonstrations.
//!
//! All localized Chinese UI copy is strictly isolated in this module so the rest of the
//! codebase remains 100% pure English.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui;

/// Active UI language. Defaults to [`Lang::En`] (`RustCV Examples`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lang {
    /// English UI (`RustCV Examples`).
    #[default]
    En,
    /// Simplified Chinese UI (`RustCV示例`).
    Zh,
}

impl Lang {
    /// Toggle between English and Simplified Chinese.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::En => Self::Zh,
            Self::Zh => Self::En,
        }
    }

    /// Label shown on the language toggle button.
    #[must_use]
    pub const fn switch_button_label(self) -> &'static str {
        match self {
            Self::En => "中文",
            Self::Zh => "EN",
        }
    }
}

/// Complete set of localized UI labels for a given [`Lang`].
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    /// Main window title.
    pub app_title: &'static str,
    /// Source toolbar label.
    pub source_label: &'static str,
    /// Synthetic animated test pattern source.
    pub source_synthetic: &'static str,
    /// Local image file source.
    pub source_image: &'static str,
    /// Live hardware camera source.
    pub source_camera: &'static str,
    /// Open image file button.
    pub open_image_btn: &'static str,
    /// Export processed output as PNG button.
    pub export_png_btn: &'static str,
    /// View mode label.
    pub view_label: &'static str,
    /// Result-only view mode.
    pub view_result: &'static str,
    /// Draggable split-screen comparison view.
    pub view_split: &'static str,
    /// Side-by-side original vs output view.
    pub view_side_by_side: &'static str,
    /// Pause/Resume animation button.
    pub pause_label: &'static str,
    /// Resume animation button.
    pub resume_label: &'static str,
    /// Camera connect button.
    pub camera_start: &'static str,
    /// Camera disconnect button.
    pub camera_stop: &'static str,
    /// Camera index label.
    pub camera_index: &'static str,
    /// Camera max_fps checkbox.
    pub camera_max_fps: &'static str,
    /// Navigation panel header.
    pub nav_header: &'static str,
    /// Inspector panel header.
    pub inspector_header: &'static str,
    /// Telemetry FPS label.
    pub telem_fps: &'static str,
    /// Telemetry camera capture FPS label.
    pub telem_cam_fps: &'static str,
    /// Telemetry UI presentation FPS label.
    pub telem_ui_fps: &'static str,
    /// Telemetry operator time label.
    pub telem_op_time: &'static str,
    /// Telemetry heap allocations label.
    pub telem_allocs: &'static str,
    /// Telemetry scratch buffer label.
    pub telem_scratch: &'static str,
    /// Original label for side-by-side/split views.
    pub original_label: &'static str,
    /// Processed output label.
    pub processed_label: &'static str,
    /// Drag-and-drop hint shown in status bar.
    pub drop_hint: &'static str,

    // --- 6 Showcase Modules ---
    /// Tab 1 title.
    pub tab_core_mat: &'static str,
    /// Tab 2 title.
    pub tab_color_geo: &'static str,
    /// Tab 3 title.
    pub tab_filter_edge: &'static str,
    /// Tab 4 title.
    pub tab_drawing_font: &'static str,
    /// Tab 5 title.
    pub tab_codecs_safety: &'static str,
    /// Tab 6 title.
    pub tab_highgui_gates: &'static str,

    // --- Module 1: Core Model & ROI ---
    /// Core Mat section title.
    pub core_desc: &'static str,
    /// ROI drag hint.
    pub roi_hint: &'static str,
    /// ROI operator selector label.
    pub roi_op_label: &'static str,
    /// Reset ROI button.
    pub reset_roi_btn: &'static str,
    /// Multi-type Mat preview selector.
    pub mat_type_mode_label: &'static str,
    /// ColorSpace metadata selector.
    pub color_space_label: &'static str,
    /// ColorRange metadata selector.
    pub color_range_label: &'static str,
    /// Zero-panic error sandbox heading.
    pub error_sandbox_title: &'static str,
    /// Trigger invalid dimensions error button.
    pub err_invalid_dims_btn: &'static str,
    /// Trigger out-of-bounds ROI error button.
    pub err_invalid_roi_btn: &'static str,
    /// Trigger unsupported channels error button.
    pub err_bad_channels_btn: &'static str,
    /// Trigger unsupported element format error button.
    pub err_bad_format_btn: &'static str,

    // --- Module 2: Color & Geometry ---
    /// Color & Geometry description.
    pub geo_desc: &'static str,
    /// Operator selector label.
    pub operator_label: &'static str,
    /// Color conversion code label.
    pub color_code_label: &'static str,
    /// Flip mode label.
    pub flip_code_label: &'static str,
    /// Rotate mode label.
    pub rotate_code_label: &'static str,
    /// Interpolation label.
    pub interp_label: &'static str,
    /// Border mode label.
    pub border_label: &'static str,
    /// Target width label.
    pub width_label: &'static str,
    /// Target height label.
    pub height_label: &'static str,
    /// Angle label.
    pub angle_label: &'static str,
    /// Scale label.
    pub scale_label: &'static str,
    /// Perspective corner drag hint.
    pub perspective_hint: &'static str,
    /// Reset corners button.
    pub reset_corners_btn: &'static str,
    /// Remap mode label.
    pub remap_mode_label: &'static str,
    /// Remap strength label.
    pub remap_strength_label: &'static str,
    /// Letterbox hover hint.
    pub letterbox_hover_hint: &'static str,

    // --- Module 3: Filter & Edges ---
    /// Filter & Edges description.
    pub filter_desc: &'static str,
    /// Gaussian kernel size label.
    pub gaussian_kernel_label: &'static str,
    /// Box blur kernel size label.
    pub box_ksize_label: &'static str,
    /// Canny low threshold label.
    pub canny_low_label: &'static str,
    /// Canny high threshold label.
    pub canny_high_label: &'static str,
    /// Threshold strategy label.
    pub thresh_mode_label: &'static str,
    /// Binary threshold value label.
    pub thresh_value_label: &'static str,
    /// Computed threshold readout label.
    pub thresh_computed_label: &'static str,
    /// CLAHE clip limit label.
    pub clahe_clip_label: &'static str,
    /// CLAHE tile grid label.
    pub clahe_tile_label: &'static str,
    /// Colormap palette label.
    pub colormap_label: &'static str,

    // --- Module 4: Drawing & Fonts ---
    /// Drawing & Fonts description.
    pub drawing_desc: &'static str,
    /// Draw shapes toggle.
    pub draw_shapes_label: &'static str,
    /// Filled shapes toggle (`thickness < 0`).
    pub draw_filled_label: &'static str,
    /// Line thickness slider.
    pub thickness_label: &'static str,
    /// Custom overlay text input.
    pub text_input_label: &'static str,
    /// Built-in 5x7 bitmap font toggle.
    pub show_bitmap_font_label: &'static str,
    /// Bitmap font scale slider.
    pub bitmap_scale_label: &'static str,
    /// TTF font (`ab_glyph`) toggle.
    pub show_ttf_font_label: &'static str,
    /// TTF font scale slider.
    pub ttf_scale_label: &'static str,
    /// Load custom TTF/OTF file button.
    pub load_ttf_btn: &'static str,

    // --- Module 5: Codecs & Safety ---
    /// Codecs & Safety description.
    pub codecs_desc: &'static str,
    /// Codec sub-mode selector.
    pub codec_mode_label: &'static str,
    /// Round-trip imencode/imdecode mode.
    pub codec_mode_roundtrip: &'static str,
    /// Decompression bomb limits mode.
    pub codec_mode_limits: &'static str,
    /// EXIF Orientation 1-8 comparison mode.
    pub codec_mode_exif: &'static str,
    /// Container format label.
    pub format_label: &'static str,
    /// ImreadMode label.
    pub imread_mode_label: &'static str,
    /// Max width limit slider.
    pub max_width_limit_label: &'static str,
    /// Max height limit slider.
    pub max_height_limit_label: &'static str,
    /// Max alloc bytes limit slider (KiB).
    pub max_bytes_limit_label: &'static str,
    /// Run decode limits test button.
    pub run_limits_test_btn: &'static str,
    /// EXIF orientation tag selector (1-8).
    pub exif_orientation_label: &'static str,
    /// Show uncorrected raw vs EXIF-corrected comparison note.
    pub exif_compare_note: &'static str,

    // --- Module 6: HighGUI & Feature Gates ---
    /// HighGUI & Feature Gates description.
    pub highgui_desc: &'static str,
    /// Launch native HighGUI window subprocess button.
    pub launch_highgui_btn: &'static str,
    /// Subprocess explanation note (macOS AppKit main-thread safety).
    pub highgui_subprocess_note: &'static str,
    /// Feature gates table title.
    pub feature_gates_title: &'static str,
}

/// English UI strings (default).
pub const EN: Strings = Strings {
    app_title: "RustCV Examples",
    source_label: "Source:",
    source_synthetic: "Synthetic",
    source_image: "Image",
    source_camera: "Camera",
    open_image_btn: "Open Image...",
    export_png_btn: "Export PNG...",
    view_label: "View:",
    view_result: "Result",
    view_split: "Split",
    view_side_by_side: "Side-by-Side",
    pause_label: "Pause",
    resume_label: "Resume",
    camera_start: "Start Cam",
    camera_stop: "Stop Cam",
    camera_index: "Cam ID",
    camera_max_fps: "max_fps()",
    nav_header: "Showcase Modules",
    inspector_header: "Parameters & Inspector",
    telem_fps: "FPS",
    telem_cam_fps: "Cam FPS",
    telem_ui_fps: "UI FPS",
    telem_op_time: "Op Time",
    telem_allocs: "Op Allocs",
    telem_scratch: "ScratchBuf",
    original_label: "Original",
    processed_label: "Processed",
    drop_hint: "Tip: Drag & drop any PNG/JPEG/BMP image onto the window.",

    tab_core_mat: "1. Core Model & ROI",
    tab_color_geo: "2. Color & Geometry",
    tab_filter_edge: "3. Filter & Edges",
    tab_drawing_font: "4. Drawing & Fonts",
    tab_codecs_safety: "5. Codecs & Safety",
    tab_highgui_gates: "6. HighGUI & Gates",

    core_desc: "Demonstrates multi-type Mat (U8/U16/F32, 1/3/4ch), ColorSpace/ColorRange metadata, zero-copy MatView/MatViewMut ROI, ScratchBuf reuse, and RustCvError zero-panic safety.",
    roi_hint: "Drag a rectangle directly on the canvas to apply a zero-copy Mat::roi_mut() region.",
    roi_op_label: "ROI In-Place Effect",
    reset_roi_btn: "Reset ROI",
    mat_type_mode_label: "Mat Data Type Demo",
    color_space_label: "ColorSpace Metadata",
    color_range_label: "ColorRange Metadata",
    error_sandbox_title: "RustCvError Zero-Panic Sandbox",
    err_invalid_dims_btn: "Test InvalidDimensions",
    err_invalid_roi_btn: "Test InvalidRoi",
    err_bad_channels_btn: "Test UnsupportedChannels",
    err_bad_format_btn: "Test UnsupportedFormat",

    geo_desc: "Zero-allocation color conversions and geometric transforms using *_into variants.",
    operator_label: "Operator",
    color_code_label: "Conversion Code",
    flip_code_label: "Flip Axis",
    rotate_code_label: "Rotation",
    interp_label: "Interpolation",
    border_label: "Border Mode",
    width_label: "Target Width",
    height_label: "Target Height",
    angle_label: "Angle (deg)",
    scale_label: "Scale",
    perspective_hint: "Drag the 4 orange corner handles on the canvas to warp perspective live.",
    reset_corners_btn: "Reset Corners",
    remap_mode_label: "F32 LUT Pattern",
    remap_strength_label: "Strength",
    letterbox_hover_hint: "Hover over the canvas to inspect LetterboxInfo::map_point_to_src().",

    filter_desc: "Spatial filtering, edge detection, Otsu/Mean/Binary thresholding, CLAHE, and false-color colormaps via zero-alloc *_into + ScratchBuf.",
    gaussian_kernel_label: "Gaussian Kernel",
    box_ksize_label: "Box Kernel Size",
    canny_low_label: "Canny Low",
    canny_high_label: "Canny High",
    thresh_mode_label: "Threshold Mode",
    thresh_value_label: "Binary Threshold",
    thresh_computed_label: "Computed Threshold",
    clahe_clip_label: "CLAHE Clip Limit",
    clahe_tile_label: "Tile Grid Size",
    colormap_label: "ColorMap Palette",

    drawing_desc: "2D raster primitives (outlined & filled thickness < 0), zero-payload 5x7 ASCII bitmap font, and optional TrueType/OpenType rendering via ab_glyph (ttf-font).",
    draw_shapes_label: "Overlay 2D Primitives",
    draw_filled_label: "Filled Shapes (thickness = -1)",
    thickness_label: "Stroke Thickness",
    text_input_label: "Overlay Text",
    show_bitmap_font_label: "Show 5x7 Bitmap Font (put_text)",
    bitmap_scale_label: "Bitmap Scale",
    show_ttf_font_label: "Show TTF Font (put_text_with_font)",
    ttf_scale_label: "TTF Scale (px)",
    load_ttf_btn: "Load .ttf / .otf Font...",

    codecs_desc: "Hardened in-memory imencode/imdecode (PNG/JPEG/BMP), ImageDecodeLimits decompression-bomb defense, and automatic EXIF Orientation (1-8) correction.",
    codec_mode_label: "Codec Lab Mode",
    codec_mode_roundtrip: "Encode / Decode Round-Trip",
    codec_mode_limits: "ImageDecodeLimits Defense",
    codec_mode_exif: "EXIF Orientation (1-8)",
    format_label: "Container Format",
    imread_mode_label: "ImreadMode",
    max_width_limit_label: "Max Width (px)",
    max_height_limit_label: "Max Height (px)",
    max_bytes_limit_label: "Max Alloc (KiB)",
    run_limits_test_btn: "Decode With Limits",
    exif_orientation_label: "EXIF Orientation Tag (1-8)",
    exif_compare_note: "Left: raw un-oriented JPEG pixels. Right: rustcv::imgcodecs::imdecode() auto-corrected upright.",

    highgui_desc: "Demonstrates rustcv::highgui native windowing (1/3/4ch display, key events, close detection) and fine-grained Cargo feature gates.",
    launch_highgui_btn: "Launch Native HighGUI Window",
    highgui_subprocess_note: "Launches an isolated `--highgui-demo` child process so macOS AppKit / Cocoa main-thread requirements never conflict with the egui event loop.",
    feature_gates_title: "Fine-Grained Cargo Feature Gates (rustcv 0.3.1)",
};

/// Simplified Chinese UI strings (`RustCV示例`).
pub const ZH: Strings = Strings {
    app_title: "RustCV示例",
    source_label: "数据源:",
    source_synthetic: "模拟场景",
    source_image: "本地图片",
    source_camera: "摄像头",
    open_image_btn: "打开图片...",
    export_png_btn: "导出 PNG...",
    view_label: "视图:",
    view_result: "结果",
    view_split: "分屏对比",
    view_side_by_side: "左右并排",
    pause_label: "暂停",
    resume_label: "继续",
    camera_start: "启动相机",
    camera_stop: "停止相机",
    camera_index: "设备编号",
    camera_max_fps: "最大帧率 max_fps()",
    nav_header: "功能演示模块",
    inspector_header: "参数与检查器",
    telem_fps: "帧率",
    telem_cam_fps: "采集帧率",
    telem_ui_fps: "画面帧率",
    telem_op_time: "算子耗时",
    telem_allocs: "算子堆分配",
    telem_scratch: "复用缓冲",
    original_label: "原图",
    processed_label: "处理结果",
    drop_hint: "提示：可直接拖拽 PNG / JPEG / BMP 图片到窗口中。",

    tab_core_mat: "1. 核心模型与 ROI",
    tab_color_geo: "2. 颜色与几何变换",
    tab_filter_edge: "3. 滤波与边缘检测",
    tab_drawing_font: "4. 2D 绘制与字体",
    tab_codecs_safety: "5. 编解码与安全防护",
    tab_highgui_gates: "6. HighGUI 与特性开关",

    core_desc: "演示多类型 Mat（U8/U16/F32，1/3/4 通道）、ColorSpace/ColorRange 元数据、零拷贝 MatView/MatViewMut ROI、ScratchBuf 复用与 RustCvError 零崩溃保护。",
    roi_hint: "可直接在画布上按住鼠标拖框，实时对零拷贝 Mat::roi_mut() 区域施加效果。",
    roi_op_label: "ROI 原地效果",
    reset_roi_btn: "重置 ROI",
    mat_type_mode_label: "Mat 数据类型演示",
    color_space_label: "色彩空间元数据",
    color_range_label: "色彩范围元数据",
    error_sandbox_title: "RustCvError 零崩溃错误演练",
    err_invalid_dims_btn: "触发非法尺寸错误",
    err_invalid_roi_btn: "触发越界 ROI 错误",
    err_bad_channels_btn: "触发非法通道错误",
    err_bad_format_btn: "触发非法格式错误",

    geo_desc: "使用零分配 *_into 接口演示色彩空间转换与几何变换算子。",
    operator_label: "选择算子",
    color_code_label: "色彩转换模式",
    flip_code_label: "翻转方向",
    rotate_code_label: "旋转角度",
    interp_label: "插值方式",
    border_label: "边界模式",
    width_label: "目标宽度",
    height_label: "目标高度",
    angle_label: "旋转角度 (度)",
    scale_label: "缩放比例",
    perspective_hint: "可直接在画布上拖动 4 个橙色角点，实时预览透视变换效果。",
    reset_corners_btn: "重置四角点",
    remap_mode_label: "F32 查找表模式",
    remap_strength_label: "畸变强度",
    letterbox_hover_hint: "鼠标悬停画布可实时查看 LetterboxInfo::map_point_to_src() 反向坐标映射。",

    filter_desc: "通过零分配 *_into + ScratchBuf 演示空间滤波、边缘检测、Otsu/均值/固定阈值、CLAHE 增强与伪彩色映射。",
    gaussian_kernel_label: "高斯核大小",
    box_ksize_label: "均值滤波核大小",
    canny_low_label: "Canny 低阈值",
    canny_high_label: "Canny 高阈值",
    thresh_mode_label: "阈值策略",
    thresh_value_label: "固定阈值",
    thresh_computed_label: "自动计算阈值",
    clahe_clip_label: "CLAHE 裁剪上限",
    clahe_tile_label: "网格划分尺寸",
    colormap_label: "伪彩色调色板",

    drawing_desc: "演示 2D 光栅图元绘制（空心与 thickness < 0 实心填充）、零依赖 5×7 ASCII 位图字体，以及基于 ab_glyph 的可选 TTF 字体渲染。",
    draw_shapes_label: "叠加 2D 几何图元",
    draw_filled_label: "实心填充 (thickness = -1)",
    thickness_label: "线条粗细",
    text_input_label: "叠加文本内容",
    show_bitmap_font_label: "显示 5×7 位图字体 (put_text)",
    bitmap_scale_label: "位图字体缩放",
    show_ttf_font_label: "显示 TTF 字体 (put_text_with_font)",
    ttf_scale_label: "TTF 字号 (px)",
    load_ttf_btn: "加载 .ttf / .otf 字体...",

    codecs_desc: "演示内存编解码 imencode/imdecode（PNG/JPEG/BMP）、ImageDecodeLimits 解压炸弹拦截，以及 EXIF Orientation（1–8）自动纠正。",
    codec_mode_label: "编解码实验模式",
    codec_mode_roundtrip: "编码 / 解码往返测试",
    codec_mode_limits: "解压炸弹上限防护",
    codec_mode_exif: "EXIF 方向 (1–8) 自动纠正",
    format_label: "容器格式",
    imread_mode_label: "解码通道模式",
    max_width_limit_label: "最大宽度限制 (px)",
    max_height_limit_label: "最大高度限制 (px)",
    max_bytes_limit_label: "最大内存限制 (KiB)",
    run_limits_test_btn: "使用当前上限执行解码",
    exif_orientation_label: "EXIF 方向标签 (1–8)",
    exif_compare_note: "左侧：未纠正的原始 JPEG 像素；右侧：rustcv::imgcodecs::imdecode() 自动旋正结果。",

    highgui_desc: "演示 rustcv::highgui 原生窗口显示（1/3/4 通道、按键捕获、关闭按钮检测）以及细粒度 Cargo feature gates 对照。",
    launch_highgui_btn: "启动原生 HighGUI 窗口",
    highgui_subprocess_note: "通过独立 `--highgui-demo` 子进程启动窗口，避免 macOS AppKit 主线程事件循环与 egui 主界面冲突。",
    feature_gates_title: "细粒度 Cargo 特性开关对照 (rustcv 0.3.1)",
};

/// Return the static [`Strings`] table for `lang`.
#[must_use]
pub const fn strings(lang: Lang) -> &'static Strings {
    match lang {
        Lang::En => &EN,
        Lang::Zh => &ZH,
    }
}

/// Discover and register a native OS CJK system font as a fallback in `egui` so Simplified
/// Chinese labels render cleanly without bundling multi-megabyte font binaries in the repo.
///
/// Returns the loaded font path on success, or `None` if no candidate system font was found.
pub fn install_cjk_fallback_font(ctx: &egui::Context) -> Option<String> {
    let candidates: &[&str] = &[
        // macOS
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/Hiragino Sans GB.ttc",
        "/System/Library/Fonts/STHeiti Medium.ttc",
        "/System/Library/Fonts/Supplemental/Songti.ttc",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        // Windows
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        // Linux
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    ];

    for &path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "system_cjk".to_owned(),
                Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .push("system_cjk".to_owned());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push("system_cjk".to_owned());
            ctx.set_fonts(fonts);
            return Some(path.to_owned());
        }
    }
    None
}

/// Locate a standalone `.ttf` or `.otf` system font suitable for `rustcv::imgproc::Font::from_file`
/// (`ab_glyph::FontVec` expects single-face TrueType/OpenType files rather than `.ttc` collections).
#[must_use]
pub fn find_system_ttf_font() -> Option<PathBuf> {
    let candidates: &[&str] = &[
        // macOS
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/System/Library/Fonts/Supplemental/Verdana.ttf",
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Monaco.ttf",
        // Windows
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\consola.ttf",
        // Linux
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/truetype/freefont/FreeSans.ttf",
    ];

    candidates.iter().map(PathBuf::from).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_language_is_english() {
        assert_eq!(Lang::default(), Lang::En);
        assert_eq!(strings(Lang::En).app_title, "RustCV Examples");
        assert_eq!(strings(Lang::Zh).app_title, "RustCV示例");
    }

    #[test]
    fn toggle_round_trips() {
        assert_eq!(Lang::En.toggled(), Lang::Zh);
        assert_eq!(Lang::Zh.toggled(), Lang::En);
    }
}
