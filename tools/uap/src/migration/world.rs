use super::record::{difference, same_id, Object};
use super::*;
use archive::Archive;
use std::collections::HashMap;

fn sector(mut input: &[u8]) -> Result<Vec<Object<'_>>> {
    let lights = word(&mut input)?;
    ensure!(lights <= 65536, "too many lights");
    take(&mut input, lights as usize * 48 + 16384)?;
    if word(&mut input)? == 0 {
        take(&mut input, 1024)?;
    }
    let v = word(&mut input)?;
    ensure!((0xaa0000..=0xaa0004).contains(&v), "invalid sector version");
    if v >= 0xaa0001 {
        let n = word(&mut input)?;
        ensure!(n <= 4096, "invalid scripts");
        take(&mut input, n as usize * 24)?;
    }
    if v >= 0xaa0002 {
        take(&mut input, 12)?;
    }
    if v >= 0xaa0003 {
        take(&mut input, 24)?;
    }
    if v >= 0xaa0004 {
        take(&mut input, 512)?;
    }
    let end = input
        .len()
        .checked_sub(4)
        .context("missing sector trailer")?;
    let count = word(&mut &input[end..])? as usize;
    input = &input[..end];
    ensure!(count <= 65536, "invalid object count");
    let objects = (0..count)
        .map(|_| Object::read(&mut input))
        .collect::<Result<Vec<_>>>()?;
    ensure!(input.is_empty(), "sector trailer mismatch");
    Ok(objects)
}

fn encode_runs(out: &mut Vec<u8>, slots: &[Option<Vec<u8>>]) {
    for run in slots.chunk_by(|a, b| a.is_some() == b.is_some()) {
        let flag = if run[0].is_some() { 0x80000000 } else { 0 };
        out.extend((flag | run.len() as u32).to_le_bytes());
        for dif in run.iter().flatten() {
            out.extend(dif);
        }
    }
}

pub(super) fn rebase(
    raw: &[u8],
    old: &[Object],
    new: &[Object],
    stats: &mut Stats,
) -> Result<Vec<u8>> {
    let mut input = raw;
    let flags = word(&mut input)?;
    ensure!(flags & !0x7ff == 0, "unknown sector flags");
    if flags & 8 == 0 {
        return Ok(raw.to_vec());
    }
    ensure!(flags & 1 == 0, "combined light differences require review");
    if flags & 2 != 0 {
        let count = word(&mut input)?;
        ensure!(count <= 4096, "invalid tile count");
        for _ in 0..count {
            ensure!(word(&mut input)? < 4096, "invalid tile index");
            take(&mut input, 4)?;
        }
    }
    if flags & 16 != 0 {
        let count = word(&mut input)?;
        ensure!(count <= 4096, "invalid script count");
        take(&mut input, count as usize * 24)?;
    }
    for (flag, n) in [(32, 12), (64, 4), (128, 4), (256, 4), (1024, 512)] {
        if flags & flag != 0 {
            take(&mut input, n)?;
        }
    }
    let mut out = raw[..raw.len() - input.len()].to_vec();
    let mut slots = vec![None; new.len()];
    let mut i = 0;
    while i < old.len() {
        let code = word(&mut input)?;
        let n = (code & 0x7fffffff) as usize;
        ensure!(n > 0 && n <= old.len() - i, "invalid sector run");
        if code >> 31 != 0 {
            for index in i..i + n {
                let a = &old[index];
                let j = if old.len() == new.len() && a.matches(&new[index]) {
                    index
                } else {
                    let mut matches = new.iter().enumerate().filter(|(_, c)| a.matches(c));
                    let (j, _) = matches.next().context("modified object removed by patch")?;
                    ensure!(
                        matches.next().is_none()
                            && old.iter().filter(|o| o.matches(a)).count() == 1,
                        "ambiguous object match"
                    );
                    j
                };
                ensure!(slots[j].is_none(), "duplicate object mapping");
                let positional = input.get(8..10) == Some(&[3, 0][..]);
                if positional {
                    ensure!(
                        input.get(24..28) == Some(&(index as u32).to_le_bytes()[..]),
                        "positional ID mismatch"
                    );
                }
                let dif = difference(&mut input, a, &new[j], stats, None)?;
                if j != index {
                    // A positional ID may also occur in another stream. Refuse to
                    // change only one copy and leave dangling references elsewhere.
                    ensure!(!positional, "moved positional reference");
                    stats.objects_remapped += 1;
                }
                slots[j] = Some(dif);
            }
        }
        i += n;
    }
    ensure!(input.is_empty(), "trailing sector data");
    encode_runs(&mut out, &slots);
    stats.sectors_checked += 1;
    Ok(out)
}

fn mobile_name(map: &str, id: &[u8]) -> Result<String> {
    ensure!(id[..2] == [2, 0], "invalid mobile ID");
    let mut g = id[8..].to_vec();
    g[..4].reverse();
    g[4..6].reverse();
    g[6..8].reverse();
    let h = hex::encode(g);
    Ok(format!(
        "{map}/g_{}_{}_{}_{}_{}.mob",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    ))
}

pub struct World {
    base: Vec<Archive>,
    changes: HashMap<String, Vec<u8>>,
    originals: HashMap<String, Vec<u8>>,
}
impl World {
    pub fn load(game: &Path, overlay: &Path) -> Result<Self> {
        let mut base = vec![];
        let catalog: serde_json::Value =
            serde_json::from_str(include_str!("../../data/catalog.json"))?;
        let hotfix: serde_json::Value =
            serde_json::from_str(include_str!("../../data/hotfix-catalog.json"))?;
        let mut french = None;
        for (name, en) in [
            (
                "modules/arcanum.dat",
                "8bddf7ae4b8f0606efd64f9137f904cfa4787d80ef85fa04d06a3def9dadc76f",
            ),
            (
                "modules/arcanum.patch0",
                "d9a3313f71d78115dcac489296bf3d8a5801dd55b20267bd6017b7a898364bce",
            ),
        ] {
            let path = archive::find_case(game, name)?;
            let digest = backup::Fingerprint::of(&path)?.sha256;
            let fr = catalog["original"][name]["sha256"] == digest;
            ensure!(
                (fr || digest == en) && french.is_none_or(|v| v == fr),
                "unknown or mixed source archives"
            );
            french = Some(fr);
            base.push(Archive::open(path)?);
        }
        let lang = if french == Some(true) { "fr" } else { "en" };
        for (name, version) in [("ready", "2.0.2"), ("hotfix/ready", "1.2.0")] {
            ensure!(
                fs::read_to_string(overlay.join(name))? == format!("{version}-{lang}-1\n"),
                "unexpected overlay version or language"
            );
        }
        for (path, meta) in [
            ("global/arcanum5.dat", &catalog["patch"]["arcanum5.dat"]),
            (
                "global/arcanumxraces.dat",
                &catalog["patch"]["arcanumxraces.dat"],
            ),
            ("hotfix/Arcanum8.dat", &hotfix["assets"]["Arcanum8.dat"]),
        ] {
            serde_json::from_value::<backup::Fingerprint>(meta.clone())?
                .verify(&overlay.join(path))?;
        }
        if lang == "fr" {
            for path in [
                "french-module.dat",
                "french-global.dat",
                "hotfix/french-module.dat",
            ] {
                ensure!(overlay.join(path).is_file(), "incomplete French overlay");
            }
        }
        let mut changes = HashMap::new();
        for (path, meta) in [
            (
                "modules/arcanum.patch1",
                &catalog["patch"]["modules/arcanum.patch1"],
            ),
            ("hotfix/Arcanum.PATCH8", &hotfix["assets"]["Arcanum.PATCH8"]),
        ] {
            let path = overlay.join(path);
            serde_json::from_value::<backup::Fingerprint>(meta.clone())?.verify(&path)?;
            let archive = Archive::open(path)?;
            for name in archive
                .names()
                .filter(|s| s.ends_with(".sec") || s.ends_with(".mob"))
            {
                changes.insert(name.to_owned(), archive.read(name)?);
            }
        }
        Ok(Self {
            base,
            changes,
            originals: HashMap::new(),
        })
    }

    pub fn convert(&mut self, path: &str, raw: &[u8], stats: &mut Stats) -> Result<Vec<u8>> {
        if let Some(prefix) = path.strip_suffix(".dif") {
            let key = format!("{prefix}.sec");
            if let Some(target) = self.changes.get(&key) {
                let old = archive::read_resource(&self.base, &key).context("no original sector")?;
                return rebase(raw, &sector(&old)?, &sector(target)?, stats);
            }
        }
        if let Some(map) = path.strip_suffix("/mobile.md") {
            if self
                .changes
                .keys()
                .any(|k| k.ends_with(".mob") && k.rsplit_once('/').is_some_and(|(m, _)| m == map))
            {
                let mut input = raw;
                let mut out = Vec::with_capacity(raw.len());
                while !input.is_empty() {
                    let id = take(&mut input, 24)?;
                    let key = mobile_name(map, id)?;
                    let bytes = match self.originals.entry(key.clone()) {
                        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                        std::collections::hash_map::Entry::Vacant(e) => e.insert(
                            archive::read_resource(&self.base, &key)
                                .context("unknown mobile object")?,
                        ),
                    };
                    let old = Object::read(&mut bytes.as_slice())?;
                    ensure!(same_id(old.id, id), "mobile ID mismatch");
                    out.extend(id);
                    let mobile = Some((path, out.len()));
                    if let Some(target) = self.changes.get(&key) {
                        let new = Object::read(&mut target.as_slice())?;
                        out.extend(difference(&mut input, &old, &new, stats, mobile)?);
                        stats.mobiles_checked += 1;
                    } else {
                        out.extend(difference(&mut input, &old, &old, stats, mobile)?);
                    }
                }
                return Ok(out);
            }
        }
        Ok(raw.to_vec())
    }
}
