use crate::{archive, backup};
use anyhow::{bail, ensure, Context, Result};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::Path;
mod narrative;
mod record;
#[cfg(test)]
mod tests;
mod validator;
mod world;
pub use narrative::Campaign;
pub use validator::Validator;
pub use world::World;

#[derive(Default, serde::Serialize)]
pub struct Stats {
    pub sectors_checked: usize,
    pub mobiles_checked: usize,
    pub objects_remapped: usize,
    pub items_reclassified: usize,
    pub guids_adopted: usize,
    pub fields_merged: usize,
    pub overlapping_fields: usize,
    pub members_changed: usize,
    pub narrative: Vec<narrative::Change>,
    pub narrative_review: Vec<&'static str>,
    pub roundtrip: bool,
    #[serde(skip)]
    dialog: BTreeMap<u32, Vec<narrative::Dialog>>,
    #[serde(skip)]
    changed: HashSet<String>,
}

impl Stats {
    pub fn changed(&mut self, path: &str) {
        self.changed.insert(path.to_owned());
        self.members_changed = self.changed.len();
    }
}

fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (a, b) = input.split_at_checked(n).context("truncated record")?;
    *input = b;
    Ok(a)
}
fn word(input: &mut &[u8]) -> Result<u32> {
    Ok(u32::from_le_bytes(take(input, 4)?.try_into()?))
}
fn string<'a>(input: &mut &'a [u8]) -> Result<&'a [u8]> {
    let length = word(input)? as usize;
    ensure!(length < 260, "oversized string");
    take(input, length)
}
pub fn metadata(mut input: &[u8]) -> Result<[u8; 8]> {
    ensure!(
        word(&mut input)? == 25 && string(&mut input)?.eq_ignore_ascii_case(b"Arcanum"),
        "expected Arcanum v25"
    );
    string(&mut input)?;
    let timestamp = take(&mut input, 32)?[4..12].try_into()?;
    string(&mut input)?;
    ensure!(input.is_empty(), "trailing metadata");
    Ok(timestamp)
}

// TFAI contains directory transitions and sizes, TFAF concatenates all payloads.
// Retain native entry order, names and every unhandled member verbatim.
pub fn rewrite(
    index: &[u8],
    mut data: &[u8],
    mut visit: impl FnMut(&str, &[u8]) -> Result<Vec<u8>>,
) -> Result<(Vec<u8>, Vec<u8>)> {
    let mut output = Vec::with_capacity(data.len());
    let mut updated = index.to_vec();
    let mut input = index;
    let mut stack = Vec::new();
    let mut seen = HashSet::new();
    let mut required = 0;
    loop {
        match word(&mut input)? {
            3 => break,
            2 => {
                stack.pop().context("unexpected directory end")?;
            }
            kind @ (0 | 1) => {
                let bytes = string(&mut input)?;
                ensure!(
                    !bytes.is_empty()
                        && !bytes.iter().any(|b| *b < 32 || b"/\\:*?\"<>|".contains(b))
                        && !matches!(bytes.last(), Some(b'.' | b' ')),
                    "invalid archive component"
                );
                let name = String::from_utf8_lossy(bytes).to_ascii_lowercase();
                stack.push(name);
                let path = stack.join("/");
                ensure!(
                    path.len() < 220
                        && stack.len() <= 32
                        && seen.len() < 100_000
                        && seen.insert(path.clone()),
                    "invalid or duplicate member"
                );
                if kind == 1 {
                    continue;
                }
                let at = index.len() - input.len();
                let size = word(&mut input)? as usize;
                let original = take(&mut data, size)?;
                if path == "data.sav" || path == "data2.sav" {
                    ensure!(
                        original.starts_with(&25u32.to_le_bytes()),
                        "expected v25 game data"
                    );
                    required += 1;
                }
                let member = visit(&path, original)?;
                updated[at..at + 4].copy_from_slice(&u32::try_from(member.len())?.to_le_bytes());
                output.extend(member);
                stack.pop();
            }
            _ => bail!("invalid archive entry"),
        }
    }
    ensure!(
        input.is_empty() && data.is_empty() && stack.is_empty(),
        "archive size mismatch"
    );
    ensure!(required == 2, "missing game data");
    Ok((updated, output))
}
