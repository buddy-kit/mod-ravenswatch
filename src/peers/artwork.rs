//! Only export known UI textures from the local installation.
use crate::{hud::icons, paths::artwork};
use anyhow::{Result, anyhow};
use buddy_net::assets::Assets;
use std::{
    collections::{BTreeSet, HashMap},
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

fn originals(game: &Path, names: &BTreeSet<String>) -> HashMap<String, PathBuf> {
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
        let original = original.replace('\\', "/");
        if !names.contains(&original) || !artwork::safe(&path) {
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
        originals.insert(original, file);
    }
    originals
}

fn assets(game: Option<&Path>, cache: &Path) -> Result<Assets> {
    let names = artwork::names();
    let mut sources = game.map(|root| originals(root, &names)).unwrap_or_default();
    let mut result = Assets::new(
        artwork::textures(cache).join("Jd"),
        512 * 1024 + 200,
        icons::valid_texture,
    )?;
    for name in names {
        let mut source = sources.remove(&name);
        if name.starts_with("Ui/MiniMap/") && name.ends_with("_Mini_Map.png.Texture.dxt") {
            // Only serve previews made here, even if a peer filled the viewer cache first.
            source = source.and_then(|file| {
                let dir = cache.join("local-previews");
                std::fs::create_dir_all(&dir).ok()?;
                let path = dir.join(Assets::cache_name(&name));
                icons::minimap::preview(&file, &path)
            });
        }
        result.register(&name, source)?;
    }
    Ok(result)
}

#[test]
fn discovery_limits_stock_and_custom_maps_to_known_ui_paths() -> Result<()> {
    use std::fs;
    let tmp = tempfile::tempdir()?;
    let game = tmp.path();
    let names = artwork::names();
    assert!(originals(game, &names).is_empty());
    fs::write(game.join("Ravenswatch.exe"), b"")?;
    let stock = originals(game, &names);
    assert_eq!(names.len(), stock.len());
    let name = "Ui/Heroes/Red/Portrait_RED_01.png.Texture.dxt";
    let key = blake3::hash(name.as_bytes()).to_hex();
    assert_eq!(artwork::key(name), format!("Jd/{key}"));
    let root = artwork::textures(game);
    let known = "Ui/HUD/AstralBonus_Frame.png.Texture.dxt";
    fs::write(
        game.join("asset_map.json"),
        serde_json::to_vec(&serde_json::json!({
            "Jd/folder/icon": name,
            "Jd/unknown": "Ui/Unrelated.png.Texture.dxt",
            "Jd/../outside": known,
        }))?,
    )?;
    assert_eq!(
        originals(game, &names),
        HashMap::from([(name.to_owned(), root.join("Jd/folder/icon"))])
    );
    #[cfg(unix)]
    {
        fs::create_dir_all(root.join("Jd"))?;
        std::os::unix::fs::symlink(game, root.join("Jd/folder"))?;
        assert!(originals(game, &names).is_empty());
    }
    Ok(())
}
