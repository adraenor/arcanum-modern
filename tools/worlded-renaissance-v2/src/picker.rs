//! Ten thumbnail slots in dialog 135. The dialog owns no game handles.
use super::*;

struct Picker<'a> {
    assets: &'a mut Assets,
    entries: &'a [(u32, String)],
    selected: usize,
    page: usize,
    title: Option<String>,
}
impl Picker<'_> {
    unsafe fn refresh(&self, h: HWND) {
        for slot in 0..10 {
            let id = 1018 + 2 * slot as i32;
            let name = self.entries.get(self.page + slot).map_or("", |v| &v.1);
            label(h, id + 1, name);
            invalidate(GetDlgItem(h, id));
        }
        enable(h, 3, self.page != 0);
        enable(h, 4, self.page + 10 < self.entries.len());
    }
    unsafe fn draw(&mut self, item: &DRAWITEMSTRUCT) {
        let index = self.page + (item.CtlID as usize - 1018) / 2;
        let w = item.rcItem.right as usize;
        let h = item.rcItem.bottom as usize;
        let mut pixels = vec![0x3c; w * h];
        if let Some((id, _)) = self.entries.get(index) {
            let _ = thumbnail(self.assets, *id, &mut pixels, w, h);
        }
        if index == self.selected && index < self.entries.len() && w > 1 && h > 1 {
            for y in 0..h {
                for x in 0..w {
                    if y == 0 || x == 0 || x == w - 1 || y == h - 1 {
                        pixels[y * w + x] = 0xffff00;
                    }
                }
            }
        }
        dib(item.hDC, 0, 0, w as _, h as _, &pixels);
    }
}
pub(super) use crate::preview::{ground_thumbnail, panel_thumbnail, thumbnail};
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<Picker>;
    if ptr.is_null() {
        return 0;
    }
    let Ok(mut p) = (*ptr).try_borrow_mut() else {
        return 0;
    };
    match msg {
        WM_INITDIALOG => {
            if let Some(title) = &p.title {
                SetWindowTextW(h, wide(title).as_ptr());
            }
            for id in (1018..1038).step_by(2) {
                let ctl = GetDlgItem(h, id);
                SetWindowLongPtrW(
                    ctl,
                    GWL_STYLE,
                    ((GetWindowLongPtrW(ctl, GWL_STYLE) as u32 & !0x1f) | SS_OWNERDRAW | SS_NOTIFY)
                        as _,
                );
            }
            p.refresh(h);
        }
        WM_DRAWITEM if (1018..1038).contains(&w) && l != 0 => {
            p.draw(&*(l as *const DRAWITEMSTRUCT))
        }
        WM_CLOSE => {
            EndDialog(h, 0);
        }
        WM_COMMAND => match w as u16 as i32 {
            IDOK => {
                EndDialog(h, 1);
            }
            IDCANCEL => {
                EndDialog(h, 0);
            }
            3 | 4 => {
                if w == 3 {
                    p.page = p.page.saturating_sub(10)
                } else if p.page + 10 < p.entries.len() {
                    p.page += 10;
                }
                p.selected = p.page;
                p.refresh(h);
            }
            id @ 1018..=1036 if id % 2 == 0 => {
                let index = p.page + (id as usize - 1018) / 2;
                if index < p.entries.len() {
                    p.selected = index;
                    if w >> 16 == STN_DBLCLK as usize {
                        EndDialog(h, 1);
                    } else {
                        p.refresh(h);
                    }
                }
            }
            _ => return 0,
        },
        _ => return 0,
    }
    1
}
impl Editor {
    pub(super) fn picker(
        &mut self,
        entries: &[(u32, String)],
        current: usize,
    ) -> Result<Option<usize>> {
        let title = palette::tool_kind(self.tool).map(|kind| self.reference.proto_title(kind));
        let initial = if title.is_some() { 0 } else { current };
        self.pick_dialog(self.hwnd, entries, initial, title)
    }
    fn pick_dialog(
        &mut self,
        owner: HWND,
        entries: &[(u32, String)],
        current: usize,
        title: Option<String>,
    ) -> Result<Option<usize>> {
        if entries.is_empty() && title.is_none() {
            return Ok(None);
        }
        let state = RefCell::new(Picker {
            assets: &mut self.doc.assets,
            entries,
            selected: current,
            page: current / 10 * 10,
            title,
        });
        let result = unsafe {
            DialogBoxParamW(
                self.reference.module,
                resource(135),
                owner,
                Some(procedure),
                &state as *const _ as _,
            )
        };
        ensure!(result != -1, "{}", std::io::Error::last_os_error());
        Ok((result == 1 && !entries.is_empty()).then(|| state.into_inner().selected))
    }
    pub(super) fn fill(&mut self, x: i32, y: i32) -> Result<()> {
        if let Some(index) = self.ground_picker()? {
            let d = &mut self.doc;
            d.ground.fill(
                d.map.as_mut().context("No map")?,
                &mut d.assets,
                x,
                y,
                index,
            )?;
        }
        Ok(())
    }
}

// ARTPICK_DLG, 00554CB0. Slot 1 is control 1055, not 1050.
// The first slot on page one is reserved for the invalid art ID.
const SLOTS: [i32; 18] = [
    1049, 1055, 1051, 1052, 1053, 1054, 1056, 1057, 1058, 1059, 1060, 1061, 1062, 1063, 1064, 1065,
    1066, 1067,
];
struct ArtPicker<'a> {
    assets: &'a mut Assets,
    entries: &'a [(u32, String)],
    unknown: String,
    tiles: bool,
    page: usize,
    picked: Option<usize>,
}
use crate::preview::slot_index;
impl ArtPicker<'_> {
    unsafe fn refresh(&self, h: HWND) {
        for (slot, id) in SLOTS.into_iter().enumerate() {
            let name = slot_index(self.page, slot, self.entries.len()).map(|i| {
                if self.tiles {
                    format!("{}bse0a", self.entries[i].1)
                } else {
                    self.entries[i].1.clone()
                }
            });
            label(
                h,
                1237 + slot as i32,
                name.as_deref().unwrap_or(&self.unknown),
            );
            invalidate(GetDlgItem(h, id));
        }
    }
    unsafe fn draw(&mut self, slot: usize, item: &DRAWITEMSTRUCT) {
        let w = item.rcItem.right as usize;
        let h = item.rcItem.bottom as usize;
        let mut pixels = vec![0x00003c; w * h];
        if let Some(i) = slot_index(self.page, slot, self.entries.len()) {
            if self.tiles {
                ground_thumbnail(self.assets, self.entries[i].0, &mut pixels, w, h);
            } else {
                let _ = thumbnail(self.assets, self.entries[i].0, &mut pixels, w, h);
            }
        }
        dib(item.hDC, 0, 0, w as _, h as _, &pixels);
    }
}
unsafe extern "system" fn art_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<ArtPicker>;
    if ptr.is_null() {
        return 0;
    }
    let Ok(mut p) = (*ptr).try_borrow_mut() else {
        return 0;
    };
    match msg {
        WM_INITDIALOG => {
            for id in SLOTS {
                let ctl = GetDlgItem(h, id);
                SetWindowLongPtrW(
                    ctl,
                    GWL_STYLE,
                    ((GetWindowLongPtrW(ctl, GWL_STYLE) as u32 & !0x1f) | SS_OWNERDRAW | SS_NOTIFY)
                        as _,
                );
            }
            p.refresh(h);
        }
        WM_DRAWITEM if l != 0 => {
            let Some(slot) = SLOTS.iter().position(|&id| id == w as i32) else {
                return 0;
            };
            p.draw(slot, &*(l as *const DRAWITEMSTRUCT));
        }
        WM_NOTIFY if w == 1047 && l != 0 && (*(l as *const NMHDR)).code == UDN_DELTAPOS => {
            if (*(l as *const NMUPDOWN)).iDelta > 0 {
                p.page = p.page.saturating_sub(1);
            } else if (p.page + 1) * SLOTS.len() <= p.entries.len() {
                p.page += 1;
            }
            p.refresh(h);
        }
        WM_COMMAND if w >> 16 == 0 => {
            if w as i32 == IDCANCEL {
                EndDialog(h, 0);
            } else if let Some(slot) = SLOTS.iter().position(|&id| id == w as i32) {
                p.picked = slot_index(p.page, slot, p.entries.len());
                EndDialog(h, 1);
            } else {
                return 0;
            }
        }
        WM_CLOSE => {
            EndDialog(h, 0);
        }
        _ => return 0,
    }
    1
}
impl Editor {
    pub(super) fn ground_picker(&mut self) -> Result<Option<usize>> {
        self.art_picker(self.hwnd, None)
    }
    pub(super) fn art_picker(
        &mut self,
        owner: HWND,
        entries: Option<&[(u32, String)]>,
    ) -> Result<Option<usize>> {
        let tiles = entries.is_none();
        let state = RefCell::new(ArtPicker {
            assets: &mut self.doc.assets,
            entries: entries.unwrap_or(&self.doc.ground.choices),
            tiles,
            unknown: self.reference.text(0x1768dc),
            page: 0,
            picked: None,
        });
        let start = std::time::Instant::now();
        let result = unsafe {
            DialogBoxParamW(
                self.reference.module,
                wide("ARTPICK_DLG").as_ptr(),
                owner,
                Some(art_proc),
                &state as *const _ as _,
            )
        };
        let error = std::io::Error::last_os_error();
        let picker = state.into_inner();
        let report = if tiles { ground_log } else { proto_log };
        report(format!(
            "picker choices={} page={} picked={} ok={} duration_ms={}\n",
            picker.entries.len(),
            picker.page + 1,
            picker.picked.is_some(),
            result != -1,
            start.elapsed().as_millis()
        ));
        ensure!(result != -1, "{error}");
        Ok(picker.picked)
    }
}
#[test]
fn three_pages_cover_all_materials_once() {
    assert_eq!(slot_index(0, 0, 52), None);
    assert_eq!(slot_index(2, 17, 52), None);
    let all: Vec<_> = (0..3)
        .flat_map(|page| (0..18).filter_map(move |slot| slot_index(page, slot, 52)))
        .collect();
    assert_eq!(all, (0..52).collect::<Vec<_>>());
}

impl Editor {
    pub(super) fn edit_appearance(&mut self) -> Result<()> {
        if self.tool == 24 {
            return Ok(());
        }
        let brush = self.brushes[self.tool];
        let p = self
            .prototypes
            .iter()
            .find(|p| p.id == brush.prototype)
            .context("Unknown prototype")?;
        let entries = palette::appearances(&mut self.doc.assets, p);
        if let Some(i) = self.art_picker(self.hwnd, Some(&entries))? {
            self.brushes[self.tool].appearance = Some(entries[i].0);
            self.preview();
        }
        Ok(())
    }
    pub(super) fn gold_picker(&mut self) -> Result<()> {
        let mut gold = self.gold;
        let result = unsafe {
            DialogBoxParamW(
                self.reference.module,
                resource(155),
                self.hwnd,
                Some(gold_proc),
                &mut gold as *mut i32 as isize,
            )
        };
        ensure!(result != -1, "{}", std::io::Error::last_os_error());
        if result == 1 {
            self.gold = gold;
        } else if result == 2 {
            let warning = self.reference.text(0x17689c);
            let title = self.reference.text(0x1768c0);
            unsafe {
                MessageBoxW(
                    self.hwnd,
                    wide(&warning).as_ptr(),
                    wide(&title).as_ptr(),
                    MB_ICONEXCLAMATION,
                );
            }
        }
        Ok(())
    }
}

unsafe extern "system" fn gold_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
        label(h, 1032, &(*(l as *const i32)).to_string());
        return 1;
    }
    if msg == WM_CLOSE {
        EndDialog(h, 0);
        return 1;
    }
    if msg != WM_COMMAND {
        return 0;
    }
    let amount = field(h, 1032).parse::<i32>().unwrap_or(0);
    match w as u16 as i32 {
        1034 => label(h, 1032, &amount.saturating_add(10).to_string()),
        1035 => label(h, 1032, &amount.saturating_sub(10).max(1).to_string()),
        IDOK if amount > 0 => {
            let out = GetWindowLongPtrW(h, GWLP_USERDATA) as *mut i32;
            if !out.is_null() {
                *out = amount;
            }
            EndDialog(h, 1);
        }
        IDOK => {
            EndDialog(h, 2);
        }
        IDCANCEL => {
            EndDialog(h, 0);
        }
        _ => return 0,
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;
    // Use the real dialog and WM_COMMAND routing, without requiring focus or
    // sending input to the user's editor. Snapshots are opt-in local artifacts.
    unsafe fn snapshot(h: HWND, page: usize) -> Result<()> {
        let Some(dir) = env::var_os("WORLDED_PICKER_SNAPSHOTS") else {
            return Ok(());
        };
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        let (w, hgt) = (r.right - r.left, r.bottom - r.top);
        ensure!(w > 0 && hgt > 0, "invalid dialog size");
        let dc = CreateCompatibleDC(null_mut());
        ensure!(!dc.is_null(), "no memory DC");
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = w;
        info.bmiHeader.biHeight = hgt;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let mut bits = null_mut();
        let image = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        if image.is_null() {
            DeleteDC(dc);
            anyhow::bail!("no bitmap");
        }
        let old = SelectObject(dc, image);
        SendMessageW(
            h,
            WM_PRINT,
            dc as _,
            (PRF_CLIENT | PRF_NONCLIENT | PRF_CHILDREN | PRF_ERASEBKGND) as _,
        );
        // WM_PRINT paints the tab background over its sibling controls on a
        // hidden parent. Repaint the overlaid controls at their native bounds.
        if let Some(panel) =
            EDITOR.with(|c| c.borrow().as_ref().filter(|e| e.hwnd == h).map(|e| e.panel))
        {
            for id in TOOLS.into_iter().chain([
                1100, 1010, 1024, 1025, 1026, 1072, 1073, 1016, 1017, 1018, 1019,
            ]) {
                let child = GetDlgItem(panel, id);
                let mut bounds = RECT::default();
                GetWindowRect(child, &mut bounds);
                let state = SaveDC(dc);
                SetViewportOrgEx(dc, bounds.left - r.left, bounds.top - r.top, null_mut());
                IntersectClipRect(
                    dc,
                    0,
                    0,
                    bounds.right - bounds.left,
                    bounds.bottom - bounds.top,
                );
                SendMessageW(
                    child,
                    WM_PRINT,
                    dc as _,
                    (PRF_CLIENT | PRF_NONCLIENT | PRF_CHILDREN | PRF_ERASEBKGND) as _,
                );
                RestoreDC(dc, state);
            }
        }
        GdiFlush();
        let n = (w * hgt * 4) as u32;
        let mut bytes = b"BM".to_vec();
        for word in [
            54 + n,
            0,
            54,
            40,
            w as u32,
            hgt as u32,
            0x200001,
            0,
            n,
            0,
            0,
            0,
            0,
        ] {
            bytes.extend(word.to_le_bytes());
        }
        bytes.extend_from_slice(std::slice::from_raw_parts(bits.cast::<u8>(), n as usize));
        SelectObject(dc, old);
        DeleteObject(image);
        DeleteDC(dc);
        fs::write(
            PathBuf::from(dir).join(format!("containers-{page}.bmp")),
            bytes,
        )?;
        Ok(())
    }

    #[test]
    #[ignore = "requires original WorldEd and local game data"]
    fn installed_editor_window() -> Result<()> {
        let r = Reference::load(Path::new(&env::var("WORLDED_REFERENCE")?))?;
        let root = env::var("WORLDED_GAME")?;
        let module = env::var("WORLDED_MODULE").unwrap_or_else(|_| "Arcanum".into());
        let mut d = Document::open(Path::new(&root), &module)?;
        let name = d
            .maps
            .iter()
            .find(|m| m.name.eq_ignore_ascii_case("Multiplayer-Map"))
            .unwrap_or(&d.maps[0])
            .name
            .clone();
        d.load(&name)?;
        unsafe {
            let mut editor = create_editor(r, d, None)?;
            let hwnd = editor.hwnd;
            let panel = editor.panel;
            MoveWindow(panel, 0, 0, editor.width(), rect(hwnd).bottom, 0);
            send(panel, 1101, TCM_SETCURSEL, 2, 0);
            editor.switch_tab(2);
            editor.switch_tool(4);
            assert_eq!(editor.proto_ids.len(), 23);
            let selected = choice(panel, 1100);
            assert_eq!(editor.choices[selected].0, 2000);
            assert_eq!(field(panel, 1100), editor.choices[selected].1);
            EDITOR.with(|c| c.replace(Some(editor)));
            snapshot(hwnd, 100)?;
            EDITOR.with(|c| {
                let mut guard = c.borrow_mut();
                let editor = guard.as_mut().unwrap();
                editor.switch_tool(7);
                editor.light_color = 0x55ff70;
                assert_eq!(editor.variants.len(), 26);
            });
            snapshot(hwnd, 101)?;
            EDITOR.with(|c| {
                let mut guard = c.borrow_mut();
                let editor = guard.as_mut().unwrap();
                editor.switch_tool(6);
                editor.step_art(true, true);
            });
            snapshot(hwnd, 106)?;
            EDITOR.with(|c| c.borrow_mut().as_mut().unwrap().switch_tool(7));
            let mut editor = EDITOR.with(|c| c.take()).unwrap();
            assert!(!editor.doc.map.as_ref().unwrap().dirty());
            forms::check_start(&editor, snapshot)?;
            for (id, house) in [(41001, false), (41002, true)] {
                editor.command(id, 0)?;
                assert_eq!(hwnd, editor.hwnd);
                assert!(IsWindow(hwnd) != 0 && editor.doc.campaign());
                assert_eq!(editor.house, house);
                assert_eq!(editor.doc.view.top_down, house);
                if house {
                    assert!(editor.doc.view.sectors);
                    assert_eq!(editor.doc.view.zoom, 12);
                }
                assert!(!editor.doc.map.as_ref().unwrap().dirty());
                assert!(editor.doc.save(None).is_err());
                assert!(editor.command(40181, 0).is_err());
                EDITOR.with(|c| c.replace(Some(editor)));
                snapshot(hwnd, if house { 104 } else { 103 })?;
                editor = EDITOR.with(|c| c.take()).unwrap();
            }
            renaissance::check_property_dialog(&mut editor, snapshot)?;
            DestroyWindow(hwnd);
            for b in editor.bitmaps {
                DeleteObject(b);
            }
        }
        Ok(())
    }

    unsafe fn check_art_pages(editor: &mut Editor, owner: HWND) -> Result<()> {
        // Copy the original dialog as aligned words and hide it for the test.
        let module = editor.reference.module;
        let resource = FindResourceW(module, wide("ARTPICK_DLG").as_ptr(), RT_DIALOG);
        ensure!(!resource.is_null(), "missing art dialog");
        let n = SizeofResource(module, resource) as usize;
        let ptr = LockResource(LoadResource(module, resource));
        ensure!(!ptr.is_null() && n >= 16, "invalid dialog template");
        let mut template = vec![0u32; n.div_ceil(4)];
        std::ptr::copy_nonoverlapping(ptr.cast::<u8>(), template.as_mut_ptr().cast(), n);
        let style = if template[0] >> 16 == 0xffff { 3 } else { 0 };
        template[style] &= !WS_VISIBLE;
        let state = RefCell::new(ArtPicker {
            assets: &mut editor.doc.assets,
            entries: &editor.variants,
            tiles: false,
            unknown: editor.reference.text(0x1768dc),
            page: 0,
            picked: None,
        });
        let h = CreateDialogIndirectParamW(
            module,
            template.as_ptr().cast(),
            owner,
            Some(art_proc),
            &state as *const _ as _,
        );
        ensure!(!h.is_null(), "{}", std::io::Error::last_os_error());
        assert_eq!(field(h, 1238), editor.variants[0].1);
        snapshot(h, 90)?;
        for (delta, page) in [(-1, 1), (-1, 1), (1, 0), (1, 0)] {
            let step = NMUPDOWN {
                hdr: NMHDR {
                    hwndFrom: GetDlgItem(h, 1047),
                    idFrom: 1047,
                    code: UDN_DELTAPOS,
                },
                iPos: 0,
                iDelta: delta,
            };
            SendMessageW(h, WM_NOTIFY, 1047, &step as *const _ as _);
            assert_eq!(state.borrow().page, page);
            if page == 1 {
                assert_eq!(field(h, 1237), editor.variants[17].1);
                snapshot(h, 91)?;
            }
        }
        DestroyWindow(h);
        Ok(())
    }

    #[test]
    #[ignore = "requires original 1.0.7.4 and local game data"]
    fn installed_prototype_pages() -> Result<()> {
        let r = Reference::load(Path::new(&env::var("WORLDED_REFERENCE")?))?;
        let root = env::var("WORLDED_GAME")?;
        let module = env::var("WORLDED_MODULE").unwrap_or_else(|_| "Arcanum".into());
        let mut assets = Assets::open(Path::new(&root), &module)?;
        let all = palette::objects(&mut assets);
        let entries: Vec<_> = palette::group(&all, 2, 2000)
            .map(|p| (p.preview, p.name.clone()))
            .collect();
        assert_eq!(entries.len(), 23);
        let title = r.proto_title(2);
        let state = RefCell::new(Picker {
            assets: &mut assets,
            entries: &entries,
            selected: 0,
            page: 0,
            title: Some(title.clone()),
        });
        unsafe {
            let h = CreateDialogParamW(
                r.module,
                resource(135),
                null_mut(),
                Some(procedure),
                &state as *const _ as _,
            );
            ensure!(!h.is_null(), "{}", std::io::Error::last_os_error());
            let mut caption = [0; 128];
            let len = GetWindowTextW(h, caption.as_mut_ptr(), 128);
            assert_eq!(String::from_utf16_lossy(&caption[..len as usize]), title);
            for (cmd, page) in [(0, 0), (4, 10), (4, 20), (3, 10), (3, 0)] {
                if cmd != 0 {
                    send(h, cmd, BM_CLICK, 0, 0);
                }
                assert_eq!(state.borrow().selected, page);
                assert_eq!(IsWindowEnabled(GetDlgItem(h, 3)) != 0, page > 0);
                assert_eq!(IsWindowEnabled(GetDlgItem(h, 4)) != 0, page < 20);
                for slot in 0..10 {
                    assert_eq!(
                        field(h, 1019 + 2 * slot as i32),
                        entries.get(page + slot).map_or("", |v| &v.1)
                    );
                }
                SendMessageW(h, WM_COMMAND, 1022, 0);
                assert_eq!(state.borrow().selected, page + 2);
                if page == 20 {
                    SendMessageW(h, WM_COMMAND, 1024, 0);
                    assert_eq!(state.borrow().selected, 22);
                }
                snapshot(h, page)?;
            }
            InitCommonControls();
            let panel = CreateDialogParamW(r.module, resource(117), h, None, 0);
            ensure!(!panel.is_null(), "no tool panel");
            let doc = Document::open(Path::new(&root), "")?;
            let mut editor = Editor::new(r, doc, h, panel, null_mut(), vec![null_mut(); 26], None);
            editor.switch_tab(0);
            editor.switch_document(Document::open(Path::new(&root), &module)?);
            editor.switch_tab(2);
            editor.switch_tool(4);
            assert_eq!(send(panel, 1100, CB_GETCOUNT, 0, 0), 16);
            assert_eq!(editor.proto_ids.len(), 23);
            let wood = (0..16)
                .find(|&row| {
                    let index = send(panel, 1100, CB_GETITEMDATA, row, 0) as usize;
                    editor.choices[index].0 == 2001
                })
                .unwrap();
            send(panel, 1100, CB_SETCURSEL, wood, 0);
            editor.choose();
            assert_eq!(editor.proto_ids, [3044]);
            editor.switch_document(Document::open(Path::new(&root), "Arcanum")?);
            assert_eq!(editor.proto_ids.len(), 23);
            assert_eq!(send(panel, 1100, CB_GETCOUNT, 0, 0), 16);
            let mut seen = std::collections::BTreeSet::new();
            for tab in 2..5 {
                editor.switch_tab(tab);
                for slot in 0..12 {
                    let Some(tool) = editor.reference.tool(tab, slot) else {
                        continue;
                    };
                    let Some(kind) = palette::tool_kind(tool) else {
                        continue;
                    };
                    editor.switch_tool(slot);
                    let count = send(panel, 1100, CB_GETCOUNT, 0, 0);
                    assert_eq!(editor.choices.len(), count as usize);
                    for row in 0..count as usize {
                        send(panel, 1100, CB_SETCURSEL, row, 0);
                        editor.choose();
                        let category = editor.choices[choice(panel, 1100)].0;
                        if kind == 8 {
                            assert!(!editor.proto_ids.is_empty());
                            continue;
                        }
                        let expected: Vec<_> = editor
                            .prototypes
                            .iter()
                            .filter(|p| p.kind == kind && p.category_id == category)
                            .map(|p| p.id)
                            .collect();
                        assert_eq!(editor.proto_ids, expected);
                        seen.extend(expected);
                    }
                }
            }
            assert!(matches!(seen.len(), 1349 | 1384));
            // The Windows control sorts the rows. Restore the selected ID
            // rather than the index in the MES file.
            let previous = editor.brushes[9].category;
            let ids: Vec<_> = palette::group(&editor.prototypes, 2, previous)
                .map(|p| p.id)
                .collect();
            editor.switch_tab(2);
            editor.switch_tool(4);
            assert_eq!(editor.brushes[9].category, previous);
            assert_eq!(editor.proto_ids, ids);
            editor.switch_tool(7);
            assert_eq!(editor.tool, 6);
            assert_ne!(IsWindowEnabled(GetDlgItem(panel, 1026)), 0);
            check_art_pages(&mut editor, h)?;
            editor.variant = 2;
            editor.light_color = 0x22aacc;
            editor.brushes[6].appearance = Some(editor.variants[2].0);
            editor.switch_tool(6);
            editor.step_art(true, true);
            let facade = editor.variant;
            editor.switch_tool(7);
            assert_eq!(editor.variant, 2);
            editor.doc.blank()?;
            editor.doc.view.width = 800;
            editor.doc.view.height = 600;
            editor.doc.view.top_down = false;
            editor.doc.center(26, 32);
            let point = |editor: &Editor, x| {
                let (u, v) = editor.doc.view.origin(x, 32);
                ((u + 40 + editor.width() - 13) | ((v + 20 + 6) << 16)) as isize
            };
            for (x, buttons, flags) in [(25, 5, 2), (26, 1, 0)] {
                editor.mouse(WM_LBUTTONDOWN, buttons, point(&editor, 24))?;
                editor.mouse(WM_MOUSEMOVE, 1, point(&editor, x))?;
                assert!(
                    matches!(editor.doc.view.placement, Some(map::Placement::Light(l)) if l.x == x && l.offset_x == -13)
                );
                editor.mouse(WM_LBUTTONUP, 0, point(&editor, x))?;
                let d = &mut editor.doc;
                let light = d.map.as_mut().unwrap().light(&mut d.assets, x, 32).unwrap();
                assert_eq!((light.offset_x, light.offset_y), (-13, 6));
                assert!(d
                    .map
                    .as_mut()
                    .unwrap()
                    .light(&mut d.assets, 24, 32)
                    .is_none());
                assert_eq!(
                    (light.art, light.flags, light.color),
                    (editor.variants[2].0, flags, 0x22aacc)
                );
            }
            editor.switch_tool(6);
            assert_eq!(editor.variant, facade);
            editor.switch_tool(4);
            // Even a new map can contain scenery from the terrain template.
            let d = &mut editor.doc;
            let before = d
                .map
                .as_mut()
                .unwrap()
                .objects(&mut d.assets, 0, 0)
                .to_vec();
            editor.mouse(WM_LBUTTONDOWN, 1, point(&editor, 28))?;
            editor.mouse(WM_MOUSEMOVE, 1, point(&editor, 29))?;
            editor.mouse(WM_LBUTTONUP, 0, point(&editor, 29))?;
            let d = &mut editor.doc;
            let chest = d.map.as_mut().unwrap().instance(&mut d.assets, 29, 32)?;
            assert_eq!((chest.obj.offset_x, chest.obj.offset_y), (-13, 6));
            assert_eq!(chest.obj.proto, editor.proto_ids[editor.variant]);
            let after = d.map.as_mut().unwrap().objects(&mut d.assets, 0, 0);
            assert_eq!(after.len(), before.len() + 1);
            assert_eq!(
                after.iter().filter(|o| o.x == 28).collect::<Vec<_>>(),
                before.iter().filter(|o| o.x == 28).collect::<Vec<_>>()
            );
            DestroyWindow(h);
        }
        Ok(())
    }
}
