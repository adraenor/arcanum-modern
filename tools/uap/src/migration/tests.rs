use super::*;
use record::Object;
use world::rebase;

fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}
fn member(index: &mut Vec<u8>, name: &str, n: u32) {
    index.extend(words(&[0, name.len() as u32]));
    index.extend(name.as_bytes());
    index.extend(n.to_le_bytes());
}
fn index() -> Vec<u8> {
    let mut bytes = Vec::new();
    member(&mut bytes, "Data.sav", 4);
    member(&mut bytes, "data2.sav", 4);
    member(&mut bytes, "opaque", 4);
    bytes.extend(3u32.to_le_bytes());
    bytes
}
#[test]
fn archive_sizes_and_unknown_members_survive() {
    let data = words(&[25, 25, 42]);
    let (idx, out) = rewrite(&index(), &data, |p, b| {
        Ok(if p == "data.sav" {
            words(&[25, 99])
        } else {
            b.to_vec()
        })
    })
    .unwrap();
    assert_eq!(out, words(&[25, 99, 25, 42]));
    let checked = rewrite(&idx, &out, |_, b| Ok(b.to_vec())).unwrap();
    assert_eq!(checked, (idx, out));
}
#[test]
fn reject_truncation_paths_duplicates_and_trailing_bytes() {
    let data = words(&[25, 25, 42]);
    let reject =
        |idx: &[u8], bytes: &[u8]| assert!(rewrite(idx, bytes, |_, b| Ok(b.to_vec())).is_err());
    let idx = index();
    for cut in 0..idx.len() {
        reject(&idx[..cut], &data);
    }
    reject(&idx, &data[..11]);
    reject(&idx, &[data.as_slice(), &[0]].concat());
    for name in ["..", "Data.Sav", "x/y", "a:b", "x\\y", ""] {
        let mut bad = idx[..idx.len() - 4].to_vec();
        member(&mut bad, name, 0);
        bad.extend(words(&[3]));
        reject(&bad, &data);
    }
}

// v119 scenery, null ID, LOCATION and FLAGS overrides.
fn scenery(tile: u32, flags: u32) -> Vec<u8> {
    let mut b = words(&[119, 1, 0, 4030, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3]);
    b.extend(2u16.to_le_bytes());
    b.extend(words(&[2 | (1 << 18), 0, 0]));
    b.push(1);
    b.extend(words(&[tile, 0, flags]));
    b
}
fn dif(id: u32) -> Vec<u8> {
    words(&[
        8,
        1,
        0x80000001,
        119,
        0x12344321,
        id,
        0,
        0,
        0,
        0,
        0,
        1 << 18,
        0,
        0,
        0x101,
        0x23455432,
    ])
}
#[test]
fn upgrades_positional_id_only_on_the_original_tile() {
    let a = scenery(5, 1);
    let b = scenery(6, 1);
    let mut c = b.clone();
    c[28] = 2;
    c[36..52].fill(42);
    let old = [
        Object::read(&mut &a[..]).unwrap(),
        Object::read(&mut &b[..]).unwrap(),
    ];
    let new = [
        Object::read(&mut &a[..]).unwrap(),
        Object::read(&mut &c[..]).unwrap(),
    ];
    let mut raw = dif(3);
    raw[28] = 6;
    raw[36] = 1;
    let mut stats = Stats::default();
    let result = rebase(&raw, &old, &new, &mut stats).unwrap();
    assert_eq!(stats.guids_adopted, 1);
    assert_eq!(&result[20..44], &c[28..52]);
    raw[28] = 7;
    assert!(rebase(&raw, &old, &new, &mut stats).is_err());
}

#[test]
fn item_class_change_preserves_shared_fields_and_blocks_specific_overrides() {
    let mut old = words(&[119, 1, 0, 15095, 0, 0, 0, 2, 0, 1, 2, 3, 4, 14]);
    old.extend([0; 18]);
    let mut new = old.clone();
    new[52] = 9;
    let a = Object::read(&mut &old[..]).unwrap();
    let b = Object::read(&mut &new[..]).unwrap();
    let mut diff = words(&[
        119,
        0x12344321,
        2,
        0,
        1,
        2,
        3,
        4,
        1 << 18,
        0,
        0,
        0,
        0x101,
        0x23455432,
    ]);
    let mut stats = Stats::default();
    assert_eq!(
        record::difference(&mut &diff[..], &a, &b, &mut stats, None).unwrap(),
        diff
    );
    assert_eq!(stats.items_reclassified, 1);
    diff[44] = 1;
    assert!(record::difference(&mut &diff[..], &a, &b, &mut stats, None).is_err());
}
#[test]
fn reorders_runs_and_merges_only_untouched_bits() {
    let a = scenery(5, 1);
    let b = scenery(6, 1);
    let c = scenery(6, 3);
    let old = [
        Object::read(&mut &a[..]).unwrap(),
        Object::read(&mut &b[..]).unwrap(),
    ];
    let new = [Object::read(&mut &c[..]).unwrap()];
    let mut stats = Stats::default();
    let result = rebase(&dif(0), &old, &new, &mut stats).unwrap();
    let mut expected = dif(0);
    expected.drain(4..8);
    let pos = expected.len() - 8;
    expected[pos..pos + 4].copy_from_slice(&0x103u32.to_le_bytes());
    assert_eq!(result, expected);
    assert_eq!((stats.objects_remapped, stats.fields_merged), (1, 1));
}
#[test]
fn refuses_missing_ambiguous_or_referenced_objects() {
    let a = scenery(5, 1);
    let b = scenery(6, 1);
    let old = [
        Object::read(&mut &a[..]).unwrap(),
        Object::read(&mut &b[..]).unwrap(),
    ];
    let mut stats = Stats::default();
    assert!(rebase(&dif(0), &old, &old[..1], &mut stats).is_err());
    assert!(rebase(&dif(3), &old, &old[1..], &mut stats).is_err());
    let dup = [
        Object::read(&mut &b[..]).unwrap(),
        Object::read(&mut &b[..]).unwrap(),
    ];
    assert!(rebase(&dif(0), &dup, &old[1..], &mut stats).is_err());
    let raw = dif(0);
    for cut in 0..raw.len() {
        assert!(rebase(&raw[..cut], &old, &old, &mut stats).is_err());
    }
}
