//! Only export known UI textures from the local installation.
use crate::{hud::icons, paths::artwork};
use anyhow::{Result, anyhow};
use buddy_net::assets::Assets;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

pub(super) fn discover() -> Result<Assets> {
    let cache = crate::paths::current()
        .map_err(|e| anyhow!("{e}"))?
        .artwork();
    let game = crate::steam::game_anchor().ok();
    assets(
        game.as_deref().and_then(|path| path.ancestors().nth(3)),
        &cache,
    )
}

fn originals(game: &Path) -> HashMap<String, PathBuf> {
    let mut originals = HashMap::new();
    if !game.join("Ravenswatch.exe").is_file() {
        return originals;
    }
    let root = artwork::textures(game);
    if game.join("DarkTalesResources").is_symlink()
        || root.is_symlink()
        || root.join("Jd").is_symlink()
    {
        return originals;
    }
    let map = icons::game_map(game).unwrap_or_else(|_| icons::stock_paths());
    for (encoded, original) in map {
        let path = encoded.replace('\\', "/");
        if !artwork::safe(&path) {
            continue;
        }
        let file = root.join(path);
        if file
            .ancestors()
            .skip(1)
            .take_while(|p| *p != root)
            .any(Path::is_symlink)
        {
            continue;
        }
        originals.insert(original.replace('\\', "/"), file);
    }
    originals
}

fn assets(game: Option<&Path>, cache: &Path) -> Result<Assets> {
    let mut sources = game.map(originals).unwrap_or_default();
    let mut result = Assets::new(
        artwork::textures(cache).join("Jd"),
        512 * 1024 + 200,
        icons::valid_texture,
    )?;
    for name in artwork::names() {
        result.register(&name, sources.remove(&name))?;
    }
    Ok(result)
}
