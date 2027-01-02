use super::*;

fn state() -> State {
    let save = vec![0; 400]
        .into_iter()
        .chain((0..1000).flat_map(|_| 2u32.to_le_bytes()))
        .collect();
    let empty = Fields::new();
    State {
        save,
        flags: 0,
        global: 400,
        story: 10,
        timestamp: [7; 8],
        quests: Array::read(&empty, "").unwrap(),
        rumors: Array::read(&empty, "").unwrap(),
        skills: Array::read(&empty, "").unwrap(),
        tech: Array::read(&empty, "").unwrap(),
        reps: Array::read(&empty, "").unwrap(),
        dates: Array::read(&empty, "").unwrap(),
    }
}
fn quest(s: &mut State, id: u32, value: u32) {
    let mut entry = [0x55; 16];
    entry[8..12].copy_from_slice(&value.to_le_bytes());
    s.quests.entries.insert(id, entry);
}
fn flag(s: &mut State, id: u32) {
    s.set(&mut Stats::default(), "fixture", id);
}
fn dialogue(stats: &mut Stats, id: u32, flags: u32) {
    stats.dialog.entry(id).or_default().push(Dialog {
        path: "map/mobile.md".into(),
        offset: 0,
        flags,
    });
}

#[test]
fn raven_needs_independent_evidence_and_never_undoes_an_outcome() {
    for bits in 0..64 {
        for outcome in [0, 1, 2, 3, 4, 5, 0x102] {
            let mut s = state();
            flag(&mut s, 1046);
            flag(&mut s, 1034);
            if bits & 1 != 0 {
                flag(&mut s, 1047);
            }
            if bits & 2 != 0 {
                s.rumors.entries.insert(1055, [1; 8]);
            }
            if bits & 4 != 0 {
                quest(&mut s, 1021, 2);
            }
            if bits & 8 != 0 {
                s.story = 9;
            }
            if bits & 16 != 0 {
                flag(&mut s, 2704);
            }
            if bits & 32 != 0 {
                quest(&mut s, 1020, 4);
            }
            quest(&mut s, 1046, outcome);
            let mut stats = Stats::default();
            let old = s.quests.entries[&1046];
            s.rules(&mut stats);
            let mut expected = old;
            if bits == 7 && outcome < 2 {
                expected[8] = 2;
            }
            assert_eq!(s.quests.entries[&1046], expected);
            assert!(s.flag(1046) && s.flag(1034));
        }
    }
}

#[test]
fn global_outcomes_and_existing_journal_dates_are_preserved() {
    for global in [2u32, 4, 6] {
        let mut s = state();
        quest(&mut s, 1055, 4);
        quest(&mut s, 1151, 1);
        flag(&mut s, 2435);
        let at = s.global + 4 * 151;
        s.save[at..at + 4].copy_from_slice(&global.to_le_bytes());
        let mut stats = Stats::default();
        s.rules(&mut stats);
        if global == 2 {
            assert_eq!(s.quest(1151), 5);
            assert_eq!(number(&s.save[at..]), 4);
            assert!(s.flag(2749));
            assert_eq!(stats.narrative.len(), 3);
        } else {
            assert_eq!(s.quest(1151), 1);
            assert_eq!(number(&s.save[at..]), global);
            assert!(!s.flag(2749));
            assert_eq!(stats.narrative_review, ["edwin_wallows"]);
        }
        let entry = s.quests.entries[&1151];
        assert_eq!(&entry[..8], &[0x55; 8]);
        assert_eq!(&entry[12..], &[0x55; 4]);
    }
}

#[test]
fn rumors_are_not_interchangeable_with_shared_flags() {
    for (known, original) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut s = state();
        if known {
            s.rumors.entries.insert(1103, [1; 8]);
        }
        if original {
            flag(&mut s, 1063);
        }
        let mut stats = Stats::default();
        s.rules(&mut stats);
        assert_eq!(s.flag(1064), original && !known);
        assert_eq!(s.flag(1063), original || known);
        assert_eq!(!stats.narrative_review.is_empty(), original && known);
    }
}

#[test]
fn master_requires_training_and_a_completed_quest_without_duplicate_reputations() {
    let mut s = state();
    for skill in [1, 3] {
        s.skills.entries.insert(skill, 192u32.to_le_bytes());
    }
    for id in [1105, 1116, 1106] {
        quest(&mut s, id, 4);
    }
    quest(&mut s, 1153, 0x102);
    let mut stats = Stats::default();
    s.rules(&mut stats);
    s.rules(&mut stats);
    assert_eq!(stats.narrative.len(), 1);
    assert_eq!(s.reps.entries[&0], 1013u32.to_le_bytes());
    assert_eq!(s.dates.entries[&0], s.timestamp);
    s.dates.entries.clear();
    flag(&mut s, 2030);
    s.rules(&mut stats);
    assert_eq!(stats.narrative_review, ["victor_wright"]);
    assert_eq!(s.reps.entries.len(), 1);
}

#[test]
fn do_not_override_negotiated_prices_or_guess_between_two_instances() {
    for payment in [0, 8, 16, 32, 64] {
        let mut s = state();
        quest(&mut s, 1078, 2);
        flag(&mut s, 2525);
        let mut stats = Stats::default();
        dialogue(&mut stats, 1375, 0x80000000 | payment);
        dialogue(&mut stats, 1039, 0);
        dialogue(&mut stats, 1039, 1);
        s.rules(&mut stats);
        assert_eq!(stats.narrative_review, ["owens"]);
        assert_eq!(stats.narrative.len(), usize::from(payment == 0));
        if payment == 0 {
            assert_eq!(stats.narrative[0].after, 0x80000008);
        }
    }
}

#[test]
fn sparse_log_roundtrip_and_invalid_mask() {
    let mut s = state();
    quest(&mut s, 1000, 0x102);
    quest(&mut s, 1999, 4);
    s.quests.id = 12345;
    s.quests.words = 70;
    let original = s.quests.encode();
    let mut fields = Fields::new();
    fields.insert("PC_QUEST_IDX", &original);
    let mut log = Array::<16>::read(&fields, "PC_QUEST_IDX").unwrap();
    assert_eq!(log.encode(), original);
    log.entries.insert(1031, [1; 16]);
    log.entries.insert(1032, [2; 16]);
    let changed = log.encode();
    fields.insert("PC_QUEST_IDX", &changed);
    let new = Array::<16>::read(&fields, "PC_QUEST_IDX").unwrap();
    assert_eq!(new.entries, log.entries);
    assert_eq!(new.id, 12345);
    assert_eq!(new.words, 70);
    let mut broken = changed.clone();
    *broken.last_mut().unwrap() = 1;
    fields.insert("PC_QUEST_IDX", &broken);
    assert!(Array::<16>::read(&fields, "PC_QUEST_IDX").is_err());
}

#[test]
fn native_comparison_checks_old_values_and_only_accounts_for_listed_edits() {
    let mut snapshot = vec![0; 26000];
    snapshot[0] = 1;
    let mut s = state();
    flag(&mut s, 2667);
    let mut stats = Stats::default();
    s.rules(&mut stats);
    let mut expected = snapshot.clone();
    expected[(1 + 2000 + 2066) * 4] = 1;
    validator::expect_changes(&mut snapshot, &stats.narrative).unwrap();
    assert_eq!(snapshot, expected);
    assert!(validator::expect_changes(&mut snapshot, &stats.narrative).is_err());
    assert!(validator::expect_changes(&mut [0; 16], &[]).is_err());
}

#[test]
fn v25_checks_identity_and_boundaries_and_creates_paired_reputation_arrays() {
    let mut raw: Vec<u8> = [119u32, 1, 0, 16086, 0, 0, 0, 2, 0, 11, 12, 13, 14, 15]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect();
    raw.extend([0; 22]); // zero overrides, five bitmap words
    let pc = Object::read(&mut &raw[..]).unwrap();
    let mut save = 25u32.to_le_bytes().to_vec();
    save.extend([0; 4]);
    let marker = 0xbeefcafeu32.to_le_bytes();
    save.extend(marker);
    save.extend([0; 8404]);
    save[12 + 8000 + 2030 / 8] |= 1 << (2030 % 8);
    let mut id_start = 0;
    for i in 0..16 {
        save.extend(marker);
        match i {
            3 => {
                id_start = save.len();
                save.extend(pc.id);
            }
            9 => save.extend([0; 251]),
            10 => save.extend((0..1000).flat_map(|_| 2u32.to_le_bytes())),
            _ => {}
        }
    }
    for len in [0, 11, 8415, save.len() - 1] {
        assert!(State::read(save[..len].to_vec(), &pc, [0; 8]).is_err());
    }
    let mut wrong = save.clone();
    wrong[id_start + 8] ^= 1;
    assert!(State::read(wrong, &pc, [0; 8]).is_err());
    let mut ambiguous = save.clone();
    ambiguous[id_start..id_start + 4].copy_from_slice(&marker);
    assert!(State::read(ambiguous, &pc, [0; 8]).is_err());
    let mut idx = Vec::new();
    let mut data = Vec::new();
    let mut entry = |kind: u32, key: &str, bytes: &[u8]| {
        idx.extend(kind.to_le_bytes());
        idx.extend((key.len() as u32).to_le_bytes());
        idx.extend(key.as_bytes());
        if kind == 0 {
            idx.extend((bytes.len() as u32).to_le_bytes());
            data.extend_from_slice(bytes);
        }
    };
    entry(0, "data.sav", &save);
    entry(0, "data2.sav", &25u32.to_le_bytes());
    entry(1, "map", &[]);
    entry(0, "mobile.mdy", &raw);
    idx.extend(2u32.to_le_bytes());
    idx.extend(3u32.to_le_bytes());
    let mut campaign = Campaign::default();
    let mut stats = Stats::default();
    rewrite(&idx, &data, |p, b| {
        campaign.collect(p, b, &mut stats)?;
        Ok(b.to_vec())
    })
    .unwrap();
    let (idx, data) = campaign.repair(idx, data, [9; 8], &mut stats).unwrap();
    assert_eq!(stats.members_changed, 1);
    assert_eq!(stats.narrative[0].rule, "victor_wright");
    let mut checked = false;
    rewrite(&idx, &data, |path, b| {
        if path == "map/mobile.mdy" {
            let mut input = b;
            let updated = Object::read(&mut input)?;
            assert!(input.is_empty());
            let mut state = State::read(save.clone(), &updated, [9; 8])?;
            assert_eq!(state.reps.entries[&0], 1051u32.to_le_bytes());
            assert_eq!(state.dates.entries[&0], [9; 8]);
            let mut repeat = Stats::default();
            state.rules(&mut repeat);
            assert!(repeat.narrative.is_empty());
            checked = true;
        }
        Ok(b.to_vec())
    })
    .unwrap();
    assert!(checked);
}
