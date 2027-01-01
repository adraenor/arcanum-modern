use super::*;
use eframe::egui::{Event, RawInput, Rect};

#[test]
fn captures_write_png_and_bmp() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let image = egui::ColorImage::new([2, 3], egui::Color32::LIGHT_GRAY);
    for ext in ["png", "bmp"] {
        let path = folder.path().join(format!("capture.{ext}"));
        save_capture(&path, &image)?;
        assert_eq!(image::open(path)?.to_rgba8().dimensions(), (2, 3));
    }
    Ok(())
}

fn frame(editor: &mut Editor, ctx: &egui::Context, keys: &[(Key, Modifiers)]) -> Result<()> {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1240.0, 820.0),
        )),
        events: keys
            .iter()
            .map(|&(key, modifiers)| Event::Key {
                key,
                modifiers,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
            })
            .collect(),
        ..Default::default()
    };
    let mut result = Ok(());
    let output = ctx.run(input, |ctx| {
        result = editor.frame(ctx);
    });
    result?;
    assert!(!output.shapes.is_empty());
    Ok(())
}

#[test]
fn desktop_tabs_shortcuts_and_dirty_state() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let file = dir.path().join("01999.wscript");
    let companion = dir.path().join("01999.scr");
    write_file(&file, b"dialog(1); label reward: return;")?;
    let mut original = native::empty_script();
    original[..4].copy_from_slice(&0x55ffu32.to_le_bytes());
    write_file(&companion, &original)?;
    let mut editor = Editor::default();
    let ctx = egui::Context::default();
    editor.project(dir.path())?;
    assert_eq!(editor.library.files.len(), 2);
    editor.open_file(&file)?;
    editor.open_file(&file)?;
    assert_eq!(editor.docs.len(), 1);
    frame(&mut editor, &ctx, &[])?;
    frame(&mut editor, &ctx, &[(Key::F7, Modifiers::NONE)])?;
    assert!(editor.docs[0].listing.as_ref().unwrap().contains("dialog"));
    frame(&mut editor, &ctx, &[(Key::Space, Modifiers::COMMAND)])?;
    assert!(editor.docs[0].completion.is_some());
    frame(&mut editor, &ctx, &[])?;
    editor.docs[0].completion = None;
    editor.docs[0].dirty = true;
    editor.action(Cmd::Save)?;
    assert!(!editor.docs[0].dirty);
    assert_eq!(
        native::inspect_script(&fs::read(&companion)?)?.local_flags,
        0x55ff
    );
    editor.open_file(&companion)?;
    editor.docs[1].props = Some(editor.docs[1].script.properties());
    frame(&mut editor, &ctx, &[])?;
    editor.action(Cmd::Close(1))?;
    assert_eq!(editor.active, 0);
    editor.new_doc("wdlg")?;
    editor.docs[1].name = "01999.wdlg".to_owned();
    let labels = editor.companion_labels(&editor.docs[1])?;
    assert_eq!(labels["reward"], 1);
    editor.docs[1].preview = Some(0);
    frame(&mut editor, &ctx, &[])?;
    editor.validate()?;
    editor.new_doc("scr")?;
    frame(&mut editor, &ctx, &[])?;
    assert!(editor.docs[2].dirty);
    Ok(())
}

#[test]
fn change_history_restores_header_and_instruction_bytes() -> Result<()> {
    let mut doc = Document::from_bytes(1, Path::new("a.scr"), &native::empty_script(), None)?;
    let mut next = doc.script.clone();
    next.rows.push([0x42; 132]);
    next.header[63] = 123;
    doc.edit(next.clone());
    assert!(doc.dirty);
    doc.history(false);
    assert_eq!(doc.script.bytes()?, native::empty_script());
    doc.history(true);
    assert_eq!(doc.script.bytes()?, next.bytes()?);
    Ok(())
}

#[test]
#[ignore = "requires local French and English Arcanum installations"]
fn game_library_opens_read_only_documents() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut editor = Editor::default();
    let ctx = egui::Context::default();
    for language in ["game", "game-en"] {
        editor.install(&root.join(language), "Arcanum")?;
        assert!(editor.library.resources.len() > 2000);
        for ext in [".dlg", ".scr"] {
            let resource = editor
                .library
                .resources
                .iter()
                .find(|s| s.ends_with(ext))
                .unwrap()
                .clone();
            editor.open_resource(&resource)?;
            let doc = &editor.docs[editor.active];
            assert!(doc.origin.is_some() && doc.path.is_none() && !doc.dirty);
            frame(&mut editor, &ctx, &[])?;
            editor.action(Cmd::Close(0))?;
        }
    }
    Ok(())
}

#[test]
fn world_editor_navigation_reuses_tabs_and_prioritizes_matching_source() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let module = root.join("modules/Fixture");
    let scr = module.join("scr");
    fs::create_dir_all(&scr)?;
    fs::write(scr.join("00014quest.scr"), native::empty_script())?;
    fs::write(scr.join("00140other.scr"), native::empty_script())?;
    fs::write(scr.join("00014quest.wscript"), b"return;")?;
    let mut editor = Editor::default();
    editor.install(root, "Fixture")?;
    editor.project(&module)?;
    editor.navigate(Navigation::Script(14))?;
    assert_eq!(editor.docs[0].name, "00014quest.wscript");
    editor.docs[0].dirty = true;
    editor.navigate(Navigation::Script(140))?;
    assert_eq!(editor.docs[1].name, "00140other.scr");
    editor.navigate(Navigation::Script(14))?;
    assert_eq!(editor.active, 0);
    assert!(editor.docs[0].dirty);
    assert!(editor.status.ends_with("00014quest.wscript"));
    editor.navigate(Navigation::Dialogue(14))?;
    editor.navigate(Navigation::Dialogue(14))?;
    assert_eq!(editor.docs[2].name, "00014.wdlg");
    editor.navigate(Navigation::Script(9999))?;
    editor.navigate(Navigation::Script(9999))?;
    assert_eq!(editor.docs.len(), 4);
    assert_eq!(editor.docs[3].name, "09999.wscript");
    assert!(editor.docs[3].dirty);
    frame(&mut editor, &egui::Context::default(), &[])?;
    assert!(!scr.join("09999.wscript").exists());
    Ok(())
}
