//! Optional display-only parsing. Never used by validation or serving.
use crate::{Package, PackageRef};
use base64::prelude::*;
use serde::Serialize;
use std::io::Cursor;

const ICON: u32 = 0x1200;
const PIC0: u32 = 0x1220;
const PIC1: u32 = 0x1006;
const SFO: u32 = 0x1000;
const MAX_PNG: usize = 5 * 1024 * 1024;

#[derive(Default, Clone, Serialize)]
pub struct Preview {
    pub title: Option<String>,
    pub version: Option<String>,
    pub category: Option<String>,
    pub icon: Option<String>,
    pub backdrop: Option<String>,
}

fn big(b: &[u8], pos: usize) -> Option<usize> {
    Some(u32::from_be_bytes(b.get(pos..pos + 4)?.try_into().ok()?) as usize)
}

fn table(file: &Package) -> Option<Vec<u8>> {
    let h = file.header();
    let n = big(h, 16)?;
    if !(1..=4096).contains(&n) {
        return None;
    }
    let offset = big(h, 24)?;
    let length = n.checked_mul(32)?;
    if offset < 0x438 || offset.checked_add(length)? as u64 > file.metadata().size {
        return None;
    }
    file.read(offset as u64, length)
        .ok()
        .filter(|b| b.len() == length)
}

fn entry(file: &Package, table: &[u8], id: u32) -> Option<Vec<u8>> {
    let mut found = table
        .as_chunks::<32>()
        .0
        .iter()
        .filter(|r| big(*r, 0) == Some(id as usize));
    let row = found.next()?;
    if found.next().is_some() || row[8] & 0x80 != 0 {
        return None;
    }
    let start = big(row, 16)?;
    let size = big(row, 20)?;
    let limit = if id == SFO { 128 * 1024 } else { MAX_PNG };
    if start < 0x438
        || size == 0
        || size > limit
        || start.checked_add(size)? as u64 > file.metadata().size
    {
        return None;
    }
    file.read(start as u64, size)
        .ok()
        .filter(|b| b.len() == size)
}

fn sfo(buf: &[u8], cid: &str) -> Option<Preview> {
    let le = |i: usize| Some(u32::from_le_bytes(buf.get(i..i + 4)?.try_into().ok()?) as usize);
    if buf.get(..4)? != b"\0PSF" {
        return None;
    }
    let (keys, values, count) = (le(8)?, le(12)?, le(16)?);
    if count > 256 || 20 + count * 16 > keys || keys > values || values > buf.len() {
        return None;
    }
    let mut out = Preview::default();
    for i in 0..count {
        let at = 20 + i * 16;
        if buf[at + 2..at + 4] != [4, 2] {
            continue;
        }
        let k = keys.checked_add(u16::from_le_bytes([buf[at], buf[at + 1]]) as usize)?;
        let name = buf.get(k..values)?.split_inclusive(|x| *x == 0).next()?;
        let start = values.checked_add(le(at + 12)?)?;
        let len = le(at + 4)?;
        if len > le(at + 8)? {
            return None;
        }
        let data = buf.get(start..start.checked_add(len)?)?;
        if len > 1024 {
            continue;
        }
        let text = std::str::from_utf8(data.strip_suffix(&[0])?).ok()?.trim();
        if text.is_empty()
            || text.chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
        {
            continue;
        }
        match name {
            b"TITLE\0" => out.title = Some(text.chars().take(256).collect()),
            b"TITLE_ID\0" if Some(text) != cid.get(7..16) => return None,
            b"CONTENT_ID\0" if text != cid => return None,
            b"APP_VER\0"
                if text.len() <= 16
                    && text
                        .split('.')
                        .all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) =>
            {
                out.version = Some(text.into())
            }
            b"CATEGORY\0" if text.len() <= 8 && text.bytes().all(|x| x.is_ascii_alphanumeric()) => {
                if out.category.is_some() {
                    return None;
                }
                out.category = Some(text.into())
            }
            _ => {}
        }
    }
    Some(out)
}

// Decode a restricted still PNG and publish only newly encoded pixels.
// The webview never sees ancillary chunks, original bytes or arbitrary URIs.
fn image(data: &[u8], edge: usize) -> Option<String> {
    if data.len() > MAX_PNG
        || data.get(..8)? != b"\x89PNG\r\n\x1a\n"
        || data.get(12..16)? != b"IHDR"
    {
        return None;
    }
    let (w, h) = (big(data, 16)?, big(data, 20)?);
    if w == 0 || h == 0 || w > 4096 || h > 4096 || w * h > 4_194_304 {
        return None;
    }
    let mut at = 8usize;
    for _ in 0..2048 {
        let size = big(data, at)?;
        let kind = data.get(at + 4..at + 8)?;
        if matches!(kind, b"acTL" | b"fdAT" | b"fcTL") {
            return None;
        }
        at = at.checked_add(12)?.checked_add(size)?;
        if at > data.len() {
            return None;
        }
        if kind == b"IEND" {
            break;
        }
    }
    if at != data.len() || data.get(at - 8..at - 4)? != b"IEND" {
        return None;
    }
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_limits(png::Limits {
        bytes: 24 * 1024 * 1024,
    });
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let len = reader.output_buffer_size()?;
    if len > 16 * 1024 * 1024 {
        return None;
    }
    let mut pixels = vec![0; len];
    let info = reader.next_frame(&mut pixels).ok()?;
    reader.finish().ok()?;
    if info.width as usize != w
        || info.height as usize != h
        || info.bit_depth != png::BitDepth::Eight
        || info.color_type == png::ColorType::Indexed
    {
        return None;
    }
    let channels = info.color_type.samples();
    let ratio = edge.min(w.max(h));
    let (dw, dh) = ((w * ratio / w.max(h)).max(1), (h * ratio / w.max(h)).max(1));
    let mut scaled = Vec::with_capacity(dw * dh * channels);
    for y in 0..dh {
        for x in 0..dw {
            let p = ((y * h / dh) * w + x * w / dw) * channels;
            scaled.extend_from_slice(pixels.get(p..p + channels)?);
        }
    }
    let mut encoded = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut encoded, dw as u32, dh as u32);
        encoder.set_color(info.color_type);
        encoder.set_compression(png::Compression::Fast);
        encoder
            .write_header()
            .ok()?
            .write_image_data(&scaled)
            .ok()?;
    }
    Some(format!(
        "data:image/png;base64,{}",
        BASE64_STANDARD.encode(encoded)
    ))
}

/// Optional bounded SFO-only read on the intake worker. No image decoding.
pub(crate) fn category(file: &Package) -> Option<String> {
    let rows = table(file)?;
    let data = entry(file, &rows, SFO)?;
    sfo(&data, &file.metadata().content_id)?.category
}

pub fn extract(source: &PackageRef, active: bool) -> Preview {
    let Ok(file) = source.reopen() else {
        return Preview::default();
    };
    let Some(rows) = table(&file) else {
        return Preview::default();
    };
    let mut out = entry(&file, &rows, SFO)
        .and_then(|b| sfo(&b, &file.metadata().content_id))
        .unwrap_or_default();
    let art = |id, edge| entry(&file, &rows, id).and_then(|bytes| image(&bytes, edge));
    out.icon = art(ICON, 112);
    if active {
        out.backdrop = art(PIC1, 640).or_else(|| art(PIC0, 640));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    fn fixture(
        id: u32,
        offset: u32,
        size: u32,
        encrypted: bool,
        data: &[u8],
    ) -> (tempfile::TempDir, PackageRef) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.pkg");
        let mut p = vec![0; 2048];
        p[..4].copy_from_slice(b"\x7fCNT");
        p[19] = 1;
        p[26] = 5;
        p[64..100].copy_from_slice(b"IV0000-TEST00001_00-0123456789ABCDEF");
        p[0x500..0x504].copy_from_slice(&id.to_be_bytes());
        if encrypted {
            p[0x508] = 128;
        }
        p[0x510..0x514].copy_from_slice(&offset.to_be_bytes());
        p[0x514..0x518].copy_from_slice(&size.to_be_bytes());
        p.extend_from_slice(data);
        let length = p.len() as u64;
        p[0x430..0x438].copy_from_slice(&length.to_be_bytes());
        fs::write(&path, p).unwrap();
        (dir, PackageRef::inspect(&path).unwrap())
    }
    const PNG: &[u8] = include_bytes!("../../branding/nexus-32.png");

    #[test]
    fn icon_and_active_only_background() {
        for id in [ICON, PIC0, PIC1] {
            let (_dir, file) = fixture(id, 2048, PNG.len() as u32, false, PNG);
            let row = extract(&file, false);
            assert!(row.backdrop.is_none());
            assert_eq!(row.icon.is_some(), id == ICON);
            let full = extract(&file, true);
            let encoded = full.icon.or(full.backdrop).unwrap();
            assert!(encoded.starts_with("data:image/png;base64,"));
        }
    }
    #[test]
    fn invalid_art_never_invalidates_package() {
        for (id, start, len, encrypted) in [
            (0, 2048, 10, false),
            (ICON, u32::MAX, 40, false),
            (ICON, 2048, PNG.len() as u32, true),
            (ICON, 2048, 80, false),
            (ICON, 2048, 1 + MAX_PNG as u32, false),
            (ICON, 2048, PNG.len() as u32 + 1, false),
        ] {
            let (_dir, file) = fixture(id, start, len, encrypted, PNG);
            assert!(extract(&file, true).icon.is_none());
            assert_eq!(file.reopen().unwrap().read(0, 4).unwrap(), b"\x7fCNT");
        }
    }
    #[test]
    fn oversized_dimensions_and_truncation() {
        let mut png = PNG.to_vec();
        png[16..20].copy_from_slice(&4097u32.to_be_bytes());
        assert!(image(&png, 112).is_none());
        assert!(image(&PNG[..PNG.len() - 8], 112).is_none());
        let (dir, file) = fixture(ICON, 2048, PNG.len() as u32, false, PNG);
        fs::write(dir.path().join("test.pkg"), b"x").unwrap();
        assert!(extract(&file, true).icon.is_none());
    }
    #[test]
    fn intake_retains_category_without_loading_artwork() {
        for code in ["gd", "gp", "ac"] {
            let mut b = vec![0; 36];
            b[..4].copy_from_slice(b"\0PSF");
            b[8] = 36;
            b[12] = 45;
            b[16] = 1;
            b[22] = 4;
            b[23] = 2;
            b[24] = 3;
            b[28] = 3;
            b.extend_from_slice(b"CATEGORY\0");
            b.extend_from_slice(code.as_bytes());
            b.push(0);
            let (_dir, file) = fixture(SFO, 2048, b.len() as u32, false, &b);
            assert_eq!(file.metadata().category.as_deref(), Some(code));
            let (_dir, encrypted) = fixture(SFO, 2048, b.len() as u32, true, &b);
            assert!(encrypted.metadata().category.is_none());
        }
    }

    #[test]
    fn synthetic_intake_cost_sample() {
        let mut data = vec![0; 36];
        data[..4].copy_from_slice(b"\0PSF");
        data[8] = 36;
        data[12] = 45;
        data[16] = 1;
        data[22] = 4;
        data[23] = 2;
        data[24] = 3;
        data[28] = 3;
        data.extend_from_slice(b"CATEGORY\0gd\0");
        let (dir, _) = fixture(SFO, 2048, data.len() as u32, false, &data);
        let paths: Vec<_> = (1..256)
            .map(|i| {
                let path = dir.path().join(format!("{i}.pkg"));
                fs::copy(dir.path().join("test.pkg"), &path).unwrap();
                path
            })
            .chain(std::iter::once(dir.path().join("test.pkg")))
            .collect();
        // Warm both header and SFO reads before sampling. Timings are observations only.
        for p in &paths {
            PackageRef::inspect(p).unwrap();
        }
        let start = std::time::Instant::now();
        for p in &paths {
            Package::open(p).unwrap();
        }
        let header = start.elapsed();
        let start = std::time::Instant::now();
        for p in &paths {
            assert_eq!(
                PackageRef::inspect(p)
                    .unwrap()
                    .metadata()
                    .category
                    .as_deref(),
                Some("gd")
            );
        }
        let intake = start.elapsed();
        let start = std::time::Instant::now();
        let scan = crate::scan::discover(vec![dir.path().to_owned()], false, |_| false);
        assert_eq!(scan.results.len(), 256);
        println!(
            "256 local synthetic packages (warm): open {header:?}, inspect {intake:?}, full scan {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn sfo_reads_bounded_utf8_and_rejects_malformed_offsets() {
        let mut b = vec![0; 36];
        b[0..4].copy_from_slice(b"\0PSF");
        b[8] = 36;
        b[12] = 42;
        b[16] = 1;
        b[22] = 4;
        b[23] = 2;
        b[24] = 5;
        b[28] = 5;
        b.extend_from_slice(b"TITLE\0Test\0");
        let (_dir, file) = fixture(SFO, 2048, b.len() as u32, false, &b);
        assert_eq!(extract(&file, false).title.as_deref(), Some("Test"));
        for n in 0..b.len() {
            assert!(sfo(&b[..n], "").is_none());
        }
        for i in [8, 12, 16, 24, 32] {
            let mut bad = b.clone();
            bad[i..i + 4].fill(255);
            assert!(sfo(&bad, "").is_none());
        }
    }
}
