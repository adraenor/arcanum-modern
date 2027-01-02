//! Publish converted copies under unused IDs before activating the prepared overlay.
use crate::backup::Files;
use anyhow::{ensure, Context, Result};
use renaissance_desktop::campaign_saves::locate;
use serde::Deserialize;
use std::collections::HashSet;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn require_empty(game: &Path) -> Result<()> {
    ensure!(locate(game)?.is_none(), "saves appeared during preparation");
    Ok(())
}

#[derive(Deserialize)]
struct Report {
    slot: String,
    status: String,
    original: Files,
    converted: Files,
}

#[derive(Default)]
pub struct Copies(Vec<PathBuf>);
impl Copies {
    pub fn commit(mut self) {
        self.0.clear();
    }
}
impl Drop for Copies {
    fn drop(&mut self) {
        for file in self.0.iter().rev() {
            let _ = fs::remove_file(file);
        }
    }
}

pub fn convert(game: &Path, overlay: &Path, backup: &Path) -> Result<Copies> {
    let dir = locate(game)?.context("save folder changed")?;
    let output = backup
        .parent()
        .context("missing backup directory")?
        .join("migration");
    let mut child = Command::new(std::env::current_exe()?.with_file_name(if cfg!(windows) {
        "uap-migrate.exe"
    } else {
        "uap-migrate"
    }));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        child.creation_flags(0x08000000);
    }
    let status = child
        .arg("--game")
        .arg(game)
        .arg("--overlay")
        .arg(overlay)
        .arg("--saves")
        .arg(&dir)
        .arg("--all-vanilla")
        .arg("--output")
        .arg(&output)
        .stdout(Stdio::null())
        .status()?;
    ensure!(
        matches!(status.code(), Some(0 | 2)),
        "save conversion failed"
    );
    ensure!(locate(game)?.as_ref() == Some(&dir), "save folder changed");
    let reports: Vec<Report> = serde_json::from_slice(&fs::read(output.join("report.json"))?)?;
    let copies = publish(&dir, &output, &reports)?;
    if reports.iter().any(|r| r.status != "structural_only") {
        renaissance_desktop::desktop_fs::write_private(&overlay.join("migration-review"), b"1\n")?;
    }
    Ok(copies)
}

fn publish(dir: &Path, output: &Path, reports: &[Report]) -> Result<Copies> {
    let mut used = HashSet::new();
    for entry in fs::read_dir(dir)? {
        let name = entry?.file_name();
        if let Some(prefix) = name.to_string_lossy().get(..8) {
            used.insert(prefix.to_ascii_lowercase());
        }
    }
    // A nonnumeric prefix leaves the engine's next manual slot number alone.
    let mut ids = (0..4096)
        .map(|id| format!("SlotU{id:03X}"))
        .filter(|id| !used.contains(&id.to_ascii_lowercase()));
    let mut copies = Copies::default();
    for report in reports {
        if report.status == "refused" {
            continue;
        }
        let slot = &report.slot;
        ensure!(
            slot.len() == 8
                && slot.starts_with("Slot")
                && slot.as_bytes()[4..].iter().all(u8::is_ascii_alphanumeric),
            "invalid slot"
        );
        let target = ids.next().context("no free conversion slot")?;
        let source = output.join("converted").join(slot);
        let mut files = std::collections::BTreeMap::new();
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            let path = entry.path();
            let ext = path
                .extension()
                .and_then(|s| s.to_str())
                .context("save extension")?
                .to_ascii_lowercase();
            ensure!(
                entry.file_type()?.is_file() && files.insert(ext, path).is_none(),
                "unexpected conversion files"
            );
        }
        // Publish the GSI last. The engine enumerates only these files.
        for ext in ["tfaf", "tfai", "bmp", "gsi"] {
            let path = files.get(ext).context("missing converted file")?;
            report
                .original
                .get(ext)
                .context("missing original hash")?
                .verify(&dir.join(path.file_name().unwrap()))?;
            let hash = report
                .converted
                .get(ext)
                .context("missing converted hash")?;
            hash.verify(path)?;
            let mut temp = tempfile::NamedTempFile::new_in(dir)?;
            let name = if ext == "gsi" {
                let bytes = fs::read(path)?;
                let (description, renamed) = label(&bytes, slot)?;
                temp.write_all(&renamed)?;
                format!("{target}{description}.gsi")
            } else {
                std::io::copy(&mut fs::File::open(path)?, &mut temp)?;
                format!("{target}.{ext}")
            };
            temp.as_file().sync_all()?;
            if ext != "gsi" {
                hash.verify(temp.path())?;
            }
            let dest = dir.join(name);
            temp.persist_noclobber(&dest)?;
            copies.0.push(dest);
        }
    }
    ensure!(!copies.0.is_empty(), "no convertible campaign");
    Ok(copies)
}

// Preserve the original description bytes, including legacy encodings. Keep
// the filename short and portable even when the original title is very long.
fn label(bytes: &[u8], slot: &str) -> Result<(String, Vec<u8>)> {
    let mut pos = 4;
    for _ in 0..2 {
        let len =
            u32::from_le_bytes(bytes.get(pos..pos + 4).context("GSI header")?.try_into()?) as usize;
        ensure!(len < 260, "GSI string");
        pos += 4 + len;
    }
    pos += 32;
    let title = bytes.get(pos + 4..).context("GSI description")?;
    let prefix = format!("UAP {} ", &slot[4..]);
    let mut description = prefix.as_bytes().to_vec();
    if title.len() + description.len() <= 255 {
        description.extend(title);
    }
    let mut renamed = bytes[..pos].to_vec();
    renamed.extend((description.len() as u32).to_le_bytes());
    renamed.extend(description);
    Ok((prefix.trim_end().into(), renamed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::Fingerprint;

    #[test]
    fn publish_preserves_occupied_slots_and_rolls_back_until_commit() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let output = tmp.path();
        let dir = output.join("modules/Arcanum/Save");
        let source = output.join("converted/Slot0001");
        fs::create_dir_all(&dir)?;
        fs::create_dir_all(&source)?;
        require_empty(output)?;
        fs::write(dir.join("slotu000.bmp"), b"occupied")?;
        let mut report = Report {
            slot: "Slot0001".into(),
            status: "review".into(),
            original: Files::new(),
            converted: Files::new(),
        };
        for ext in ["tfaf", "tfai", "bmp", "gsi"] {
            let name = format!("Slot0001.{ext}");
            fs::write(dir.join(&name), [0; 48])?;
            fs::copy(dir.join(&name), source.join(&name))?;
            report
                .original
                .insert(ext.into(), Fingerprint::of(&dir.join(&name))?);
            report
                .converted
                .insert(ext.into(), Fingerprint::of(&source.join(&name))?);
        }
        assert!(require_empty(output).is_err());
        let reports = std::slice::from_ref(&report);
        let copy = dir.join("SlotU001UAP 0001.gsi");
        let pending = publish(&dir, output, reports)?;
        assert_eq!(&fs::read(&copy)?[48..], b"UAP 0001 ");
        drop(pending);
        assert_eq!(fs::read_dir(&dir)?.count(), 5);
        // A changed original discovered after three files were published
        // must also roll back the incomplete slot.
        fs::write(dir.join("Slot0001.gsi"), [1; 48])?;
        assert!(publish(&dir, output, reports).is_err());
        assert_eq!(fs::read_dir(&dir)?.count(), 5);
        fs::write(dir.join("Slot0001.gsi"), [0; 48])?;
        publish(&dir, output, reports)?.commit();
        assert!(copy.is_file());
        assert_eq!(fs::read(dir.join("slotu000.bmp"))?, b"occupied");
        for (ext, hash) in &report.original {
            hash.verify(&dir.join(format!("Slot0001.{ext}")))?;
        }
        report.status = "refused".into();
        assert!(publish(&dir, output, &[report]).is_err());
        Ok(())
    }
}
