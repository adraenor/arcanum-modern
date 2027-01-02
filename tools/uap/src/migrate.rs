//! Offline Arcanum 1.0.7.4 -> managed UAP 2.0.2 + hotfixes 1.2.0.
#[allow(dead_code)]
mod archive;
#[allow(dead_code)]
mod backup;
mod migration;
use anyhow::{ensure, Context, Result};
use migration::{Stats, World};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE:&str="uap-migrate --game DIR --overlay DIR --output NEW_DIR (--slot Slot0001 | --all-vanilla) [--saves DIR] [--validator CHECK_CAMPAIGN]";
struct Args {
    game: PathBuf,
    overlay: PathBuf,
    output: PathBuf,
    saves: PathBuf,
    slot: Option<String>,
    validator: Option<PathBuf>,
}
fn valid_slot(name: &str) -> bool {
    name.len() == 8
        && name
            .get(..4)
            .is_some_and(|s| s.eq_ignore_ascii_case("Slot"))
        && name.as_bytes()[4..].iter().all(u8::is_ascii_alphanumeric)
}
fn parse() -> Result<Args> {
    let mut args = std::env::args_os().skip(1);
    let mut options = BTreeMap::new();
    let mut all = false;
    while let Some(key) = args.next() {
        let key = key.into_string().map_err(|_| anyhow::anyhow!(USAGE))?;
        if key == "--all-vanilla" {
            ensure!(!all, USAGE);
            all = true;
            continue;
        }
        ensure!(
            matches!(
                key.as_str(),
                "--game" | "--overlay" | "--saves" | "--output" | "--slot" | "--validator"
            ),
            USAGE
        );
        let value = args.next().context(USAGE)?;
        ensure!(
            !value.is_empty() && options.insert(key, PathBuf::from(value)).is_none(),
            USAGE
        );
    }
    let game = options.remove("--game").context(USAGE)?;
    let overlay = options.remove("--overlay").context(USAGE)?;
    let output = options.remove("--output").context(USAGE)?;
    let slot = options
        .remove("--slot")
        .map(|s| s.to_string_lossy().to_string());
    ensure!(
        slot.is_some() != all && slot.as_deref().is_none_or(valid_slot),
        USAGE
    );
    let saves = match options.remove("--saves") {
        Some(path) => path,
        None => {
            let preference = game.join("modern-ui/save-directory.txt");
            ensure!(
                !preference.try_exists()? || fs::metadata(preference)?.len() == 0,
                "external saves configured: pass their Arcanum folder explicitly with --saves"
            );
            archive::find_case(&game, "modules/arcanum/save")?
        }
    };
    Ok(Args {
        game,
        overlay,
        output,
        saves,
        slot,
        validator: options.remove("--validator"),
    })
}

#[derive(Default, Serialize)]
struct Report {
    slot: String,
    status: &'static str,
    reason: Option<String>,
    #[serde(flatten)]
    stats: Stats,
    original: BTreeMap<String, backup::Fingerprint>,
    converted: BTreeMap<String, backup::Fingerprint>,
}

fn inventory(args: &Args) -> Result<BTreeMap<String, Vec<PathBuf>>> {
    let mut slots = BTreeMap::<String, Vec<PathBuf>>::new();
    for entry in fs::read_dir(&args.saves)? {
        let entry = entry?;
        let filename = entry.file_name();
        let name = filename.to_string_lossy();
        let Some(slot) = name.get(..8).filter(|s| valid_slot(s)) else {
            continue;
        };
        if args
            .slot
            .as_ref()
            .is_some_and(|s| !slot.eq_ignore_ascii_case(s))
        {
            continue;
        }
        let ext = name[8..].to_ascii_lowercase();
        if matches!(ext.as_str(), ".tfaf" | ".tfai" | ".bmp") || ext.ends_with(".gsi") {
            slots
                .entry(slot.to_ascii_lowercase())
                .or_default()
                .push(entry.path());
        }
    }
    ensure!(!slots.is_empty(), "no matching vanilla saves");
    Ok(slots)
}

fn process(
    args: &Args,
    world: &mut World,
    validator: Option<&migration::Validator>,
    paths: &[PathBuf],
    report: &mut Report,
) -> Result<()> {
    let slot = &report.slot;
    let original = args.output.join("original").join(slot);
    fs::create_dir(&original)?;
    let mut files = BTreeMap::new();
    for path in paths {
        let meta = fs::symlink_metadata(path)?;
        ensure!(
            meta.is_file() && meta.len() <= 256 * 1024 * 1024,
            "unsupported save file"
        );
        let name = path.file_name().unwrap();
        let dest = original.join(name);
        let ext = path
            .extension()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase();
        ensure!(
            files.insert(ext.clone(), dest.clone()).is_none(),
            "ambiguous slot files"
        );
        let fingerprint = backup::Fingerprint::of(path)?;
        fingerprint.copy_verified(path, &dest)?;
        report.original.insert(ext, fingerprint);
    }
    for ext in ["tfaf", "tfai", "gsi", "bmp"] {
        ensure!(files.contains_key(ext), "missing {ext}");
    }
    ensure!(
        fs::metadata(&files["tfai"])?.len() <= 16 * 1024 * 1024,
        "index too large"
    );
    let timestamp = migration::metadata(&fs::read(&files["gsi"])?)?;
    // The launcher assigns SlotUxxx to converted copies. These can still
    // be present after disabling an overlay or restoring a save directory.
    ensure!(
        !(slot.starts_with("SlotU") && slot.as_bytes()[5..].iter().all(u8::is_ascii_hexdigit)),
        "reserved UAP conversion slot"
    );
    let mut campaign = migration::Campaign::default();
    let (index, data) = migration::rewrite(
        &fs::read(&files["tfai"])?,
        &fs::read(&files["tfaf"])?,
        |path, bytes| {
            campaign.collect(path, bytes, &mut report.stats)?;
            let result = world.convert(path, bytes, &mut report.stats)?;
            if result != bytes {
                report.stats.changed(path);
            }
            Ok(result)
        },
    )?;
    let (index, data) = campaign.repair(index, data, timestamp, &mut report.stats)?;
    let stage = tempfile::Builder::new()
        .prefix(".partial-")
        .tempdir_in(&args.output)?;
    for (ext, src) in &files {
        let dest = stage.path().join(src.file_name().unwrap());
        match ext.as_str() {
            "tfai" => fs::write(&dest, &index)?,
            "tfaf" => fs::write(&dest, &data)?,
            _ => report.original[ext].copy_verified(src, &dest)?,
        }
        let fingerprint = backup::Fingerprint::of(&dest)?;
        report.converted.insert(ext.clone(), fingerprint);
    }
    for path in paths {
        let ext = path
            .extension()
            .unwrap()
            .to_string_lossy()
            .to_ascii_lowercase();
        report.original[&ext].verify(path)?;
    }
    if let Some(validator) = validator {
        validator.validate(&original, stage.path(), &report.stats.narrative)?;
        report.stats.roundtrip = true;
    }
    fs::rename(stage.path(), args.output.join("converted").join(slot))?;
    report.status =
        if report.stats.overlapping_fields > 0 || !report.stats.narrative_review.is_empty() {
            "review"
        } else if args.validator.is_some() {
            "roundtrip_passed"
        } else {
            "structural_only"
        };
    Ok(())
}

fn run() -> Result<bool> {
    let args = parse()?;
    let slots = inventory(&args)?;
    let mut world = World::load(&args.game, &args.overlay)?;
    renaissance_desktop::desktop_fs::private_dir_builder(false)
        .create(&args.output)
        .context("output must be a new directory")?;
    let validator = args
        .validator
        .as_ref()
        .map(|p| migration::Validator::new(p, &args.game, &args.overlay, &args.output))
        .transpose()?;
    for sub in ["original", "converted"] {
        fs::create_dir(args.output.join(sub))?;
    }
    let mut reports = vec![];
    let mut ok = true;
    for (id, paths) in slots {
        let mut report = Report {
            slot: format!("Slot{}", &id[4..].to_ascii_uppercase()),
            status: "refused",
            ..Default::default()
        };
        if let Err(e) = process(&args, &mut world, validator.as_ref(), &paths, &mut report) {
            ok = false;
            report.reason = Some(e.to_string());
            report.converted.clear();
        }
        println!("{}", serde_json::to_string(&report)?);
        reports.push(report);
    }
    fs::write(
        args.output.join("report.json"),
        serde_json::to_vec_pretty(&reports)?,
    )?;
    Ok(ok)
}
fn main() -> ExitCode {
    if std::env::args_os().nth(1).is_some_and(|a| a == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(e) => {
            eprintln!("{e:#}");
            ExitCode::FAILURE
        }
    }
}
