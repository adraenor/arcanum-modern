//! Native v119 object fields. Keep padding and opaque values byte-for-byte.
use super::*;
use std::sync::OnceLock;
type Schema = BTreeMap<String, Vec<(String, String)>>;

fn groups(class: u32) -> Result<Vec<&'static [(String, String)]>> {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    let schema = SCHEMA.get_or_init(|| {
        let js = include_str!("../../../save-editor/schema.js");
        let value: serde_json::Value =
            serde_json::from_str(&js[js.find('{').unwrap()..=js.rfind('}').unwrap()]).unwrap();
        serde_json::from_value(value["groups"].clone()).unwrap()
    });
    let name="WALL PORTAL CONTAINER SCENERY PROJECTILE WEAPON AMMO ARMOR GOLD FOOD SCROLL KEY KEY_RING WRITTEN GENERIC PC NPC TRAP"
        .split_whitespace().nth(class as usize).context("unknown object class")?;
    let mut list = vec![schema["BASE"].as_slice()];
    match class {
        5..=14 => list.push(&schema["ITEM"]),
        15 | 16 => list.push(&schema["CRITTER"]),
        _ => {}
    }
    list.push(&schema[name]);
    Ok(list)
}

fn field(input: &mut &[u8], kind: &str) -> Result<()> {
    if kind == "INT32" {
        take(input, 4)?;
        return Ok(());
    }
    match take(input, 1)?[0] {
        0 => return Ok(()),
        1 => {}
        _ => bail!("invalid presence marker"),
    }
    match kind {
        "INT64" => {
            take(input, 8)?;
        }
        "HANDLE" => {
            take(input, 24)?;
        }
        "STRING" => {
            let n = word(input)? as usize;
            take(input, n)?;
            ensure!(take(input, 1)? == [0], "invalid string");
        }
        _ => {
            let width = match kind {
                "INT32_ARRAY" | "UINT32_ARRAY" => 4,
                "INT64_ARRAY" | "UINT64_ARRAY" => 8,
                "SCRIPT_ARRAY" => 12,
                "QUEST_ARRAY" => 16,
                "HANDLE_ARRAY" => 24,
                _ => bail!("unknown field kind"),
            };
            ensure!(word(input)? == width, "invalid array width");
            let count = word(input)?;
            take(input, 4)?;
            take(
                input,
                usize::try_from(count.checked_mul(width).context("array overflow")?)?,
            )?;
            let n = word(input)?;
            ensure!(n <= 100_000, "array mask too large");
            let mask = take(input, n as usize * 4)?;
            ensure!(
                mask.iter().map(|b| b.count_ones()).sum::<u32>() == count,
                "invalid array mask"
            );
        }
    }
    Ok(())
}

pub(super) type Fields<'a> = BTreeMap<&'static str, &'a [u8]>;
fn fields<'a>(input: &mut &'a [u8], class: u32) -> Result<Fields<'a>> {
    let groups = groups(class)?;
    let mut masks = take(input, groups.iter().map(|g| g.len().div_ceil(32) * 4).sum())?;
    let mut result = Fields::new();
    for group in groups {
        for chunk in group.chunks(32) {
            let bits = word(&mut masks)?;
            ensure!(
                chunk.len() == 32 || bits >> chunk.len() == 0,
                "unknown field bits"
            );
            for (i, (name, kind)) in chunk.iter().enumerate() {
                if bits & (1 << i) != 0 {
                    let before = *input;
                    field(input, kind)?;
                    result.insert(name.as_str(), &before[..before.len() - input.len()]);
                }
            }
        }
    }
    Ok(result)
}

#[derive(PartialEq, Eq)]
pub struct Object<'a> {
    pub class: u32,
    proto: u32,
    pub id: &'a [u8],
    pub(super) fields: Fields<'a>,
}
pub fn same_id(a: &[u8], b: &[u8]) -> bool {
    a[..2] == b[..2] && (a[..2] == [0, 0] || a[8..] == b[8..])
}
impl<'a> Object<'a> {
    pub fn read(input: &mut &'a [u8]) -> Result<Self> {
        ensure!(word(input)? == 119, "object version");
        let proto = take(input, 24)?;
        ensure!(proto[..2] == [1, 0], "invalid prototype");
        let proto = word(&mut &proto[8..])?;
        let id = take(input, 24)?;
        let class = word(input)?;
        let count = u16::from_le_bytes(take(input, 2)?.try_into()?);
        let fields = fields(input, class)?;
        ensure!(fields.len() == count as usize, "invalid field count");
        Ok(Self {
            class,
            proto,
            id,
            fields,
        })
    }
    // Rebuild presence bits when a quest log or reputation list is first created.
    pub(super) fn write(&self, header: &[u8]) -> Result<Vec<u8>> {
        let mut bytes = header[..56].to_vec();
        bytes.extend(u16::try_from(self.fields.len())?.to_le_bytes());
        let mut payload = Vec::new();
        let mut count = 0;
        for group in groups(self.class)? {
            for chunk in group.chunks(32) {
                let mut mask = 0u32;
                for (i, (name, _)) in chunk.iter().enumerate() {
                    if let Some(value) = self.fields.get(name.as_str()) {
                        mask |= 1 << i;
                        payload.extend_from_slice(value);
                        count += 1;
                    }
                }
                bytes.extend(mask.to_le_bytes());
            }
        }
        ensure!(count == self.fields.len(), "unknown object field");
        bytes.extend(payload);
        Ok(bytes)
    }
    pub fn matches(&self, new: &Self) -> bool {
        if self.class != new.class {
            return false;
        }
        if self.id[..2] != [0, 0] {
            return same_id(self.id, new.id);
        }
        // UAP assigns persistent GUIDs to existing static objects, including
        // walls that the original engine identified by tile and load order.
        matches!(&new.id[..2], [0, 0] | [2, 0])
            && self.proto == new.proto
            && self
                .fields
                .get("LOCATION")
                .is_some_and(|loc| loc.len() == 9 && Some(loc) == new.fields.get("LOCATION"))
    }
}

pub fn difference<'a>(
    input: &mut &'a [u8],
    old: &Object,
    new: &Object,
    stats: &mut Stats,
    mobile: Option<(&str, usize)>,
) -> Result<Vec<u8>> {
    // Four patched items change between GENERIC and FOOD. Their BASE and ITEM
    // bitmaps are identical, but the final class word has different meanings.
    let item_change = matches!((old.class, new.class), (14, 9) | (9, 14))
        && old.id[..2] == [2, 0]
        && same_id(old.id, new.id);
    ensure!(old.matches(new) || item_change, "unrelated objects");
    let start = *input;
    ensure!(
        word(input)? == 119 && word(input)? == 0x12344321,
        "invalid difference header"
    );
    let id = take(input, 24)?;
    ensure!(
        old.id[..2] == [0, 0] || same_id(old.id, id),
        "difference ID mismatch"
    );
    let saved = fields(input, old.class)?;
    if old.class == 16 {
        if let Some((path, offset)) = mobile {
            narrative::remember_dialog(&saved, stats, path, start, offset)?;
        }
    }
    if item_change {
        ensure!(start[44..48] == [0; 4], "incompatible item-specific fields");
        stats.items_reclassified += 1;
    }
    ensure!(word(input)? == 0x23455432, "invalid difference trailer");
    let mut out = start[..start.len() - input.len()].to_vec();
    if old.id[..2] == [0, 0] && new.id[..2] == [2, 0] {
        ensure!(
            id[..2] == [0, 0] || (id[..2] == [3, 0] && id[8..16] == old.fields["LOCATION"][1..]),
            "conflicting saved object ID"
        );
        out[8..32].copy_from_slice(new.id);
        stats.guids_adopted += 1;
    }
    for (key, value) in saved {
        let a = old.fields.get(key).copied();
        let c = new.fields.get(key).copied();
        if a == c || c == Some(value) {
            continue;
        }
        let at = value.as_ptr() as usize - start.as_ptr() as usize;
        // Only merge independent flag bits. Never guess how to merge inventory,
        // script arrays or other composite properties that changed on both sides.
        if let (Some(a), Some(c)) = (a, c) {
            if matches!(
                key,
                "FLAGS"
                    | "CRITTER_FLAGS"
                    | "CRITTER_FLAGS2"
                    | "NPC_FLAGS"
                    | "PORTAL_FLAGS"
                    | "CONTAINER_FLAGS"
            ) {
                let mut changed = false;
                for i in 0..4 {
                    let touched = a[i] ^ value[i];
                    let merged = (value[i] & touched) | (c[i] & !touched);
                    changed |= merged != value[i];
                    out[at + i] = merged;
                }
                stats.fields_merged += usize::from(changed);
                continue;
            }
            if value == a
                && c.len() == 4
                && value.len() == 4
                && matches!(
                    key,
                    "CURRENT_AID" | "DESCRIPTION" | "DESTROYED_AID" | "ITEM_INV_AID"
                )
            {
                out[at..at + 4].copy_from_slice(c);
                stats.fields_merged += 1;
                continue;
            }
        }
        stats.overlapping_fields += 1;
    }
    Ok(out)
}
