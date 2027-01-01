#![cfg_attr(windows, windows_subsystem = "windows")]
use anyhow::{bail, ensure, Context, Result};
use screditor_renaissance::{compiler, native, project, ui};
use std::{
    env, fs,
    path::{Path, PathBuf},
};

fn main() {
    let cli = env::args_os().skip(1).any(|s| {
        matches!(
            s.to_str(),
            Some("--compile" | "--validate" | "--compile-project" | "--help" | "--version")
        )
    });
    #[cfg(windows)]
    if cli {
        unsafe {
            use windows_sys::Win32::System::Console::{AttachConsole, ATTACH_PARENT_PROCESS};
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
    if let Err(e) = run() {
        if cli {
            eprintln!("{e:#}");
        } else {
            rfd::MessageDialog::new()
                .set_title("ScrEditor Renaissance")
                .set_level(rfd::MessageLevel::Error)
                .set_description(format!("{e:#}"))
                .show();
        }
        std::process::exit(1);
    }
}
fn validate(path: &Path) -> Result<()> {
    let data = fs::read(path)?;
    match path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
        .as_str()
    {
        "wscript" => {
            compiler::compile(
                std::str::from_utf8(&data)?.trim_start_matches('\u{feff}'),
                &[],
            )?;
        }
        "wdlg" => {
            native::read_dialogue_source(&data)?;
        }
        "dlg" => {
            for warning in native::NativeDialogue::parse(&data)?.warnings {
                eprintln!("{warning}");
            }
        }
        "scr" => {
            for warning in native::script_warnings(&data)? {
                eprintln!("{warning}");
            }
        }
        _ => bail!("Expected .wscript, .wdlg, .scr or .dlg"),
    }
    println!("OK {}", path.display());
    Ok(())
}
fn run() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mut game = None;
    let mut open = None;
    let mut module = String::from("Arcanum");
    let mut path = None;
    let mut out = None;
    let mut mode = String::new();
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--help") => {
                println!("screditor-renaissance [--game DIR] [--module NAME] [--script ID|--dialogue ID] [FILE|PROJECT]\n  --compile FILE.wscript --output FILE.scr\n  --compile-project DIR --output DIR\n  --validate FILE");
                return Ok(());
            }
            Some("--version") => {
                println!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            Some("--game") => game = Some(PathBuf::from(args.next().context("Missing game path")?)),
            Some(flag @ ("--script" | "--dialogue")) => {
                use worlded_renaissance_v2::scripts::Navigation;
                let id: i32 = args
                    .next()
                    .context("Missing resource number")?
                    .to_string_lossy()
                    .parse()?;
                ensure!(
                    id > 0 && open.is_none(),
                    "Choose one positive resource number"
                );
                open = Some(if flag == "--script" {
                    Navigation::Script(id)
                } else {
                    Navigation::Dialogue(id)
                });
            }
            Some("--module") => {
                module = args
                    .next()
                    .context("Missing module name")?
                    .into_string()
                    .map_err(|_| anyhow::anyhow!("Invalid module"))?;
                ensure!(
                    worlded_renaissance_v2::map::valid_name(&module),
                    "Invalid module"
                );
            }
            Some("--output") => {
                out = Some(PathBuf::from(args.next().context("Missing output path")?))
            }
            Some(flag @ ("--compile" | "--validate" | "--compile-project")) => {
                ensure!(mode.is_empty(), "Choose one command");
                mode = flag.to_owned();
            }
            _ => {
                ensure!(path.is_none(), "Only one input is supported");
                path = Some(PathBuf::from(arg));
            }
        }
    }
    if mode.is_empty() {
        ensure!(out.is_none(), "An output path requires a compile command");
        return ui::run(path, game, &module, open);
    }
    ensure!(open.is_none(), "Opening a tab requires interactive mode");
    let src = path.context("Missing input")?;
    if mode == "--validate" {
        return validate(&src);
    }
    let dest = out.context("Missing --output path")?;
    if mode == "--compile-project" {
        let n = project::export(&src, &dest)?;
        println!("Exported {n} resources");
        return Ok(());
    }
    ensure!(
        dest.extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("scr")),
        "Output must be a .scr file"
    );
    let header = if dest.is_file() {
        let b = fs::read(&dest)?;
        native::inspect_script(&b)?;
        b
    } else {
        Vec::new()
    };
    let result = compiler::compile(
        fs::read_to_string(src)?.trim_start_matches('\u{feff}'),
        &header,
    )?;
    ui::write_file(&dest, &result.bytes)?;
    println!("Compiled {} instructions", result.source_lines.len());
    Ok(())
}
