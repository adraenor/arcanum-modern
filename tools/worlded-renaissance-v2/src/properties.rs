//! Object context menu and property sheets. The PE contains the captions and
//! buttons. Numeric, graphics and flag controls are added at dialog creation.
use super::*;
use crate::schema::{self, flag_ids, int_at, toggle_portal, Attachment, Property, Property::*};
#[path = "property_art.rs"]
mod art;
#[path = "property_lists.rs"]
mod lists;
use map::{
    instances::{
        inventory::{InventoryPreview, Item},
        Instance,
    },
    lighting::Light,
};
const PAGES: [&str; 18] = [
    "DLG_WALL_PR",
    "DLG_PORTAL_PR",
    "DLG_CONTAINER_PR",
    "DLG_SCENERY_PR",
    "",
    "DLG_WEAPON_PR",
    "DLG_AMMO_PR",
    "DLG_ARMOR_PR",
    "DLG_GOLD_PR",
    "DLG_FOOD_PR",
    "DLG_SCROLL_PR",
    "DLG_KEY_PR",
    "DLG_KEY_RING_PR",
    "DLG_WRITTEN_PR",
    "DLG_GENERIC_PR",
    "",
    "DLG_NPC_PR",
    "DLG_TRAP_PR",
];
#[derive(Default)]
pub(super) struct Actions {
    links: schema::ObjectLinks,
}
impl Editor {
    pub(super) unsafe fn object_menu(&mut self, x: i32, y: i32, kind: u32) -> Result<()> {
        let menu = LoadMenuW(self.reference.module, resource(137));
        ensure!(!menu.is_null(), "Object menu");
        let popup = GetSubMenu(menu, kind as i32);
        if popup.is_null() {
            DestroyMenu(menu);
            return Ok(());
        }
        let doc = &mut self.doc;
        let campaign = doc.campaign();
        let object = doc
            .map
            .as_mut()
            .and_then(|m| m.menu_instance(&mut doc.assets, x, y, campaign).ok());
        if let Some(npc) = object.as_ref().filter(|o| o.obj.kind == 16) {
            let has_points = npc.waypoints(false).is_ok_and(|p| !p.is_empty());
            let title = if has_points {
                "Waypoints *"
            } else {
                "Waypoints"
            };
            ModifyMenuW(
                popup,
                40107,
                MF_BYCOMMAND | MF_STRING,
                40107,
                wide(title).as_ptr(),
            );
            if doc.map.as_ref().is_some_and(|m| m.patrols.shown(npc)) {
                CheckMenuItem(popup, 40178, MF_CHECKED);
            }
        }
        let label = object.and_then(|i| i.id_label());
        if let Some(text) = &label {
            AppendMenuW(popup, MF_STRING, 9002, wide(text).as_ptr());
        }
        let mut p = POINT::default();
        GetCursorPos(&mut p);
        let id = TrackPopupMenu(popup, TPM_RETURNCMD, p.x, p.y, 0, self.hwnd, null());
        DestroyMenu(menu);
        if id == 9002 {
            if let Some(text) = label {
                arboard::Clipboard::new()?.set_text(text)?;
            }
            return Ok(());
        }
        if id == 0 {
            return Ok(());
        }
        let d = &mut self.doc;
        let m = d.map.as_mut().context("No map")?;
        let mut edit = m.instance(&mut d.assets, x, y)?;
        let mut inventory = InventoryDraft::default();
        match id {
            40099 => {
                if !self.sheet(
                    self.hwnd,
                    &mut edit,
                    PAGES[kind as usize],
                    false,
                    &mut inventory,
                )? {
                    return Ok(());
                }
            }
            40091 => {
                m.delete_from_menu(&mut d.assets, x, y)?;
                self.refresh();
                return Ok(());
            }
            40090 => {
                m.damage_object(&mut d.assets, edit)?;
                self.refresh();
                return Ok(());
            }
            40092 => edit.palette()?,
            40093 => edit.rotate()?,
            40136 | 40085 => {
                let tool = if id == 40136 {
                    4
                } else if edit.obj.art & 0x400 != 0 {
                    5
                } else {
                    11
                };
                map::building::click(m, &mut d.assets, tool, Some(edit.obj), true)?;
                self.refresh();
                return Ok(());
            }
            40088 => {
                let count = d.assets.frame_count(edit.obj.art)?;
                toggle_portal(&mut edit, count)?;
            }
            40153 => {
                self.actions.links.remember_npc(&edit);
                return Ok(());
            }
            40154 => self.actions.links.notify(&mut edit)?,
            40165 => {
                self.actions.links.remember_container(&edit);
                return Ok(());
            }
            40166 => self.actions.links.substitute(&mut edit)?,
            40157 => {
                m.drop_inventory(&mut d.assets, x, y)?;
                self.refresh();
                return Ok(());
            }
            40107 | 40178 => {
                if id == 40107 {
                    m.begin_patrol(&mut d.assets, edit)?;
                } else {
                    m.patrols.toggle(&edit)?;
                }
                self.refresh();
                return Ok(());
            }
            40108 | 40109 => edit.stand(id == 40109, x, y)?,
            _ => return Ok(()),
        }
        let d = &mut self.doc;
        let m = d.map.as_mut().unwrap();
        if let Some(preview) = inventory.preview {
            preview.commit(m, &mut d.assets, edit, inventory.items.as_deref())?;
        } else if let Some(items) = inventory.items {
            m.edit_with_inventory(&mut d.assets, edit, &items)?;
        } else {
            m.update_instance(&mut d.assets, edit)?;
        }
        self.refresh();
        Ok(())
    }
    pub(super) fn edit_prototype(&mut self) -> Result<()> {
        ensure!(!self.doc.campaign(), "Campaign prototypes are read-only");
        let Some(&id) = self.proto_ids.get(self.variant) else {
            return Ok(());
        };
        let mut edit = Instance::prototype(&mut self.doc.assets, id)?;
        let page = PAGES[edit.obj.kind as usize];
        let before = edit.bytes()?;
        if self.sheet(
            self.hwnd,
            &mut edit,
            page,
            true,
            &mut InventoryDraft::default(),
        )? && edit.bytes()? != before
        {
            let d = &mut self.doc;
            let dir = d.root.join("modules").join(&d.module);
            anyhow::ensure!(!d.campaign(), "Campaign prototypes are read-only");
            edit.save_prototype(&mut d.assets, &dir)?;
            d.pending_pack = true;
            if let Some(m) = &mut d.map {
                m.invalidate_prototype(&mut d.assets, id)?;
            }
            self.prototypes = palette::objects(&mut d.assets);
            self.brushes[self.tool].appearance = None;
            self.choose();
            if let Some(ix) = self.proto_ids.iter().position(|&i| i == id) {
                self.variant = ix;
                self.preview();
            }
        }
        Ok(())
    }
    fn sheet(
        &mut self,
        h: HWND,
        edit: &mut Instance,
        page: &'static str,
        prototype: bool,
        inventory: &mut InventoryDraft,
    ) -> Result<bool> {
        if page.is_empty() {
            return Ok(false);
        }
        let module = self.reference.module;
        let cell = RefCell::new(Sheet {
            editor: self,
            edit: edit.clone(),
            prototype,
            page,
            bindings: vec![],
            attachment: Attachment::default(),
            inventory: inventory.clone(),
        });
        let answer = unsafe {
            DialogBoxParamW(
                module,
                wide(page).as_ptr(),
                h,
                Some(procedure),
                &cell as *const _ as _,
            )
        };
        ensure!(answer != -1, "{page}: {}", std::io::Error::last_os_error());
        if answer == 1 {
            let s = cell.into_inner();
            *edit = s.edit;
            *inventory = s.inventory;
        }
        Ok(answer == 1)
    }
}
#[derive(Clone, Copy)]
enum Input {
    Spinner,
    Check,
    List,
}
#[derive(Clone, Default)]
struct InventoryDraft {
    source: Option<i32>,
    preview: Option<InventoryPreview>,
    items: Option<Vec<Item>>,
}
struct Sheet<'a> {
    editor: &'a mut Editor,
    edit: Instance,
    prototype: bool,
    page: &'static str,
    bindings: Vec<(i32, Property, i32, Input)>,
    attachment: Attachment,
    inventory: InventoryDraft,
}
fn check(h: HWND, id: i32, value: bool) {
    unsafe {
        CheckDlgButton(h, id, value as u32);
    }
}
fn checked(h: HWND, id: i32) -> bool {
    unsafe { IsDlgButtonChecked(h, id) != 0 }
}
fn radio(h: HWND, id: i32, n: i32, value: i32) {
    unsafe {
        CheckRadioButton(h, id, id + n - 1, id + value);
    }
}
fn selected(h: HWND, id: i32, n: i32) -> i32 {
    (0..n).find(|i| checked(h, id + i)).unwrap_or(0)
}
fn refresh_toggle(h: HWND, id: i32) {
    let on = checked(h, id);
    label(h, id, if on { "Yes" } else { "No" });
    if id == 1270 {
        for control in (1267..=1269)
            .chain(1271..=1276)
            .chain(1279..=1291)
            .chain(4400..=4405)
        {
            enable(h, control, on);
        }
    } else {
        enable(h, 4400, on);
        enable(h, 4401, on);
    }
}
fn scale_value(a: i32, b: i32, c: i32) -> i32 {
    (a * b + c / 2) / c.max(1)
}
fn anchor(h: HWND, id: i32) -> Option<[i32; 4]> {
    unsafe {
        let mut r = RECT::default();
        if GetWindowRect(GetDlgItem(h, id), &mut r) == 0 {
            return None;
        }
        let mut p = POINT {
            x: r.left,
            y: r.top,
        };
        ScreenToClient(h, &mut p);
        let mut scale = RECT {
            left: 0,
            top: 0,
            right: 100,
            bottom: 100,
        };
        MapDialogRect(h, &mut scale);
        Some([
            scale_value(p.x, 100, scale.right),
            scale_value(p.y, 100, scale.bottom),
            scale_value(r.right - r.left, 100, scale.right),
            scale_value(r.bottom - r.top, 100, scale.bottom),
        ])
    }
}
unsafe fn stat_beside(h: HWND, id: i32, anchor: i32) {
    let mut r = RECT::default();
    GetWindowRect(GetDlgItem(h, anchor), &mut r);
    let mut p = POINT {
        x: r.right,
        y: r.top - 2,
    };
    ScreenToClient(h, &mut p);
    stat_label(h, id, p.x, p.y);
}

unsafe fn stat_label(h: HWND, id: i32, x: i32, y: i32) {
    let mut size = RECT {
        right: 21,
        bottom: 10,
        ..Default::default()
    };
    MapDialogRect(h, &mut size);
    let child = CreateWindowExW(
        WS_EX_CLIENTEDGE | WS_EX_RIGHT,
        wide("STATIC").as_ptr(),
        null(),
        WS_VISIBLE | WS_CHILD,
        x,
        y,
        size.right - 1,
        size.bottom,
        h,
        id as usize as _,
        null_mut(),
        null(),
    );
    SendMessageW(
        child,
        WM_SETFONT,
        SendMessageW(h, WM_GETFONT, 0, 0) as usize,
        0,
    );
}

fn spinner_number(h: HWND, id: i32) -> i32 {
    let n = schema::spinner_value(&field(h, id));
    match id {
        3300 => n.clamp(0, 51),
        7105..=7133 | 7200..=7221 => n.clamp(0, 1000),
        _ => n,
    }
}

unsafe fn control(
    h: HWND,
    id: i32,
    class: &str,
    style: u32,
    [left, top, right, bottom]: [i32; 4],
    text: &str,
) -> HWND {
    let mut r = RECT {
        left,
        top,
        right,
        bottom,
    };
    MapDialogRect(h, &mut r);
    pixel_control(h, id, class, style, r, text)
}

unsafe fn pixel_control(h: HWND, id: i32, class: &str, style: u32, r: RECT, text: &str) -> HWND {
    let child = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(text).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        r.left,
        r.top,
        r.right,
        r.bottom,
        h,
        id as usize as _,
        null_mut(),
        null(),
    );
    SendMessageW(
        child,
        WM_SETFONT,
        SendMessageW(h, WM_GETFONT, 0, 0) as usize,
        0,
    );
    child
}
fn read_number(h: HWND, id: i32) -> Result<i32> {
    let s = field(h, id);
    match s.trim().parse() {
        Ok(n) => Ok(n),
        Err(e) => {
            unsafe {
                SetFocus(GetDlgItem(h, id));
            }
            Err(e.into())
        }
    }
}

impl Sheet<'_> {
    fn checkbox(&mut self, h: HWND, id: i32, p: Property) -> Result<()> {
        let n = p.read(&self.edit)?;
        check(h, id, n != 0);
        self.bindings.push((id, p, n, Input::Check));
        Ok(())
    }
    unsafe fn flags(&mut self, h: HWND) -> Result<()> {
        let Some([x, y, _, _]) = anchor(h, 1080) else {
            return Ok(());
        };
        let k = self.edit.obj.kind;
        let entries = flag_ids(k);
        let captions = self.editor.doc.assets.table("oemes/oeflags.mes")?.clone();
        let mut r = RECT {
            left: x,
            top: y,
            right: schema::FLAG_WIDTH,
            bottom: 10,
        };
        MapDialogRect(h, &mut r);
        let step = schema::flag_pitch(rect(h).bottom - r.top, entries.len(), r.bottom);
        r.bottom = step;
        for (key, f, b) in entries {
            let Some(name) = captions.get(&key) else {
                continue;
            };
            let id = 3000 + key;
            pixel_control(
                h,
                id,
                "BUTTON",
                WS_TABSTOP | (BS_AUTOCHECKBOX | BS_LEFTTEXT | BS_MULTILINE) as u32,
                r,
                name,
            );
            r.top += step;
            self.checkbox(h, id, Bits(f, b, 1))?;
        }
        Ok(())
    }
    fn summaries(&mut self, h: HWND, after: i32) -> Result<()> {
        for (id, value) in schema::summaries(&self.edit, &mut self.editor.doc.assets, after)? {
            label(h, id, &value);
        }
        Ok(())
    }
    unsafe fn main_page(&mut self, h: HWND) -> Result<()> {
        let k = self.edit.obj.kind;
        self.selectors(h)?;
        self.summaries(h, 0)?;
        for (anchor_id, id, p) in schema::numbers(k) {
            if GetDlgItem(h, anchor_id).is_null() {
                continue;
            }
            let value = p.read(&self.edit)?;
            forms::spinner(h, anchor_id, id, value, -32768..=32767, 42);
            self.bindings.push((id, p, value, Input::Spinner));
        }
        if let Some((id, field)) = schema::lock_stat(k) {
            stat_beside(h, id, 1031);
            label(h, id, &self.edit.get(field).to_string());
        }
        if k == 7 {
            let mut r = RECT {
                left: 215,
                top: schema::ARMOR_RESISTANCE_Y,
                ..Default::default()
            };
            MapDialogRect(h, &mut r);
            SetWindowPos(
                GetDlgItem(h, 1027),
                null_mut(),
                r.left,
                r.top,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            );
            radio(h, 1246, 4, (self.edit.get(95) >> 4) & 3);
        }
        if k == 16 {
            self.checkbox(h, 1228, Bits(218, 0, 1))?;
        }
        self.pictures(h);
        if matches!(k, 2 | 16) && !self.prototype {
            let r = if k == 2 {
                [115, 72, 65, 14]
            } else {
                [310, 245, 50, 14]
            };
            let mut name = [0u16; 96];
            let title = FindResourceW(
                self.editor.reference.module,
                wide(if k == 2 {
                    "DLG_INV_CONTAINER"
                } else {
                    "DLG_INV_CRITTER"
                })
                .as_ptr(),
                RT_DIALOG,
            );
            let mut caption = String::new();
            if !title.is_null() {
                let data =
                    LockResource(LoadResource(self.editor.reference.module, title)) as *const u16;
                let len = SizeofResource(self.editor.reference.module, title) as usize / 2;
                if !data.is_null() && len > 15 {
                    let u = std::slice::from_raw_parts(data, len);
                    let pos = if u[1] == 0xffff { 15 } else { 11 };
                    caption = String::from_utf16_lossy(
                        u[pos..].split(|c| *c == 0).next().unwrap_or_default(),
                    );
                }
            }
            if caption.is_empty() {
                GetDlgItemTextW(h, if k == 2 { 1032 } else { 1252 }, name.as_mut_ptr(), 96);
                caption = String::from_utf16_lossy(&name)
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .into();
            }
            control(h, 1174, "BUTTON", WS_TABSTOP, r, &caption);
        }
        self.flags(h)
    }
    unsafe fn grid_cell(
        &mut self,
        h: HWND,
        prop: Option<Property>,
        id: i32,
        x: i32,
        y: i32,
    ) -> Result<()> {
        let mut pos = RECT {
            left: x,
            top: y,
            right: 2,
            bottom: y + 15,
        };
        MapDialogRect(h, &mut pos);
        let mut size = RECT {
            left: 0,
            top: 2,
            right: 37,
            bottom: 13,
        };
        MapDialogRect(h, &mut size);
        if let Some(prop) = prop {
            let value = prop.read(&self.edit)?;
            forms::spinner_at(
                h,
                id,
                value,
                0..=1000,
                [pos.left, pos.top - size.top, size.right - 1, size.bottom],
            );
            self.bindings.push((id, prop, value, Input::Spinner));
        } else {
            stat_label(h, id, pos.left, pos.top - size.top);
        }
        if self.page != "DLG_WEAPON_DAMAGE" {
            stat_label(
                h,
                id + 1 + prop.is_some() as i32,
                pos.left,
                pos.bottom - size.top,
            );
        }
        Ok(())
    }

    unsafe fn init(&mut self, h: HWND) -> Result<()> {
        match self.page {
            "DLG_FLAGS" | "DLG_FLAGS_SCENERY" => {
                self.flags(h)?;
                if self.page == "DLG_FLAGS_SCENERY" {
                    radio(
                        h,
                        1296,
                        4,
                        match self.edit.get(69) & 448 {
                            64 => 0,
                            128 => 1,
                            256 => 3,
                            _ => 2,
                        },
                    );
                    radio(
                        h,
                        1300,
                        3,
                        match self.edit.get(9) & (0x10 | 0x40) {
                            0x10 => 1,
                            0x40 => 2,
                            _ => 0,
                        },
                    );
                }
            }
            "DLG_HP" => {
                for (anchor, id, f) in [(1005, 7005, 27), (1006, 7007, 28), (1007, 7009, 29)] {
                    let value = self.edit.get(f);
                    forms::spinner(h, anchor, id, value, -32768..=32767, 42);
                    self.bindings.push((id, Number(f), value, Input::Spinner));
                }
                for (id, anchor) in [(7011, 1093), (7012, 1092), (7013, 1095), (7014, 1094)] {
                    if id == 7011 && !matches!(self.edit.obj.kind, 15 | 16) {
                        enable(h, anchor, false);
                        continue;
                    }
                    stat_beside(h, id, anchor);
                }
                self.recalculate(h);
            }
            "DLG_LEVEL" => forms::spinner(h, 1255, 3300, int_at(&self.edit, 220, 17)?, 0..=51, 26),
            "DLG_BLEND" => {
                let b = schema::Blend::load(&self.edit);
                forms::spinner(h, 1293, 4400, b.alpha, 0..=255, 31);
                check(h, 1292, b.enabled);
                refresh_toggle(h, 1292);
            }
            "DLG_WEAPON_DAMAGE" => {
                for (p, id, x, y) in schema::damage_positions() {
                    self.grid_cell(h, Some(p), id, x, y)?;
                }
            }
            "DLG_NPC_BASIC_STATS" | "DLG_NPC_DERIVED_STATS" => {
                let basic = self.page == "DLG_NPC_BASIC_STATS";
                for (i, id, x, y) in schema::stat_positions(basic) {
                    self.grid_cell(h, basic.then_some(Element(220, i)), id, x, y)?;
                }
                self.recalculate(h);
            }
            "DLG_NPC_GENERATOR" => {
                let g = schema::Generator::load(&self.edit, &mut self.editor.doc.last_generator);
                forms::spinner(h, 1267, 4400, g.id, 0..=255, 42);
                forms::spinner(h, 1268, 4402, g.concurrent, 1..=31, 42);
                forms::spinner(h, 1269, 4404, g.total, 1..=127, 42);
                check(h, 1270, g.enabled);
                check(h, 1291, g.inactive);
                check(h, 1275, g.unlimited);
                radio(h, 1271, 3, g.time - 1);
                check(h, 1274, !g.all);
                check(h, 1276, g.all);
                radio(h, 1279, 8, g.rate);
                refresh_toggle(h, 1270);
            }
            "DLG_NPC_SPELLS" => {
                for col in 0..16 {
                    let level = int_at(&self.edit, 223, col)?;
                    for j in 0..5 {
                        check(h, 1261 + 5 * col as i32 + j, j < level);
                    }
                }
            }
            "DLG_SKILL" => self.skills(h)?,
            "DLG_SCRIPT" => {
                for (i, anchor) in [1096, 1175, 1174, 1173, 1172].into_iter().enumerate() {
                    forms::spinner(h, anchor, 7031 + 2 * i as i32, 0, -32768..=32767, 42);
                }
                self.load_attachment(h, 0)?;
            }
            _ => self.main_page(h)?,
        }
        Ok(())
    }

    // 0055BC80..0055BF30. Twelve basic skills on the left,
    // four technical skills on the right, with a reversed training list.
    unsafe fn skills(&mut self, h: HWND) -> Result<()> {
        let a = &mut self.editor.doc.assets;
        let skills = map::levels::skill_rows(&self.edit, a)?;
        let names = a.table("mes/skill.mes")?;
        let labels =
            [0x1a2658, 0x1a2650, 0x1a2644, 0x1a2638].map(|off| self.editor.reference.text(off));
        let client = rect(h);
        let mut units = RECT {
            left: 10,
            top: 10,
            right: 54,
            bottom: 13,
        };
        MapDialogRect(h, &mut units);
        let mut widths = RECT {
            left: 26,
            top: 0,
            right: 48,
            bottom: 0,
        };
        MapDialogRect(h, &mut widths);
        let step = (client.bottom - 2 * units.top) / 12;
        let font = SendMessageW(h, WM_GETFONT, 0, 0) as usize;
        for (index, row) in skills.iter().enumerate() {
            let i = index as i32;
            let x = units.left + (i / 12) * (client.right / 2);
            let y = units.top + (i % 12) * step;
            let name = names.get(&i).cloned().unwrap_or_else(|| i.to_string());
            let make = |id: i32, class: &str, style: u32, px, py, w, ht, s: &str| {
                let mut ex = WS_EX_CLIENTEDGE;
                if class == "STATIC" {
                    ex = 0;
                }
                let child = CreateWindowExW(
                    ex,
                    wide(class).as_ptr(),
                    wide(s).as_ptr(),
                    WS_CHILD | WS_VISIBLE | style,
                    px,
                    py,
                    w,
                    ht,
                    h,
                    id as usize as _,
                    null_mut(),
                    null(),
                );
                SendMessageW(child, WM_SETFONT, font, 0);
                child
            };
            make(4390, "STATIC", 0, x, y, units.right - 2, units.top, &name);
            let bx = x + units.right;
            let edit = make(
                4400 + i,
                "EDIT",
                WS_TABSTOP | (ES_READONLY | ES_RIGHT) as u32,
                bx,
                y - 2,
                widths.left,
                units.bottom,
                "",
            );
            let spin = WS_CHILD
                | WS_VISIBLE
                | WS_BORDER
                | UDS_SETBUDDYINT
                | UDS_ALIGNRIGHT
                | UDS_ARROWKEYS;
            CreateUpDownControl(
                spin | UDS_NOTHOUSANDS,
                0,
                0,
                units.bottom,
                units.bottom,
                h,
                4450 + i,
                null_mut(),
                edit,
                20,
                0,
                row.score,
            );
            let list = make(
                4500 + i,
                "LISTBOX",
                WS_TABSTOP | LBS_NOSEL as u32,
                bx + widths.right * 2 / 3,
                y - 2,
                widths.right,
                34,
                "",
            );
            for name in &labels {
                SendMessageW(list, LB_ADDSTRING, 0, wide(name).as_ptr() as _);
            }
            CreateUpDownControl(
                spin,
                0,
                0,
                units.bottom,
                units.bottom,
                h,
                4550 + i,
                null_mut(),
                list,
                0,
                3,
                3 - row.training as i32,
            );
        }
        Ok(())
    }

    fn skill_change(&mut self, event: &mut NMUPDOWN) -> Result<()> {
        use map::levels::{self, SkillControl};
        let (i, control, up) = match event.hdr.idFrom {
            n @ 4450..=4465 => (n - 4450, SkillControl::Points, event.iDelta > 0),
            n @ 4550..=4565 => (n - 4550, SkillControl::Training, event.iDelta < 0),
            _ => return Ok(()),
        };
        let row = levels::step_skill(&mut self.edit, &mut self.editor.doc.assets, i, control, up)?;
        let value = match control {
            SkillControl::Points => row.score,
            SkillControl::Training => 3 - row.training as i32,
        };
        event.iDelta = value - event.iPos;
        Ok(())
    }

    // Commit into this dialog's private copy so a child sheet sees the
    // change immediately. Cancelling the parent still discards the copy.
    fn finish_spinner(&mut self, h: HWND, id: i32) -> Result<()> {
        if let Some((_, property, previous, _)) = self
            .bindings
            .iter_mut()
            .find(|(control, _, _, input)| *control == id && matches!(input, Input::Spinner))
        {
            let value = spinner_number(h, id);
            send(h, id + 1, UDM_SETPOS32, 0, value as isize);
            if value != *previous {
                property.write(&mut self.edit, value)?;
                *previous = value;
                self.recalculate(h);
            }
        } else if id == 3300 && self.page == "DLG_LEVEL" {
            send(h, 3301, UDM_SETPOS32, 0, spinner_number(h, id) as isize);
        }
        Ok(())
    }

    // A changed level scheme must reach the draft before opening Level
    // or Spells. Clearing it later keeps an explicit zero on the mobile.
    fn finish_scheme(&mut self, h: HWND) -> Result<()> {
        if let Some((_, property, previous, _)) = self.bindings.iter_mut().find(|row| row.0 == 7186)
        {
            let value = lists::read(h, 7186)?;
            if value != *previous {
                property.write(&mut self.edit, value)?;
                *previous = value;
            }
        }
        Ok(())
    }

    fn save_attachment(&mut self, h: HWND) -> Result<()> {
        let number = |id| schema::spinner_value(&field(h, id));
        let id = number(7031);
        let mut next = self.attachment;
        if id != next.data.id {
            let warning = next.assign(&mut self.editor.doc.assets, id);
            next.save(&mut self.edit)?;
            self.attachment = next;
            self.attachment_values(h);
            if let Some(msg) = warning {
                unsafe {
                    MessageBoxW(
                        h,
                        wide(msg).as_ptr(),
                        wide("Warning").as_ptr(),
                        MB_OK | MB_ICONWARNING,
                    );
                }
            }
        } else {
            for i in 0..4 {
                let control = 7039 - 2 * i as i32;
                let value = number(control);
                if next.inputs[i] != value {
                    next.set_counter(i, value);
                    send(h, control + 1, UDM_SETPOS32, 0, value as isize);
                }
            }
            next.data.flags =
                (0..32).fold(0, |bits, i| bits | (u32::from(checked(h, 1104 + i)) << i));
            if next != self.attachment {
                next.save(&mut self.edit)?;
                self.attachment = next;
            }
        }
        Ok(())
    }

    fn load_attachment(&mut self, h: HWND, index: usize) -> Result<()> {
        self.attachment = Attachment::load(&self.edit, index)?;
        radio(h, 1300, 48, index as i32);
        let entries = self.edit.array(32)?;
        for i in 0..36 {
            check(
                h,
                1400 + i as i32,
                entries.iter().any(|r| r.0 == i && r.1[8..] != [0; 4]),
            );
        }
        self.attachment_values(h);
        Ok(())
    }

    fn attachment_values(&self, h: HWND) {
        let s = &self.attachment;
        check(h, 1400 + s.event as i32, s.data.id != 0);
        send(h, 7032, UDM_SETPOS32, 0, s.data.id as isize);
        for i in 0..32 {
            check(h, 1104 + i, s.data.flags & (1 << i) != 0);
        }
        for (i, n) in s.inputs.iter().enumerate() {
            send(h, 7040 - 2 * i as i32, UDM_SETPOS32, 0, *n as isize);
        }
    }

    fn source_changed(&mut self, h: HWND) -> Result<()> {
        if self.prototype {
            return Ok(());
        }
        let (control, field) = match self.page {
            "DLG_CONTAINER_PR" => (7053, 61),
            "DLG_NPC_PR" => (7187, 239),
            _ => return Ok(()),
        };
        let current = self
            .inventory
            .source
            .unwrap_or_else(|| self.edit.get(field));
        let next = lists::read(h, control)?;
        if next == current {
            return Ok(());
        }
        let d = &mut self.editor.doc;
        let result =
            d.map
                .as_ref()
                .context("No map")?
                .preview_inventory(&mut d.assets, &self.edit, next);
        match result {
            Ok(preview) => {
                self.inventory = InventoryDraft {
                    source: Some(next),
                    preview,
                    items: None,
                }
            }
            Err(error) => {
                // Keep the previous preview and selection if a mod supplied
                // an invalid source. No owner or children have been saved.
                for i in 0..send(h, control, CB_GETCOUNT, 0, 0) as usize {
                    if send(h, control, CB_GETITEMDATA, i, 0) as i32 == current {
                        send(h, control, CB_SETCURSEL, i, 0);
                        break;
                    }
                }
                return Err(error);
            }
        }
        Ok(())
    }

    fn apply(&mut self, h: HWND) -> Result<()> {
        self.source_changed(h)?;
        let mut obj = self.edit.clone();
        for &(id, p, before, input) in &self.bindings {
            let n = match input {
                Input::Spinner => spinner_number(h, id),
                Input::Check => checked(h, id) as i32,
                Input::List => lists::read(h, id)?,
            };
            if n != before {
                p.write(&mut obj, n)?;
            }
        }
        match self.page {
            "DLG_LEVEL" => map::levels::set_level_on_map(
                self.editor.doc.map.as_ref(),
                &mut obj,
                &mut self.editor.doc.assets,
                spinner_number(h, 3300),
            )?,
            "DLG_SCRIPT" => return self.save_attachment(h),
            "DLG_NPC_SPELLS" => {
                let ranks = std::array::from_fn(|col| {
                    (0..5)
                        .filter(|i| checked(h, 1261 + col as i32 * 5 + i))
                        .count() as i32
                });
                map::levels::set_spells(&mut obj, &mut self.editor.doc.assets, ranks)?;
            }
            "DLG_BLEND" => {
                let mut b = schema::Blend::load(&obj);
                b.enabled = checked(h, 1292);
                if b.enabled {
                    b.alpha = read_number(h, 4400)?;
                }
                b.save(&mut obj)?;
            }
            "DLG_NPC_GENERATOR" => {
                let last = &mut self.editor.doc.last_generator;
                let mut g = schema::Generator::load(&obj, last);
                g.enabled = checked(h, 1270);
                if g.enabled {
                    g.unlimited = checked(h, 1275);
                    g.inactive = checked(h, 1291);
                    g.all = checked(h, 1276);
                    g.time = 1 + selected(h, 1271, 3);
                    g.rate = selected(h, 1279, 8);
                    if !g.unlimited {
                        g.total = read_number(h, 4404)?;
                    }
                    g.id = read_number(h, 4400)?;
                    g.concurrent = read_number(h, 4402)?;
                }
                g.save(&mut obj, last)?;
            }
            "DLG_FLAGS_SCENERY" => {
                Bits(69, 6, 7).write(&mut obj, [1, 2, 0, 4][selected(h, 1296, 4) as usize])?;
                let mode = selected(h, 1300, 3);
                Bits(9, 4, 1).write(&mut obj, (mode == 1) as i32)?;
                Bits(9, 6, 1).write(&mut obj, (mode == 2) as i32)?;
            }
            "DLG_ARMOR_PR" => Bits(95, 4, 3).write(&mut obj, selected(h, 1246, 4))?,
            _ => {}
        }
        self.edit = obj;
        Ok(())
    }
    fn requires_ok(&self) -> bool {
        matches!(
            self.page,
            "DLG_HP" | "DLG_NPC_BASIC_STATS" | "DLG_NPC_DERIVED_STATS" | "DLG_WEAPON_DAMAGE"
        )
    }
    fn recalculate(&mut self, h: HWND) {
        if self.page == "DLG_HP" {
            let (stats, points, max, current) =
                map::levels::effective_hp(&self.edit, &mut self.editor.doc.assets);
            for (id, n) in [(7011, stats), (7012, points), (7013, max), (7014, current)] {
                label(h, id, &n.to_string());
            }
        } else if matches!(self.page, "DLG_NPC_BASIC_STATS" | "DLG_NPC_DERIVED_STATS") {
            let basic = self.page == "DLG_NPC_BASIC_STATS";
            let rows = map::levels::stat_rows(&self.edit, &mut self.editor.doc.assets);
            for (i, id, _, _) in schema::stat_positions(basic) {
                let (base, effective) = rows[i];
                if !basic {
                    label(h, id, &base.to_string());
                }
                label(h, id + 1 + basic as i32, &effective.to_string());
            }
        }
    }
    fn command(&mut self, h: HWND, id: i32) -> Result<()> {
        if id == 2 && self.requires_ok() {
            return Ok(());
        }
        if matches!(id, 1 | 2) {
            if id == 1 {
                self.apply(h)?;
            }
            unsafe {
                EndDialog(h, (id == 1) as isize);
            }
            return Ok(());
        }
        if self.page == "DLG_SCRIPT" {
            if (1300..1348).contains(&id) {
                self.save_attachment(h)?;
                return self.load_attachment(h, (id - 1300) as usize);
            }
            if (1104..1136).contains(&id) {
                return self.save_attachment(h);
            }
        }
        if self.page == "DLG_NPC_SPELLS" && (1261..1341).contains(&id) {
            let first = 1261 + (id - 1261) / 5 * 5;
            let end = id + checked(h, id) as i32;
            for i in first..first + 5 {
                check(h, i, i < end);
            }
            return Ok(());
        }
        if matches!(
            (self.page, id),
            ("DLG_NPC_GENERATOR", 1270) | ("DLG_BLEND", 1292)
        ) {
            refresh_toggle(h, id);
            return Ok(());
        }
        if !self.page.ends_with("_PR") {
            return Ok(());
        }
        match id {
            1243 => unsafe {
                let destroyed = checked(h, 1243);
                ShowWindow(
                    GetDlgItem(h, art::BASE),
                    if destroyed { SW_HIDE } else { SW_SHOW },
                );
                ShowWindow(
                    GetDlgItem(h, art::DESTROYED),
                    if destroyed { SW_SHOW } else { SW_HIDE },
                );
            },
            1246..=1249 if self.edit.obj.kind == 7 => unsafe {
                invalidate(GetDlgItem(h, art::USE));
            },
            1174 => {
                self.source_changed(h)?;
                let o = &self.edit.obj;
                let d = &mut self.editor.doc;
                let mut items = match self
                    .inventory
                    .items
                    .clone()
                    .or_else(|| self.inventory.preview.as_ref().map(|p| p.items.clone()))
                {
                    Some(v) => v,
                    None => d
                        .map
                        .as_mut()
                        .context("No map")?
                        .inventory(&mut d.assets, o.x, o.y)?,
                };
                let original = items.clone();
                self.editor.inventory_dialog(h, o.kind, &mut items)?;
                if items != original {
                    self.inventory.items = Some(items);
                }
            }
            1235 => {
                let art = self.edit.get(14) as u32;
                let light = Light {
                    art: if art == u32::MAX { 0x90000000 } else { art },
                    flags: self.edit.get(13) as u32,
                    color: self.edit.get(15) as u32,
                    ..Default::default()
                };
                if let Some(l) = self.editor.light_dialog(h, light)? {
                    for (f, n) in [(13, l.flags), (14, l.art), (15, l.color)] {
                        self.edit.set(f, n as i32)?;
                    }
                }
            }
            art::BASE | art::DESTROYED | art::ITEM => self.pick_picture(h, id)?,
            _ => {
                let page = match id {
                    1079 => "DLG_SCRIPT",
                    1081 if self.edit.obj.kind == 3 => "DLG_FLAGS_SCENERY",
                    1081 => "DLG_FLAGS",
                    1082 => "DLG_WEAPON_DAMAGE",
                    1185 => "DLG_HP",
                    1183 => "DLG_NPC_BASIC_STATS",
                    1200 => "DLG_NPC_DERIVED_STATS",
                    1254 => "DLG_LEVEL",
                    1266 => "DLG_NPC_SPELLS",
                    1267 => "DLG_SKILL",
                    1269 => "DLG_NPC_GENERATOR",
                    1270 => "DLG_BLEND",
                    _ => return Ok(()),
                };
                if matches!(id, 1254 | 1266) {
                    self.finish_scheme(h)?;
                }
                let accepted = self.editor.sheet(
                    h,
                    &mut self.edit,
                    page,
                    self.prototype,
                    &mut self.inventory,
                )?;
                if accepted && id == 1266 {
                    // "No Scheme" is inserted at row zero by property_lists.
                    send(h, 7186, CB_SETCURSEL, 0, 0);
                    self.finish_scheme(h)?;
                }
                if accepted || matches!(id, 1183 | 1185 | 1200) {
                    self.summaries(h, id)?;
                }
            }
        }
        Ok(())
    }
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<Sheet>;
    let Some(cell) = ptr.as_ref() else { return 0 };
    let Ok(mut sheet) = cell.try_borrow_mut() else {
        return 0;
    };
    let result = match msg {
        WM_INITDIALOG => sheet.init(h),
        WM_NOTIFY
            if sheet.page == "DLG_SKILL"
                && l != 0
                && (*(l as *const NMHDR)).code == UDN_DELTAPOS =>
        {
            sheet.skill_change(&mut *(l as *mut NMUPDOWN))
        }
        WM_COMMAND if (w >> 16) as u32 == CBN_KILLFOCUS && w as u16 == 7186 => {
            sheet.finish_scheme(h)
        }
        WM_COMMAND if (w >> 16) as u32 == CBN_SELCHANGE && matches!(w as u16, 7053 | 7187) => {
            sheet.source_changed(h)
        }
        WM_COMMAND
            if (w >> 16) as u32 == EN_KILLFOCUS
                && sheet.page == "DLG_SCRIPT"
                && matches!(w as u16, 7031 | 7033 | 7035 | 7037 | 7039) =>
        {
            sheet.save_attachment(h)
        }
        WM_COMMAND
            if (w >> 16) as u32 == EN_KILLFOCUS
                && (sheet.page.ends_with("_PR")
                    || matches!(
                        sheet.page,
                        "DLG_LEVEL" | "DLG_HP" | "DLG_NPC_BASIC_STATS" | "DLG_WEAPON_DAMAGE"
                    )) =>
        {
            sheet.finish_spinner(h, w as u16 as i32)
        }
        WM_CTLCOLORSTATIC
            if matches!(sheet.page, "DLG_NPC_BASIC_STATS" | "DLG_NPC_DERIVED_STATS") =>
        {
            let id = GetDlgCtrlID(l as HWND);
            let base = match id {
                7202..=7223 if (id - 7202) % 3 == 0 => id - 2,
                7225..=7241 if id % 2 == 1 => id - 1,
                _ => return 0,
            };
            if field(h, id) == field(h, base) {
                return 0;
            }
            SetTextColor(w as HDC, 0xff);
            SetBkColor(w as HDC, GetSysColor(COLOR_BTNFACE));
            return GetSysColorBrush(COLOR_BTNFACE) as isize;
        }
        WM_COMMAND if w >> 16 == 0 => sheet.command(h, w as u16 as i32),
        WM_DRAWITEM if matches!(w as i32, art::BASE | art::DESTROYED | art::ITEM | art::USE) => {
            let item = &*(l as *const DRAWITEMSTRUCT);
            let (width, height) = (item.rcItem.right as usize, item.rcItem.bottom as usize);
            let art = sheet.picture(h, w as i32);
            let d = &mut sheet.editor.doc;
            let pixels = crate::preview::property_image(
                &mut d.assets,
                &d.view,
                art,
                width,
                height,
                w as i32 != art::USE,
            );
            dib(item.hDC, 0, 0, width as _, height as _, &pixels);
            Ok(())
        }
        WM_CLOSE if sheet.requires_ok() => return 1,
        WM_CLOSE => {
            EndDialog(h, 0);
            Ok(())
        }
        _ => return 0,
    };
    if let Err(e) = result {
        message(h, &format!("{e:#}"), MB_ICONERROR);
        if msg == WM_INITDIALOG {
            EndDialog(h, 0);
        }
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn select_key(h: HWND, id: i32, key: i32) -> Result<()> {
        let row = (0..send(h, id, CB_GETCOUNT, 0, 0))
            .find(|&i| send(h, id, CB_GETITEMDATA, i as usize, 0) as i32 == key)
            .with_context(|| format!("{id}: missing {key}"))?;
        send(h, id, CB_SETCURSEL, row as usize, 0);
        assert_eq!(lists::read(h, id)?, key);
        Ok(())
    }

    fn check_placed_owner(sheet: &mut Sheet) -> Result<()> {
        let d = &mut sheet.editor.doc;
        let mut map = Map::new(
            MapInfo {
                id: 0,
                name: "Test".into(),
                x: 65,
                y: 66,
            },
            128,
            128,
            0,
        )?;
        let o = sheet.edit.obj;
        map.place(&mut d.assets, 65, 66, o.proto, o.art)?;
        let mut owner = map.instance(&mut d.assets, 65, 66)?;
        owner.set(22, 765432)?; // Unknown module-specific internal name.
        owner.set(23, 1001)?; // Multiple walls have the same description.
        let (source, control) = if o.kind == 2 {
            owner.set(56, owner.get(56) & !0x200)?;
            (61, 7053)
        } else {
            (239, 7187)
        };
        owner.set(source, 0)?;
        map.update_instance(&mut d.assets, owner)?;
        sheet.edit = map.instance(&mut d.assets, 65, 66)?;
        let before = sheet.edit.bytes()?;
        d.map = Some(map);
        sheet.prototype = false;
        sheet.bindings.clear();
        let h = unsafe {
            CreateDialogParamW(
                sheet.editor.reference.module,
                wide(sheet.page).as_ptr(),
                null_mut(),
                None,
                0,
            )
        };
        ensure!(!h.is_null());
        unsafe { sheet.init(h)? };
        assert_eq!(field(h, 7001), "[765432]");
        assert_eq!(lists::read(h, 7000)?, 1001);
        let names = sheet.editor.doc.assets.table("mes/description.mes")?;
        assert_eq!(field(h, 7000), names[&1001]);
        select_key(h, 7000, 1000)?;
        assert_eq!(field(h, 7000), names[&1000]);
        select_key(h, 7000, 1001)?;
        if o.kind == 16 {
            let id = lists::read(h, 7179)?;
            assert_eq!(
                field(h, 7179),
                sheet.editor.doc.assets.table("mes/stat.mes")?[&(id + 28)]
            );
        }
        sheet.apply(h)?;
        assert_eq!(sheet.edit.bytes()?, before);
        select_key(h, control, 1)?;
        sheet.source_changed(h)?;
        let rolled = sheet.inventory.preview.as_ref().unwrap().items.clone();
        let d = &mut sheet.editor.doc;
        assert_eq!(
            d.map
                .as_mut()
                .unwrap()
                .instance(&mut d.assets, 65, 66)?
                .bytes()?,
            before
        );
        sheet.apply(h)?;
        let preview = sheet.inventory.preview.take().unwrap();
        let d = &mut sheet.editor.doc;
        let mut map = d.map.take().unwrap();
        preview.commit(&mut map, &mut d.assets, sheet.edit.clone(), None)?;
        assert_eq!(map.inventory(&mut d.assets, 65, 66)?, rolled);
        assert_eq!(map.instance(&mut d.assets, 65, 66)?.get(source), 1);
        unsafe { DestroyWindow(h) };
        Ok(())
    }

    fn check_lists(sheet: &mut Sheet, h: HWND) -> Result<()> {
        let mut changed = Vec::new();
        let mut count = 0;
        for &(id, p, before, input) in &sheet.bindings {
            if !matches!(input, Input::List) {
                continue;
            }
            count += 1;
            assert_eq!(lists::read(h, id)?, before);
            let len = send(h, id, CB_GETCOUNT, 0, 0);
            ensure!(len > 0, "{}: {id} empty", sheet.page);
            if matches!(id, 7000 | 7056 | 7176) {
                ensure!(len > 2000, "{id} descriptions");
                ensure!(send(h, id, CB_GETITEMDATA, 0, 0) == 0);
            } else if matches!(id, 7069..=7073 | 7092 | 7137) {
                assert_eq!(send(h, id, CB_GETITEMDATA, 0, 0), 10000);
            }
            if len > 1 {
                let i = (send(h, id, CB_GETCURSEL, 0, 0) + 1) % len;
                let expected = send(h, id, CB_GETITEMDATA, i as usize, 0) as i32;
                assert_ne!(before, expected);
                send(h, id, CB_SETCURSEL, i as usize, 0);
                changed.push((id, p, expected));
            }
        }
        let expected = match sheet.edit.obj.kind {
            2 => 3,
            5 => 12,
            6 | 13 => 10,
            7..=14 => 9,
            16 => 12,
            _ => 2,
        };
        assert_eq!(count, expected, "{}", sheet.page);
        sheet.apply(h)?;
        for (id, p, n) in changed {
            assert_eq!(p.read(&sheet.edit)?, n, "{}: {id}", sheet.page);
        }
        Ok(())
    }
    #[test]
    #[ignore = "requires original 1.0.7.4 and local prototype data"]
    fn installed_property_roundtrips() -> Result<()> {
        let r = Reference::load(&PathBuf::from(env::var("WORLDED_REFERENCE")?).canonicalize()?)?;
        let d = Document::open(&PathBuf::from(env::var("WORLDED_GAME")?), "Arcanum")?;
        let mut editor = Editor::new(r, d, null_mut(), null_mut(), null_mut(), vec![], None);
        let mut seen = std::collections::BTreeSet::new();
        let mut pages = std::collections::BTreeSet::new();
        for p in palette::objects(&mut editor.doc.assets) {
            let k = p.kind as usize;
            if PAGES[k].is_empty() || !seen.insert(k) {
                continue;
            }
            let edit = Instance::prototype(&mut editor.doc.assets, p.id)?;
            let mut list = vec![PAGES[k], "DLG_SCRIPT", "DLG_HP"];
            match k {
                3 => list.push("DLG_FLAGS_SCENERY"),
                5 => list.extend(["DLG_FLAGS", "DLG_WEAPON_DAMAGE"]),
                16 => list.extend([
                    "DLG_FLAGS",
                    "DLG_LEVEL",
                    "DLG_NPC_BASIC_STATS",
                    "DLG_NPC_DERIVED_STATS",
                    "DLG_SKILL",
                    "DLG_NPC_SPELLS",
                    "DLG_BLEND",
                    "DLG_NPC_GENERATOR",
                ]),
                _ => {}
            }
            for page in list {
                pages.insert(page);
                let mut sheet = Sheet {
                    editor: &mut editor,
                    edit: edit.clone(),
                    prototype: true,
                    page,
                    bindings: vec![],
                    attachment: Attachment::default(),
                    inventory: InventoryDraft::default(),
                };
                unsafe {
                    let h = CreateDialogParamW(
                        sheet.editor.reference.module,
                        wide(page).as_ptr(),
                        null_mut(),
                        None,
                        0,
                    );
                    ensure!(!h.is_null(), "{page}");
                    sheet.init(h).with_context(|| page)?;
                    for &(id, _, _, _) in &sheet.bindings {
                        ensure!(!GetDlgItem(h, id).is_null(), "{page}: {id}");
                    }
                    if anchor(h, 1080).is_some() {
                        let captions = sheet.editor.doc.assets.table("oemes/oeflags.mes")?;
                        let mut bottom = 0;
                        assert!(GetDlgItem(h, 3009).is_null());
                        for (key, f, bit) in flag_ids(edit.obj.kind) {
                            let id = 3000 + key;
                            assert_eq!(&field(h, id), &captions[&key], "{page} {id}");
                            assert_eq!(
                                send(h, id, BM_GETCHECK, 0, 0) != 0,
                                edit.get(f) as u32 & (1 << bit) != 0,
                                "{page} {id}"
                            );
                            let mut bounds = RECT::default();
                            assert_ne!(GetWindowRect(GetDlgItem(h, id), &mut bounds), 0);
                            let mut pt = POINT {
                                x: bounds.left,
                                y: bounds.top,
                            };
                            ScreenToClient(h, &mut pt);
                            assert!(pt.y >= bottom, "{page} {id}");
                            bottom = pt.y + bounds.bottom - bounds.top;
                            assert!(bottom <= rect(h).bottom, "{page} {id}");
                        }
                    }
                    if page.ends_with("_PR") {
                        for (anchor_id, id, _) in schema::numbers(edit.obj.kind) {
                            if !GetDlgItem(h, anchor_id).is_null() {
                                assert_eq!(
                                    send(h, id + 1, UDM_GETRANGE, 0, 0) as u32,
                                    0x80007fff,
                                    "{page} {id}"
                                );
                            }
                        }
                        if let Some((id, f)) = schema::lock_stat(edit.obj.kind) {
                            assert_eq!(field(h, id), sheet.edit.get(f).to_string());
                            assert!(!sheet.bindings.iter().any(|b| b.0 == id));
                        }
                    }
                    let mut expected = edit.clone();
                    match page {
                        "DLG_LEVEL" => {
                            assert_eq!(send(h, 3301, UDM_GETRANGE, 0, 0), 51);
                            let level = int_at(&edit, 220, 17)?;
                            map::levels::set_level(
                                &mut expected,
                                &mut sheet.editor.doc.assets,
                                level,
                            )?;
                        }
                        "DLG_NPC_BASIC_STATS" => {
                            assert_eq!(send(h, 7201, UDM_GETRANGE, 0, 0), 1000)
                        }
                        "DLG_HP" => {
                            assert_eq!(send(h, 7006, UDM_GETRANGE, 0, 0) as u32, 0x80007fff)
                        }
                        _ => {}
                    }
                    sheet.apply(h).with_context(|| page)?;
                    ensure!(
                        sheet.edit.bytes()? == expected.bytes()?,
                        "{page}: unchanged fields modified prototype {}",
                        p.id
                    );
                    if page == "DLG_NPC_BASIC_STATS" {
                        for (raw, expected) in [("-1", 0), ("1001", 1000), ("65545", 9)] {
                            label(h, 7200, raw);
                            sheet.finish_spinner(h, 7200)?;
                            assert_eq!(field(h, 7200), expected.to_string());
                            assert_eq!(int_at(&sheet.edit, 220, 0)?, expected);
                            let effective = map::levels::effective(
                                &sheet.edit,
                                &mut sheet.editor.doc.assets,
                                0,
                            );
                            assert_eq!(field(h, 7202), effective.to_string());
                        }
                    }
                    if page == "DLG_LEVEL" {
                        for (raw, level) in [("-1", 0), ("52", 51)] {
                            label(h, 3300, raw);
                            sheet.finish_spinner(h, 3300)?;
                            assert_eq!(field(h, 3300), level.to_string());
                            assert_eq!(sheet.edit.bytes()?, expected.bytes()?);
                        }
                    }
                    if page == "DLG_NPC_PR" {
                        send(h, 7186, CB_SETCURSEL, 1, 0);
                        sheet.finish_scheme(h)?;
                        assert_ne!(sheet.edit.get(245), 0);
                        send(h, 7186, CB_SETCURSEL, 0, 0);
                        sheet.finish_scheme(h)?;
                        assert_eq!(sheet.edit.get(245), 0);
                        for (raw, value) in [
                            ("32768", -32768),
                            ("-32769", 32767),
                            ("99999", -31073),
                            ("invalid", 0),
                        ] {
                            label(h, 7015, raw);
                            sheet.finish_spinner(h, 7015)?;
                            assert_eq!(sheet.edit.get(26), value);
                            assert_eq!(field(h, 7015), value.to_string());
                        }
                    }
                    if matches!(page, "DLG_BLEND" | "DLG_NPC_GENERATOR") {
                        let generator = page == "DLG_NPC_GENERATOR";
                        let toggle = if generator { 1270 } else { 1292 };
                        assert_eq!(
                            field(h, toggle),
                            if checked(h, toggle) { "Yes" } else { "No" }
                        );
                        assert_eq!(send(h, 4401, UDM_GETRANGE, 0, 0), 255);
                        if generator {
                            assert_eq!(send(h, 4403, UDM_GETRANGE, 0, 0), 0x1001f);
                            assert_eq!(send(h, 4405, UDM_GETRANGE, 0, 0), 0x1007f);
                        }
                        for enabled in [false, true] {
                            check(h, toggle, enabled);
                            sheet.command(h, toggle)?;
                            assert_eq!(field(h, toggle), if enabled { "Yes" } else { "No" });
                            for id in 4400..=if generator { 4405 } else { 4401 } {
                                assert_eq!(IsWindowEnabled(GetDlgItem(h, id)) != 0, enabled);
                            }
                        }
                        label(h, 4400, "256");
                        assert!(sheet.apply(h).is_err());
                        label(h, 4400, "198");
                        sheet.apply(h)?;
                        assert_eq!(
                            sheet.edit.get(if generator { 301 } else { 11 })
                                >> if generator { 19 } else { 0 }
                                & 255,
                            198
                        );
                    }
                    if page == "DLG_SCRIPT" {
                        for n in (7032..=7040).step_by(2) {
                            assert_eq!(send(h, n, UDM_GETRANGE, 0, 0) as u32, 0x80007fff);
                        }
                        sheet.attachment.data.id = 30001;
                        sheet.attachment.save(&mut sheet.edit)?;
                        sheet.load_attachment(h, 0)?;
                        assert!(checked(h, 1400));
                        label(h, 7033, "218");
                        check(h, 1135, true);
                        sheet.command(h, 1301)?;
                        sheet.command(h, 1300)?;
                        assert_eq!(field(h, 7031), "30001");
                        assert_eq!(field(h, 7033), "218");
                        assert!(checked(h, 1135));
                        label(h, 7031, "0");
                        sheet.save_attachment(h)?;
                        assert_eq!(field(h, 7033), "0");
                        assert!(!checked(h, 1135));
                        assert!(!checked(h, 1400));
                    } else if page.ends_with("_PR") && anchor(h, 1008).is_some() {
                        let &(id, _, val, _) = sheet
                            .bindings
                            .iter()
                            .find(|row| matches!(row.1, Number(26)))
                            .unwrap();
                        label(h, id, &(val + 1).to_string());
                        sheet.apply(h)?;
                        assert_eq!(sheet.edit.get(26), val + 1);
                    }
                    if page.ends_with("_PR") {
                        art::check(&sheet.edit)?;
                        check_lists(&mut sheet, h)?;
                    }
                    if page == "DLG_WEAPON_DAMAGE" {
                        for i in 0..15 {
                            let id = 7105 + 6 * (i % 5) + 2 * (i / 5);
                            assert_eq!(send(h, id + 1, UDM_GETRANGE, 0, 0), 1000);
                            label(h, id, &(i + 1).to_string());
                        }
                        sheet.apply(h)?;
                        for i in 0..15 {
                            assert_eq!(int_at(&sheet.edit, 116 + i / 5, i % 5)?, i as i32 + 1);
                        }
                        for (id, raw, value) in [(7105, "-1", 0), (7107, "1001", 1000)] {
                            label(h, id, raw);
                            sheet.finish_spinner(h, id)?;
                            assert_eq!(field(h, id), value.to_string());
                        }
                        assert_eq!(sheet.edit.array(116)?[0], (0, 0_i32.to_le_bytes().to_vec()));
                        assert_eq!(int_at(&sheet.edit, 117, 0)?, 1000);
                    }
                    DestroyWindow(h);
                    if page.ends_with("_PR") && matches!(k, 2 | 16) {
                        check_placed_owner(&mut sheet)?;
                    }
                }
            }
        }
        eprintln!("{} templates - kinds {seen:?}", pages.len());
        ensure!(
            seen.contains(&16) && seen.contains(&5),
            "insufficient prototype coverage"
        );
        Ok(())
    }
}
