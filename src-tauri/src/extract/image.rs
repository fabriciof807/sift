use std::fs::File;
use std::io::BufReader;
use std::path::Path;

use base64::Engine;
use image::{DynamicImage, ImageReader};

use crate::extract::text::truncate;
use crate::model::{Metadata, Palette};

pub fn extract(path: &Path, meta: &mut Metadata) {
    if let Ok((w, h)) = image::image_dimensions(path) {
        meta.width = Some(w);
        meta.height = Some(h);
    }
    extract_exif(path, meta);
    if meta.width.unwrap_or(0) as u64 * meta.height.unwrap_or(0) as u64 <= 30_000_000 {
        if let Some(palette) = palette(path) {
            meta.palette = Some(palette);
        }
    }
}

fn extract_exif(path: &Path, meta: &mut Metadata) {
    let Ok(file) = File::open(path) else { return };
    let mut reader = BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut reader) else {
        return;
    };

    let taken = get_ascii(&exif, exif::Tag::DateTimeOriginal)
        .or_else(|| get_ascii(&exif, exif::Tag::DateTimeDigitized))
        .or_else(|| get_ascii(&exif, exif::Tag::DateTime));
    if let Some(raw) = taken {
        meta.taken_at = Some(format_exif_date(&raw));
    }

    let make = get_ascii(&exif, exif::Tag::Make).unwrap_or_default();
    let model = get_ascii(&exif, exif::Tag::Model).unwrap_or_default();
    let camera = match (make.trim(), model.trim()) {
        ("", "") => None,
        ("", m) => Some(m.to_string()),
        (m, "") => Some(m.to_string()),
        (make, model) if model.to_lowercase().contains(&make.to_lowercase()) => {
            Some(model.to_string())
        }
        (make, model) => Some(format!("{make} {model}")),
    };
    meta.camera = camera.map(|c| truncate(&c, 60));

    meta.gps = read_gps(&exif);
}

fn get_ascii(exif: &exif::Exif, tag: exif::Tag) -> Option<String> {
    let field = exif.get_field(tag, exif::In::PRIMARY)?;
    match &field.value {
        exif::Value::Ascii(values) => {
            let first = values.first()?;
            let s = String::from_utf8_lossy(first)
                .trim_matches(|c: char| c == '\0' || c.is_whitespace())
                .to_string();
            if s.is_empty() {
                None
            } else {
                Some(s)
            }
        }
        _ => {
            let s = field.display_value().to_string();
            if s.trim().is_empty() {
                None
            } else {
                Some(s)
            }
        }
    }
}

fn format_exif_date(raw: &str) -> String {
    // EXIF uses "2023:07:14 19:42:31".
    let fixed = raw.replacen(':', "-", 1).replacen(':', "-", 1);
    let chars: Vec<char> = fixed.chars().collect();
    if chars.len() >= 16 {
        chars[..16].iter().collect::<String>()
    } else {
        fixed
    }
}

fn read_gps(exif: &exif::Exif) -> Option<crate::model::Gps> {
    let lat = rational_triplet(exif, exif::Tag::GPSLatitude)?;
    let lon = rational_triplet(exif, exif::Tag::GPSLongitude)?;
    let lat_ref = get_ascii(exif, exif::Tag::GPSLatitudeRef).unwrap_or_default();
    let lon_ref = get_ascii(exif, exif::Tag::GPSLongitudeRef).unwrap_or_default();
    let mut lat = lat.0 + lat.1 / 60.0 + lat.2 / 3600.0;
    let mut lon = lon.0 + lon.1 / 60.0 + lon.2 / 3600.0;
    if lat_ref.trim().to_uppercase().starts_with('S') {
        lat = -lat;
    }
    if lon_ref.trim().to_uppercase().starts_with('W') {
        lon = -lon;
    }
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    if lat == 0.0 && lon == 0.0 {
        return None;
    }
    Some(crate::model::Gps { lat, lon })
}

fn rational_triplet(exif: &exif::Exif, tag: exif::Tag) -> Option<(f64, f64, f64)> {
    let field = exif.get_field(tag, exif::In::PRIMARY)?;
    if let exif::Value::Rational(v) = &field.value {
        if v.len() >= 3 {
            let val = |r: &exif::Rational| {
                if r.denom == 0 {
                    0.0
                } else {
                    r.num as f64 / r.denom as f64
                }
            };
            return Some((val(&v[0]), val(&v[1]), val(&v[2])));
        }
    }
    None
}

fn palette(path: &Path) -> Option<Palette> {
    let img = ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let small = img.thumbnail_exact(64, 64).to_rgb8();
    let mut sum = (0u64, 0u64, 0u64);
    let mut green = 0u64;
    let mut blue = 0u64;
    let total = (small.width() * small.height()) as u64;
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0;
        sum.0 += r as u64;
        sum.1 += g as u64;
        sum.2 += b as u64;
        if g > r.saturating_add(12) && g > b.saturating_add(12) {
            green += 1;
        }
        if b > r.saturating_add(12) && b > g.saturating_add(6) {
            blue += 1;
        }
    }
    if total == 0 {
        return None;
    }
    let r = (sum.0 / total) as u8;
    let g = (sum.1 / total) as u8;
    let b = (sum.2 / total) as u8;
    let max = r.max(g).max(b) as f32;
    let min = r.min(g).min(b) as f32;
    let saturation = if max > 0.0 { (max - min) / max } else { 0.0 };
    Some(Palette {
        r,
        g,
        b,
        brightness: (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32) / 255.0,
        saturation,
        green_ratio: green as f32 / total as f32,
        blue_ratio: blue as f32 / total as f32,
    })
}

pub fn thumbnail(path: &Path) -> Option<String> {
    let metadata = std::fs::metadata(path).ok()?;
    if metadata.len() > 120 * 1024 * 1024 {
        return None;
    }
    let img = ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let img = apply_orientation(img, exif_orientation(path));
    Some(to_data_url(img))
}

fn exif_orientation(path: &Path) -> u32 {
    let Ok(file) = File::open(path) else { return 1 };
    let mut reader = BufReader::new(file);
    let Ok(exif) = exif::Reader::new().read_from_container(&mut reader) else {
        return 1;
    };
    exif.get_field(exif::Tag::Orientation, exif::In::PRIMARY)
        .and_then(|f| f.value.get_uint(0))
        .unwrap_or(1)
}

fn apply_orientation(img: DynamicImage, orientation: u32) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

fn to_data_url(img: DynamicImage) -> String {
    let thumb = img.thumbnail(420, 420);
    let mut rgba = thumb.to_rgba8();
    // Flatten transparency onto a paper-white background so PNGs read well.
    for pixel in rgba.pixels_mut() {
        let alpha = pixel[3] as f32 / 255.0;
        pixel[0] = (pixel[0] as f32 * alpha + 247.0 * (1.0 - alpha)) as u8;
        pixel[1] = (pixel[1] as f32 * alpha + 245.0 * (1.0 - alpha)) as u8;
        pixel[2] = (pixel[2] as f32 * alpha + 241.0 * (1.0 - alpha)) as u8;
        pixel[3] = 255;
    }
    let rgb = DynamicImage::ImageRgba8(rgba).to_rgb8();
    let mut buf = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 76);
    if encoder.encode_image(&rgb).is_err() {
        return String::new();
    }
    let b64 = base64::engine::general_purpose::STANDARD.encode(buf);
    format!("data:image/jpeg;base64,{b64}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_exif_dates() {
        assert_eq!(format_exif_date("2023:07:14 19:42:31"), "2023-07-14 19:42");
        assert_eq!(format_exif_date("2023:07:14"), "2023-07-14");
    }
}
