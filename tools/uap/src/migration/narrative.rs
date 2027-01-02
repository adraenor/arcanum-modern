//! Campaign repairs for the managed 2.0.2 overlay. IDs refer to native
//! dialogue, quest and script numbers, shared by the two supported editions.
use super::*;
use record::{Fields, Object};
#[cfg(test)]
#[path = "narrative_tests.rs"]
mod tests;

#[derive(serde::Serialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Flag,
    Quest,
    GlobalQuest,
    Reputation,
    DialogFlags,
}

#[derive(serde::Serialize, Debug, PartialEq, Eq)]
pub struct Change {
    pub rule: &'static str,
    pub kind: Kind,
    pub id: u32,
    pub before: u32,
    pub after: u32,
}

// Native indexed arrays store only populated slots in ascending bit order.
// Keep the original runtime ID and spare bitmap words when extending an array.
struct Array<const N: usize> {
    id: u32,
    words: usize,
    entries: BTreeMap<u32, [u8; N]>,
}
impl<const N: usize> Array<N> {
    fn read(fields: &Fields, key: &str) -> Result<Self> {
        let mut result = Self {
            id: 0,
            words: 0,
            entries: BTreeMap::new(),
        };
        let mut input = fields.get(key).copied().unwrap_or(&[0]);
        if input == [0] {
            return Ok(result);
        }
        ensure!(
            take(&mut input, 1)? == [1] && word(&mut input)? as usize == N,
            "unexpected campaign array"
        );
        let n = word(&mut input)? as usize;
        ensure!(n <= 65536, "oversized campaign array");
        result.id = word(&mut input)?;
        let mut values = take(&mut input, n * N)?;
        result.words = word(&mut input)? as usize;
        for i in 0..result.words {
            let mut bits = word(&mut input)?;
            while bits != 0 {
                result.entries.insert(
                    32 * i as u32 + bits.trailing_zeros(),
                    take(&mut values, N)?.try_into()?,
                );
                bits &= bits - 1;
            }
        }
        ensure!(
            input.is_empty() && values.is_empty(),
            "campaign array mask mismatch"
        );
        Ok(result)
    }
    fn encode(&self) -> Vec<u8> {
        let mut out = vec![1];
        for v in [N as u32, self.entries.len() as u32, self.id] {
            out.extend(v.to_le_bytes());
        }
        let mut mask = vec![0u32; self.words];
        for (&idx, value) in &self.entries {
            out.extend(value);
            let block = idx as usize / 32;
            if block >= mask.len() {
                mask.resize(block + 1, 0);
            }
            mask[block] |= 1 << (idx % 32);
        }
        out.extend((mask.len() as u32).to_le_bytes());
        for v in mask {
            out.extend(v.to_le_bytes());
        }
        out
    }
}
fn number(bytes: &[u8]) -> u32 {
    u32::from_le_bytes(bytes[..4].try_into().unwrap())
}

pub(super) struct Dialog {
    path: String,
    offset: usize,
    flags: u32,
}

pub(super) fn remember_dialog(
    fields: &Fields,
    stats: &mut Stats,
    path: &str,
    start: &[u8],
    offset: usize,
) -> Result<()> {
    let scripts = Array::<12>::read(fields, "SCRIPTS_IDX")?;
    if let Some(script) = scripts.entries.get(&9) {
        // SAP_DIALOG
        let num = number(&script[8..]);
        if matches!(
            num,
            1033 | 1039 | 1040 | 1046 | 1056 | 1116 | 1329 | 1375 | 1481 | 1762
        ) {
            let field = fields["SCRIPTS_IDX"];
            let at = field.as_ptr() as usize - start.as_ptr() as usize;
            let dense = scripts.entries.range(..9).count();
            stats.dialog.entry(num).or_default().push(Dialog {
                path: path.to_owned(),
                offset: offset + at + 13 + 12 * dense,
                flags: number(script),
            });
        }
    }
    Ok(())
}

#[derive(Default)]
pub struct Campaign {
    save: Vec<u8>,
    player: Option<(String, usize, Vec<u8>)>,
}
impl Campaign {
    pub fn collect(&mut self, path: &str, bytes: &[u8], stats: &mut Stats) -> Result<()> {
        if path == "data.sav" {
            self.save = bytes.to_vec();
        }
        if path.ends_with("/mobile.mdy") {
            let mut input = bytes;
            while !input.is_empty() {
                let start = input;
                let obj = Object::read(&mut input)?;
                if obj.class == 15 {
                    ensure!(self.player.is_none(), "multiple player characters");
                    self.player = Some((
                        path.to_owned(),
                        bytes.len() - start.len(),
                        start[..start.len() - input.len()].to_vec(),
                    ));
                } else if obj.class == 16 {
                    remember_dialog(&obj.fields, stats, path, start, bytes.len() - start.len())?;
                }
            }
        }
        Ok(())
    }

    pub fn repair(
        self,
        index: Vec<u8>,
        data: Vec<u8>,
        timestamp: [u8; 8],
        stats: &mut Stats,
    ) -> Result<(Vec<u8>, Vec<u8>)> {
        let (member, offset, raw) = self.player.context("missing player record")?;
        let mut pc = Object::read(&mut &raw[..])?;
        let mut state = State::read(self.save, &pc, timestamp)?;
        state.rules(stats);
        if stats.narrative.is_empty() {
            return Ok((index, data));
        }
        let quests = state.quests.encode();
        let reps = state.reps.encode();
        let dates = state.dates.encode();
        for change in &stats.narrative {
            match change.kind {
                Kind::Quest => {
                    pc.fields.insert("PC_QUEST_IDX", &quests);
                }
                Kind::Reputation => {
                    pc.fields.insert("PC_REPUTATION_IDX", &reps);
                    pc.fields.insert("PC_REPUTATION_TS_IDX", &dates);
                }
                _ => {}
            }
        }
        let player = pc.write(&raw)?;
        rewrite(&index, &data, |path, bytes| {
            if path == "data.sav" && state.save != bytes {
                stats.changed(path);
                return Ok(std::mem::take(&mut state.save));
            }
            let mut out = bytes.to_vec();
            for change in &stats.narrative {
                if matches!(change.kind, Kind::DialogFlags) {
                    let dialog = &stats.dialog[&change.id][0];
                    if dialog.path == path {
                        let script = out
                            .get_mut(dialog.offset..dialog.offset + 12)
                            .context("missing dialog")?;
                        ensure!(
                            number(script) == change.before && number(&script[8..]) == change.id,
                            "dialog moved during conversion"
                        );
                        script[..4].copy_from_slice(&change.after.to_le_bytes());
                    }
                }
            }
            if path == member && player != raw {
                ensure!(
                    bytes.get(offset..offset + raw.len()) == Some(&raw),
                    "player moved during conversion"
                );
                out.splice(offset..offset + raw.len(), player.iter().copied());
            }
            if out != bytes {
                stats.changed(path);
            }
            Ok(out)
        })
    }
}

struct State {
    save: Vec<u8>,
    flags: usize,
    global: usize,
    story: u32,
    timestamp: [u8; 8],
    quests: Array<16>,
    rumors: Array<8>,
    skills: Array<4>,
    tech: Array<4>,
    reps: Array<4>,
    dates: Array<8>,
}
impl State {
    fn read(save: Vec<u8>, pc: &Object, timestamp: [u8; 8]) -> Result<Self> {
        // gamelib v25. Sector history precedes the fixed-size script block.
        // Variable-sized subsystems follow. Check the full sentinel sequence,
        // player identity, rumor and quest sizes before taking any offsets.
        let mut input = &save[..];
        ensure!(word(&mut input)? == 25, "campaign version");
        let sectors = word(&mut input)?;
        take(
            &mut input,
            sectors.checked_mul(16).context("sector history overflow")? as usize,
        )?;
        const END: u32 = 0xbeefcafe;
        ensure!(word(&mut input)? == END, "sector history trailer");
        let flags = save.len() - input.len() + 8000;
        take(&mut input, 8400)?;
        let story = word(&mut input)?;
        let start = save.len() - input.len();
        let marks: Vec<_> = input
            .windows(4)
            .enumerate()
            .filter(|(_, b)| *b == END.to_le_bytes())
            .map(|(i, _)| i + start)
            .take(17)
            .collect();
        ensure!(
            marks.len() == 16
                && marks[0] == start
                && marks[15] + 4 == save.len()
                && marks[4] - marks[3] == 28
                && marks[10] - marks[9] == 255
                && marks[11] - marks[10] == 4004,
            "ambiguous campaign layout"
        );
        ensure!(
            pc.id[..2] == [2, 0] && record::same_id(pc.id, &save[marks[3] + 4..marks[4]]),
            "player ID mismatch"
        );
        let global = marks[10] + 4;
        ensure!(
            save[global..global + 4000]
                .chunks_exact(4)
                .all(|v| number(v) <= 6),
            "invalid global quest state"
        );
        Ok(Self {
            save,
            flags,
            global,
            story,
            timestamp,
            quests: Array::read(&pc.fields, "PC_QUEST_IDX")?,
            rumors: Array::read(&pc.fields, "PC_RUMOR_IDX")?,
            skills: Array::read(&pc.fields, "CRITTER_BASIC_SKILL_IDX")?,
            tech: Array::read(&pc.fields, "CRITTER_TECH_SKILL_IDX")?,
            reps: Array::read(&pc.fields, "PC_REPUTATION_IDX")?,
            dates: Array::read(&pc.fields, "PC_REPUTATION_TS_IDX")?,
        })
    }
    fn flag(&self, id: u32) -> bool {
        self.save[self.flags + id as usize / 8] & (1 << (id % 8)) != 0
    }
    fn set(&mut self, stats: &mut Stats, rule: &'static str, id: u32) {
        if !self.flag(id) {
            self.save[self.flags + id as usize / 8] |= 1 << (id % 8);
            stats.narrative.push(Change {
                rule,
                kind: Kind::Flag,
                id,
                before: 0,
                after: 1,
            });
        }
    }
    fn rumor(&self, id: u32) -> bool {
        self.rumors
            .entries
            .get(&(id - 1000))
            .is_some_and(|date| *date != [0; 8])
    }
    fn quest(&self, id: u32) -> u32 {
        let value = self.quests.entries.get(&id).map_or(0, |v| number(&v[8..]));
        if value & 0x100 != 0 {
            6
        } else {
            value
        }
    }
    fn advance(
        &mut self,
        stats: &mut Stats,
        rule: &'static str,
        id: u32,
        after: u32,
        related: u32,
    ) {
        let before = self.quest(id);
        if before == after || before >= 4 || (after == 2 && before >= 2) {
            return;
        }
        let at = self.global + 4 * (id - 1000) as usize;
        let global = number(&self.save[at..]);
        if global != 2 || before > 2 {
            stats.narrative_review.push(rule);
            return;
        }
        let mut fresh = [0; 16];
        let date = self
            .quests
            .entries
            .get(&related)
            .map(|v| &v[..8])
            .filter(|v| *v != [0; 8])
            .unwrap_or(&self.timestamp);
        fresh[..8].copy_from_slice(date);
        let entry = self.quests.entries.entry(id).or_insert(fresh);
        entry[8..12].copy_from_slice(&after.to_le_bytes());
        stats.narrative.push(Change {
            rule,
            kind: Kind::Quest,
            id,
            before,
            after,
        });
        if after == 5 {
            self.save[at..at + 4].copy_from_slice(&4u32.to_le_bytes());
            stats.narrative.push(Change {
                rule,
                kind: Kind::GlobalQuest,
                id,
                before: global,
                after: 4,
            });
        }
    }
    fn reputation(&mut self, stats: &mut Stats, rule: &'static str, id: u32) {
        if self.reps.entries.values().any(|v| number(v) == id) {
            return;
        }
        let index = self.reps.entries.len() as u32;
        if !self.reps.entries.keys().copied().eq(0..index)
            || !self.dates.entries.keys().copied().eq(0..index)
        {
            stats.narrative_review.push(rule);
            return;
        }
        self.reps.entries.insert(index, id.to_le_bytes());
        self.dates.entries.insert(index, self.timestamp);
        stats.narrative.push(Change {
            rule,
            kind: Kind::Reputation,
            id,
            before: 0,
            after: 1,
        });
    }
    fn rules(&mut self, stats: &mut Stats) {
        let local = |script, bit: u32| {
            stats
                .dialog
                .get(&script)
                .is_some_and(|v| v.len() == 1 && v[0].flags & (1u32 << bit) != 0)
        };
        let (theodore, magnus, ring) = (local(1033, 0), local(1046, 6), local(1329, 3));
        if self.quest(1096) == 2 && self.flag(2198) && self.flag(2199) && local(1481, 1) {
            stats.narrative_review.push("richard_leeks");
        }
        if self.quest(1030) < 2 && self.flag(2068) && (local(1116, 18) || local(1116, 19)) {
            stats.narrative_review.push("arronax");
        }
        // Only touch an existing, unique saved script. Do not invent a
        // mobile difference, or override Swyft's negotiated payment tier.
        for (condition, id, bit, rule) in [
            (self.flag(2525), 1039, 27, "owens"),
            (
                self.rumor(2031)
                    && !self.flag(2697)
                    && self.quest(1037) != 4
                    && matches!(self.quest(1011), 2..=4),
                1040,
                16,
                "ristezze",
            ),
            (self.quest(1041) == 2, 1056, 2, "cedric"),
            (self.quest(1078) == 2, 1375, 3, "swyft"),
            (self.quest(1125) == 4 && self.flag(2338), 1762, 7, "madam"),
        ] {
            if !condition {
                continue;
            }
            let Some([dialog]) = stats.dialog.get(&id).map(Vec::as_slice) else {
                stats.narrative_review.push(rule);
                continue;
            };
            let before = dialog.flags;
            if id == 1375 && before & 0x78 != 0 {
                continue;
            }
            let after = before | (1 << bit);
            if after != before {
                stats.narrative.push(Change {
                    rule,
                    kind: Kind::DialogFlags,
                    id,
                    before,
                    after,
                });
            }
        }
        if theodore && self.quest(1008) == 1 {
            self.advance(stats, "theodore", 1008, 2, 1008);
        }
        if magnus {
            self.set(stats, "magnus", 2712);
        }
        if ring {
            self.set(stats, "molochean_ring", 2311);
        }

        // Schuyler 50, Raven 896-900, Edwin Wallows 189.
        if self.flag(1022) && self.quest(1012) < 2 {
            if self.story >= 2 && self.quest(1010) == 4 && self.quest(1011) == 4 {
                self.advance(stats, "schuyler", 1012, 2, 1011);
            } else {
                stats.narrative_review.push("schuyler");
            }
        }
        // Vanilla "gf1046 2" writes bit 1047. Thorvald sets 1046 on departure.
        // Never clear either bit, or infer the outcome of Raven's later dialogue.
        if self.quest(1046) < 2 && (self.flag(1047) || (self.flag(1046) && !self.flag(1034))) {
            if self.flag(1047)
                && self.story >= 10
                && self.rumor(2055)
                && matches!(self.quest(1021), 2..=4)
                && self.quest(1020) < 4
                && !self.flag(2704)
            {
                self.advance(stats, "raven", 1046, 2, 1021);
            } else {
                stats.narrative_review.push("raven");
            }
        }
        if self.flag(2435) && !self.flag(2749) {
            if self.quest(1055) == 4 && self.quest(1151) <= 2 {
                self.advance(stats, "edwin_wallows", 1151, 5, 1055);
                if self.quest(1151) == 5 {
                    self.set(stats, "edwin_wallows", 2749);
                }
            } else {
                stats.narrative_review.push("edwin_wallows");
            }
        }
        // Only repair the Randver branch from the ORIGINAL flag. Fenwick can
        // produce the same bit, and one vanilla line sets the wrong bit.
        let fenwick = self.rumor(2103);
        if self.flag(1063) && !self.flag(1064) {
            if !fenwick {
                self.set(stats, "randver", 1064);
            } else {
                stats.narrative_review.push("randver");
            }
        }
        for (condition, rule, id) in [
            (self.rumor(2102), "fenwick_2102", 1054),
            (fenwick, "fenwick_2103", 1063),
            (self.rumor(2066), "alexander", 2689),
            (self.flag(2666) || self.flag(2667), "kerghan", 2066),
            (self.quest(1051) == 2, "nasrudin", 2089),
            (matches!(self.quest(1142), 1 | 2), "water_master", 2394),
        ] {
            if condition {
                self.set(stats, rule, id);
            }
        }
        if self.flag(2030) {
            self.reputation(stats, "victor_wright", 1051);
        }
        for (skill, quest, rep, rule) in [
            (0, 1004, 1012, "bow_master"),
            (2, 1114, 1014, "melee_master"),
            (1, 1105, 1013, "dodge_master"),
            (1, 1116, 1013, "dodge_master"),
            (3, 1153, 1015, "throwing_master"),
            (8, 1108, 1016, "gambling_master"),
            (9, 1106, 1017, "haggle_master"),
            (12, 1141, 1019, "repair_master"),
            (13, 1113, 1020, "firearms_master"),
            (14, 1112, 1021, "locksmith_master"),
        ] {
            let tier = if skill < 12 {
                self.skills.entries.get(&skill)
            } else {
                self.tech.entries.get(&(skill - 12))
            };
            if self.quest(quest) == 4 && tier.is_some_and(|v| (number(v) >> 6) & 3 == 3) {
                self.reputation(stats, rule, rep);
            }
        }
    }
}
