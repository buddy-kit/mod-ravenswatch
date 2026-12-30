//! Optional, local-only Buddy prompt strips. Built on the artwork worker.
use crate::hud::icons::Icons;
use image::{RgbaImage, imageops};
use std::path::PathBuf;

const SHEETS: [&str; 5] = [
    "@ButtonsPC",
    "@ButtonsPS4",
    "@ButtonsPS5",
    "@ButtonsXbox",
    "@ButtonsSwitch",
];

// Confirm, cancel, west, north, directions, shoulders. Cell 0 is a blank PC keycap.
fn strip(sheet: &RgbaImage, keyboard: bool) -> Option<RgbaImage> {
    if sheet.dimensions() != (1024, 512) {
        return None;
    }
    let cells = if keyboard {
        [17, 0, 0, 0, 8, 9, 10, 11, 12, 13]
    } else {
        [0, 1, 2, 3, 10, 11, 12, 13, 6, 7]
    };
    let mut row = RgbaImage::new(640, 64);
    for (i, n) in cells.into_iter().enumerate() {
        let cell = imageops::crop_imm(sheet, n % 8 * 128, n / 8 * 128, 128, 128);
        let glyph = imageops::resize(&*cell, 64, 64, imageops::FilterType::Triangle);
        if !glyph.pixels().any(|pixel| pixel[3] > 32) {
            return None;
        }
        imageops::replace(&mut row, &glyph, i as i64 * 64, 0);
    }
    Some(row)
}

pub(super) fn publish(mut icons: Icons) -> Icons {
    let Some(dir) = std::env::var_os("BUDDY_PROMPTS_V1").map(PathBuf::from) else {
        return icons;
    };
    for (index, key) in SHEETS.iter().enumerate() {
        let path = dir.join(format!("{index}.rgba"));
        if path.exists() {
            continue;
        }
        if let Some((sheet, _)) = icons.get("", key)
            && let Some(row) = strip(sheet, index == 0)
        {
            let tmp = path.with_extension("tmp");
            if std::fs::write(&tmp, row.as_raw()).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }
    icons
}

#[test]
fn prompts_preserve_button_order_and_reject_empty_cells() {
    let mut sheet = RgbaImage::from_fn(1024, 512, |x, y| {
        image::Rgba([((y / 128) * 8 + x / 128) as u8, 0, 0, 255])
    });
    for keyboard in [true, false] {
        let row = strip(&sheet, keyboard).unwrap();
        let cells = (0..10)
            .map(|i| row.get_pixel(i * 64 + 32, 32)[0])
            .collect::<Vec<_>>();
        assert_eq!(
            cells,
            if keyboard {
                [17, 0, 0, 0, 8, 9, 10, 11, 12, 13]
            } else {
                [0, 1, 2, 3, 10, 11, 12, 13, 6, 7]
            }
        );
    }
    imageops::replace(&mut sheet, &RgbaImage::new(128, 128), 6 * 128, 0);
    assert!(strip(&sheet, false).is_none());
}
