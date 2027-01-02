//! Locate the active Arcanum save folder using the engine's save-directory convention.
use anyhow::{ensure, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

fn child(parent: &Path, name: &str) -> Result<Option<PathBuf>> {
    let mut found = None;
    for item in fs::read_dir(parent)? {
        let item = item?;
        if item.file_name().eq_ignore_ascii_case(name) {
            ensure!(
                found.is_none() && item.file_type()?.is_dir(),
                "ambiguous or linked save folder"
            );
            found = Some(item.path());
        }
    }
    Ok(found)
}

/// None means a verified empty campaign. Never treat an unreachable external
/// volume, a bad preference or an unreadable directory as a fresh game.
pub fn locate(game: &Path) -> Result<Option<PathBuf>> {
    let preference = game.join("modern-ui/save-directory.txt");
    let path = if preference.try_exists()? {
        fs::read_to_string(preference)?
    } else {
        String::new()
    };
    let folder = if path.is_empty() {
        let modules = child(game, "modules")?.context("missing game modules")?;
        let Some(module) = child(&modules, "Arcanum")? else {
            return Ok(None);
        };
        child(&module, "Save")?
    } else {
        let root = PathBuf::from(path.replace('\\', "/"));
        ensure!(root.is_absolute(), "invalid external save location");
        child(&root, "Arcanum")?
    };
    if let Some(dir) = folder {
        for entry in fs::read_dir(&dir)? {
            let item = entry?;
            let name = item.file_name().to_string_lossy().to_ascii_lowercase();
            if name.starts_with("slot") && name.ends_with(".gsi") {
                ensure!(item.file_type()?.is_file(), "linked save metadata");
                return Ok(Some(dir));
            }
        }
    }
    Ok(None)
}
