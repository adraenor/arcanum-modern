//! Script lookup and map references shared by both editors.
use crate::{
    assets::Assets,
    document::{Document, ScriptData},
    map::Map,
    native,
    operations::*,
};
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub fn number(path: &Path) -> Option<i32> {
    let s = path.file_name()?.to_str()?;
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    s[..n].parse().ok().filter(|n| *n > 0)
}

#[derive(Clone, Debug, Serialize)]
pub struct Resource {
    pub id: i32,
    pub path: String,
    pub archive: bool,
    pub active: bool,
}

pub fn catalog(a: &Assets) -> Vec<Resource> {
    let mut list = Vec::<Resource>::new();
    let mut by_number = std::collections::BTreeMap::<i32, usize>::new();
    for path in a.list("scr/") {
        if !path.ends_with(".scr") || path[4..].contains('/') {
            continue;
        }
        let Some(id) = number(Path::new(&path)) else {
            continue;
        };
        if let Some(i) = by_number.insert(id, list.len()) {
            list[i].active = false;
        }
        list.push(Resource {
            id,
            archive: !a.is_loose(&path),
            path,
            active: true,
        });
    }
    list.sort_by_key(|r| r.id);
    list
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Usage {
    pub map: String,
    pub x: i32,
    pub y: i32,
    pub kind: String,
    pub proto: Option<u32>,
    pub index: Option<usize>,
    pub event: Option<usize>,
    pub id: i32,
}

pub fn scan(m: &mut Map, a: &mut Assets, wanted: Option<i32>) -> Result<Vec<Usage>> {
    let mut out = vec![];
    let map = m.info.name.clone();
    let mut defaults = crate::map::instances::ScanDefaults::default();
    let mut add = |id, x, y, kind: &str, proto, index, event| {
        if id > 0 && wanted.is_none_or(|n| id == n) {
            out.push(Usage {
                map: map.clone(),
                x,
                y,
                kind: kind.into(),
                proto,
                index,
                event,
                id,
            });
        }
    };
    for (sx, sy) in m.populated_sectors() {
        let x = sx * 64;
        let y = sy * 64;
        add(
            m.sector_properties(a, x, y)?.script,
            x,
            y,
            "sector",
            None,
            None,
            None,
        );
        for (x, y, id) in m.tile_scripts(a, sx, sy)? {
            add(id, x, y, "tile", None, None, None);
        }
        let mut counts = std::collections::HashMap::<_, usize>::new();
        for (i, o) in m
            .checked_objects(a, sx, sy)?
            .to_vec()
            .into_iter()
            .enumerate()
        {
            let index = counts.entry((o.x, o.y)).or_default();
            let edit = m
                .scan_instance(a, sx, sy, i, Some(&mut defaults))
                .with_context(|| format!("{} at ({},{})", o.proto, o.x, o.y))?;
            let rows = edit.array(32)?;
            for (event, _) in &rows {
                add(
                    ScriptData::attachment(&rows, *event).id,
                    o.x,
                    o.y,
                    "object",
                    Some(o.proto),
                    Some(*index),
                    Some(*event),
                );
            }
            *index += 1;
        }
    }
    Ok(out)
}

#[derive(Default, Serialize)]
pub struct References {
    pub results: Vec<Usage>,
    pub errors: Vec<String>,
}
pub fn references(d: &mut Document, id: i32, all: bool) -> Result<References> {
    ensure!(id > 0, "Expected a positive script number");
    let mut report = References::default();
    let mut record = |name: &str, result: Result<Vec<Usage>>| match result {
        Ok(rows) => report.results.extend(rows),
        Err(e) => report.errors.push(format!("{name}: {e:#}")),
    };
    if let Some(m) = &mut d.map {
        let name = m.info.name.clone();
        record(&name, scan(m, &mut d.assets, Some(id)));
    } else {
        ensure!(all, "Select a map or search all maps");
    }
    if all {
        for info in &d.maps {
            if d.map.as_ref().is_some_and(|m| m.info.name == info.name) {
                continue;
            }
            record(
                &info.name,
                Map::open(&mut d.assets, info.clone())
                    .and_then(|mut m| scan(&mut m, &mut d.assets, Some(id))),
            );
        }
    }
    Ok(report)
}

pub fn operation_name(part: usize, opcode: u32) -> &'static str {
    let names: &[&str] = if part == 0 { &CONDITIONS } else { &ACTIONS };
    names.get(opcode as usize).copied().unwrap_or("Unknown")
}

pub fn preview(a: &mut Assets, id: i32, offset: usize, limit: usize) -> Result<serde_json::Value> {
    use serde_json::json;
    ensure!((1..=1000).contains(&limit), "Invalid page size");
    let path = a.script_path(id).context("Script not found")?;
    let bytes = a.read(&path)?;
    let script = native::Script::parse(&bytes)?;
    let info = script.properties();
    let mut rows = vec![];
    let end = offset.saturating_add(limit).min(script.rows.len());
    for i in offset..end {
        let mut parts = vec![];
        for part in 0..3 {
            let op = script.operation(i, part)?;
            parts.push(json!({"name":operation_name(part,op.opcode),"opcode":op.opcode,"types":op.types,"values":op.values}));
        }
        rows.push(json!({"row":i,"parts":parts}));
    }
    Ok(
        json!({"id":id,"path":path,"archive":!a.is_loose(&path),"description":info.description,
        "flags":info.flags,"local_flags":info.local_flags,"counters":info.counters.to_le_bytes(),"lines":info.lines,
        "rows":rows,"next":(end<script.rows.len()).then_some(end),"warnings":native::script_warnings(&bytes)?}),
    )
}

// A per-installation inbox carries typed editor navigation only. No listener,
// OS-specific window handles, external file paths or commands are accepted.
#[derive(Clone, Debug)]
pub struct Inbox(pub(crate) std::path::PathBuf);
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Navigation {
    Script(i32),
    Dialogue(i32),
    Locate { map: String, x: i32, y: i32 },
    Refresh(i32),
}
impl Navigation {
    fn suffix(&self) -> &'static str {
        match self {
            Self::Script(_) | Self::Dialogue(_) => "scr",
            _ => "map",
        }
    }
}
impl Inbox {
    pub fn new(game: &Path, module: &str) -> Result<Self> {
        use sha2::{Digest, Sha256};
        let root = game.canonicalize()?;
        let key = format!(
            "{:x}",
            Sha256::digest(format!("{}\0{}", root.display(), module.to_lowercase()))
        );
        let base = std::env::var_os(if cfg!(windows) {
            "LOCALAPPDATA"
        } else {
            "HOME"
        })
        .context("No user folder")?;
        let dir = std::path::PathBuf::from(base)
            .join(".arcanum-renaissance/editor-inbox")
            .join(key);
        std::fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    // Only a live test needs the compiled bytes. A project can be outside
    // the installation, so never assume that the mounted copy was updated.
    pub(crate) fn testing(&self) {
        let marker = self.0.join("testing");
        if !self.recent(&marker, 2) {
            if let Ok(file) = tempfile::NamedTempFile::new_in(&self.0) {
                let _ = file.persist(marker);
            }
        }
    }
    fn recent(&self, path: &Path, seconds: u64) -> bool {
        path.symlink_metadata().is_ok_and(|m| {
            m.is_file()
                && m.modified()
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .is_some_and(|age| age.as_secs() < seconds)
        })
    }
    pub fn compiled(&self, id: i32, bytes: &[u8]) -> Result<()> {
        use std::io::Write;
        if !self.recent(&self.0.join("testing"), 5) {
            return Ok(());
        }
        ensure!(
            (1..=99999).contains(&id) && native::inspect_script(bytes)?.lines <= 65536,
            "Invalid script for live reload"
        );
        let mut file = tempfile::NamedTempFile::new_in(&self.0)?;
        file.write_all(bytes)?;
        file.persist(self.0.join(format!("{id}.reload")))?;
        Ok(())
    }
    pub(crate) fn reloads(&self) -> Vec<(i32, Vec<u8>)> {
        let mut pending = Vec::new();
        for entry in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("reload") {
                continue;
            }
            let Some(id) = number(&path) else { continue };
            let Ok(file) = tempfile::NamedTempFile::new_in(&self.0) else {
                continue;
            };
            let claim = file.into_temp_path();
            if std::fs::rename(&path, &claim).is_err() {
                continue;
            }
            if self.recent(&claim, 10)
                && claim.metadata().is_ok_and(|m| m.len() <= 64 + 132 * 65536)
            {
                if let Ok(data) = std::fs::read(&claim) {
                    pending.push((id, data));
                }
            }
            if pending.len() >= 2 {
                break;
            }
        }
        pending
    }

    pub fn send(&self, msg: &Navigation) -> Result<std::path::PathBuf> {
        let mut file = tempfile::NamedTempFile::new_in(&self.0)?;
        serde_json::to_writer(&mut file, msg)?;
        let dest = file.path().with_extension(msg.suffix());
        file.persist_noclobber(&dest)?;
        Ok(dest)
    }

    // Only one running editor can consume each request. When none claims
    // a launch request, its sender opens the tab in a new window.
    pub fn forward(&self, msg: &Navigation) -> Result<bool> {
        let file = self.send(msg)?;
        for _ in 0..15 {
            std::thread::sleep(std::time::Duration::from_millis(40));
            if !file.try_exists()? {
                return Ok(true);
            }
        }
        match std::fs::remove_file(file) {
            Ok(()) => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
            Err(e) => Err(e.into()),
        }
    }

    pub fn receive(&self, script_editor: bool) -> Vec<Navigation> {
        let mut messages = vec![];
        let suffix = if script_editor { "scr" } else { "map" };
        for entry in std::fs::read_dir(&self.0).into_iter().flatten().flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) != Some(suffix)
                || !entry.file_type().is_ok_and(|t| t.is_file())
            {
                continue;
            }
            let Ok(meta) = entry.metadata() else { continue };
            let expired = meta
                .modified()
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|t| t.as_secs() > 20);
            let msg = if !expired && meta.len() < 4096 {
                std::fs::read(&p)
                    .ok()
                    .and_then(|s| serde_json::from_slice::<Navigation>(&s).ok())
            } else {
                None
            };
            if std::fs::remove_file(p).is_ok() {
                messages.extend(msg.filter(|m| m.suffix() == suffix));
            }
        }
        messages
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_live_test_receives_the_latest_compilation() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = Inbox(dir.path().into());
        let mut code = crate::native::empty_script();
        a.compiled(321, &code)?;
        assert!(a.reloads().is_empty());
        a.testing();
        a.compiled(321, &code)?;
        code[0] = 7;
        a.compiled(321, &code)?;
        assert_eq!(a.reloads(), [(321, code)]);
        assert!(a.reloads().is_empty());
        Ok(())
    }

    #[test]
    fn directed_requests_have_a_single_consumer() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let a = Inbox(dir.path().into());
        let b = a.clone();
        let receiver = std::thread::spawn(move || {
            for _ in 0..50 {
                let got = b.receive(true);
                if !got.is_empty() {
                    return got;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            vec![]
        });
        a.send(&Navigation::Refresh(321))?;
        assert!(a.forward(&Navigation::Script(321))?);
        assert_eq!(receiver.join().unwrap(), [Navigation::Script(321)]);
        assert_eq!(a.receive(false), [Navigation::Refresh(321)]);
        assert!(a.receive(true).is_empty());
        Ok(())
    }
}
