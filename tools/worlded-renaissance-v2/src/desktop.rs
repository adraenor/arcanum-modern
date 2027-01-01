//! Windows front end. WorldEd.exe is a data file, never an executable dependency.
use crate::{
    assets::Assets,
    map::{self, Jump, Map, MapInfo},
    palette,
    render::{self, View},
};
use anyhow::{ensure, Context, Result};
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    env, fs,
    mem::size_of,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{
        LibraryLoader::*,
        SystemServices::{SS_NOTIFY, SS_OWNERDRAW},
    },
    UI::{
        Controls::{Dialogs::*, *},
        Input::KeyboardAndMouse::*,
        WindowsAndMessaging::*,
    },
};
#[path = "forms.rs"]
mod forms;
#[path = "renaissance.rs"]
mod renaissance;

#[path = "batch_dialog.rs"]
mod batch_dialog;
#[path = "inv_dialog.rs"]
mod inv_dialog;
#[path = "light_dialog.rs"]
mod light_dialog;
#[path = "navigation.rs"]
mod navigation;
#[path = "picker.rs"]
mod picker;
#[path = "properties.rs"]
mod properties;
#[path = "terrain.rs"]
mod terrain;

const TOOLS: [i32; 12] = [
    1110, 1109, 1111, 1105, 1106, 1107, 1108, 1112, 1113, 1114, 1115, 1116,
];
const CHOOSE_MODULE: u32 = WM_APP + 1;
const PALETTE: u32 = WM_APP + 2;
const PALETTE_STEP: u32 = WM_APP + 3;
const MINIMAP_POINT: u32 = WM_APP + 4;

fn write_log(path: &Path, line: &str) -> std::io::Result<()> {
    use std::io::Write;
    if path.is_symlink() {
        return Ok(());
    }
    let full = path
        .metadata()
        .is_ok_and(|f| f.len().saturating_add(line.len() as u64) > 64 * 1024);
    let mut f = fs::OpenOptions::new()
        .create(true)
        .write(full)
        .append(!full)
        .truncate(full)
        .open(path)?;
    f.write_all(line.as_bytes())
}
fn proto_log(line: String) {
    let _ = write_log(
        &env::temp_dir().join("worlded-renaissance-v2-prototypes.log"),
        &line,
    );
}
fn ground_log(line: String) {
    let _ = write_log(
        &env::temp_dir().join("worlded-renaissance-v2-ground.log"),
        &line,
    );
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn resource(n: u16) -> *const u16 {
    n as usize as _
}
fn message(owner: HWND, msg: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(owner, wide(msg).as_ptr(), wide(TITLE).as_ptr(), flags) }
}
fn label(hwnd: HWND, id: i32, value: &str) {
    unsafe {
        SetDlgItemTextW(hwnd, id, wide(value).as_ptr());
    }
}
fn field(hwnd: HWND, id: i32) -> String {
    let mut buf = [0; 512];
    let len = unsafe { GetDlgItemTextW(hwnd, id, buf.as_mut_ptr(), buf.len() as i32) };
    String::from_utf16_lossy(&buf[..len as usize])
}
fn send(hwnd: HWND, id: i32, msg: u32, w: usize, l: isize) -> isize {
    unsafe { SendDlgItemMessageW(hwnd, id, msg, w, l) }
}
fn enable(hwnd: HWND, id: i32, on: bool) {
    unsafe {
        EnableWindow(GetDlgItem(hwnd, id), on as i32);
    }
}
fn combo(hwnd: HWND, id: i32, items: &[(u32, String)], current: usize) {
    // The PE templates only reserve the height of the text field. The
    // dialog controllers extend the dropdown after creation (00407ad0).
    unsafe {
        let control = GetDlgItem(hwnd, id);
        let mut r = RECT::default();
        GetWindowRect(control, &mut r);
        SetWindowPos(
            control,
            null_mut(),
            0,
            0,
            r.right - r.left,
            (r.bottom - r.top) + if id == 1100 { 232 } else { 100 },
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
    }
    send(hwnd, id, CB_RESETCONTENT, 0, 0);
    // CBS_SORT changes the row order as each string is inserted. Keep the
    // original index as item data, just like the native dialog procedures.
    for (index, (_, s)) in items.iter().enumerate() {
        let row = send(hwnd, id, CB_ADDSTRING, 0, wide(s).as_ptr() as _);
        if row >= 0 {
            send(hwnd, id, CB_SETITEMDATA, row as usize, index as _);
        }
    }
    let row = (0..items.len())
        .find(|&i| send(hwnd, id, CB_GETITEMDATA, i, 0) as usize == current)
        .unwrap_or(0);
    send(hwnd, id, CB_SETCURSEL, row, 0);
}
fn choice(hwnd: HWND, id: i32) -> usize {
    let row = send(hwnd, id, CB_GETCURSEL, 0, 0);
    if row < 0 {
        return usize::MAX;
    }
    send(hwnd, id, CB_GETITEMDATA, row as usize, 0) as usize
}
fn rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    unsafe {
        GetClientRect(hwnd, &mut r);
    }
    r
}
fn invalidate(hwnd: HWND) {
    unsafe {
        InvalidateRect(hwnd, null(), 0);
    }
}

// .data addresses in the supplied PE32 have identical RVA and raw offsets.
// Pin the image before using either the resource numbers or the string table.
struct Reference {
    bytes: Vec<u8>,
    module: HMODULE,
}
impl Reference {
    fn load(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).with_context(|| path.display().to_string())?;
        ensure!(
            format!("{:x}", Sha256::digest(&bytes)) == crate::REFERENCE_SHA,
            "WorldEd.exe 1.0.7.4 required"
        );
        let file: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
        let module = unsafe {
            LoadLibraryExW(
                file.as_ptr(),
                null_mut(),
                LOAD_LIBRARY_AS_DATAFILE_EXCLUSIVE | LOAD_LIBRARY_AS_IMAGE_RESOURCE,
            )
        };
        ensure!(!module.is_null(), "{}", std::io::Error::last_os_error());
        Ok(Self { bytes, module })
    }
    fn text(&self, offset: usize) -> String {
        let raw = self.bytes[offset..].split(|b| *b == 0).next().unwrap();
        encoding_rs::WINDOWS_1252.decode(raw).0.into_owned()
    }
    // The two parallel arrays in FUN_00416d60 map all 46 MES commands.
    fn edit_path(&self, id: u32) -> Option<String> {
        (0..46)
            .find(|i| self.word(0x177508 + 4 * i) == id)
            .map(|i| self.text(self.word(0x1775c0 + 4 * i) as usize - 0x400000))
    }
    fn word(&self, offset: usize) -> u32 {
        u32::from_le_bytes(self.bytes[offset..offset + 4].try_into().unwrap())
    }
    fn proto_title(&self, kind: u32) -> String {
        let label = self.word(0x176e70 + kind as usize * 4);
        self.text(0x177088)
            .replace("%s", &self.text(label as usize - 0x400000))
    }
    fn tool(&self, tab: usize, index: usize) -> Option<usize> {
        let n = self.word(0x1762d0 + 56 * tab + 4 * index) as usize;
        (n < 26).then_some(n)
    }
}
impl Drop for Reference {
    fn drop(&mut self) {
        unsafe {
            FreeLibrary(self.module);
        }
    }
}

use crate::document::Move;
use crate::document::{Document, ScriptData, TITLE};
#[derive(Clone, Copy, Default)]
struct Brush {
    category: u32,
    prototype: u32,
    appearance: Option<u32>,
}

struct Editor {
    reference: Reference,
    hwnd: HWND,
    panel: HWND,
    save_button: HWND,
    doc: Document,
    house: bool,
    tab: usize,
    tool: usize,
    slots: [usize; 5],
    brushes: [Brush; 26],
    gold: i32,
    light_color: u32,
    choices: Vec<(u32, String)>,
    variants: Vec<(u32, String)>,
    variant: usize,
    prototypes: Vec<palette::Proto>,
    proto_ids: Vec<u32>,
    hour: i32,
    searches: batch_dialog::Searches,
    actions: properties::Actions,
    build_start: Option<(i32, i32)>,
    scroll: i32,
    motion: navigation::Motion,
    moving: Option<Move>,
    drag: Option<(i32, i32, i32, i32)>,
    brush: Option<bool>,
    last: Option<(i32, i32)>,
    bitmaps: Vec<HBITMAP>,
    launch_map: Option<String>,
    terrain: terrain::TerrainWindow,
}
thread_local! {static EDITOR:RefCell<Option<Editor>>=const{RefCell::new(None)};}
impl Editor {
    fn new(
        reference: Reference,
        doc: Document,
        hwnd: HWND,
        panel: HWND,
        save_button: HWND,
        bitmaps: Vec<HBITMAP>,
        launch_map: Option<String>,
    ) -> Self {
        Self {
            reference,
            doc,
            house: false,
            hwnd,
            panel,
            save_button,
            tab: 0,
            tool: 0,
            slots: [0; 5],
            brushes: [Brush::default(); 26],
            gold: 50,
            light_color: 0xffffff,
            choices: Vec::new(),
            variants: Vec::new(),
            variant: 0,
            prototypes: Vec::new(),
            proto_ids: Vec::new(),
            hour: 12,
            searches: Default::default(),
            actions: Default::default(),
            build_start: None,
            scroll: 3,
            motion: Default::default(),
            moving: None,
            drag: None,
            brush: None,
            last: None,
            bitmaps,
            launch_map,
            terrain: Default::default(),
        }
    }

    fn width(&self) -> i32 {
        rect(self.panel).right
    }
    fn refresh(&self) {
        let doc = &self.doc;
        let mut title = TITLE.to_owned();
        if !doc.module.is_empty() {
            let marker = if doc.map.as_ref().is_some_and(Map::dirty) {
                "*"
            } else {
                ""
            };
            title.push_str(&format!(
                " - [{} : {}{marker}]",
                if self.house {
                    "Edwin Harrow"
                } else {
                    &doc.module
                },
                doc.map.as_ref().map_or("untitled", |m| &m.info.name)
            ));
        }
        unsafe {
            SetWindowTextW(self.hwnd, wide(&title).as_ptr());
            let menu = GetMenu(self.hwnd);
            let active = doc.map.is_some();
            for ix in 0..46 {
                EnableMenuItem(
                    menu,
                    self.reference.word(0x177508 + 4 * ix),
                    if doc.module.is_empty() || doc.campaign() {
                        MF_GRAYED
                    } else {
                        MF_ENABLED
                    },
                );
            }
            for id in [
                40003, 40004, 40005, 40006, 40007, 40029, 40030, 40175, 40044, 40150, 40158, 40164,
                40156, 40133, 40167, 40172, 40168, 40181, 40182, 40191, 40192, 40194, 40195, 40196,
                40197, 40198, 40200, 40201, 40202, 40203, 40204, 40205, 40206,
            ] {
                let on = match id {
                    40003 => !doc.module.is_empty() && !doc.campaign(),
                    40006 if doc.campaign() => false,
                    40004 => !doc.module.is_empty(),
                    40133
                    | 40167
                    | 40172
                    | 40156
                    | 40181
                    | 40182
                    | 40191
                    | 40192
                    | 40194
                    | 40202..=40206
                        if doc.campaign() =>
                    {
                        false
                    }
                    40007 => active && !doc.untitled,
                    40150 => active && !doc.view.top_down,
                    40044 | 40029 | 40030 => active && doc.view.top_down,
                    _ => active,
                };
                EnableMenuItem(menu, id, if on { MF_ENABLED } else { MF_GRAYED });
            }
            let v = &doc.view;
            for (id, checked) in [
                (40034, v.tiles),
                (40035, v.roofs),
                (40036, v.scenery),
                (40037, v.portals),
                (40038, v.walls),
                (40039, v.items),
                (40041, v.critters),
                (40162, v.jumps),
                (40163, v.scripts),
                (40164, v.waypoints),
                (40173, v.blockers),
                (40150, v.game_window),
                (40199, v.crosshair),
                (40044, v.sectors),
                (40080, v.ambient),
            ] {
                CheckMenuItem(menu, id, if checked { MF_CHECKED } else { MF_UNCHECKED });
            }
            CheckMenuRadioItem(menu, 40046, 40049, 40046 + self.scroll as u32, MF_BYCOMMAND);
            CheckRadioButton(self.panel, 1012, 1013, 1012 + v.top_down as i32);
            EnableWindow(
                self.save_button,
                (doc.module.is_empty() || doc.map.as_ref().is_some_and(Map::dirty)) as i32,
            );
            enable(self.panel, 1014, active);
            self.terrain.update(doc.map.as_ref());
        }
        invalidate(self.hwnd);
    }
    fn switch_tab(&mut self, tab: usize) {
        self.tab = tab;
        for (index, id) in TOOLS.into_iter().enumerate() {
            let tool = self.reference.tool(tab, index);
            send(
                self.panel,
                id,
                BM_SETIMAGE,
                IMAGE_BITMAP as _,
                tool.map_or(0, |t| self.bitmaps[t] as _),
            );
            enable(self.panel, id, tool.is_some());
        }
        self.switch_tool(self.slots[tab]);
    }
    fn switch_tool(&mut self, index: usize) {
        let Some(tool) = self.reference.tool(self.tab, index) else {
            return;
        };
        self.slots[self.tab] = index;
        self.tool = tool;
        for (i, id) in TOOLS.into_iter().enumerate() {
            send(self.panel, id, BM_SETCHECK, (i == index) as _, 0);
        }
        let a = &mut self.doc.assets;
        if (palette::tool_kind(tool).is_some() || tool == 4) && self.prototypes.is_empty() {
            self.prototypes = palette::objects(a);
        }
        self.choices = palette::categories(a, tool);
        let remembered = self.brushes[tool].category;
        // Keep the user's choice across tool changes. Initially show the
        // unassigned group when populated, or the first sorted row.
        let ix = self
            .choices
            .iter()
            .position(|(id, _)| *id == remembered)
            .or_else(|| {
                self.choices.iter().position(|(id, _)| {
                    id % 1000 == 0 && self.prototypes.iter().any(|p| p.category_id == *id)
                })
            })
            .unwrap_or(usize::MAX);
        combo(self.panel, 1100, &self.choices, ix);
        enable(self.panel, 1100, !self.choices.is_empty());
        let arrows = matches!(tool, 4 | 12);
        label(
            self.panel,
            1025,
            &self
                .reference
                .text(if arrows { 0x1767e0 } else { 0x1767ec }),
        );
        label(
            self.panel,
            1026,
            &self
                .reference
                .text(if arrows { 0x1767d8 } else { 0x176710 }),
        );
        enable(self.panel, 1026, arrows);
        self.choose();
    }
    fn choose(&mut self) {
        let ix = choice(self.panel, 1100);
        self.variant = 0;
        self.variants.clear();
        self.proto_ids.clear();
        if self.tool == 1 {
            self.variants = self.doc.ground.choices.clone();
            self.variant = self.doc.ground.selected;
        } else if let Some(kind) = palette::tool_kind(self.tool) {
            let category = if kind == 8 {
                8001
            } else {
                self.choices.get(ix).map_or(u32::MAX, |v| v.0)
            };
            let start = std::time::Instant::now();
            let brush = &mut self.brushes[self.tool];
            if brush.category != category {
                *brush = Brush {
                    category,
                    ..Default::default()
                };
            }
            for p in palette::group(&self.prototypes, kind, category) {
                if p.id == brush.prototype {
                    self.variant = self.variants.len();
                }
                self.variants.push((
                    p.preview,
                    if p.name.is_empty() {
                        p.category.clone()
                    } else {
                        p.name.clone()
                    },
                ));
                self.proto_ids.push(p.id);
            }
            if self.proto_ids.get(self.variant) != Some(&brush.prototype) {
                brush.prototype = self
                    .proto_ids
                    .get(self.variant)
                    .copied()
                    .unwrap_or_default();
                brush.appearance = None;
            }
            proto_log(format!("kind={kind} category={category} categories={} prototypes={} matches={} duration_us={}\n",self.choices.len(),self.prototypes.len(),self.proto_ids.len(),start.elapsed().as_micros()));
        } else {
            self.variants = palette::art_choices(&mut self.doc.assets, self.tool);
            if let Some(art) = self.brushes[self.tool].appearance {
                self.variant = self
                    .variants
                    .iter()
                    .position(|v| v.0 == art)
                    .unwrap_or_default();
            }
        }
        enable(
            self.panel,
            1026,
            matches!(self.tool, 4 | 6 | 12) && !self.variants.is_empty()
                || (!self.proto_ids.is_empty() && self.tool != 24),
        );
        enable(
            self.panel,
            1025,
            self.tool != 19
                && (!self.variants.is_empty() || palette::tool_kind(self.tool).is_some()),
        );
        self.preview();
    }
    fn preview(&mut self) {
        label(
            self.panel,
            1024,
            self.variants.get(self.variant).map_or("", |p| &p.1),
        );
        unsafe {
            invalidate(GetDlgItem(self.panel, 1010));
        }
    }
    fn browse(&mut self, cmd: u32) -> Result<()> {
        if palette::tool_kind(self.tool).is_some() {
            if cmd == 1025 {
                if let Some(i) = self.picker(&self.variants.clone(), self.variant)? {
                    self.variant = i;
                    let brush = &mut self.brushes[self.tool];
                    brush.prototype = self.proto_ids[i];
                    brush.appearance = None;
                }
            }
        } else if self.tool == 1 {
            if cmd == 1025 {
                if let Some(index) = self.ground_picker()? {
                    self.variant = index;
                    self.doc.ground.selected = index;
                }
            }
        } else if self.tool == 6 && cmd == 1025 {
            if let Some(index) = self.art_picker(self.hwnd, Some(&self.variants.clone()))? {
                self.variant = index;
                self.brushes[self.tool].appearance = Some(self.variants[index].0);
            }
        } else if matches!(self.tool, 4 | 12) && matches!(cmd, 1025 | 1026) {
            self.step_art(cmd == 1026, false);
            return Ok(());
        }
        self.preview();
        Ok(())
    }
    fn step_art(&mut self, forward: bool, fast: bool) {
        if let Some(next) =
            palette::step_art(self.tool, &self.variants, self.variant, forward, fast)
        {
            self.variant = next;
            self.brushes[self.tool].appearance = Some(self.variants[next].0);
            self.preview();
        }
    }
    fn save(&mut self, as_new: bool) -> Result<bool> {
        if self.doc.campaign() {
            let output = if self.house {
                self.export_house()?
            } else {
                crate::document::export_update(&mut self.doc)?
            };
            if let Some(folder) = output {
                message(
                    self.hwnd,
                    &format!(
                        "Exported {}. The original map is unchanged.",
                        folder.display()
                    ),
                    MB_OK,
                );
                return Ok(true);
            }
            return Ok(false);
        }
        let mut dest = None;
        if self.doc.untitled || as_new {
            let Some((name, _, _)) = self.pick_name(40006)? else {
                return Ok(false);
            };
            dest = Some(name);
        }
        self.doc.save(dest.as_deref())?;
        self.refresh();
        Ok(true)
    }
    fn leave(&mut self) -> Result<bool> {
        if self.doc.map.as_ref().is_some_and(Map::has_edits) {
            self.ask_to_save()
        } else {
            Ok(true)
        }
    }
    fn ask_to_save(&mut self) -> Result<bool> {
        let map = self.doc.map.as_ref().context("No map")?;
        match message(
            self.hwnd,
            &self.reference.text(0x178260).replace("%s", &map.info.name),
            MB_YESNOCANCEL | MB_ICONQUESTION,
        ) {
            IDYES => self.save(false),
            IDNO => Ok(true),
            _ => Ok(false),
        }
    }
    fn finish_module(&mut self) -> Result<bool> {
        if !self.leave()? {
            return Ok(false);
        }
        let d = &mut self.doc;
        if !d.pending_pack {
            return Ok(true);
        }
        let base = d.root.join("modules");
        if matches!(
            d.module.to_lowercase().as_str(),
            "arcanum" | "vormantown" | "vormantown (français)"
        ) || (0..10).any(|i| base.join(format!("{}.patch{i}", d.module)).exists())
        {
            return Ok(true);
        }
        if map::registry::start_map(&mut d.assets)?.is_none() {
            message(self.hwnd, &self.reference.text(0x179478), MB_ICONWARNING);
            return Ok(true);
        }
        let replace = base.join(format!("{}.dat", d.module)).try_exists()?;
        if replace
            && message(
                self.hwnd,
                &self.reference.text(0x17936c),
                MB_OKCANCEL | MB_ICONWARNING,
            ) != IDOK
        {
            return Ok(true);
        }
        match Assets::pack_module(&d.root, &d.module, replace) {
            Ok(bytes) => {
                d.pending_pack = false;
                let archive = self.reference.text(0x17930c).replace("%s", &d.module);
                let body = self
                    .reference
                    .text(0x19fde8)
                    .replace("%s", &archive)
                    .replace("%u", &bytes.to_string());
                unsafe {
                    MessageBoxW(
                        self.hwnd,
                        wide(&body).as_ptr(),
                        wide(&self.reference.text(0x1792e0)).as_ptr(),
                        MB_OK,
                    );
                }
                Ok(true)
            }
            Err(err) => {
                let text = format!("{}\n{err:#}", self.reference.text(0x1792a8));
                Ok(message(self.hwnd, &text, MB_ICONWARNING | MB_RETRYCANCEL) == IDCANCEL)
            }
        }
    }
    fn switch_document(&mut self, doc: Document) {
        self.doc = doc;
        self.house = false;
        self.searches = Default::default();
        self.actions = Default::default();
        self.hour = 12;
        self.motion = Default::default();
        self.moving = None;
        self.drag = None;
        self.brush = None;
        self.build_start = None;
        self.last = None;
        self.prototypes.clear();
        self.brushes.fill(Brush::default());
        self.gold = 50;
        self.light_color = 0xffffff;
        self.switch_tab(self.tab);
    }
    fn open_campaign(&mut self, house: bool) -> Result<()> {
        let next = Document::open_campaign(&self.doc.root, house)?;
        self.launch_map = None;
        self.switch_document(next);
        self.house = house;
        self.mode_labels();
        self.refresh();
        Ok(())
    }
    fn open_module(&mut self) -> Result<()> {
        let Some((name, multiplayer, mode)) = self.pick_name(40179)? else {
            if self.doc.module.is_empty() {
                unsafe {
                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                }
            }
            return Ok(());
        };
        if !self.doc.module.is_empty() && !self.finish_module()? {
            return Ok(());
        }
        if mode != 0 || name.eq_ignore_ascii_case("Arcanum") {
            return self.open_campaign(mode == 41002);
        }
        let dir = self.doc.root.join("modules").join(&name);
        if !dir.is_dir()
            && !self
                .doc
                .root
                .join("modules")
                .join(format!("{name}.dat"))
                .is_file()
        {
            if message(
                self.hwnd,
                &self.reference.text(0x178ce0).replace("%s", &name),
                MB_YESNO,
            ) != IDYES
            {
                return Ok(());
            }
            let tag = multiplayer.then(|| self.reference.text(0x178bec));
            Assets::open(&self.doc.root, "")?.create_module(&dir, tag.as_deref())?;
        }
        let mut next = Document::open(&self.doc.root, &name)?;
        if let Some(name) = self.launch_map.take() {
            next.load(&name)?;
        } else {
            next.blank()?;
        }
        self.switch_document(next);
        self.mode_labels();
        self.refresh();
        Ok(())
    }
}

impl Editor {
    fn external_editor(&mut self, id: u32) -> Result<()> {
        use std::{io::Write, process::Command};
        use windows_sys::Win32::UI::Shell::FindExecutableW;
        let d = &mut self.doc;
        ensure!(!d.module.is_empty(), "Missing module");
        let dir = d.root.join("modules").join(&d.module);
        if id == 40265 {
            if crate::document::script_editor().is_file() {
                return d.launch_scripts();
            }
            let program = d
                .root
                .ancestors()
                .map(|p| p.join("ScrMaker.exe"))
                .find(|p| p.is_file())
                .context("ScrMaker.exe")?;
            fs::create_dir_all(dir.join("scr"))?;
            Command::new(program)
                .current_dir(&d.root)
                .arg(dir.join("scr"))
                .spawn()?;
            return Ok(());
        }
        ensure!(!d.campaign(), "Campaign resources are read-only");
        let relative = self.reference.edit_path(id).context("Unknown command")?;
        let path = dir.join(&relative);
        if !path.try_exists()? {
            let bytes = if d.assets.contains(&relative) {
                d.assets.read(&relative)?
            } else {
                Vec::new()
            };
            fs::create_dir_all(path.parent().unwrap())?;
            fs::File::create_new(&path)?.write_all(&bytes)?;
        }
        let mut exe = [0u16; 260];
        let name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        ensure!(name.len() < 260, "Path too long");
        let result = unsafe { FindExecutableW(name.as_ptr(), null(), exe.as_mut_ptr()) };
        ensure!(
            result as usize > 32,
            "{}",
            self.reference
                .text(0x179870)
                .replace("%s", &path.display().to_string())
        );
        let len = exe
            .iter()
            .position(|&n| n == 0)
            .context("Invalid editor path")?;
        Command::new(String::from_utf16(&exe[..len])?)
            .arg(path)
            .spawn()?;
        Ok(())
    }
    fn command(&mut self, cmd: u32, notification: u32) -> Result<()> {
        if matches!(cmd, 41001 | 41002) {
            if self.finish_module()? {
                self.open_campaign(cmd == 41002)?;
            }
            return Ok(());
        }
        if self.doc.campaign()
            && matches!(
                cmd,
                40003
                    | 40133
                    | 40167
                    | 40172
                    | 40156
                    | 40181
                    | 40182
                    | 40191
                    | 40192
                    | 40194
                    | 40202..=40206
            )
        {
            anyhow::bail!("Campaign resources are read-only");
        }
        if matches!(cmd, 40003 | 40004 | 40007) {
            self.actions = Default::default();
        }
        if cmd == 40265 || self.reference.edit_path(cmd).is_some() {
            return self.external_editor(cmd);
        }
        let d = &mut self.doc;
        let v = &mut d.view;
        match cmd {
            40001 => self.about()?,
            40002 => unsafe {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            },
            40003 => {
                if self.leave()? {
                    self.new_map()?
                }
            }
            40004 => {
                if self.leave()? {
                    while let Some((name, _, action)) = self.pick_name(cmd)? {
                        if action != 1109 {
                            self.doc.load(&name)?;
                            break;
                        }
                        if let Err(e) = self.doc.delete_map(&name) {
                            message(self.hwnd, &e.to_string(), MB_ICONERROR);
                        }
                    }
                }
            }
            9001 | 40005 | 40006 if d.map.is_some() => {
                self.save(cmd == 40006)?;
            }
            40007 if !d.untitled => {
                if let Some(map) = &d.map {
                    let name = map.info.name.clone();
                    if message(
                        self.hwnd,
                        &self.reference.text(0x17851c).replace("%s", &name),
                        MB_YESNO,
                    ) == IDYES
                    {
                        d.load(&name)?;
                    }
                }
            }
            40179 => self.open_module()?,
            40180 if !d.module.is_empty() => {
                self.finish_module()?;
            }
            40175 => self.export()?,
            40181 if d.map.is_some() => self.townmaps(None)?,
            40046..=40049 => self.scroll = cmd as i32 - 40046,
            40029 | 40030 if v.top_down => {
                v.zoom = (v.zoom + if cmd == 40029 { 2 } else { -2 }).clamp(12, 64)
            }
            40034 => v.tiles = !v.tiles,
            40035 => v.roofs = !v.roofs,
            40036 => v.scenery = !v.scenery,
            40037 => v.portals = !v.portals,
            40038 => v.walls = !v.walls,
            40039 => v.items = !v.items,
            40041 => v.critters = !v.critters,
            40044 => v.sectors = !v.sectors,
            40080 => v.ambient = !v.ambient,
            40081 | 40082 => self.tint(cmd == 40081),
            40158 => self.sector_menu(cmd, 0, 0)?,
            40150 => v.game_window = !v.game_window,
            40199 => v.crosshair = !v.crosshair,
            40162 => v.jumps = !v.jumps,
            40164 => v.waypoints = !v.waypoints,
            40133 | 40172 | 40167 if d.map.is_some() => {
                let m = d.map.as_mut().unwrap();
                let (title, text) =
                    map::batch::inventory_report(m, &mut d.assets, cmd, &self.reference.bytes)?;
                unsafe {
                    MessageBoxW(
                        self.hwnd,
                        wide(&text).as_ptr(),
                        wide(&title).as_ptr(),
                        MB_OK,
                    );
                }
            }
            40156 | 40168 | 40182 | 40191 | 40192 | 40194..=40198 | 40200..=40206
                if d.map.is_some() =>
            {
                self.batch_command(cmd)?
            }
            40163 => v.scripts = !v.scripts,
            40173 => v.blockers = !v.blockers,
            1014 => unsafe { self.open_terrain()? },
            1012 | 1013 => {
                v.top_down = cmd == 1013;
                v.shift = (0, 0);
            }
            1074 => d.center(
                field(self.panel, 1072).parse()?,
                field(self.panel, 1073).parse()?,
            ),
            1100 if notification == CBN_SELCHANGE => {
                self.choose();
                return Ok(());
            }
            1024 if !self.proto_ids.is_empty() && self.tool != 19 => self.edit_prototype()?,
            1026 if self.tool == 19 => self.gold_picker()?,
            1026 if self.tool == 6 => {
                light_dialog::choose_color(self.hwnd, &mut self.light_color);
                self.preview();
            }
            1026 if !self.proto_ids.is_empty() => self.edit_appearance()?,
            1025 if palette::tool_kind(self.tool).is_some() && self.tool != 19 => {
                self.browse(cmd)?
            }
            1025 | 1026 | 1010 if !self.variants.is_empty() => {
                self.browse(cmd)?;
            }
            _ => {
                if let Some(i) = TOOLS.iter().position(|&id| id == cmd as i32) {
                    self.switch_tool(i);
                }
                return Ok(());
            }
        }
        self.refresh();
        Ok(())
    }

    fn begin_placement(&mut self, buttons: usize) -> Result<Option<map::Placement>> {
        let Some((art, _)) = self.variants.get(self.variant) else {
            return Ok(None);
        };
        if self.tool == 6 {
            return Ok(Some(map::Placement::Light(map::lighting::Light {
                art: *art,
                color: self.light_color,
                flags: if buttons & 4 != 0 { 2 } else { 0 },
                ..Default::default()
            })));
        }
        let Some(id) = self.proto_ids.get(self.variant) else {
            return Ok(None);
        };
        let p = self
            .prototypes
            .iter()
            .find(|p| p.id == *id)
            .context("Unknown prototype")?;
        let d = &mut self.doc;
        d.map
            .as_mut()
            .context("missing map")?
            .prototype_brush(
                &mut d.assets,
                p,
                self.brushes[self.tool].appearance,
                self.gold,
            )
            .map(Some)
    }

    fn paint_at(&mut self, x: i32, y: i32, first: bool, buttons: usize) -> Result<()> {
        let single = buttons & 8 != 0;
        if !first && self.last == Some((x, y)) {
            return Ok(());
        }
        let d = &mut self.doc;
        let Some(m) = &mut d.map else { return Ok(()) };
        if !(0..m.width).contains(&x) || !(0..m.height).contains(&y) {
            return Ok(());
        }
        self.last = Some((x, y));
        let a = &mut d.assets;
        match self.tool {
            0 => {
                if first {
                    d.center(x, y);
                }
            }
            25 => {
                if first {
                    self.brush = Some(!m.blocked(a, x, y));
                }
                if let Some(on) = self.brush {
                    m.set_blocked(a, x, y, on)?;
                }
            }
            1 => {
                let start = std::time::Instant::now();
                let outcome = d.ground.paint(m, a, (x, y), single);
                if first || outcome.is_err() {
                    ground_log(format!(
                        "paint single={single} ok={} tiles={} duration_us={}\n",
                        outcome.is_ok(),
                        outcome.as_ref().copied().unwrap_or_default(),
                        start.elapsed().as_micros()
                    ));
                }
                outcome?;
            }
            _ => {}
        }
        self.refresh();
        Ok(())
    }
    unsafe fn context(
        &mut self,
        x: i32,
        y: i32,
        light: Option<map::lighting::Light>,
    ) -> Result<()> {
        let d = &mut self.doc;
        let Some(m) = &mut d.map else { return Ok(()) };
        if x < 0 || y < 0 || x >= m.width || y >= m.height {
            return Ok(());
        }
        if let Some(obj) = m
            .selected
            .and_then(|_| m.hit(&mut d.assets, x, y))
            .filter(|o| o.kind != 15)
        {
            return self.object_menu(x, y, obj.kind);
        }
        let kind = if light.is_some() {
            156
        } else if m.has_jump(x, y) {
            148
        } else if m.has_script(&mut d.assets, x, y) {
            d.last_script = ScriptData::read(m, &mut d.assets, x, y);
            166
        } else {
            151
        };
        let menu = LoadMenuW(self.reference.module, resource(kind));
        ensure!(!menu.is_null(), "Missing menu");
        let popup = GetSubMenu(menu, 0);

        if kind == 151 && d.module.eq_ignore_ascii_case("Arcanum") {
            EnableMenuItem(popup, 40184, MF_BYCOMMAND | MF_GRAYED);
        }
        if kind == 151 && m.blocked_on_world_map(x, y) {
            CheckMenuItem(popup, 40176, MF_CHECKED);
        }
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let id = TrackPopupMenu(popup, TPM_RETURNCMD, p.x, p.y, 0, self.hwnd, null());
        DestroyMenu(menu);
        match id {
            40155 | 40159 | 40160 | 40161 | 40171 | 40176 => self.sector_menu(id as u32, x, y)?,
            40147 => self.fill(x, y)?,
            40184
                if MessageBoxW(
                    self.hwnd,
                    wide(&self.reference.text(0x17918c)).as_ptr(),
                    wide(&self.reference.text(0x179218)).as_ptr(),
                    MB_YESNO | MB_ICONWARNING,
                ) == IDYES =>
            {
                m.reset_sector(&mut d.assets, x, y)?;
            }
            40129 => {
                d.remembered = Some(Jump {
                    map: if m.info.id == 0 { -1 } else { m.info.id },
                    x,
                    y,
                    flags: 0,
                })
            }
            40174 => m.set_start(x, y)?,
            40099 | 40091 if kind == 156 => {
                self.edit_light(light.context("Missing light")?, id == 40091)?
            }
            40099 if kind == 148 => self.jump(x, y, false)?,
            40099 => self.script(x, y)?,
            40091 if kind == 148 => m.set_jump(x, y, None)?,
            40091 => m.set_script(&mut d.assets, x, y, None)?,
            _ => {}
        }
        self.refresh();
        Ok(())
    }
    unsafe fn mouse(&mut self, msg: u32, w: usize, l: isize) -> Result<()> {
        let px = l as i16 as i32 - self.width();
        let py = (l >> 16) as i16 as i32;
        let d = &mut self.doc;
        if d.map.is_none() {
            return Ok(());
        }
        use map::drag::Selection;
        let ground = d.view.pick(px, py);
        let on_map =
            |m: &Map, (x, y): (i32, i32)| (0..m.width).contains(&x) && (0..m.height).contains(&y);
        let in_view = px >= 0 && py >= 0 && px < d.view.width as i32 && py < d.view.height as i32;
        if msg == WM_MOUSEMOVE && in_view && on_map(d.map.as_ref().unwrap(), ground) {
            // 00411670 -> 00405220. Location tracks the mouse on the main map.
            if d.view.hover != Some(ground) {
                label(self.panel, 1072, &ground.0.to_string());
                label(self.panel, 1073, &ground.1.to_string());
            }
        }
        if d.map.as_ref().unwrap().patrols.placing() {
            match msg {
                WM_LBUTTONDOWN => return Ok(()),
                WM_LBUTTONUP => {
                    if in_view {
                        d.map
                            .as_mut()
                            .unwrap()
                            .append_waypoint(&mut d.assets, ground)?;
                        self.refresh();
                    }
                    return Ok(());
                }
                WM_RBUTTONUP => {
                    let valid = d.map.as_mut().unwrap().finish_patrol(&mut d.assets)?;
                    self.refresh();
                    if !valid {
                        MessageBoxW(
                            self.hwnd,
                            wide("Waypoints Invalid").as_ptr(),
                            wide("Warning").as_ptr(),
                            MB_OK | MB_ICONWARNING,
                        );
                    }
                    return Ok(());
                }
                _ => {}
            }
        }
        // A newly placed jump or script is edited on mouse-up (0040FE50).
        if msg == WM_LBUTTONDOWN && matches!(self.tool, 16 | 21) {
            if d.view.top_down || !in_view || !on_map(d.map.as_ref().unwrap(), ground) {
                return Ok(());
            }
            d.view.preview = Some(if self.tool == 16 {
                Selection::Jump(ground)
            } else {
                Selection::Script(ground)
            });
            SetFocus(self.hwnd);
            SetCapture(self.hwnd);
        }
        if self.moving.is_none() {
            if let Some(marker @ (Selection::Jump(_) | Selection::Script(_))) = d.view.preview {
                if in_view && on_map(d.map.as_ref().unwrap(), ground) {
                    d.view.preview = Some(marker.at(ground, (0, 0)));
                    d.view.hover = Some(ground);
                }
                invalidate(self.hwnd);
                match msg {
                    WM_LBUTTONUP => {
                        let (x, y) = d.view.preview.take().unwrap().location();
                        ReleaseCapture();
                        if matches!(marker, Selection::Jump(_)) {
                            self.jump(x, y, true)?;
                        } else {
                            // 0040E720 places the remembered script before the
                            // editor opens. Cancel keeps that placement.
                            d.last_script
                                .apply(d.map.as_mut().unwrap(), &mut d.assets, x, y)?;
                            self.script(x, y)?;
                        }
                        self.refresh();
                    }
                    WM_CAPTURECHANGED => d.view.preview = None,
                    WM_RBUTTONUP => {
                        d.view.preview = None;
                        ReleaseCapture();
                    }
                    _ => {}
                }
                return Ok(());
            }
        }
        // 00401360/00401440 measure from the center of the 80x40 diamond.
        // Keep a preview during capture and serialize only the final position.
        if msg == WM_LBUTTONDOWN && (self.tool == 6 || palette::tool_kind(self.tool).is_some()) {
            let (x, y) = ground;
            let m = d.map.as_ref().unwrap();
            if d.view.top_down || !in_view || !on_map(m, (x, y)) {
                return Ok(());
            }
            self.doc.view.placement = self.begin_placement(w)?;
            if self.doc.view.placement.is_none() {
                return Ok(());
            }
            SetFocus(self.hwnd);
            SetCapture(self.hwnd);
        }
        let d = &mut self.doc;
        if let Some(mut pending) = d.view.placement {
            let (x, y) = ground;
            let m = d.map.as_mut().unwrap();
            if matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE)
                && in_view
                && on_map(m, ground)
            {
                let (u, v) = d.view.origin(x, y);
                pending.position(ground, (px - u - 40, py - v - 20));
                d.view.hover = Some(ground);
                d.view.placement = Some(pending);
            }
            match msg {
                WM_LBUTTONUP => {
                    d.view.placement = None;
                    ReleaseCapture();
                    invalidate(self.hwnd);
                    m.commit_brush(&mut d.assets, pending)?;
                    self.refresh();
                }
                WM_CAPTURECHANGED => {
                    d.view.placement = None;
                    invalidate(self.hwnd);
                }
                _ => invalidate(self.hwnd),
            }
            return Ok(());
        }
        if msg == WM_LBUTTONDOWN && map::building::targets_sprite(self.tool, d.view.top_down) {
            SetFocus(self.hwnd);
            let hit = d.renderer.hit(&d.view, px, py);
            if map::building::click(
                d.map.as_mut().unwrap(),
                &mut d.assets,
                self.tool,
                hit,
                w & 8 != 0,
            )? {
                self.refresh();
            } else {
                self.drag = Some((px, py, d.view.x, d.view.y));
                SetCapture(self.hwnd);
            }
            return Ok(());
        }
        let roof = if msg == WM_RBUTTONUP || msg == WM_LBUTTONDOWN && matches!(self.tool, 0 | 3) {
            d.renderer
                .roof_at(&d.view, d.map.as_mut().unwrap(), &mut d.assets, px, py)
        } else {
            None
        };
        let sprite = if roof.is_some() {
            None
        } else if msg == WM_RBUTTONUP || msg == WM_LBUTTONDOWN && matches!(self.tool, 0 | 3) {
            d.renderer.hit(&d.view, px, py)
        } else if msg == WM_LBUTTONUP {
            self.moving.as_ref().and_then(|mv| match mv.sel {
                map::drag::Selection::Object(obj) => Some(obj),
                _ => None,
            })
        } else {
            None
        };
        let light = if roof.is_none()
            && sprite.is_none()
            && (msg == WM_RBUTTONUP || msg == WM_LBUTTONDOWN && matches!(self.tool, 0 | 3))
        {
            d.renderer.light_at(&d.view, px, py)
        } else {
            None
        };
        d.map.as_mut().unwrap().selected = sprite;
        let (x, y) = if msg == WM_LBUTTONUP {
            ground
        } else {
            sprite.map_or(ground, |o| (o.x, o.y))
        };
        match msg {
            WM_LBUTTONUP | WM_MBUTTONUP | WM_CAPTURECHANGED => {
                let moved = self.moving.take();
                if moved.is_some() {
                    d.view.hidden = None;
                    d.view.preview = None;
                    invalidate(self.hwnd);
                }
                let build_start = self.build_start.take();
                if d.view.facade.take().is_some() {
                    invalidate(self.hwnd);
                }
                self.drag = None;
                self.last = None;
                self.brush = None;
                if msg != WM_CAPTURECHANGED {
                    ReleaseCapture();
                }
                if let Some(mv) =
                    moved.filter(|o| msg == WM_LBUTTONUP && (o.copy || o.start != (px, py)))
                {
                    if !in_view {
                        return Ok(());
                    }
                    if let Selection::Object(o) = mv.sel {
                        if (5..=14).contains(&o.kind) {
                            if let Some(target) =
                                d.renderer.hit_except(&d.view, px, py, Some(o.kind))
                            {
                                if d.map.as_mut().unwrap().transfer_at(
                                    &mut d.assets,
                                    o,
                                    target,
                                    mv.dest(&d.view, px, py),
                                    mv.copy,
                                    w & 4 != 0,
                                )? {
                                    self.refresh();
                                    return Ok(());
                                }
                            }
                        }
                    }
                    let (dest, offset) = mv.dest(&d.view, px, py);
                    if !on_map(d.map.as_ref().unwrap(), dest) {
                        return Ok(());
                    }
                    d.map.as_mut().unwrap().drag_to(
                        &mut d.assets,
                        mv.sel,
                        dest,
                        offset,
                        mv.copy,
                    )?;
                    self.refresh();
                    return Ok(());
                }
                if let Some(start) = build_start.filter(|_| msg == WM_LBUTTONUP && in_view) {
                    let art = self.variants.get(self.variant).map_or(0, |v| v.0);
                    if art != 0 {
                        map::building::apply(
                            d.map.as_mut().unwrap(),
                            &mut d.assets,
                            self.tool,
                            art,
                            start,
                            (x, y),
                            d.view.top_down,
                        )?;
                    }
                    self.refresh();
                }
            }
            WM_LBUTTONDOWN | WM_MBUTTONDOWN => {
                SetFocus(self.hwnd);
                if msg == WM_LBUTTONDOWN && self.tool == 3 {
                    let m = d.map.as_mut().unwrap();
                    if let Some((u, v)) = roof.filter(|_| w & 8 != 0) {
                        m.erase_roof(&mut d.assets, u, v)?;
                    } else if let Some(o) = sprite {
                        if matches!(o.kind, 0 | 1) {
                            m.erase_structure(&mut d.assets, o, w & 8 != 0)?;
                        } else {
                            m.delete_object(&mut d.assets, x, y)?;
                        }
                    } else if let Some(l) = light {
                        m.replace_light(&mut d.assets, l, None)?;
                    } else if on_map(m, (x, y))
                        && !m.erase_facade(&mut d.assets, &mut d.ground, x, y)?
                        && !d.view.top_down
                    {
                        if m.has_jump(x, y) {
                            m.set_jump(x, y, None)?;
                        } else if m.has_script(&mut d.assets, x, y) {
                            m.set_script(&mut d.assets, x, y, None)?;
                        }
                    }
                    self.refresh();
                    return Ok(());
                }
                if msg == WM_LBUTTONDOWN && self.tool == 0 && !d.view.top_down {
                    let m = d.map.as_mut().unwrap();
                    let selection = if let Some(o) = sprite {
                        (o.kind != 0).then_some(Selection::Object(o))
                    } else if let Some(l) = light {
                        Some(Selection::Light(l))
                    } else if m.has_jump(x, y) {
                        Some(Selection::Jump((x, y)))
                    } else {
                        m.has_script(&mut d.assets, x, y)
                            .then_some(Selection::Script((x, y)))
                    };
                    if let Some(sel) = selection {
                        if let Selection::Jump((x, y)) = sel {
                            d.remembered = m.jump(x, y);
                        }
                        if let Selection::Script((x, y)) = sel {
                            d.last_script = ScriptData::read(m, &mut d.assets, x, y);
                        }
                        self.moving = Some(Move::new(sel, (px, py), w & 8 != 0));
                        SetCapture(self.hwnd);
                        return Ok(());
                    }
                }
                if msg == WM_MBUTTONDOWN || self.tool == 0 {
                    self.drag = Some((px, py, d.view.x, d.view.y));
                } else {
                    if matches!(self.tool, 4 | 12) {
                        if self.tool == 12 {
                            if let Some((art, _)) = self.variants.get(self.variant) {
                                d.view.facade =
                                    Some(map::eraser::Facade::load(&mut d.assets, *art)?);
                                d.view.hover = Some((x, y));
                                invalidate(self.hwnd);
                            }
                        }
                        self.build_start = Some((x, y));
                    } else {
                        self.paint_at(x, y, true, w)?;
                    }
                }
                SetCapture(self.hwnd);
            }
            WM_RBUTTONUP => self.context(x, y, light)?,
            WM_MOUSEMOVE => {
                if let Some(mv) = &self.moving {
                    let (dest, offset) = mv.dest(&d.view, px, py);
                    if in_view && on_map(d.map.as_ref().unwrap(), dest) {
                        d.view.hover = Some(dest);
                        d.view.preview = Some(mv.sel.at(dest, offset));
                        d.view.hidden = (!mv.copy).then_some(mv.sel);
                    }
                    invalidate(self.hwnd);
                } else if let Some((sx, sy, cx, cy)) = self.drag {
                    let v = &d.view;
                    let (a, b) =
                        v.pick(v.width as i32 / 2 + sx - px, v.height as i32 / 2 + sy - py);
                    d.center(cx + a - v.x, cy + b - v.y);
                    self.refresh();
                } else if w & 1 != 0 && self.last.is_some() && matches!(self.tool, 1 | 25) {
                    self.paint_at(x, y, false, w)?;
                } else if d.view.hover != Some((x, y)) {
                    d.view.hover = Some((x, y));
                    invalidate(self.hwnd);
                }
            }
            _ => {}
        }
        Ok(())
    }
    unsafe fn paint(&mut self) {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(self.hwnd, &mut ps);
        self.paint_to(dc);
        EndPaint(self.hwnd, &ps);
        invalidate(GetDlgItem(self.panel, 1015));
    }
    unsafe fn paint_to(&mut self, dc: HDC) {
        let r = rect(self.hwnd);
        let left = self.width();
        let doc = &mut self.doc;
        if let Some(map) = &mut doc.map {
            let view = &mut doc.view;
            view.width = (r.right - left).max(0) as usize;
            view.height = r.bottom.max(0) as usize;
            if view.width > 0 && view.height > 0 {
                let pixels = doc.renderer.draw(map, &mut doc.assets, view);
                dib(dc, left, 0, view.width as _, view.height as _, pixels);
                if self.tool == 4 && view.top_down {
                    if let Some((start, end)) = self.build_start.zip(view.hover) {
                        let (x0, y0, x1, y1) = map::building::bounds(start, end);
                        let z = view.zoom;
                        let center = (
                            left + view.width as i32 / 2 - z / 2 + view.shift.0,
                            view.height as i32 / 2 - z / 2 + view.shift.1,
                        );
                        let r = RECT {
                            left: center.0 + (view.x - x1) * z,
                            top: center.1 + (y0 - view.y) * z,
                            right: center.0 + (view.x - x0 + 1) * z,
                            bottom: center.1 + (y1 - view.y + 1) * z,
                        };
                        DrawFocusRect(dc, &r);
                    }
                }
            }
        } else {
            FillRect(dc, &r, GetStockObject(BLACK_BRUSH) as _);
        }
    }
    unsafe fn draw_control(&mut self, item: &DRAWITEMSTRUCT) {
        let w = item.rcItem.right as usize;
        let h = item.rcItem.bottom as usize;
        if w == 0 || h == 0 {
            return;
        }
        let d = &mut self.doc;
        let mut pixels = vec![0; w * h];
        if item.CtlID == 1015 {
            if let Some(m) = &mut d.map {
                pixels = d.renderer.minimap(m, &mut d.assets, &d.view, w, h);
            }
        } else if let Some((art, _)) = self.variants.get(self.variant) {
            if self.tool == 1 {
                picker::ground_thumbnail(&mut d.assets, *art, &mut pixels, w, h);
            } else if self.tool == 6 {
                let lamp = map::lighting::Light {
                    art: *art,
                    color: self.light_color,
                    ..Default::default()
                };
                pixels = render::light_thumbnail(&mut d.assets, lamp, &d.view, w, h, 0);
            } else {
                let art = self.brushes[self.tool].appearance.unwrap_or(*art);
                picker::panel_thumbnail(&mut d.assets, art, &mut pixels, w, h, self.tool);
            }
        }
        if item.CtlID == 1010 {
            crate::preview::panel_frame(&mut pixels, w, h);
        }
        dib(item.hDC, 0, 0, w as _, h as _, &pixels);
    }
}
unsafe fn dib(dc: HDC, x: i32, y: i32, w: i32, h: i32, pixels: &[u32]) {
    if w <= 0 || h <= 0 || pixels.len() != w as usize * h as usize {
        return;
    }
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as _,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    SetDIBitsToDevice(
        dc,
        x,
        y,
        w as _,
        h as _,
        0,
        0,
        0,
        h as _,
        pixels.as_ptr().cast(),
        &info,
        DIB_RGB_COLORS,
    );
}
unsafe extern "system" fn panel_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    match msg {
        WM_COMMAND => {
            if matches!(w as u16, 1072 | 1073) {
                return 0;
            }
            // Capture Ctrl at the button notification, before queued key-up.
            if matches!(w, 1025 | 1026) && GetKeyState(VK_CONTROL as i32) < 0 {
                PostMessageW(GetParent(h), PALETTE_STEP, w, 0);
            } else {
                PostMessageW(GetParent(h), WM_COMMAND, w, l);
            }
            1
        }
        WM_MOUSEMOVE | WM_LBUTTONUP => {
            let mini = GetDlgItem(h, 1015);
            let mut p = POINT {
                x: l as i16 as i32,
                y: (l >> 16) as i16 as i32,
            };
            ClientToScreen(h, &mut p);
            ScreenToClient(mini, &mut p);
            let r = rect(mini);
            if (0..r.right).contains(&p.x) && (0..r.bottom).contains(&p.y) {
                PostMessageW(
                    GetParent(h),
                    MINIMAP_POINT,
                    msg as usize,
                    (p.x | (p.y << 16)) as isize,
                );
            }
            0
        }
        WM_NOTIFY if l != 0 && (*(l as *const NMHDR)).code == TCN_SELCHANGE => {
            PostMessageW(
                GetParent(h),
                PALETTE,
                send(h, 1101, TCM_GETCURSEL, 0, 0) as _,
                0,
            );
            1
        }
        WM_DRAWITEM if l != 0 => EDITOR.with(|cell| {
            if let Ok(mut guard) = cell.try_borrow_mut() {
                if let Some(e) = guard.as_mut() {
                    e.draw_control(&*(l as *const DRAWITEMSTRUCT));
                    return 1;
                }
            }
            0
        }),
        _ => 0,
    }
}
unsafe fn dispatch(e: &mut Editor, msg: u32, w: usize, l: isize) -> Result<bool> {
    let d = &mut e.doc;
    match msg {
        WM_PAINT => e.paint(),
        WM_PRINTCLIENT if w != 0 => e.paint_to(w as HDC),
        WM_SIZE => {
            MoveWindow(e.panel, 0, 0, e.width(), rect(e.hwnd).bottom, 1);
            invalidate(e.hwnd);
        }
        WM_CLOSE => {
            if e.finish_module()? {
                DestroyWindow(e.hwnd);
            }
        }
        CHOOSE_MODULE => {
            if d.module.is_empty() {
                e.open_module()?;
            } else if let Some(name) = e.launch_map.take() {
                d.load(&name)?;
            } else {
                d.blank()?;
            }
            e.refresh();
        }
        MINIMAP_POINT => {
            if let Some(map) = &d.map {
                let r = rect(GetDlgItem(e.panel, 1015));
                let (x, y) = render::minimap_pick(
                    map,
                    l as u16 as i32,
                    (l >> 16) as i32,
                    r.right as usize,
                    r.bottom as usize,
                );
                let clicked = w == WM_LBUTTONUP as usize;
                let id = if clicked { 1016 } else { 1018 };
                label(e.panel, id, &(x >> 6).to_string());
                label(e.panel, id + 1, &(y >> 6).to_string());
                if clicked {
                    d.center(x, y);
                    invalidate(e.hwnd);
                }
            }
        }
        PALETTE if w < 5 => e.switch_tab(w),
        PALETTE_STEP if matches!(e.tool, 4 | 12) => e.step_art(w == 1026, true),
        PALETTE_STEP => e.command(w as u32, 0)?,
        WM_COMMAND => e.command(w as u16 as u32, (w >> 16) as u32)?,
        WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP | WM_MOUSEMOVE
        | WM_RBUTTONUP | WM_CAPTURECHANGED => {
            let result = e.mouse(msg, w, l);
            if let Some(m) = &mut e.doc.map {
                m.selected = None;
            }
            result?;
        }
        WM_MOUSEWHEEL if d.view.top_down => {
            e.command(if (w >> 16) as i16 > 0 { 40029 } else { 40030 }, 0)?
        }
        WM_KEYUP if navigation::keypad(w as u16, e.scroll).is_some() => e.motion.finish(),
        WM_KILLFOCUS => {
            e.motion.finish();
            return Ok(false);
        }
        WM_KEYDOWN => {
            if let Some(step) = navigation::keypad(w as u16, e.scroll) {
                if let Some(m) = &d.map {
                    e.motion.step(&mut d.view, m, step, l as u16, e.scroll);
                    e.refresh();
                }
                return Ok(true);
            }
            if w as u16 == VK_HOME {
                d.center(64, 64);
                e.refresh();
                return Ok(true);
            }
            match w as u16 {
                VK_F | VK_U => {
                    let _notice = batch_dialog::Status::show(
                        e.hwnd,
                        &e.reference,
                        &e.reference
                            .text(if w as u16 == VK_F { 0x178224 } else { 0x17820c }),
                    );
                    if w as u16 == VK_F {
                        if let Some(map) = &mut d.map {
                            map.flush_clean();
                        }
                    }
                    d.renderer = Default::default();
                    e.refresh();
                    UpdateWindow(e.hwnd);
                }
                VK_L | VK_SEPARATOR if GetKeyState(VK_CONTROL as i32) < 0 => {
                    if !d.campaign()
                        && d.map.is_some()
                        && message(
                            e.hwnd,
                            &e.reference.text(0x178a70),
                            MB_YESNO | MB_ICONWARNING,
                        ) == IDYES
                        && e.save(false)?
                    {
                        let d = &mut e.doc;
                        if d.map.as_mut().unwrap().reprocess_locations(&mut d.assets)? > 0 {
                            e.save(false)?;
                        }
                    }
                }
                _ => return Ok(false),
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}
unsafe extern "system" fn window_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    if msg == WM_ERASEBKGND {
        return 1;
    }
    // Win32 sends nested messages during focus changes, paint and modal loops.
    // Never reborrow the active document while processing a previous command.
    let result = EDITOR.with(|cell| {
        if let Ok(mut guard) = cell.try_borrow_mut() {
            if let Some(e) = guard.as_mut() {
                return dispatch(e, msg, w, l);
            }
        }
        Ok(false)
    });
    match result {
        Ok(false) => DefWindowProcW(h, msg, w, l),
        Ok(true) => 0,
        Err(err) => {
            message(h, &format!("{err:#}"), MB_ICONERROR);
            0
        }
    }
}

fn supported(id: u32) -> bool {
    matches!(id,40001..=40007|40265|40179|40029|40030|40034..=40039|40041|40044|40046..=40049|40080..=40082|40158|40150|40162|40163|40173|40175|40181|40199|40164|40133|40167|40172|40156|40168 | 40182 | 40191 | 40192 | 40194..=40198 | 40200..=40206)
}
unsafe fn filter_menu(menu: HMENU, r: &Reference) {
    for i in 0..GetMenuItemCount(menu) {
        let sub = GetSubMenu(menu, i);
        if !sub.is_null() {
            filter_menu(sub, r);
        } else {
            let id = GetMenuItemID(menu, i);
            if id > 0 && !supported(id) && r.edit_path(id).is_none() {
                EnableMenuItem(menu, i as u32, MF_BYPOSITION | MF_GRAYED);
            }
        }
    }
}

unsafe fn create_editor(
    reference: Reference,
    doc: Document,
    launch_map: Option<String>,
) -> Result<Editor> {
    InitCommonControls();
    let instance = GetModuleHandleW(null());
    let class = wide("worlded-renaissance-v2");
    let wc = WNDCLASSW {
        lpfnWndProc: Some(window_proc),
        hInstance: instance,
        hIcon: LoadIconW(reference.module, wide("TIGICON").as_ptr()),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        lpszClassName: class.as_ptr(),
        ..Default::default()
    };
    ensure!(
        RegisterClassW(&wc) != 0,
        "{}",
        std::io::Error::last_os_error()
    );
    let menu = LoadMenuW(reference.module, wide("TIGMENU").as_ptr());
    ensure!(!menu.is_null(), "Missing WorldEd menu");
    filter_menu(menu, &reference);
    for (id, name) in crate::document::MODES {
        InsertMenuW(
            GetSubMenu(menu, 0),
            40002,
            MF_BYCOMMAND | MF_STRING,
            id as usize,
            wide(name).as_ptr(),
        );
    }
    let hwnd = CreateWindowExW(
        0,
        class.as_ptr(),
        wide(TITLE).as_ptr(),
        WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1152,
        900,
        null_mut(),
        menu,
        instance,
        null(),
    );
    ensure!(!hwnd.is_null(), "{}", std::io::Error::last_os_error());
    let panel = CreateDialogParamW(reference.module, resource(117), hwnd, Some(panel_proc), 0);
    ensure!(!panel.is_null(), "{}", std::io::Error::last_os_error());
    let save_button = CreateWindowExW(
        0x300,
        wide("BUTTON").as_ptr(),
        wide(&reference.text(0x177d90)).as_ptr(),
        WS_VISIBLE | WS_CHILD | BS_DEFPUSHBUTTON as u32,
        rect(panel).right,
        0,
        56,
        56,
        hwnd,
        9001 as _,
        instance,
        null(),
    );
    for i in 0..5 {
        let mut name = wide(&reference.text(reference.word(0x1762c8 + 56 * i) as usize - 0x400000));
        let item = TCITEMW {
            mask: TCIF_TEXT | TCIF_IMAGE,
            pszText: name.as_mut_ptr(),
            iImage: -1,
            ..Default::default()
        };
        send(panel, 1101, TCM_INSERTITEMW, i, &item as *const _ as _);
    }
    let bitmaps = (0..26)
        .map(|i| {
            LoadImageW(
                reference.module,
                resource(reference.word(0x176410 + i * 4) as u16),
                IMAGE_BITMAP,
                0,
                0,
                LR_LOADMAP3DCOLORS | LR_LOADTRANSPARENT,
            )
        })
        .collect();
    for id in [1010, 1015] {
        let h = GetDlgItem(panel, id);
        // The minimap passes motion and release to the parent dialog (00401D10).
        let style = GetWindowLongPtrW(h, GWL_STYLE) as u32 & !(0x1f | SS_NOTIFY);
        let notify = if id == 1010 { SS_NOTIFY } else { 0 };
        SetWindowLongPtrW(h, GWL_STYLE, (style | SS_OWNERDRAW | notify) as _);
    }
    enable(panel, 1014, false);
    let mut editor = Editor::new(
        reference,
        doc,
        hwnd,
        panel,
        save_button,
        bitmaps,
        launch_map,
    );
    editor.switch_tab(0);
    editor.refresh();
    Ok(editor)
}

unsafe fn start(opts: crate::Options) -> Result<()> {
    let crate::Options {
        root,
        reference,
        module,
        map: launch_map,
        house,
        ..
    } = opts;
    let path = reference.context("Missing WorldEd.exe")?;
    let reference = Reference::load(&path)?;
    let doc = Document::open(&root, &module)?;
    let mut editor = create_editor(reference, doc, launch_map)?;
    editor.house = house;
    editor.mode_labels();
    if house {
        editor.doc.house_view();
    }
    let (hwnd, panel, save_button) = (editor.hwnd, editor.panel, editor.save_button);
    let keys = LoadAcceleratorsW(editor.reference.module, resource(112));
    ensure!(!keys.is_null(), "Missing WorldEd accelerators");
    EDITOR.with(|cell| cell.replace(Some(editor)));
    ShowWindow(hwnd, SW_SHOWMAXIMIZED);
    UpdateWindow(hwnd);
    UpdateWindow(GetDlgItem(panel, 1015));
    PostMessageW(hwnd, CHOOSE_MODULE, 0, 0);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        let focus = GetFocus();
        let editing = focus == GetDlgItem(panel, 1072) || focus == GetDlgItem(panel, 1073);
        if editing && msg.message == WM_KEYDOWN && msg.wParam == VK_RETURN as usize {
            PostMessageW(hwnd, WM_COMMAND, 1074, 0);
            SetFocus(hwnd);
            continue;
        }
        if !editing
            && matches!(msg.message, WM_KEYDOWN | WM_KEYUP)
            && (msg.hwnd == hwnd
                || IsChild(panel, msg.hwnd) != 0
                || msg.hwnd == panel
                || msg.hwnd == save_button)
            && (navigation::keypad(msg.wParam as u16, 0).is_some()
                || matches!(msg.wParam as u16, VK_HOME | VK_U | VK_F)
                || (matches!(msg.wParam as u16, VK_L | VK_SEPARATOR)
                    && GetKeyState(VK_CONTROL as i32) < 0))
        {
            SendMessageW(hwnd, msg.message, msg.wParam, msg.lParam);
            continue;
        }
        if !editing && TranslateAcceleratorW(hwnd, keys, &msg) != 0 {
            continue;
        }
        if IsDialogMessageW(panel, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if let Some(editor) = EDITOR.with(|cell| cell.take()) {
        for bitmap in editor.bitmaps {
            DeleteObject(bitmap);
        }
    }
    Ok(())
}
pub(super) fn run(opts: crate::Options) {
    if let Err(e) = unsafe { start(opts) } {
        message(null_mut(), &format!("{e:#}"), MB_ICONERROR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorted_combo_keeps_its_source_indices() {
        unsafe {
            let parent = CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                250,
                250,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            );
            assert!(!parent.is_null());
            let control = CreateWindowExW(
                0,
                wide("COMBOBOX").as_ptr(),
                null(),
                WS_CHILD | CBS_DROPDOWNLIST as u32 | CBS_SORT as u32,
                0,
                0,
                200,
                150,
                parent,
                1000 as _,
                null_mut(),
                null(),
            );
            assert!(!control.is_null());
            let data = [
                (11, "Zinc".to_owned()),
                (44, "Bed".to_owned()),
                (71, "Gate".to_owned()),
            ];
            combo(parent, 1000, &data, 0);
            assert_eq!(field(parent, 1000), "Zinc");
            assert_eq!(choice(parent, 1000), 0);
            send(parent, 1000, CB_SETCURSEL, 0, 0);
            assert_eq!(choice(parent, 1000), 1);
            combo(parent, 1000, &data, usize::MAX);
            assert_eq!(field(parent, 1000), "Bed");
            assert_eq!(choice(parent, 1000), 1);
            DestroyWindow(parent);
        }
    }

    #[test]
    #[ignore = "requires original 1.0.7.4 and local game data"]
    fn installed_editor() -> Result<()> {
        let r = Reference::load(
            Path::new(&env::var("WORLDED_REFERENCE")?)
                .canonicalize()?
                .as_path(),
        )?;
        let root = PathBuf::from(env::var("WORLDED_GAME")?);
        assert_eq!(r.text(0x177d70), "Arcanum World Editor");
        assert_eq!(r.tool(0, 2), Some(21));
        assert_eq!(r.tool(2, 2), Some(1));
        assert_eq!(r.tool(2, 3), Some(2));
        let menu = unsafe { LoadMenuW(r.module, wide("TIGMENU").as_ptr()) };
        assert!(!menu.is_null());
        unsafe fn collect(menu: HMENU, keys: &mut Vec<u32>) {
            for index in 0..GetMenuItemCount(menu) {
                let child = GetSubMenu(menu, index);
                if child.is_null() {
                    let id = GetMenuItemID(menu, index);
                    if id != 0 {
                        keys.push(id)
                    }
                } else {
                    collect(child, keys);
                }
            }
        }
        let mut keys = vec![];
        unsafe {
            collect(menu, &mut keys);
        }
        assert_eq!(keys.len(), 105);
        let mut missing = keys
            .into_iter()
            .filter(|&id| !supported(id) && r.edit_path(id).is_none())
            .collect::<Vec<_>>();
        missing.sort_unstable();
        // These three entries are disabled in TIGMENU. 40190 returns
        // immediately in the original command switch (0040CE70).
        assert_eq!(missing, [40040, 40042, 40043, 40190]);
        for i in 0..46 {
            let cmd = r.word(0x177508 + 4 * i);
            let path = r.edit_path(cmd).unwrap();
            assert!(path.ends_with(".mes") && !path.contains(".."));
            assert_ne!(unsafe { GetMenuState(menu, cmd, MF_BYCOMMAND) }, u32::MAX);
        }
        unsafe {
            DestroyMenu(menu);
        }
        let mut d = Document::open(&root, "Arcanum")?;
        d.blank()?;
        let m = d.map.as_mut().unwrap();
        assert_eq!((m.width, m.height), (4096, 4096));
        let id = m
            .tile(&mut d.assets, 2048, 2048)
            .context("Missing template")?;
        d.assets.tile(id)?;
        let name = d.maps.first().unwrap().name.clone();
        d.load(&name)?;
        let m = d.map.as_mut().unwrap();
        for top_down in [false, true] {
            let view = View {
                width: 640,
                height: 480,
                top_down,
                ..d.view.clone()
            };
            let pixels = d.renderer.draw(m, &mut d.assets, &view);
            assert!(pixels.iter().any(|&p| p & 0xffffff != 0));
            assert_eq!(pixels.len(), 640 * 480);
        }
        assert!(!m.dirty());
        Ok(())
    }
}
