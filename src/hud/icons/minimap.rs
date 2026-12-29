//! Only chapter backgrounds need a smaller copy for paired viewers.
//! Fixed dimensions keep validation cheap and fit the existing asset budget.
use super::*;

const SIDE: u32 = 352;
const HEADER: &[u8] = b"RW-MAP-1";
const SIZE: usize = (SIDE * SIDE * 4) as usize;

pub(super) fn pixels(raw: &[u8]) -> Option<&[u8]> {
    raw.strip_prefix(HEADER).filter(|p| p.len() == SIZE)
}

pub(super) fn read(raw: &[u8]) -> Option<RgbaImage> {
    if let Some(data) = pixels(raw) {
        return RgbaImage::from_raw(SIDE, SIDE, data.to_vec());
    }
    let (width, height, ..) = layout(raw)?;
    if width == height && width >= 1024 {
        return Some(image::imageops::thumbnail(&decode(raw)?, SIDE, SIDE));
    }
    None
}

#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
pub(crate) fn preview(original: &Path, cache: &Path) -> Option<PathBuf> {
    let source = original.symlink_metadata().ok()?;
    if !source.is_file() || !matches!(source.len(), 1048776 | 4194504) {
        return None;
    }
    if let Ok(meta) = cache.symlink_metadata()
        && meta.is_file()
        && meta.len() == (SIZE + HEADER.len()) as u64
        && meta.modified().ok()? >= source.modified().ok()?
        && pixels(&std::fs::read(cache).ok()?).is_some()
    {
        return Some(cache.to_owned());
    }
    let thumb = read(&std::fs::read(original).ok()?)?;
    let bytes = [HEADER, thumb.as_raw()].concat();
    crate::library::atomic(cache, &bytes).ok()?;
    Some(cache.to_owned())
}

#[test]
fn paired_previews_have_one_exact_layout() {
    let mut bytes = HEADER.to_vec();
    bytes.resize(HEADER.len() + SIZE, 0);
    assert!(valid_texture(&bytes));
    assert_eq!(read(&bytes).unwrap().dimensions(), (SIDE, SIDE));
    bytes.push(0);
    assert!(!valid_texture(&bytes));
    bytes.truncate(bytes.len() - 2);
    assert!(read(&bytes).is_none());
}

#[test]
#[cfg(all(feature = "buddy-plugin-ui", not(target_arch = "wasm32")))]
fn local_chapter_becomes_one_bounded_reusable_preview() {
    let dir = tempfile::tempdir().unwrap();
    let original = dir.path().join("chapter");
    let cache = dir.path().join("preview");
    let mut raw = vec![0; 1_048_776];
    raw[20..29].copy_from_slice(b"oCTexture");
    for (offset, val) in [
        (137, 1024u32),
        (141, 1024),
        (149, 5),
        (153, 1 << 20),
        (157, 1 << 20),
        (1_048_772, 0xaabb2222),
    ] {
        raw[offset..offset + 4].copy_from_slice(&val.to_le_bytes());
    }
    assert!(!valid_texture(&raw));
    std::fs::write(&original, &raw).unwrap();
    assert_eq!(preview(&original, &cache).as_ref(), Some(&cache));
    let bytes = std::fs::read(&cache).unwrap();
    assert!(valid_texture(&bytes) && bytes.len() < 512 * 1024);
    let stamp = cache.metadata().unwrap().modified().unwrap();
    assert_eq!(preview(&original, &cache).as_ref(), Some(&cache));
    assert_eq!(stamp, cache.metadata().unwrap().modified().unwrap());
    std::fs::write(&cache, b"interrupted").unwrap();
    assert!(preview(&original, &cache).is_some());
    assert_eq!(bytes, std::fs::read(&cache).unwrap());
    std::fs::write(&original, b"invalid").unwrap();
    assert!(preview(&original, &cache).is_none());
}
