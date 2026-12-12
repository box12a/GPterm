//! Terminal image pipeline supporting both raster assets (`PNG`, `JPG`, `WebP`)
//! and official MotoGP vector assets (`SVG` circuit maps and flags via `resvg`),
//! rendered adaptively with `ratatui-image` (Kitty / Sixel / iTerm2 / Halfblocks).

use std::borrow::Cow;
use std::path::Path;
use std::process::{Command, Stdio};

use image::{DynamicImage, Rgb, RgbImage, RgbaImage};
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui_image::picker::{Picker, ProtocolType};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

use crate::error::{TuiError, TuiResult};
use crate::theme::TuiTheme;

/// Target maximum pixel dimension when rasterizing SVG assets for terminal panels and HD zoom.
const SVG_MAX_EDGE_PX: u32 = 1920;

/// Dark neutral matte used behind transparent light/colored artwork (e.g., white silhouettes).
const DARK_MATTE: [u8; 3] = [24, 26, 32];

/// Soft light slate matte used behind predominantly dark line-art on transparent canvases.
const LIGHT_MATTE: [u8; 3] = [216, 220, 228];

/// Detects the best terminal image [`Picker`] (`Kitty`, `Sixel`, `iTerm2`, or `Halfblocks`).
///
/// Must be called **before** entering Crossterm raw mode / alternate screen, because
/// [`Picker::from_query_stdio`] temporarily enables and disables raw mode while probing
/// terminal graphics capabilities. Always falls back gracefully to [`Picker::halfblocks`].
pub fn detect_image_picker(show_images: bool) -> Option<Picker> {
    if !show_images {
        return None;
    }
    Some(Picker::from_query_stdio().unwrap_or_else(|_| Picker::halfblocks()))
}

/// Returns a concise human-readable label for the detected terminal graphics protocol
/// (surfaced in the Developer Mode console).
#[must_use]
pub const fn graphics_protocol_label(protocol: Option<ProtocolType>) -> &'static str {
    match protocol {
        Some(ProtocolType::Kitty) => "Kitty HD",
        Some(ProtocolType::Sixel) => "Sixel HD",
        Some(ProtocolType::Iterm2) => "iTerm2 HD",
        Some(ProtocolType::Halfblocks) => "Text (Braille circuits)",
        None => "Disabled",
    }
}

/// Opens a local cached image file in the operating system's default image viewer
/// (`xdg-open` on Linux/BSD, `open` on macOS, `cmd /C start` on Windows) without writing
/// any child process output into the active TUI alternate screen.
pub fn open_file_in_system_viewer(path: &Path) -> TuiResult<()> {
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = Command::new("open");
        c.arg(path);
        c
    };

    #[cfg(target_os = "windows")]
    let mut cmd = {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]).arg(path);
        c
    };

    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };

    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|err| {
            TuiError::ExternalViewer(format!("failed to launch system viewer: {err}"))
        })?;
    Ok(())
}

/// Decodes raw image bytes (`PNG`, `JPG`, `WebP`, or `SVG`) into an [`image::DynamicImage`].
///
/// Automatically detects SVG payloads from `content_type`, URL extension hint, or XML `<svg`
/// header, rasterizes them in pure Rust via `resvg`, trims excessive transparent padding,
/// and alpha-composites transparent canvases onto a contrasting matte so `Halfblocks`
/// (which drops alpha via `to_rgb8()`) never renders transparent PNGs as solid white blocks.
pub fn decode_image_bytes(
    bytes: &[u8],
    content_type: Option<&str>,
    url_hint: Option<&str>,
) -> TuiResult<DynamicImage> {
    if bytes.is_empty() {
        return Err(TuiError::ImageDecode("empty image payload".to_owned()));
    }

    let decoded = if is_svg_payload(bytes, content_type, url_hint) {
        rasterize_svg(bytes)?
    } else {
        image::load_from_memory(bytes).map_err(|err| TuiError::ImageDecode(err.to_string()))?
    };

    Ok(normalize_for_terminal(decoded))
}

fn normalize_for_terminal(img: DynamicImage) -> DynamicImage {
    if !img.color().has_alpha() {
        return img;
    }

    let rgba = img.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return img;
    }

    let stats = inspect_alpha_and_luminance(&rgba);
    if !stats.has_transparency {
        return DynamicImage::ImageRgb8(img.to_rgb8());
    }

    let matte = if stats.opaque_count > 0 && stats.avg_luminance() < 0.42 {
        LIGHT_MATTE
    } else {
        DARK_MATTE
    };

    let (x0, y0, crop_w, crop_h) = stats.padded_crop_bounds(width, height);
    let mut out = RgbImage::new(crop_w, crop_h);

    for dy in 0..crop_h {
        for dx in 0..crop_w {
            let px = rgba.get_pixel(x0 + dx, y0 + dy);
            let alpha = u16::from(px[3]);
            let inv = 255_u16.saturating_sub(alpha);
            let red = blend_channel(px[0], matte[0], alpha, inv);
            let green = blend_channel(px[1], matte[1], alpha, inv);
            let blue = blend_channel(px[2], matte[2], alpha, inv);
            out.put_pixel(dx, dy, Rgb([red, green, blue]));
        }
    }

    DynamicImage::ImageRgb8(out)
}

fn blend_channel(fg: u8, bg: u8, alpha: u16, inv_alpha: u16) -> u8 {
    let blended = (u16::from(fg) * alpha + u16::from(bg) * inv_alpha + 127) / 255;
    u8::try_from(blended).unwrap_or(255)
}

struct AlphaStats {
    has_transparency: bool,
    opaque_count: u64,
    luminance_sum: f64,
    min_x: u32,
    min_y: u32,
    max_x: u32,
    max_y: u32,
}

impl AlphaStats {
    fn avg_luminance(&self) -> f64 {
        if self.opaque_count == 0 {
            return 1.0;
        }
        #[allow(clippy::cast_precision_loss)]
        {
            self.luminance_sum / (self.opaque_count as f64)
        }
    }

    fn padded_crop_bounds(&self, width: u32, height: u32) -> (u32, u32, u32, u32) {
        if self.min_x > self.max_x || self.min_y > self.max_y {
            return (0, 0, width, height);
        }
        let content_w = self.max_x - self.min_x + 1;
        let content_h = self.max_y - self.min_y + 1;
        let pad_x = (content_w / 16).max(2);
        let pad_y = (content_h / 16).max(2);

        let x0 = self.min_x.saturating_sub(pad_x);
        let y0 = self.min_y.saturating_sub(pad_y);
        let x1 = self
            .max_x
            .saturating_add(pad_x)
            .min(width.saturating_sub(1));
        let y1 = self
            .max_y
            .saturating_add(pad_y)
            .min(height.saturating_sub(1));
        (x0, y0, x1 - x0 + 1, y1 - y0 + 1)
    }
}

fn inspect_alpha_and_luminance(rgba: &RgbaImage) -> AlphaStats {
    let mut stats = AlphaStats {
        has_transparency: false,
        opaque_count: 0,
        luminance_sum: 0.0,
        min_x: u32::MAX,
        min_y: u32::MAX,
        max_x: 0,
        max_y: 0,
    };

    for (x, y, px) in rgba.enumerate_pixels() {
        let a = px[3];
        if a < 250 {
            stats.has_transparency = true;
        }
        if a >= 24 {
            stats.min_x = stats.min_x.min(x);
            stats.min_y = stats.min_y.min(y);
            stats.max_x = stats.max_x.max(x);
            stats.max_y = stats.max_y.max(y);
        }
        if a >= 64 {
            let lum =
                (0.2126 * f64::from(px[0]) + 0.7152 * f64::from(px[1]) + 0.0722 * f64::from(px[2]))
                    / 255.0;
            stats.luminance_sum += lum;
            stats.opaque_count += 1;
        }
    }

    stats
}

fn is_svg_payload(bytes: &[u8], content_type: Option<&str>, url_hint: Option<&str>) -> bool {
    if content_type.is_some_and(|ct| ct.to_ascii_lowercase().contains("svg")) {
        return true;
    }
    if url_hint.is_some_and(|url| {
        let clean = url.split('?').next().unwrap_or(url);
        clean
            .rsplit('.')
            .next()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
    }) {
        return true;
    }
    let prefix_len = bytes.len().min(256);
    if let Ok(head) = std::str::from_utf8(&bytes[..prefix_len]) {
        let lower = head.trim_start().to_ascii_lowercase();
        return lower.starts_with("<svg") || (lower.starts_with("<?xml") && lower.contains("<svg"));
    }
    false
}

fn rasterize_svg(bytes: &[u8]) -> TuiResult<DynamicImage> {
    let options = usvg::Options::default();
    let tree = usvg::Tree::from_data(bytes, &options)
        .map_err(|err| TuiError::ImageDecode(format!("invalid SVG: {err}")))?;

    let size = tree.size();
    let src_w = size.width().max(1.0);
    let src_h = size.height().max(1.0);

    #[allow(clippy::cast_precision_loss)]
    let max_edge = SVG_MAX_EDGE_PX as f32;
    let scale = (max_edge / src_w.max(src_h)).clamp(0.1, 16.0);

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = ((src_w * scale).round() as u32).clamp(1, SVG_MAX_EDGE_PX);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let height = ((src_h * scale).round() as u32).clamp(1, SVG_MAX_EDGE_PX);

    let mut pixmap = Pixmap::new(width, height)
        .ok_or_else(|| TuiError::ImageDecode("failed to allocate SVG pixmap".to_owned()))?;

    let transform = Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert tiny-skia premultiplied RGBA into straight RGBA for `image::RgbaImage`.
    let mut straight_rgba = Vec::with_capacity(pixmap.data().len());
    for px in pixmap.pixels() {
        let c = px.demultiply();
        straight_rgba.push(c.red());
        straight_rgba.push(c.green());
        straight_rgba.push(c.blue());
        straight_rgba.push(c.alpha());
    }

    let rgba_img = RgbaImage::from_raw(width, height, straight_rgba)
        .ok_or_else(|| TuiError::ImageDecode("invalid RGBA dimensions".to_owned()))?;
    Ok(DynamicImage::ImageRgba8(rgba_img))
}

/// Renders a decoded circuit image into high-resolution colored Unicode Braille (`2×4` subpixels
/// per terminal cell = 4× sharper than Halfblocks), preserving aspect ratio and prioritizing
/// red `FL`/`I1-I3` markers and white `Speed Trap` markers over gray track lines.
///
/// On dark-matted official MotoGP `info.svg` maps, dark-gray (`#444444`) turn-number circles and
/// their tiny interior bitmap numerals are automatically stripped so the Braille outline stays
/// crisp without overlapping or illegible subpixel text.
pub fn render_braille_circuit(
    img: &DynamicImage,
    area: Rect,
    theme: TuiTheme,
) -> Vec<Line<'static>> {
    if area.width == 0 || area.height == 0 {
        return Vec::new();
    }

    let rgb: Cow<'_, RgbImage> = match img.as_rgb8() {
        Some(borrowed) => Cow::Borrowed(borrowed),
        None => Cow::Owned(img.to_rgb8()),
    };
    let (src_w, src_h) = rgb.dimensions();
    if src_w == 0 || src_h == 0 {
        return Vec::new();
    }

    let matte = detect_corner_matte(&rgb);
    let matte_is_dark = u16::from(matte[0]) + u16::from(matte[1]) + u16::from(matte[2]) < 360;
    let ignored_mask = if matte_is_dark {
        build_turn_badge_mask(&rgb, matte)
    } else {
        Vec::new()
    };

    let total_sub_w = u32::from(area.width) * 2;
    let total_sub_h = u32::from(area.height) * 4;

    let scale =
        (f64::from(total_sub_w) / f64::from(src_w)).min(f64::from(total_sub_h) / f64::from(src_h));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let draw_w = ((f64::from(src_w) * scale).round() as u32).clamp(1, total_sub_w);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let draw_h = ((f64::from(src_h) * scale).round() as u32).clamp(1, total_sub_h);
    let off_x = (total_sub_w - draw_w) / 2;
    let off_y = (total_sub_h - draw_h) / 2;

    let layout = BrailleFit {
        src_w,
        src_h,
        draw_w,
        draw_h,
        off_x,
        off_y,
        matte,
        matte_is_dark,
    };

    let mut lines = Vec::with_capacity(usize::from(area.height));
    for cell_y in 0..u32::from(area.height) {
        let mut spans = Vec::with_capacity(usize::from(area.width));
        for cell_x in 0..u32::from(area.width) {
            let (braille_char, fg) =
                sample_braille_cell(&rgb, &ignored_mask, cell_x, cell_y, layout, theme);
            let style = match fg {
                Some(color) => Style::new().fg(color).bg(Color::Reset),
                None => Style::new().bg(Color::Reset),
            };
            spans.push(Span::styled(braille_char.to_string(), style));
        }
        lines.push(Line::from(spans));
    }
    lines
}

#[derive(Clone, Copy)]
struct BrailleFit {
    src_w: u32,
    src_h: u32,
    draw_w: u32,
    draw_h: u32,
    off_x: u32,
    off_y: u32,
    matte: [u8; 3],
    matte_is_dark: bool,
}

fn detect_corner_matte(rgb: &RgbImage) -> [u8; 3] {
    let (w, h) = rgb.dimensions();
    let p = rgb.get_pixel(0, 0);
    let p2 = rgb.get_pixel(w.saturating_sub(1), h.saturating_sub(1));
    [
        u8::midpoint(p[0], p2[0]),
        u8::midpoint(p[1], p2[1]),
        u8::midpoint(p[2], p2[2]),
    ]
}

/// Identifies pixels belonging to official MotoGP `#444444` turn-number badges and their interior
/// `#c6c6c6` bitmap numerals so Braille rendering preserves only the clean track, pit lane, red
/// `FL`/`I1-I3` markers, and white `Speed Trap (S)` marker.
fn build_turn_badge_mask(rgb: &RgbImage, matte: [u8; 3]) -> Vec<bool> {
    let (w, h) = rgb.dimensions();
    let total = (w as usize).saturating_mul(h as usize);
    let mut is_disc_px = vec![false; total];

    for (x, y, p) in rgb.enumerate_pixels() {
        if is_turn_disc_gray([p[0], p[1], p[2]]) {
            is_disc_px[(y * w + x) as usize] = true;
        }
    }

    // Keep only solid `#444444` interior pixels (>= 5 matching neighbors in 3x3) so 1px
    // anti-aliased edges of the `#a0a0a0` track or `#606060` pit lane are never matched.
    let mut disc_interior = vec![false; total];
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            let idx = (y * w + x) as usize;
            if !is_disc_px[idx] {
                continue;
            }
            let mut neighbors = 0_u8;
            for ny in (y - 1)..=(y + 1) {
                for nx in (x - 1)..=(x + 1) {
                    if (nx != x || ny != y) && is_disc_px[(ny * w + nx) as usize] {
                        neighbors += 1;
                    }
                }
            }
            if neighbors >= 5 {
                disc_interior[idx] = true;
            }
        }
    }

    let mut mask = disc_interior.clone();
    for y in 0..h {
        for x in 0..w {
            let idx = (y * w + x) as usize;
            if mask[idx] {
                continue;
            }
            let p = rgb.get_pixel(x, y);
            let px = [p[0], p[1], p[2]];
            if color_distance(px, matte) < 20 || !is_neutral_non_white(px) {
                continue;
            }
            let max_ch = px[0].max(px[1]).max(px[2]);
            if max_ch <= 86 && has_disc_within(x, y, w, h, &disc_interior, 2) {
                // Outer 1–2px anti-aliased rim of the `#444444` circle.
                mask[idx] = true;
            } else if is_enclosed_by_disc(rgb, &disc_interior, x, y, w, h, matte) {
                // Interior `#c6c6c6` turn numeral strictly trapped inside a `#444444` disc.
                mask[idx] = true;
            }
        }
    }

    mask
}

fn is_turn_disc_gray(px: [u8; 3]) -> bool {
    let min_ch = px[0].min(px[1]).min(px[2]);
    let max_ch = px[0].max(px[1]).max(px[2]);
    max_ch.saturating_sub(min_ch) <= 14 && (48..=84).contains(&min_ch) && max_ch <= 86
}

fn is_neutral_non_white(px: [u8; 3]) -> bool {
    let min_ch = px[0].min(px[1]).min(px[2]);
    let max_ch = px[0].max(px[1]).max(px[2]);
    max_ch.saturating_sub(min_ch) <= 18 && max_ch <= 218
}

fn has_disc_within(x: u32, y: u32, w: u32, h: u32, disc: &[bool], radius: u32) -> bool {
    let x0 = x.saturating_sub(radius);
    let y0 = y.saturating_sub(radius);
    let x1 = x.saturating_add(radius).min(w.saturating_sub(1));
    let y1 = y.saturating_add(radius).min(h.saturating_sub(1));
    for ny in y0..=y1 {
        for nx in x0..=x1 {
            if disc[(ny * w + nx) as usize] {
                return true;
            }
        }
    }
    false
}

fn is_enclosed_by_disc(
    rgb: &RgbImage,
    disc: &[bool],
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    matte: [u8; 3],
) -> bool {
    let hit_left = ray_hits_disc(rgb, disc, x, y, -1, 0, w, h, matte);
    let hit_right = ray_hits_disc(rgb, disc, x, y, 1, 0, w, h, matte);
    if hit_left && hit_right {
        return true;
    }
    let hit_up = ray_hits_disc(rgb, disc, x, y, 0, -1, w, h, matte);
    let hit_down = ray_hits_disc(rgb, disc, x, y, 0, 1, w, h, matte);
    hit_up && hit_down
}

#[allow(clippy::too_many_arguments)]
fn ray_hits_disc(
    rgb: &RgbImage,
    disc: &[bool],
    start_x: u32,
    start_y: u32,
    dx: i32,
    dy: i32,
    width: u32,
    height: u32,
    matte: [u8; 3],
) -> bool {
    const MAX_RAY_PX: i32 = 16;
    for step in 1..=MAX_RAY_PX {
        let Some(nx) = i32::try_from(start_x)
            .ok()
            .and_then(|v| v.checked_add(dx * step))
            .and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v < width)
        else {
            return false;
        };
        let Some(ny) = i32::try_from(start_y)
            .ok()
            .and_then(|v| v.checked_add(dy * step))
            .and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v < height)
        else {
            return false;
        };
        if disc[(ny * width + nx) as usize] {
            return true;
        }
        let pixel = rgb.get_pixel(nx, ny);
        let px = [pixel[0], pixel[1], pixel[2]];
        // Stop at background matte or vivid markers so rays never bridge across empty space.
        if color_distance(px, matte) < 20 || !is_neutral_non_white(px) {
            return false;
        }
    }
    false
}

fn sample_braille_cell(
    rgb: &RgbImage,
    ignored_mask: &[bool],
    cell_x: u32,
    cell_y: u32,
    fit: BrailleFit,
    theme: TuiTheme,
) -> (char, Option<Color>) {
    // Braille dot bit positions: (dx, dy) -> bit value in U+2800..U+28FF.
    const DOT_BITS: [(u32, u32, u8); 8] = [
        (0, 0, 0x01),
        (0, 1, 0x02),
        (0, 2, 0x04),
        (1, 0, 0x08),
        (1, 1, 0x10),
        (1, 2, 0x20),
        (0, 3, 0x40),
        (1, 3, 0x80),
    ];

    let mut mask = 0_u8;
    let mut sum_r = 0_u32;
    let mut sum_g = 0_u32;
    let mut sum_b = 0_u32;
    let mut count = 0_u32;
    let mut has_red_marker = false;
    let mut has_white_marker = false;

    for (dx, dy, bit) in DOT_BITS {
        let sx = cell_x * 2 + dx;
        let sy = cell_y * 4 + dy;
        if sx < fit.off_x
            || sx >= fit.off_x + fit.draw_w
            || sy < fit.off_y
            || sy >= fit.off_y + fit.draw_h
        {
            continue;
        }
        let px = sample_max_contrast_pixel(rgb, ignored_mask, sx - fit.off_x, sy - fit.off_y, fit);
        if color_distance(px, fit.matte) >= 34 {
            mask |= bit;
            sum_r += u32::from(px[0]);
            sum_g += u32::from(px[1]);
            sum_b += u32::from(px[2]);
            count += 1;
            if px[0] >= 165 && px[1] <= 85 && px[2] <= 85 {
                has_red_marker = true;
            } else if fit.matte_is_dark && px[0] >= 225 && px[1] >= 225 && px[2] >= 225 {
                has_white_marker = true;
            }
        }
    }

    if mask == 0 {
        return (' ', None);
    }

    let ch = char::from_u32(0x2800 + u32::from(mask)).unwrap_or('⣿');
    let chosen_rgb = if has_red_marker {
        gpterm_core::RgbColor::new(235, 38, 32)
    } else if has_white_marker {
        gpterm_core::RgbColor::new(245, 245, 245)
    } else {
        let r = u8::try_from(sum_r / count.max(1)).unwrap_or(180);
        let g = u8::try_from(sum_g / count.max(1)).unwrap_or(180);
        let b = u8::try_from(sum_b / count.max(1)).unwrap_or(180);
        gpterm_core::RgbColor::new(r, g, b)
    };
    let color = theme.rgb(chosen_rgb);
    (ch, (color != Color::Reset).then_some(color))
}

fn sample_max_contrast_pixel(
    rgb: &RgbImage,
    ignored_mask: &[bool],
    sub_x: u32,
    sub_y: u32,
    fit: BrailleFit,
) -> [u8; 3] {
    let x0 = (sub_x * fit.src_w) / fit.draw_w;
    let y0 = (sub_y * fit.src_h) / fit.draw_h;
    let x1 = (((sub_x + 1) * fit.src_w) / fit.draw_w)
        .max(x0 + 1)
        .min(fit.src_w);
    let y1 = (((sub_y + 1) * fit.src_h) / fit.draw_h)
        .max(y0 + 1)
        .min(fit.src_h);

    // Step across the source box (up to 4x4 samples) keeping the highest-contrast pixel so thin
    // SVG track lines and FL/I1-I3/Speed Trap badges never drop out when downscaled.
    let step_x = ((x1 - x0) / 4).max(1);
    let step_y = ((y1 - y0) / 4).max(1);

    let mut best = fit.matte;
    let mut best_dist = 0_u32;
    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let idx = (y * fit.src_w + x) as usize;
            if ignored_mask.get(idx).copied().unwrap_or(false) {
                x += step_x;
                continue;
            }
            let p = rgb.get_pixel(x, y);
            let candidate = [p[0], p[1], p[2]];
            let dist = color_distance(candidate, fit.matte);
            if dist > best_dist {
                best_dist = dist;
                best = candidate;
            }
            x += step_x;
        }
        y += step_y;
    }
    best
}

fn color_distance(a: [u8; 3], b: [u8; 3]) -> u32 {
    u32::from(a[0].abs_diff(b[0])) + u32::from(a[1].abs_diff(b[1])) + u32::from(a[2].abs_diff(b[2]))
}

/// Framing preset applied when rendering photographic terminal images (portraits vs team bikes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhotoCrop {
    /// Render the full image preserving its natural aspect ratio.
    Full,
    /// Focus on the upper head-and-shoulders framing (~58% height) for vertical rider portraits.
    HeadAndShoulders,
}

/// Renders a photographic image (rider portrait or team photo) into dual-color Unicode Braille
/// (`2×4` subpixels per terminal cell = 4× sharper than Halfblocks and 2× sharper vertically than
/// Quadrants) using per-cell luminance splitting (`fg` light cluster + `bg` dark cluster) with
/// gentle 4×4 Bayer ordered dithering, while keeping normalized transparent cutouts razor-sharp
/// against the terminal's native background (`Color::Reset`).
pub fn render_braille_photo(
    img: &DynamicImage,
    area: Rect,
    theme: TuiTheme,
    crop: PhotoCrop,
) -> Vec<Line<'static>> {
    if area.width == 0 || area.height == 0 {
        return Vec::new();
    }

    let rgb: Cow<'_, RgbImage> = match img.as_rgb8() {
        Some(borrowed) => Cow::Borrowed(borrowed),
        None => Cow::Owned(img.to_rgb8()),
    };
    let (src_w, src_h) = rgb.dimensions();
    if src_w == 0 || src_h == 0 {
        return Vec::new();
    }

    let matte = detect_corner_matte(&rgb);
    let is_normalized_dark_matte = color_distance(matte, DARK_MATTE) <= 12;
    let (roi_x, roi_y, roi_w, roi_h) = compute_photo_roi(&rgb, matte, crop);

    let total_sub_w = u32::from(area.width) * 2;
    let total_sub_h = u32::from(area.height) * 4;
    let scale =
        (f64::from(total_sub_w) / f64::from(roi_w)).min(f64::from(total_sub_h) / f64::from(roi_h));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let draw_w = ((f64::from(roi_w) * scale).round() as u32).clamp(1, total_sub_w);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let draw_h = ((f64::from(roi_h) * scale).round() as u32).clamp(1, total_sub_h);
    let off_x = (total_sub_w - draw_w) / 2;
    let off_y = (total_sub_h - draw_h) / 2;

    let fit = QuadrantFit {
        roi_x,
        roi_y,
        roi_w,
        roi_h,
        draw_w,
        draw_h,
        off_x,
        off_y,
        matte,
        is_normalized_dark_matte,
    };

    let mut lines = Vec::with_capacity(usize::from(area.height));
    for cell_y in 0..u32::from(area.height) {
        let mut spans = Vec::with_capacity(usize::from(area.width));
        for cell_x in 0..u32::from(area.width) {
            let (ch, style) = sample_braille_photo_cell(&rgb, cell_x, cell_y, fit, theme);
            spans.push(Span::styled(ch.to_string(), style));
        }
        lines.push(Line::from(spans));
    }
    lines
}

const BRAILLE_DOT_BITS: [(u32, u32, u8); 8] = [
    (0, 0, 0x01),
    (0, 1, 0x02),
    (0, 2, 0x04),
    (1, 0, 0x08),
    (1, 1, 0x10),
    (1, 2, 0x20),
    (0, 3, 0x40),
    (1, 3, 0x80),
];

// Centered 4×4 Bayer ordered dithering offsets in [-7..=+8].
const BAYER_4X4: [[i32; 4]; 4] = [
    [-7, 1, -5, 3],
    [5, -3, 7, -1],
    [-4, 4, -6, 2],
    [8, 0, 6, -2],
];

fn sample_braille_photo_cell(
    rgb: &RgbImage,
    cell_x: u32,
    cell_y: u32,
    fit: QuadrantFit,
    theme: TuiTheme,
) -> (char, Style) {
    let mut pixels = [[0_u8; 3]; 8];
    let mut is_subject = [false; 8];
    let mut subject_count = 0_u32;

    for (idx, &(dx, dy, _)) in BRAILLE_DOT_BITS.iter().enumerate() {
        let sx = cell_x * 2 + dx;
        let sy = cell_y * 4 + dy;
        if sx < fit.off_x
            || sx >= fit.off_x + fit.draw_w
            || sy < fit.off_y
            || sy >= fit.off_y + fit.draw_h
        {
            continue;
        }
        let sample = sample_average_rgb(rgb, sx - fit.off_x, sy - fit.off_y, fit);
        let is_transparent_matte =
            fit.is_normalized_dark_matte && color_distance(sample, fit.matte) <= 12;
        if !is_transparent_matte {
            pixels[idx] = sample;
            is_subject[idx] = true;
            subject_count += 1;
        }
    }

    if subject_count == 0 {
        (' ', Style::new().bg(Color::Reset))
    } else if subject_count < 8 {
        render_braille_silhouette_cell(pixels, is_subject, subject_count, theme)
    } else {
        render_braille_interior_cell(pixels, cell_x, cell_y, theme)
    }
}

fn render_braille_silhouette_cell(
    pixels: [[u8; 3]; 8],
    is_subject: [bool; 8],
    subject_count: u32,
    theme: TuiTheme,
) -> (char, Style) {
    let mut mask = 0_u8;
    let mut sum = [0_u32; 3];
    for (idx, &(_, _, bit)) in BRAILLE_DOT_BITS.iter().enumerate() {
        if is_subject[idx] {
            mask |= bit;
            sum[0] += u32::from(pixels[idx][0]);
            sum[1] += u32::from(pixels[idx][1]);
            sum[2] += u32::from(pixels[idx][2]);
        }
    }
    let ch = char::from_u32(0x2800 + u32::from(mask)).unwrap_or('⣿');
    let avg = mean_rgb(sum, subject_count);
    let fg = theme.rgb(gpterm_core::RgbColor::new(avg[0], avg[1], avg[2]));
    let style = if fg == Color::Reset {
        Style::new().bg(Color::Reset)
    } else {
        Style::new().fg(fg).bg(Color::Reset)
    };
    (ch, style)
}

fn render_braille_interior_cell(
    pixels: [[u8; 3]; 8],
    cell_x: u32,
    cell_y: u32,
    theme: TuiTheme,
) -> (char, Style) {
    let mut lums = [0_i32; 8];
    let mut min_lum = 255_i32;
    let mut max_lum = 0_i32;
    for (idx, px) in pixels.iter().enumerate() {
        let lum = (i32::from(px[0]) * 54 + i32::from(px[1]) * 183 + i32::from(px[2]) * 19) >> 8;
        lums[idx] = lum;
        min_lum = min_lum.min(lum);
        max_lum = max_lum.max(lum);
    }

    let contrast = max_lum - min_lum;
    let mid = (min_lum + max_lum) / 2;
    let dither_scale = if contrast < 28 { 2 } else { 1 };

    let mut mask = 0_u8;
    let mut fg_sum = [0_u32; 3];
    let mut bg_sum = [0_u32; 3];
    let mut fg_count = 0_u32;
    let mut bg_count = 0_u32;

    for (idx, &(dx, dy, bit)) in BRAILLE_DOT_BITS.iter().enumerate() {
        let bx = usize::try_from((cell_x * 2 + dx) & 3).unwrap_or(0);
        let by = usize::try_from((cell_y * 4 + dy) & 3).unwrap_or(0);
        if lums[idx] + BAYER_4X4[by][bx] * dither_scale > mid {
            mask |= bit;
            fg_sum[0] += u32::from(pixels[idx][0]);
            fg_sum[1] += u32::from(pixels[idx][1]);
            fg_sum[2] += u32::from(pixels[idx][2]);
            fg_count += 1;
        } else {
            bg_sum[0] += u32::from(pixels[idx][0]);
            bg_sum[1] += u32::from(pixels[idx][1]);
            bg_sum[2] += u32::from(pixels[idx][2]);
            bg_count += 1;
        }
    }

    let fg_avg = mean_rgb(fg_sum, fg_count);
    let bg_avg = mean_rgb(bg_sum, bg_count);
    let fg_col = theme.rgb(gpterm_core::RgbColor::new(fg_avg[0], fg_avg[1], fg_avg[2]));
    let bg_col = theme.rgb(gpterm_core::RgbColor::new(bg_avg[0], bg_avg[1], bg_avg[2]));

    if fg_col == Color::Reset && bg_col == Color::Reset {
        return render_braille_mono_cell(lums, cell_x, cell_y);
    }

    if mask == 0 || mask == 0xFF || contrast <= 6 {
        let solid = if fg_count >= bg_count { fg_col } else { bg_col };
        return (' ', Style::new().bg(solid));
    }

    let ch = char::from_u32(0x2800 + u32::from(mask)).unwrap_or('⣿');
    (ch, Style::new().fg(fg_col).bg(bg_col))
}

fn render_braille_mono_cell(lums: [i32; 8], cell_x: u32, cell_y: u32) -> (char, Style) {
    let mut mono_mask = 0_u8;
    for (idx, &(dx, dy, bit)) in BRAILLE_DOT_BITS.iter().enumerate() {
        let bx = usize::try_from((cell_x * 2 + dx) & 3).unwrap_or(0);
        let by = usize::try_from((cell_y * 4 + dy) & 3).unwrap_or(0);
        if lums[idx] + BAYER_4X4[by][bx] * 4 >= 96 {
            mono_mask |= bit;
        }
    }
    let ch = if mono_mask == 0 {
        ' '
    } else {
        char::from_u32(0x2800 + u32::from(mono_mask)).unwrap_or('⣿')
    };
    (ch, Style::new().bg(Color::Reset))
}

fn mean_rgb(sum: [u32; 3], count: u32) -> [u8; 3] {
    [
        u8::try_from(sum[0].checked_div(count).unwrap_or(0)).unwrap_or(0),
        u8::try_from(sum[1].checked_div(count).unwrap_or(0)).unwrap_or(0),
        u8::try_from(sum[2].checked_div(count).unwrap_or(0)).unwrap_or(0),
    ]
}

/// Renders a photographic image (rider portrait or team photo) into solid two-color Unicode
/// Quadrant Blocks (`2×2` subpixels per terminal cell = 2× sharper horizontally than Halfblocks
/// with zero dotted screen-door gaps), preserving true visual aspect ratio (`1:2` terminal cell
/// geometry) and picking the minimum-L2-error 2-color partition for every cell.
pub fn render_quadrant_image(
    img: &DynamicImage,
    area: Rect,
    theme: TuiTheme,
    crop: PhotoCrop,
) -> Vec<Line<'static>> {
    if area.width == 0 || area.height == 0 {
        return Vec::new();
    }

    let rgb: Cow<'_, RgbImage> = match img.as_rgb8() {
        Some(borrowed) => Cow::Borrowed(borrowed),
        None => Cow::Owned(img.to_rgb8()),
    };
    let (src_w, src_h) = rgb.dimensions();
    if src_w == 0 || src_h == 0 {
        return Vec::new();
    }

    let matte = detect_corner_matte(&rgb);
    let is_normalized_dark_matte = color_distance(matte, DARK_MATTE) <= 12;
    let (roi_x, roi_y, roi_w, roi_h) = compute_photo_roi(&rgb, matte, crop);

    let total_sub_w = u32::from(area.width) * 2;
    let total_sub_h = u32::from(area.height) * 2;
    // Account for terminal cell ~1:2 aspect ratio: 1 vertical quadrant subpixel is ~2× taller
    // than 1 horizontal quadrant subpixel.
    let scale = (f64::from(total_sub_w) / f64::from(roi_w))
        .min((f64::from(total_sub_h) * 2.0) / f64::from(roi_h));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let draw_w = ((f64::from(roi_w) * scale).round() as u32).clamp(1, total_sub_w);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let draw_h = (((f64::from(roi_h) * scale) / 2.0).round() as u32).clamp(1, total_sub_h);
    let off_x = (total_sub_w - draw_w) / 2;
    let off_y = (total_sub_h - draw_h) / 2;

    let fit = QuadrantFit {
        roi_x,
        roi_y,
        roi_w,
        roi_h,
        draw_w,
        draw_h,
        off_x,
        off_y,
        matte,
        is_normalized_dark_matte,
    };

    let mut lines = Vec::with_capacity(usize::from(area.height));
    for cell_y in 0..u32::from(area.height) {
        let mut spans = Vec::with_capacity(usize::from(area.width));
        for cell_x in 0..u32::from(area.width) {
            let (ch, style) = sample_quadrant_cell(&rgb, cell_x, cell_y, fit, theme);
            spans.push(Span::styled(ch.to_string(), style));
        }
        lines.push(Line::from(spans));
    }
    lines
}

#[derive(Clone, Copy)]
struct QuadrantFit {
    roi_x: u32,
    roi_y: u32,
    roi_w: u32,
    roi_h: u32,
    draw_w: u32,
    draw_h: u32,
    off_x: u32,
    off_y: u32,
    matte: [u8; 3],
    is_normalized_dark_matte: bool,
}

fn compute_photo_roi(rgb: &RgbImage, matte: [u8; 3], crop: PhotoCrop) -> (u32, u32, u32, u32) {
    let (src_w, src_h) = rgb.dimensions();
    if crop != PhotoCrop::HeadAndShoulders || src_h.saturating_mul(10) <= src_w.saturating_mul(9) {
        return (0, 0, src_w, src_h);
    }

    let roi_h = (src_h.saturating_mul(58) / 100).max(1).min(src_h);
    let mut min_x = src_w;
    let mut max_x = 0_u32;
    let step_x = (src_w / 160).max(1);
    let step_y = (roi_h / 120).max(1);

    let mut y = 0;
    while y < roi_h {
        let mut x = 0;
        while x < src_w {
            let p = rgb.get_pixel(x, y);
            if color_distance([p[0], p[1], p[2]], matte) >= 20 {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
            }
            x += step_x;
        }
        y += step_y;
    }

    if min_x < max_x {
        let span = max_x - min_x + 1;
        let pad = (span / 14).max(2);
        let x0 = min_x.saturating_sub(pad);
        let x1 = max_x.saturating_add(pad).min(src_w.saturating_sub(1));
        (x0, 0, (x1 - x0 + 1).max(1), roi_h)
    } else {
        (0, 0, src_w, roi_h)
    }
}

fn sample_quadrant_cell(
    rgb: &RgbImage,
    cell_x: u32,
    cell_y: u32,
    fit: QuadrantFit,
    theme: TuiTheme,
) -> (char, Style) {
    let coords = [(0_u32, 0_u32), (1, 0), (0, 1), (1, 1)];
    let mut samples = [None; 4];
    let mut any_in_bounds = false;
    for (idx, (dx, dy)) in coords.into_iter().enumerate() {
        let sx = cell_x * 2 + dx;
        let sy = cell_y * 2 + dy;
        if sx >= fit.off_x
            && sx < fit.off_x + fit.draw_w
            && sy >= fit.off_y
            && sy < fit.off_y + fit.draw_h
        {
            any_in_bounds = true;
            samples[idx] = Some(sample_average_rgb(rgb, sx - fit.off_x, sy - fit.off_y, fit));
        }
    }

    if !any_in_bounds {
        return (' ', Style::new().bg(Color::Reset));
    }

    let pixels = samples.map(|s| s.unwrap_or(fit.matte));
    if fit.is_normalized_dark_matte && pixels.iter().all(|&px| color_distance(px, fit.matte) <= 10)
    {
        return (' ', Style::new().bg(Color::Reset));
    }

    let (ch, fg_rgb, bg_rgb) = best_quadrant_partition(pixels);
    let fg = theme.rgb(gpterm_core::RgbColor::new(fg_rgb[0], fg_rgb[1], fg_rgb[2]));
    let bg = theme.rgb(gpterm_core::RgbColor::new(bg_rgb[0], bg_rgb[1], bg_rgb[2]));
    if fg == Color::Reset && bg == Color::Reset {
        // Monochrome `--no-color` fallback: map luminance to Unicode shade characters.
        let avg_lum: u32 = pixels
            .iter()
            .map(|p| (u32::from(p[0]) * 54 + u32::from(p[1]) * 183 + u32::from(p[2]) * 19) >> 8)
            .sum::<u32>()
            / 4;
        let shade = match avg_lum {
            0..=40 => ' ',
            41..=95 => '░',
            96..=155 => '▒',
            156..=210 => '▓',
            _ => '█',
        };
        return (shade, Style::new().bg(Color::Reset));
    }
    if ch == ' ' {
        (' ', Style::new().bg(bg))
    } else {
        (ch, Style::new().fg(fg).bg(bg))
    }
}

fn sample_average_rgb(rgb: &RgbImage, sub_x: u32, sub_y: u32, fit: QuadrantFit) -> [u8; 3] {
    let x0 = fit.roi_x + (sub_x * fit.roi_w) / fit.draw_w;
    let y0 = fit.roi_y + (sub_y * fit.roi_h) / fit.draw_h;
    let x1 = (fit.roi_x + ((sub_x + 1) * fit.roi_w) / fit.draw_w)
        .max(x0 + 1)
        .min(fit.roi_x + fit.roi_w);
    let y1 = (fit.roi_y + ((sub_y + 1) * fit.roi_h) / fit.draw_h)
        .max(y0 + 1)
        .min(fit.roi_y + fit.roi_h);

    let step_x = ((x1 - x0) / 4).max(1);
    let step_y = ((y1 - y0) / 4).max(1);
    let mut sum_r = 0_u32;
    let mut sum_g = 0_u32;
    let mut sum_b = 0_u32;
    let mut count = 0_u32;

    let mut y = y0;
    while y < y1 {
        let mut x = x0;
        while x < x1 {
            let p = rgb.get_pixel(x, y);
            sum_r += u32::from(p[0]);
            sum_g += u32::from(p[1]);
            sum_b += u32::from(p[2]);
            count += 1;
            x += step_x;
        }
        y += step_y;
    }

    let denom = count.max(1);
    [
        u8::try_from(sum_r / denom).unwrap_or(0),
        u8::try_from(sum_g / denom).unwrap_or(0),
        u8::try_from(sum_b / denom).unwrap_or(0),
    ]
}

fn best_quadrant_partition(pixels: [[u8; 3]; 4]) -> (char, [u8; 3], [u8; 3]) {
    // All 8 unique 2-color partitions of a 2×2 pixel block (bit 0=TL, 1=TR, 2=BL, 3=BR).
    const PATTERNS: [(u8, char); 8] = [
        (0b0000, ' '),
        (0b0001, '▘'),
        (0b0010, '▝'),
        (0b0100, '▖'),
        (0b1000, '▗'),
        (0b0011, '▀'),
        (0b0101, '▌'),
        (0b1001, '▚'),
    ];

    let mut best_char = ' ';
    let mut best_foreground = [0_u8; 3];
    let mut best_background = [0_u8; 3];
    let mut best_err = u64::MAX;

    for (mask, ch) in PATTERNS {
        let (fg_rgb, bg_rgb, err) = evaluate_quadrant_pattern(pixels, mask);
        if err < best_err {
            best_err = err;
            best_char = ch;
            best_foreground = fg_rgb;
            best_background = bg_rgb;
        }
    }

    (best_char, best_foreground, best_background)
}

fn evaluate_quadrant_pattern(pixels: [[u8; 3]; 4], mask: u8) -> ([u8; 3], [u8; 3], u64) {
    let mut fg_sum = [0_u32; 3];
    let mut bg_sum = [0_u32; 3];
    let mut fg_n = 0_u32;
    let mut bg_n = 0_u32;

    for (i, px) in pixels.iter().enumerate() {
        let in_fg = (mask & (1 << i)) != 0;
        if in_fg {
            fg_sum[0] += u32::from(px[0]);
            fg_sum[1] += u32::from(px[1]);
            fg_sum[2] += u32::from(px[2]);
            fg_n += 1;
        } else {
            bg_sum[0] += u32::from(px[0]);
            bg_sum[1] += u32::from(px[1]);
            bg_sum[2] += u32::from(px[2]);
            bg_n += 1;
        }
    }

    let fg_mean = [
        u8::try_from(fg_sum[0].checked_div(fg_n).unwrap_or(0)).unwrap_or(0),
        u8::try_from(fg_sum[1].checked_div(fg_n).unwrap_or(0)).unwrap_or(0),
        u8::try_from(fg_sum[2].checked_div(fg_n).unwrap_or(0)).unwrap_or(0),
    ];
    let bg_mean = [
        u8::try_from(bg_sum[0].checked_div(bg_n).unwrap_or(u32::from(fg_mean[0]))).unwrap_or(0),
        u8::try_from(bg_sum[1].checked_div(bg_n).unwrap_or(u32::from(fg_mean[1]))).unwrap_or(0),
        u8::try_from(bg_sum[2].checked_div(bg_n).unwrap_or(u32::from(fg_mean[2]))).unwrap_or(0),
    ];

    let mut err = 0_u64;
    for (i, px) in pixels.iter().enumerate() {
        let target = if (mask & (1 << i)) != 0 {
            fg_mean
        } else {
            bg_mean
        };
        let dr = u64::from(px[0].abs_diff(target[0]));
        let dg = u64::from(px[1].abs_diff(target[1]));
        let db = u64::from(px[2].abs_diff(target[2]));
        err += dr * dr + dg * dg + db * db;
    }

    (fg_mean, bg_mean, err)
}
