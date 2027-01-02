//! The Windows editors are distributed together, separately from game updates.
use crate::{
    archive_checksum, file_hash, mkdir, open_zip, packs::Loading, platform, private_file,
    read_remote, safe_install_path, safe_path, window::Lines, App,
};
use anyhow::{ensure, Context, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    io::{self, Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::Duration,
};

const DIR: &str = "ArcanumModern/editors";
const ARCHIVE: &str = "worlded-renaissance-win.zip";
const MANIFEST: &str = "package-manifest.json";
const GUIDE: &str = "worlded-renaissance-guide.html";
const WORLD: &str = "worlded-renaissance-v2.exe";
const SCRIPT: &str = "screditor-renaissance.exe";
const LIMIT: u64 = 128 << 20;
const RELEASE: &str = "https://github.com/adraenor/arcanum-modern/releases/latest/download";

#[derive(Deserialize)]
struct Manifest {
    format: String,
    version: u32,
    files: BTreeMap<String, String>,
}

#[derive(Debug, PartialEq)]
enum Download {
    Installed,
    Legacy,
}

fn unpack(root: &Path, bytes: &[u8], digest: &str, stop: &AtomicBool) -> Result<Download> {
    ensure!(
        hex::encode(Sha256::digest(bytes)) == digest,
        "editor ZIP checksum mismatch"
    );
    let mut zip = open_zip(Cursor::new(bytes), 1024)?;
    let manifest: Manifest = serde_json::from_reader(zip.by_name(MANIFEST)?.take(1 << 20))?;
    if manifest.format == "worlded-windows-package" && manifest.version == 1 {
        return Ok(Download::Legacy);
    }
    let mut names = HashSet::new();
    let mut total = 0;
    for i in 0..zip.len() {
        let f = zip.by_index_raw(i)?;
        ensure!(
            f.name().is_ascii()
                && safe_install_path(&format!("{DIR}/{}", f.name()))
                && names.insert(f.name().to_ascii_lowercase())
                && !f.is_dir()
                && matches!(f.unix_mode().unwrap_or(0) & 0o170000, 0 | 0o100000),
            "invalid editor entry"
        );
        ensure!(
            f.size() > 0 && f.size() <= LIMIT,
            "invalid editor file size"
        );
        total += f.size();
        ensure!(total <= 256 << 20, "editor package too large");
    }
    ensure!(
        manifest.format == "worlded-windows-package"
            && manifest.version == 2
            && manifest.files.len() + 1 == zip.len()
            && [WORLD, SCRIPT, GUIDE]
                .iter()
                .all(|n| manifest.files.contains_key(*n)),
        "incompatible editor package"
    );

    let target = safe_path(root, DIR)?;
    let parent = target.parent().unwrap();
    mkdir(parent)?;
    let stage = tempfile::Builder::new()
        .prefix(".editors-")
        .tempdir_in(parent)?;
    for (name, hash) in &manifest.files {
        ensure!(!stop.load(Ordering::Acquire), "installation cancelled");
        ensure!(
            name != MANIFEST && safe_install_path(&format!("{DIR}/{name}")),
            "invalid file"
        );
        let mut f = zip.by_name(name)?;
        let dest = stage.path().join(name);
        mkdir(dest.parent().unwrap())?;
        let size = f.size();
        let copied = io::copy(
            &mut f.by_ref().take(size + 1),
            &mut private_file(&dest, true)?,
        )?;
        ensure!(
            copied == size && file_hash(&dest)? == *hash,
            "editor file mismatch: {name}"
        );
    }
    io::copy(
        &mut zip.by_name(MANIFEST)?.take(1 << 20),
        &mut private_file(&stage.path().join(MANIFEST), true)?,
    )?;
    ensure!(!stop.load(Ordering::Acquire), "installation cancelled");
    // Preserve user files even when repairing an incomplete installation.
    let previous = if target.try_exists()? {
        ensure!(target.is_dir(), "editor destination is a file");
        let old = tempfile::Builder::new()
            .prefix("editors-backup-")
            .tempdir_in(parent)?;
        fs::rename(&target, old.path().join("previous"))?;
        Some(old.keep())
    } else {
        None
    };
    if let Err(e) = fs::rename(stage.path(), &target) {
        if let Some(old) = previous {
            fs::rename(old.join("previous"), &target)?;
        }
        return Err(e.into());
    }
    Ok(Download::Installed)
}

fn install(root: &Path, loading: &Loading, stop: &AtomicBool) -> Result<Download> {
    let cancelled = || stop.load(Ordering::Acquire);
    let sums = read_remote(
        &format!("{RELEASE}/SHA256SUMS.txt"),
        64 << 10,
        Duration::from_secs(15),
        cancelled,
        &Loading::default(),
    )?;
    let hash = archive_checksum(&sums, ARCHIVE)?;
    let zip = read_remote(
        &format!("{RELEASE}/{ARCHIVE}"),
        LIMIT,
        Duration::from_secs(180),
        cancelled,
        loading,
    )?;
    unpack(root, &zip, &hash, stop)
}

fn binary(root: &Path, name: &str) -> Result<PathBuf> {
    let name = if cfg!(windows) {
        name
    } else {
        name.trim_end_matches(".exe")
    };
    safe_path(root, &format!("{DIR}/{name}"))
}

fn installed(root: &Path) -> bool {
    [WORLD, SCRIPT]
        .iter()
        .all(|n| binary(root, n).is_ok_and(|p| p.is_file()))
}

fn editor_command(root: &Path, name: &str) -> Result<Command> {
    ensure!(
        matches!(name, WORLD | SCRIPT) && installed(root),
        "missing editors"
    );
    let exe = binary(root, name)?;
    let mut cmd = Command::new(&exe);
    cmd.current_dir(exe.parent().unwrap())
        .arg("--game")
        .arg(root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

fn guide(root: &Path) -> Result<()> {
    let path = safe_path(root, &format!("ArcanumModern/docs/{GUIDE}"))?;
    ensure!(path.is_file(), "missing editor guide");
    let url =
        url::Url::from_file_path(path).map_err(|_| anyhow::anyhow!("invalid guide location"))?;
    ensure!(platform::open_url(url.as_str()), "cannot open editor guide");
    Ok(())
}

#[derive(Default)]
pub struct Editors {
    ready: bool,
    loading: Loading,
    stop: Arc<AtomicBool>,
    worker: Option<thread::JoinHandle<Result<Download>>>,
    error: Option<&'static str>,
}

impl Drop for Editors {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Editors {
    pub fn refresh(&mut self, root: &Path) {
        self.ready = installed(root);
    }

    pub fn poll(&mut self, app: &App) {
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let result = self
                .worker
                .take()
                .unwrap()
                .join()
                .map_err(|_| anyhow::anyhow!("editor worker stopped"))
                .and_then(|r| r);
            self.refresh(&app.root);
            match result {
                Ok(Download::Installed) => self.error = None,
                Ok(Download::Legacy) => self.error = Some("legacy"),
                Err(e) => {
                    app.record(format!("editor download: {e:#}"));
                    self.error = Some("download");
                }
            }
        }
    }

    pub fn act(&mut self, app: &App, action: &str) {
        self.error = None;
        let result = match action {
            "editor-guide" => guide(&app.root),
            "editor-install"
                if cfg!(windows) && !app.preview && self.worker.is_none() && !self.ready =>
            {
                let (root, loading, stop) =
                    (app.root.clone(), Loading::default(), self.stop.clone());
                self.loading = loading.clone();
                self.worker = Some(thread::spawn(move || install(&root, &loading, &stop)));
                return;
            }
            "editor-world" | "editor-script"
                if self.ready && self.worker.is_none() && !app.preview =>
            {
                let name = if action == "editor-world" {
                    WORLD
                } else {
                    SCRIPT
                };
                editor_command(&app.root, name).and_then(|mut cmd| {
                    let mut child = cmd.spawn().context("starting editor")?;
                    thread::spawn(move || {
                        let _ = child.wait();
                    });
                    Ok(())
                })
            }
            _ => return,
        };
        if let Err(e) = result {
            app.record(format!("{action}: {e:#}"));
            self.refresh(&app.root);
            self.error = Some("open");
        }
    }

    pub fn show(&self, out: &mut Lines, language: &str) {
        let tr = |fr: &str, en: &str| crate::localized(language, fr, en);
        let busy = self.worker.is_some();
        let mode = if busy {
            "busy"
        } else if self.ready {
            "ready"
        } else if cfg!(windows) {
            "install"
        } else {
            "manual"
        };
        let message = match self.error {
            Some("legacy") => tr(
                "Les nouveaux éditeurs ne sont pas encore disponibles dans cette version.",
                "The new editors are not available in this release yet.",
            ),
            Some("download") => tr(
                "Téléchargement ou vérification impossible. Réessayez.",
                "Download or verification failed. Try again.",
            ),
            Some(_) => tr(
                "Impossible d’ouvrir ce fichier.",
                "Could not open this file.",
            ),
            None if busy => self
                .loading
                .amount(language)
                .unwrap_or_else(|| tr("Téléchargement…", "Downloading…")),
            None if self.ready => String::new(),
            None if !cfg!(windows) => tr(
                "Téléchargement disponible sous Windows uniquement.",
                "Download available on Windows only.",
            ),
            None => tr(
                "Les deux éditeurs s’installent ensemble.",
                "Both editors install together.",
            ),
        };
        out.add(
            "tools",
            &[
                &tr("Outils", "Tools"),
                &tr("Guide des éditeurs", "Editor guide"),
                mode,
                &message,
                &tr("Télécharger les deux", "Download both"),
                &self.loading.percent().to_string(),
                if self.error.is_some() { "1" } else { "0" },
            ],
        );
        out.add(
            "editors",
            &[
                &tr(
                    "Créez des cartes et modifiez le monde du jeu.",
                    "Create maps and edit the game world.",
                ),
                &tr(
                    "Écrivez des scripts et des dialogues.",
                    "Write scripts and dialogues.",
                ),
                &tr("Lancer WorldEd", "Launch WorldEd"),
                &tr("Lancer ScrEditor", "Launch ScrEditor"),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::{write::SimpleFileOptions, ZipWriter};

    fn fixture(names: &[&str], version: u32, corrupt: bool) -> Result<Vec<u8>> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        let mut files = BTreeMap::new();
        for &name in names {
            writer.start_file(name, SimpleFileOptions::default())?;
            writer.write_all(name.as_bytes())?;
            let data = if corrupt && name == WORLD {
                "invalid"
            } else {
                name
            };
            files.insert(name, hex::encode(Sha256::digest(data.as_bytes())));
        }
        writer.start_file(MANIFEST, SimpleFileOptions::default())?;
        serde_json::to_writer(
            &mut writer,
            &serde_json::json!({
                "format":"worlded-windows-package","version":version,"files":files
            }),
        )?;
        Ok(writer.finish()?.into_inner())
    }

    fn extract(root: &Path, bytes: &[u8]) -> Result<Download> {
        unpack(
            root,
            bytes,
            &hex::encode(Sha256::digest(bytes)),
            &AtomicBool::new(false),
        )
    }

    #[test]
    fn only_a_verified_pair_replaces_the_directory() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        let target = root.join(DIR);
        fs::create_dir_all(&target)?;
        fs::write(target.join(WORLD), "previous")?;
        assert!(!installed(root));
        let pair = [WORLD, SCRIPT, GUIDE];
        let good = fixture(&pair, 2, false)?;
        assert!(unpack(root, &good, "wrong", &AtomicBool::new(false)).is_err());
        assert!(unpack(
            root,
            &good,
            &hex::encode(Sha256::digest(&good)),
            &AtomicBool::new(true)
        )
        .is_err());
        assert_eq!(extract(root, &fixture(&pair, 1, false)?)?, Download::Legacy);
        for bad in [
            fixture(&pair, 2, true)?,
            fixture(&[WORLD, GUIDE], 2, false)?,
            fixture(&[WORLD, SCRIPT, GUIDE, "../escape"], 2, false)?,
            fixture(
                &[WORLD, SCRIPT, GUIDE, "SCREDITOR-RENAISSANCE.EXE"],
                2,
                false,
            )?,
        ] {
            assert!(extract(root, &bad).is_err());
            assert_eq!(fs::read(target.join(WORLD))?, b"previous");
            assert!(!target.join(SCRIPT).exists());
        }
        assert_eq!(extract(root, &good)?, Download::Installed);
        for name in pair {
            assert_eq!(fs::read(target.join(name))?, name.as_bytes());
        }
        assert!(fs::read_dir(target.parent().unwrap())?
            .flatten()
            .any(
                |d| fs::read(d.path().join("previous").join(WORLD)).is_ok_and(|v| v == b"previous")
            ));
        Ok(())
    }

    #[test]
    fn each_editor_receives_the_game_directory() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("Arcanum test");
        fs::create_dir_all(root.join(DIR))?;
        for name in [WORLD, SCRIPT] {
            assert!(editor_command(&root, name).is_err());
            fs::write(binary(&root, name)?, b"program")?;
        }
        for name in [WORLD, SCRIPT] {
            let cmd = editor_command(&root, name)?;
            assert_eq!(cmd.get_program(), binary(&root, name)?.as_os_str());
            assert_eq!(cmd.get_current_dir(), Some(root.join(DIR).as_path()));
            assert!(cmd
                .get_args()
                .eq([std::ffi::OsStr::new("--game"), root.as_os_str()]));
        }
        assert!(editor_command(&root, "other").is_err());
        Ok(())
    }

    #[test]
    fn distributed_editors() -> Result<()> {
        let Some(path) = std::env::var_os("RENAISSANCE_EDITOR_PACKAGE") else {
            return Ok(());
        };
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        assert_eq!(extract(root, &fs::read(path)?)?, Download::Installed);
        for name in [WORLD, SCRIPT, GUIDE] {
            assert!(root.join(DIR).join(name).is_file());
        }
        #[cfg(windows)]
        for name in [WORLD, SCRIPT] {
            assert!(editor_command(root, name)?
                .arg("--help")
                .status()?
                .success());
        }
        Ok(())
    }
}
