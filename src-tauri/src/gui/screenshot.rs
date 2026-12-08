//! 窗口截图与像素基线对比(`ui_screenshot` / `ui_screenshot_diff` 的底座)。
//!
//! 只读能力:PrintWindow 优先(可截被遮挡窗口),失败退回 BitBlt(前台可见内容);
//! PNG 落到 `<工作区>/outputs/screenshots/`,不写入会话数据库正文。
//! 截图本身只是捕获;是否把图片回传给模型由 dispatcher 按模型视觉能力决定。

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

/// 单张截图最大边长:超过说明窗口尺寸异常(或传错 hwnd),直接报错而不是拖垮内存。
const MAX_SIDE: i32 = 4096;
/// 回传模型的 data URL 体积上限(解码后约 3.5MB)。
const MAX_DATA_URL_BYTES: usize = 3_500_000;

#[derive(Debug, Clone, Serialize)]
pub struct CaptureInfo {
    /// 工作区相对路径(无法相对化时为绝对路径)
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub dpi_scale: f32,
    pub window_title: String,
    /// PrintWindow / BitBlt
    pub method: String,
    /// 降级或提示信息(如截图为空白)
    pub note: Option<String>,
}

/// 截图输出目录:工作区 `outputs/screenshots/`。
pub fn output_dir(session_id: Option<&str>) -> Result<PathBuf, String> {
    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    let dir = root.join("outputs").join("screenshots");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建截图目录失败: {e}"))?;
    Ok(dir)
}

fn stamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
        .to_string()
}

fn display_path(session_id: Option<&str>, path: &Path) -> String {
    crate::fs::paths::resolve_workspace_root(session_id)
        .ok()
        .and_then(|root| crate::fs::paths::rel_of(&root, path).ok())
        .unwrap_or_else(|| path.display().to_string())
}

/// 截取窗口;`region = [x, y, w, h]` 时按窗口内坐标裁剪(便于只截某块区域)。
pub fn capture_window(
    hwnd: i64,
    session_id: Option<&str>,
    region: Option<[i32; 4]>,
) -> Result<CaptureInfo, String> {
    let raw = capture_raw(hwnd)?;
    let mut image = image::RgbaImage::from_raw(raw.width, raw.height, raw.pixels)
        .ok_or_else(|| "像素缓冲尺寸与窗口不一致".to_string())?;
    if let Some([x, y, w, h]) = region {
        let max_w = raw.width as i32;
        let max_h = raw.height as i32;
        let x = x.max(0).min(max_w);
        let y = y.max(0).min(max_h);
        let w = w.min(max_w - x);
        let h = h.min(max_h - y);
        if w <= 0 || h <= 0 {
            return Err(format!(
                "region 超出窗口范围(窗口 {max_w}x{max_h},请求 x={x} y={y} w={w} h={h});请缩小 region 后重试"
            ));
        }
        image =
            image::imageops::crop_imm(&image, x as u32, y as u32, w as u32, h as u32).to_image();
    }
    let dir = output_dir(session_id)?;
    let path = dir.join(format!("shot-{}-{}.png", stamp(), hwnd.max(0)));
    image
        .save(&path)
        .map_err(|e| format!("写入截图失败: {e}"))?;
    Ok(CaptureInfo {
        path: display_path(session_id, &path),
        width: image.width(),
        height: image.height(),
        dpi_scale: raw.dpi_scale,
        window_title: raw.title,
        method: raw.method,
        note: raw.note,
    })
}

/// PNG 转 data URL(供多模态回传);超过上限时先缩到 1400px,再不行就放弃。
pub fn data_url_png(path: &Path) -> Result<String, String> {
    use base64::Engine as _;
    use image::ImageFormat;
    use std::io::Cursor;

    guard_size(path, "截图")?;
    let mut img = image::open(path).map_err(|e| format!("读取截图失败: {e}"))?;
    for max_side in [1600u32, 1200, 900] {
        if img.width() > max_side || img.height() > max_side {
            img = img.resize(max_side, max_side, image::imageops::FilterType::Triangle);
        }
        let mut buf = Vec::new();
        img.write_to(&mut Cursor::new(&mut buf), ImageFormat::Png)
            .map_err(|e| format!("编码截图失败: {e}"))?;
        if buf.len() <= MAX_DATA_URL_BYTES {
            let b64 = base64::engine::general_purpose::STANDARD.encode(buf);
            return Ok(format!("data:image/png;base64,{b64}"));
        }
    }
    Err("截图体积过大,已跳过图片回传(路径仍可用于交付)".into())
}

#[derive(Debug, Clone, Serialize)]
pub struct DiffInfo {
    pub baseline: String,
    pub current: String,
    pub diff_path: String,
    pub diff_ratio: f32,
    pub changed_pixels: u64,
    pub total_pixels: u64,
    /// 发生变化的区块(像素坐标 [x, y, w, h],最多 12 个)
    pub regions: Vec<[u32; 4]>,
    pub message: String,
}

/// 读图前先看尺寸:异常大的图会直接打爆内存(与 capture 的上限保持一致)。
fn guard_size(path: &Path, label: &str) -> Result<(), String> {
    let (w, h) = image::image_dimensions(path)
        .map_err(|e| format!("读取{label}失败 `{}`: {e}", path.display()))?;
    if w > MAX_SIDE as u32 || h > MAX_SIDE as u32 {
        return Err(format!(
            "{label}尺寸 {w}x{h} 超过 {MAX_SIDE}px 上限;请先用 ui_screenshot 的 region 截取局部"
        ));
    }
    Ok(())
}

/// 同尺寸像素对比:逐像素取通道最大差,超过 `tolerance`(0-255)记为变化。
pub fn compare(
    baseline: &Path,
    current: &Path,
    tolerance: u8,
    session_id: Option<&str>,
) -> Result<DiffInfo, String> {
    guard_size(baseline, "基线截图")?;
    guard_size(current, "当前截图")?;
    let before = image::open(baseline)
        .map_err(|e| format!("读取基线截图失败 `{}`: {e}", baseline.display()))?
        .to_rgba8();
    let after = image::open(current)
        .map_err(|e| format!("读取当前截图失败 `{}`: {e}", current.display()))?
        .to_rgba8();
    if before.dimensions() != after.dimensions() {
        let (bw, bh) = before.dimensions();
        let (cw, ch) = after.dimensions();
        return Err(format!(
            "两张截图尺寸不同(基线 {bw}x{bh},当前 {cw}x{ch});请在同一视口、同一窗口大小下重截后再比较"
        ));
    }
    let (width, height) = before.dimensions();
    let mut diff = after.clone();
    let mut changed = 0u64;
    // 4x4 网格用于指出「具体变化区域」,避免只给一个百分比
    let mut cells = [[0u64; 4]; 4];
    for y in 0..height {
        for x in 0..width {
            let a = before.get_pixel(x, y);
            let b = after.get_pixel(x, y);
            let delta = (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0);
            if delta > tolerance {
                changed += 1;
                let gx = (x as usize * 4 / width as usize).min(3);
                let gy = (y as usize * 4 / height as usize).min(3);
                cells[gy][gx] += 1;
                diff.put_pixel(x, y, image::Rgba([220, 38, 38, 255]));
            }
        }
    }
    let total = width as u64 * height as u64;
    let ratio = if total == 0 {
        0.0
    } else {
        changed as f32 * 100.0 / total as f32
    };
    let cell_area = total / 16;
    let mut regions = Vec::new();
    for (gy, row) in cells.iter().enumerate() {
        for (gx, count) in row.iter().enumerate() {
            if *count > 0 && (cell_area == 0 || *count * 100 / cell_area.max(1) >= 2) {
                let w = width / 4;
                let h = height / 4;
                regions.push([gx as u32 * w, gy as u32 * h, w, h]);
            }
        }
    }
    regions.truncate(12);
    let dir = output_dir(session_id)?;
    let diff_path = dir.join(format!("diff-{}.png", stamp()));
    diff.save(&diff_path)
        .map_err(|e| format!("写入差异图失败: {e}"))?;
    let message = if changed == 0 {
        format!("无可见差异(容差 {tolerance})")
    } else {
        format!("检测到 {changed} 个像素差异({ratio:.2}%)(容差 {tolerance});差异区域已标红")
    };
    Ok(DiffInfo {
        baseline: display_path(session_id, baseline),
        current: display_path(session_id, current),
        diff_path: display_path(session_id, &diff_path),
        diff_ratio: ratio,
        changed_pixels: changed,
        total_pixels: total,
        regions,
        message,
    })
}

struct RawCapture {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    dpi_scale: f32,
    title: String,
    method: String,
    note: Option<String>,
}

#[cfg(windows)]
fn capture_raw(hwnd: i64) -> Result<RawCapture, String> {
    use std::ffi::c_void;

    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleBitmap,
        CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits,
        GetDeviceCaps, GetWindowDC, HGDIOBJ, LOGPIXELSX, ReleaseDC, SRCCOPY, SelectObject,
    };
    use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;

    let window = crate::gui::uia::window_info(hwnd)
        .ok_or_else(|| format!("窗口 {hwnd} 不存在,请重新执行 ui_list_windows"))?;
    let target = HWND(hwnd as *mut c_void);
    let mut rect = RECT::default();
    unsafe { GetWindowRect(target, &mut rect) }
        .map_err(|e| format!("读取窗口位置失败(窗口可能已关闭): {e}"))?;
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if width <= 0 || height <= 0 {
        return Err("窗口尺寸为 0(可能已最小化),请先 ui_focus_window 恢复后再截图".into());
    }
    if width > MAX_SIDE || height > MAX_SIDE {
        return Err(format!(
            "窗口尺寸 {width}x{height} 超过 {MAX_SIDE}px 上限,请改用 region 参数截取局部"
        ));
    }

    unsafe {
        let screen = GetDC(None);
        if screen.0.is_null() {
            return Err("获取屏幕 DC 失败".into());
        }
        let mem = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, width, height);
        if mem.0.is_null() || bitmap.0.is_null() {
            // 两个资源可能只创建成功一个,分别释放,避免句柄泄漏
            if !bitmap.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(bitmap.0));
            }
            if !mem.0.is_null() {
                let _ = DeleteDC(mem);
            }
            let _ = ReleaseDC(None, screen);
            return Err("创建截图缓冲区失败(内存不足?)".into());
        }
        let old = SelectObject(mem, HGDIOBJ(bitmap.0));
        let mut method = "PrintWindow".to_string();
        let printed = PrintWindow(target, mem, PRINT_WINDOW_FLAGS(2)).as_bool();

        let mut bi = BITMAPINFO::default();
        bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bi.bmiHeader.biWidth = width;
        bi.bmiHeader.biHeight = -height; // 负数 = 自上而下,省一次翻转
        bi.bmiHeader.biPlanes = 1;
        bi.bmiHeader.biBitCount = 32;
        bi.bmiHeader.biCompression = BI_RGB.0;
        let mut buf = vec![0u8; (width * height * 4) as usize];
        let mut lines = if printed {
            GetDIBits(
                mem,
                bitmap,
                0,
                height as u32,
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut bi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };
        if lines == 0 {
            // 兜底:直接从窗口 DC 位块传送(只反映当前前台可见内容)
            method = "BitBlt".into();
            let window_dc = GetWindowDC(Some(target));
            let _ = BitBlt(
                mem,
                0,
                0,
                width,
                height,
                Some(window_dc),
                0,
                0,
                windows::Win32::Graphics::Gdi::ROP_CODE(SRCCOPY.0 | CAPTUREBLT.0),
            );
            let _ = ReleaseDC(Some(target), window_dc);
            lines = GetDIBits(
                mem,
                bitmap,
                0,
                height as u32,
                Some(buf.as_mut_ptr() as *mut c_void),
                &mut bi,
                DIB_RGB_COLORS,
            );
        }
        let dpi = GetDeviceCaps(Some(screen), LOGPIXELSX);
        SelectObject(mem, old);
        let _ = DeleteObject(HGDIOBJ(bitmap.0));
        let _ = DeleteDC(mem);
        let _ = ReleaseDC(None, screen);
        if lines == 0 {
            return Err("读取窗口像素失败(窗口可能受保护或使用独占全屏)".into());
        }

        // BGRA → RGBA;PrintWindow 常返回全 0 alpha,统一补成不透明
        for px in buf.chunks_mut(4) {
            px.swap(0, 2);
            px[3] = 255;
        }
        let blank = buf
            .chunks(4)
            .all(|px| px[0] == 0 && px[1] == 0 && px[2] == 0);
        let mut note = None;
        if blank {
            note = Some(
                "截图为纯黑:窗口可能已最小化、使用硬件加速或受保护内容,请恢复窗口后重试"
                    .to_string(),
            );
        }
        Ok(RawCapture {
            pixels: buf,
            width: width as u32,
            height: height as u32,
            dpi_scale: (dpi.max(96) as f32) / 96.0,
            title: window.title,
            method,
            note,
        })
    }
}

#[cfg(not(windows))]
fn capture_raw(_hwnd: i64) -> Result<RawCapture, String> {
    Err("窗口截图仅支持 Windows(当前平台未提供桌面捕获)".into())
}
