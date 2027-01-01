//! DLG_INV_CONTAINER and DLG_INV_CRITTER (005569e0, 0055e960).
//! Their controls 2000..2003 are created at run time, after loading the
//! original dialog resource. Keep edits local until the properties sheet OK.
use super::*;
use crate::inv_catalog::Dialog;
use map::instances::inventory::Item;

const TYPE: i32 = 2000;
const AVAILABLE: i32 = 2001;
const CARRIED: i32 = 2002;
const WIELDED: i32 = 2003;
const ADD: i32 = 1177;
const DELETE: i32 = 1181;
const WIELD: i32 = 1180;
const REMOVE: i32 = 1182;

fn selection(h: HWND, id: i32) -> Option<usize> {
    let row = send(h, id, LB_GETCURSEL, 0, 0);
    if row < 0 {
        return None;
    }
    send(h, id, LB_GETITEMDATA, row as _, 0).try_into().ok()
}

fn select(h: HWND, id: i32, index: usize) {
    let count = send(h, id, LB_GETCOUNT, 0, 0).max(0) as usize;
    if let Some(row) = (0..count).find(|&row| send(h, id, LB_GETITEMDATA, row, 0) as usize == index)
    {
        send(h, id, LB_SETCURSEL, row, 0);
    }
}

unsafe fn control(h: HWND, id: i32, left: i32, top: i32, height: i32) -> Result<()> {
    let mut r = RECT {
        left,
        top,
        right: left + 94,
        bottom: top + height,
    };
    ensure!(MapDialogRect(h, &mut r) != 0, "invalid dialog coordinates");
    let (class, style) = if id == TYPE {
        ("COMBOBOX", CBS_DROPDOWNLIST as u32 | CBS_SORT as u32)
    } else {
        (
            "LISTBOX",
            LBS_SORT as u32 | LBS_NOTIFY as u32 | LBS_NOINTEGRALHEIGHT as u32 | WS_HSCROLL,
        )
    };
    let child = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide(class).as_ptr(),
        null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | style,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        h,
        id as _,
        null_mut(),
        null(),
    );
    ensure!(!child.is_null(), "{}", std::io::Error::last_os_error());
    SendMessageW(child, WM_SETFONT, SendMessageW(h, WM_GETFONT, 0, 0) as _, 0);
    Ok(())
}

// LBS_SORT inserts in locale order. Keep the original prototype ID or item
// index on the row, including when several names in description.mes coincide.
fn populate(h: HWND, id: i32, rows: impl Iterator<Item = (usize, String)>) -> Result<()> {
    let old = send(h, id, LB_GETCURSEL, 0, 0).max(0);
    send(h, id, LB_RESETCONTENT, 0, 0);
    let mut labels = Vec::new();
    for (index, name) in rows {
        let name = wide(&name);
        let pos = send(h, id, LB_ADDSTRING, 0, name.as_ptr() as _);
        ensure!(
            pos >= 0 && send(h, id, LB_SETITEMDATA, pos as _, index as _) >= 0,
            "cannot insert inventory entry"
        );
        labels.push(name);
    }
    let count = send(h, id, LB_GETCOUNT, 0, 0);
    if count > 0 {
        send(h, id, LB_SETCURSEL, old.min(count - 1) as _, 0);
    }
    let mut max_width = 0;
    unsafe {
        let list = GetDlgItem(h, id);
        let dc = GetDC(list);
        if !dc.is_null() {
            let font = SendMessageW(list, WM_GETFONT, 0, 0);
            let prev = SelectObject(dc, font as _);
            for name in labels {
                let mut extent = SIZE::default();
                GetTextExtentPoint32W(dc, name.as_ptr(), (name.len() - 1) as _, &mut extent);
                max_width = max_width.max(extent.cx);
            }
            SelectObject(dc, prev);
            ReleaseDC(list, dc);
        }
    }
    send(h, id, LB_SETHORIZONTALEXTENT, (max_width + 6) as _, 0);
    Ok(())
}

impl Dialog {
    fn template(&self) -> &'static str {
        if self.critter {
            "DLG_INV_CRITTER"
        } else {
            "DLG_INV_CONTAINER"
        }
    }
    unsafe fn init(&self, h: HWND) -> Result<()> {
        // The narrow static label in the resource wraps "In Inventory" to
        // a clipped second line with some system fonts. Use its column width.
        let mut label = RECT {
            right: 94,
            bottom: 9,
            ..Default::default()
        };
        MapDialogRect(h, &mut label);
        SetWindowPos(
            GetDlgItem(h, 1176),
            null_mut(),
            0,
            0,
            label.right,
            label.bottom,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        control(h, TYPE, 5, 15, 14)?;
        control(h, AVAILABLE, 5, 34, 133)?;
        control(h, CARRIED, 105, 15, 152)?;
        if self.critter {
            control(h, WIELDED, 205, 15, 152)?;
        }
        combo(h, TYPE, &self.types, 0);
        self.available(h)?;
        self.contents(h)?;
        self.buttons(h);
        Ok(())
    }
    fn available(&self, h: HWND) -> Result<()> {
        let kind = self
            .types
            .get(choice(h, TYPE))
            .context("missing inventory item type")?
            .0;
        populate(
            h,
            AVAILABLE,
            self.catalog
                .iter()
                .filter(|(_, p)| p.kind == kind)
                .map(|(&id, p)| (id as _, p.text.clone())),
        )
    }
    fn contents(&self, h: HWND) -> Result<()> {
        for id in [CARRIED, WIELDED] {
            if id == WIELDED && !self.critter {
                continue;
            }
            populate(
                h,
                id,
                self.items
                    .iter()
                    .enumerate()
                    .filter(|(_, item)| (item.slot >= 1000) == (id == WIELDED))
                    .map(|(i, item)| {
                        (
                            i,
                            self.catalog
                                .get(&item.proto)
                                .map(|p| p.text.clone())
                                .unwrap_or_else(|| item.proto.to_string()),
                        )
                    }),
            )?;
        }
        Ok(())
    }
    fn buttons(&self, h: HWND) {
        let carried = selection(h, CARRIED);
        enable(h, ADD, selection(h, AVAILABLE).is_some());
        enable(h, DELETE, carried.is_some());
        if self.critter {
            enable(h, WIELD, carried.and_then(|i| self.free_slot(i)).is_some());
            enable(h, REMOVE, selection(h, WIELDED).is_some());
        }
    }
    fn command(&mut self, h: HWND, id: i32, notification: u32) -> Result<()> {
        match (id, notification) {
            (TYPE, CBN_SELCHANGE) => self.available(h)?,
            (ADD, 0) => {
                let Some(proto) = selection(h, AVAILABLE) else {
                    return Ok(());
                };
                self.items.push(Item {
                    id: [0; 24],
                    proto: proto as u32,
                    slot: -1,
                });
                self.contents(h)?;
                select(h, CARRIED, self.items.len() - 1);
            }
            (DELETE, 0) => {
                if let Some(i) = selection(h, CARRIED).filter(|&i| i < self.items.len()) {
                    self.items.remove(i);
                    self.contents(h)?;
                }
            }
            (WIELD | REMOVE, 0) if self.critter => {
                let (from, to) = if id == WIELD {
                    (CARRIED, WIELDED)
                } else {
                    (WIELDED, CARRIED)
                };
                let Some(i) = selection(h, from).filter(|&i| i < self.items.len()) else {
                    return Ok(());
                };
                self.items[i].slot = if id == REMOVE {
                    -1
                } else if let Some(slot) = self.free_slot(i) {
                    slot
                } else {
                    return Ok(());
                };
                self.contents(h)?;
                select(h, to, i);
            }
            _ => {}
        }
        self.buttons(h);
        Ok(())
    }
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<Dialog>;
    let Some(cell) = ptr.as_ref() else {
        return 0;
    };
    let Ok(mut state) = cell.try_borrow_mut() else {
        return 0;
    };
    let result = match msg {
        WM_INITDIALOG => state.init(h),
        WM_CLOSE => {
            EndDialog(h, 0);
            return 1;
        }
        WM_COMMAND if w == 1 || w == 2 => {
            EndDialog(h, (w == 1) as isize);
            return 1;
        }
        WM_COMMAND => state.command(h, w as u16 as i32, (w >> 16) as u32),
        _ => return 0,
    };
    if let Err(e) = result {
        message(h, &format!("{e:#}"), MB_ICONWARNING);
        if msg == WM_INITDIALOG {
            EndDialog(h, 0);
        }
    }
    1
}

impl Editor {
    pub(super) fn inventory_dialog(
        &mut self,
        h: HWND,
        kind: u32,
        items: &mut Vec<Item>,
    ) -> Result<()> {
        if self.prototypes.is_empty() {
            self.prototypes = palette::objects(&mut self.doc.assets);
        }
        let state = Dialog::new(&mut self.doc.assets, &self.prototypes, kind, items)?;
        let template = wide(state.template());
        let state = RefCell::new(state);
        let answer = unsafe {
            DialogBoxParamW(
                self.reference.module,
                template.as_ptr(),
                h,
                Some(procedure),
                &state as *const _ as _,
            )
        };
        ensure!(answer != -1, "{}", std::io::Error::last_os_error());
        if answer == 1 {
            *items = state.into_inner().items;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires original 1.0.7.4 and local game data"]
    fn installed_inventory_controls() -> Result<()> {
        let reference =
            Reference::load(&PathBuf::from(env::var("WORLDED_REFERENCE")?).canonicalize()?)?;
        let mut assets = Assets::open(&PathBuf::from(env::var("WORLDED_GAME")?), "Arcanum")?;
        let prototypes = palette::objects(&mut assets);
        for kind in [2, 16] {
            let state = Dialog::new(&mut assets, &prototypes, kind, &[])?;
            let template = wide(state.template());
            let state = RefCell::new(state);
            unsafe {
                let h = CreateDialogParamW(
                    reference.module,
                    template.as_ptr(),
                    null_mut(),
                    Some(procedure),
                    &state as *const _ as _,
                );
                ensure!(!h.is_null(), "{}", std::io::Error::last_os_error());
                assert_eq!(send(h, TYPE, CB_GETCOUNT, 0, 0), 10);
                assert_eq!(field(h, TYPE), state.borrow().types[0].1);
                assert_eq!(
                    send(h, AVAILABLE, LB_GETCOUNT, 0, 0) as usize,
                    prototypes.iter().filter(|p| p.kind == 5).count()
                );
                assert_eq!(GetDlgItem(h, WIELDED).is_null(), kind == 2);
                for (id, button) in [
                    (AVAILABLE, ADD),
                    (CARRIED, if kind == 2 { DELETE } else { WIELD }),
                    (WIELDED, REMOVE),
                ] {
                    if id == WIELDED && kind == 2 {
                        continue;
                    }
                    let (mut list, mut action) = (RECT::default(), RECT::default());
                    assert_ne!(GetWindowRect(GetDlgItem(h, id), &mut list), 0);
                    assert_ne!(GetWindowRect(GetDlgItem(h, button), &mut action), 0);
                    assert!(list.bottom <= action.top && list.left == action.left);
                }
                let command = |id: i32| {
                    SendMessageW(h, WM_COMMAND, id as _, 0);
                };
                command(ADD);
                command(ADD);
                assert_eq!(send(h, CARRIED, LB_GETCOUNT, 0, 0), 2);
                assert_eq!(selection(h, CARRIED), Some(1));
                if kind == 16 {
                    command(WIELD);
                    assert_eq!(send(h, WIELDED, LB_GETCOUNT, 0, 0), 1);
                    assert_eq!(state.borrow().items[1].slot, 1004);
                    assert_eq!(IsWindowEnabled(GetDlgItem(h, WIELD)), 0);
                    command(REMOVE);
                    assert_eq!(state.borrow().items[1].slot, -1);
                    assert_eq!(send(h, WIELDED, LB_GETCOUNT, 0, 0), 0);
                }
                command(DELETE);
                assert_eq!(state.borrow().items.len(), 1);
                for row in 0..10 {
                    send(h, TYPE, CB_SETCURSEL, row, 0);
                    SendMessageW(
                        h,
                        WM_COMMAND,
                        TYPE as usize | ((CBN_SELCHANGE as usize) << 16),
                        0,
                    );
                    let target = state.borrow().types[choice(h, TYPE)].0;
                    assert_eq!(
                        send(h, AVAILABLE, LB_GETCOUNT, 0, 0) as usize,
                        prototypes.iter().filter(|p| p.kind == target).count()
                    );
                }
                DestroyWindow(h);
            }
        }
        Ok(())
    }
}
