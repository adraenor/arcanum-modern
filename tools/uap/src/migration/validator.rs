//! Run the native campaign probe only in new, independent test installations.
use super::*;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    ensure!(
        fs::symlink_metadata(from)?.is_dir(),
        "expected real directory"
    );
    fs::create_dir_all(to)?;
    for item in fs::read_dir(from)? {
        let item = item?;
        let dest = to.join(item.file_name());
        let kind = item.file_type()?;
        if kind.is_dir() {
            copy_tree(&item.path(), &dest)?;
        } else {
            ensure!(kind.is_file(), "unsupported linked resource");
            fs::copy(item.path(), dest)?;
        }
    }
    Ok(())
}

fn run(probe: &Path, root: &Path, input: &Path, patched: bool) -> Result<Vec<u8>> {
    let save = root.join("modules/Arcanum/Save");
    fs::create_dir_all(&save)?;
    for ext in ["tfai", "tfaf"] {
        let path = fs::read_dir(input)?
            .filter_map(Result::ok)
            .find(|e| {
                e.path()
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case(ext))
            })
            .context("missing archive")?;
        fs::copy(path.path(), save.join(format!("SlotTEST.{ext}")))?;
    }
    fs::write(root.join(".renaissance-campaign-test"), b"1\n")?;
    let state = root.join("migration-state.bin");
    if state.try_exists()? {
        fs::remove_file(&state)?;
    }
    let log = root.join("probe.log");
    let mut child = Command::new(std::path::absolute(probe)?)
        .current_dir(root)
        .arg(".")
        .arg("SlotTEST")
        .arg(if patched {
            "--migration-target"
        } else {
            "--migration-source"
        })
        .env_remove("ARCANUM_UI_LANGUAGE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(fs::File::create(&log)?)
        .spawn()?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if !status.success() {
                let phase = if patched { "target" } else { "source" };
                let detail = fs::read(&log)?;
                let line = String::from_utf8_lossy(&detail).lines().find_map(|s| {
                    s.strip_prefix("FAIL line ")?
                        .split(':')
                        .next()?
                        .parse::<usize>()
                        .ok()
                });
                let log = String::from_utf8_lossy(&detail);
                let step = log
                    .lines()
                    .rev()
                    .filter_map(|s| s.strip_prefix("migration-phase="))
                    .find(|s| matches!(*s, "load" | "snapshot" | "save" | "reload" | "shutdown"))
                    .unwrap_or("startup");
                bail!("native {phase} check failed at {step} ({status}, probe line {line:?})");
            }
            break;
        }
        if start.elapsed() > Duration::from_secs(300) {
            let _ = child.kill();
            let _ = child.wait();
            bail!("native check timed out")
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Ok(fs::read(state)?)
}

pub struct Validator {
    temp: tempfile::TempDir,
    probe: std::path::PathBuf,
}
impl Validator {
    pub fn new(probe: &Path, game: &Path, overlay: &Path, output: &Path) -> Result<Self> {
        ensure!(probe.is_file(), "missing native campaign probe");
        let temp = tempfile::Builder::new()
            .prefix(".check-")
            .tempdir_in(std::path::absolute(output)?)?;
        let root = temp.path();
        for source in [
            overlay.to_owned(),
            game.join("ArcanumModern/house"),
            game.join("ArcanumModern/tutorial"),
        ] {
            if source.try_exists()? {
                ensure!(
                    !root.canonicalize()?.starts_with(source.canonicalize()?),
                    "output inside validation resources"
                );
            }
        }
        // Fresh map caches for each data set. Never copy a save redirect or player settings.
        for (dir, patched) in [("base", false), ("patched", true)] {
            let dir = root.join(dir);
            fs::create_dir_all(dir.join("modules"))?;
            for file in [
                "tig.dat",
                "arcanum1.dat",
                "arcanum2.dat",
                "arcanum3.dat",
                "arcanum4.dat",
                "modules/Arcanum.dat",
                "modules/Arcanum.PATCH0",
            ] {
                fs::copy(archive::find_case(game, file)?, dir.join(file))?;
            }
            fs::create_dir(dir.join("modern-ui"))?;
            for entry in fs::read_dir(game.join("modern-ui"))? {
                let e = entry?;
                if e.file_type()?.is_file()
                    && e.path().extension().is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("ttf") || ext.eq_ignore_ascii_case("png")
                    })
                {
                    fs::copy(e.path(), dir.join("modern-ui").join(e.file_name()))?;
                }
            }
            fs::create_dir(dir.join("ArcanumModern"))?;
            for sub in ["ArcanumModern/house", "ArcanumModern/tutorial"] {
                if game.join(sub).try_exists()? {
                    copy_tree(&game.join(sub), &dir.join(sub))?;
                }
            }
            if patched {
                let fr = fs::read_to_string(overlay.join("ready"))?.contains("-fr-");
                copy_tree(
                    overlay,
                    &dir.join(if fr {
                        "modern-ui/uap-fr/active"
                    } else {
                        "modern-ui/uap-en/active"
                    }),
                )?;
            }
        }
        Ok(Self {
            temp,
            probe: probe.to_owned(),
        })
    }
    pub fn validate(
        &self,
        source: &Path,
        target: &Path,
        changes: &[narrative::Change],
    ) -> Result<()> {
        let mut before = run(&self.probe, &self.temp.path().join("base"), source, false)?;
        let after = run(&self.probe, &self.temp.path().join("patched"), target, true)?;
        expect_changes(&mut before, changes)?;
        ensure!(
            !before.is_empty() && before == after,
            "campaign snapshot changed"
        );
        Ok(())
    }
}

// Only the documented edits can differ. The engine independently verifies
// the complete target snapshot again after saving and reloading.
pub(super) fn expect_changes(snapshot: &mut [u8], changes: &[narrative::Change]) -> Result<()> {
    use narrative::Kind::*;
    ensure!(
        snapshot.len() > 6201 * 4 && snapshot.starts_with(&1u32.to_le_bytes()),
        "incompatible native snapshot"
    );
    for change in changes {
        let id = change.id as usize;
        let index = 1 + match change.kind {
            Quest => 2 * (id - 1000),
            GlobalQuest => 2 * (id - 1000) + 1,
            Flag => 2000 + id,
            Reputation => 5200 + id - 1000,
            // NPCs on unloaded maps are not in the live PC snapshot.
            DialogFlags => continue,
        };
        let field = &mut snapshot[4 * index..4 * index + 4];
        ensure!(
            field == change.before.to_le_bytes(),
            "native precondition mismatch for {}",
            change.rule
        );
        field.copy_from_slice(&change.after.to_le_bytes());
    }
    Ok(())
}
