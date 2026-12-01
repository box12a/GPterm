//! Terminal image pipeline supporting both raster assets (`PNG`, `JPG`, `WebP`)
//! and official MotoGP vector assets (`SVG` circuit maps and flags via `resvg`),
//! rendered adaptively with `ratatui-image` (Kitty / Sixel / iTerm2 / Halfblocks).

use image::{DynamicImage, RgbaImage};
use ratatui_image::picker::Picker;
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg;

use crate::error::{TuiError, TuiResult};

/// Target maximum pixel dimension when rasterizing SVG assets for terminal panels.
const SVG_MAX_EDGE_PX: u32 = 640;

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

/// Decodes raw image bytes (`PNG`, `JPG`, `WebP`, or `SVG`) into an [`image::DynamicImage`].
///
/// Automatically detects SVG payloads from `content_type`, URL extension hint, or XML `<svg`
/// header, rasterizing them cleanly in pure Rust via `resvg` with unpremultiplied alpha.
pub fn decode_image_bytes(
    bytes: &[u8],
    content_type: Option<&str>,
    url_hint: Option<&str>,
) -> TuiResult<DynamicImage> {
    if bytes.is_empty() {
        return Err(TuiError::ImageDecode("empty image payload".to_owned()));
    }

    if is_svg_payload(bytes, content_type, url_hint) {
        rasterize_svg(bytes)
    } else {
        image::load_from_memory(bytes).map_err(|err| TuiError::ImageDecode(err.to_string()))
    }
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
    let scale = (max_edge / src_w.max(src_h)).clamp(0.1, 8.0);

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let width = ((src_w * scale).ceil() as u32).clamp(1, SVG_MAX_EDGE_PX);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let height = ((src_h * scale).ceil() as u32).clamp(1, SVG_MAX_EDGE_PX);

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
