//! Win32 mode selection and property export, owned by the active editor.
use super::*;
use crate::{document::HouseForm, map::updates::housing::FIELDS};

unsafe fn child(h: HWND, id: i32, class: &str, name: &str, style: u32, r: [i32; 4]) -> HWND {
    let [x, y, w, height] = r;
    let out = CreateWindowExW(
        if matches!(class, "EDIT" | "LISTBOX") {
            WS_EX_CLIENTEDGE
        } else {
            0
        },
        wide(class).as_ptr(),
        wide(name).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        w,
        height,
        h,
        id as HMENU,
        GetModuleHandleW(null()),
        null(),
    );
    SendMessageW(
        out,
        WM_SETFONT,
        SendMessageW(h, WM_GETFONT, 0, 0) as usize,
        1,
    );
    out
}
pub(super) unsafe fn add_modes(h: HWND) {
    let mut bounds = RECT::default();
    GetWindowRect(h, &mut bounds);
    let width = rect(h).right;
    let delta = (width * 40 + 148) / 296;
    SetWindowPos(
        h,
        null_mut(),
        0,
        0,
        bounds.right - bounds.left,
        bounds.bottom - bounds.top + delta,
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
    );
    let mut item = GetWindow(h, GW_CHILD);
    while !item.is_null() {
        GetWindowRect(item, &mut bounds);
        let mut p = POINT {
            x: bounds.left,
            y: bounds.top,
        };
        ScreenToClient(h, &mut p);
        SetWindowPos(
            item,
            null_mut(),
            p.x,
            p.y + delta,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        );
        item = GetWindow(item, GW_HWNDNEXT);
    }
    for (i, (cmd, name)) in crate::document::START_CHOICES.into_iter().enumerate() {
        let scale = |v: i32| (width * v + 148) / 296;
        child(
            h,
            cmd as i32,
            "BUTTON",
            name,
            WS_TABSTOP,
            [scale(8 + i as i32 * 142), scale(8), scale(136), scale(25)],
        );
    }
}

// DLGTEMPLATE with a system dialog font and no static children. Win32
// requires DWORD alignment. MapDialogRect scales all rows with that font.
fn property_template() -> Vec<u32> {
    let style = WS_POPUP
        | WS_CAPTION
        | WS_SYSMENU
        | DS_MODALFRAME as u32
        | DS_SETFONT as u32
        | DS_CENTER as u32;
    let mut words = vec![
        style as u16,
        (style >> 16) as u16,
        0,
        0,
        0,
        0,
        0,
        416,
        330,
        0,
        0,
    ];
    words.extend(wide("Edwin Harrow — New property"));
    words.push(8);
    words.extend(wide("MS Shell Dlg"));
    words.push(0);
    words
        .chunks_exact(2)
        .map(|p| p[0] as u32 | ((p[1] as u32) << 16))
        .collect()
}
unsafe fn populate(h: HWND, form: &HouseForm) -> Result<()> {
    let control = |id, class: &str, name: &str, style, [x, y, w, height]: [i32; 4]| -> Result<()> {
        let mut r = RECT {
            left: x,
            top: y,
            right: w,
            bottom: height,
        };
        MapDialogRect(h, &mut r);
        ensure!(
            !child(
                h,
                id,
                class,
                name,
                style,
                [r.left, r.top, r.right, r.bottom]
            )
            .is_null(),
            "Cannot create {class} control {id}"
        );
        Ok(())
    };
    let label = |s: &str, r| control(-1, "STATIC", s, 0, r);
    let edit = |id, v: &str, r| control(id, "EDIT", v, WS_TABSTOP | ES_AUTOHSCROLL as u32, r);
    let p = &form.data;
    label(
        &format!(
            "Sector {}, {}     {}",
            form.sector[0],
            form.sector[1],
            form.update.summary()
        ),
        [8, 7, 400, 12],
    )?;
    for (i, (s, v, x, y, w)) in [
        ("Scene ID", p.id.clone(), 8, 23, 126),
        ("Price", p.price.to_string(), 201, 23, 65),
        ("Slot", p.slot.to_string(), 330, 23, 36),
        ("Ownership global", p.globals[0].to_string(), 8, 43, 60),
        ("Discovery global", p.globals[1].to_string(), 147, 43, 60),
        ("Key ID", p.key.to_string(), 286, 43, 58),
    ]
    .into_iter()
    .enumerate()
    {
        let dx = if i == 1 || i == 2 { 40 } else { 64 };
        label(s, [x, y + 2, dx, 12])?;
        edit(100 + i as i32, &v, [x + dx, y, w, 14])?;
    }
    label(
        "Check the suggested IDs against scripts and other contributions before submission.",
        [8, 62, 400, 12],
    )?;
    label("English", [72, 79, 165, 11])?;
    label("Français", [243, 79, 165, 11])?;
    for (i, (y, height)) in [(91, 14), (109, 14), (127, 31), (162, 31), (197, 14)]
        .into_iter()
        .enumerate()
    {
        label(FIELDS[i], [8, y + 2, 62, 12])?;
        for (lang, row) in p.text.iter().enumerate() {
            let style = if height > 14 {
                WS_VSCROLL | (ES_MULTILINE | ES_AUTOVSCROLL | ES_WANTRETURN) as u32
            } else {
                ES_AUTOHSCROLL as u32
            };
            control(
                200 + i as i32 + 10 * lang as i32,
                "EDIT",
                &row[i],
                WS_TABSTOP | style,
                [72 + 171 * lang as i32, y, 165, height],
            )?;
        }
    }
    label(
        "Doors and chests share the property key. Select new NPCs to act as guards.",
        [8, 220, 400, 11],
    )?;
    control(
        300,
        "LISTBOX",
        "",
        WS_TABSTOP | WS_VSCROLL | (LBS_MULTIPLESEL | LBS_NOINTEGRALHEIGHT) as u32,
        [8, 234, 400, 59],
    )?;
    for (guid, proto, x, y) in form.update.agents() {
        let row = send(
            h,
            300,
            LB_ADDSTRING,
            0,
            wide(&format!("Guard · {proto} ({x}, {y})")).as_ptr() as _,
        );
        if p.guards.contains(&guid) {
            send(h, 300, LB_SETSEL, 1, row);
        }
    }
    control(
        IDOK,
        "BUTTON",
        "Export for review...",
        WS_TABSTOP | BS_DEFPUSHBUTTON as u32,
        [256, 307, 94, 15],
    )?;
    control(IDCANCEL, "BUTTON", "Cancel", WS_TABSTOP, [358, 307, 50, 15])
}

unsafe fn read_listing(h: HWND, form: &mut HouseForm) -> Result<()> {
    let p = &mut form.data;
    p.id = field(h, 100).trim().to_owned();
    for (i, name) in [
        "Price",
        "Slot",
        "Ownership global",
        "Discovery global",
        "Key ID",
    ]
    .iter()
    .enumerate()
    {
        let n = field(h, 101 + i as i32)
            .trim()
            .parse()
            .with_context(|| format!("Invalid {name}"))?;
        match i {
            0 => p.price = n,
            1 => p.slot = n,
            2 | 3 => p.globals[i - 2] = n,
            _ => p.key = n,
        }
    }
    for (lang, row) in p.text.iter_mut().enumerate() {
        for (i, s) in row.iter_mut().enumerate() {
            let ctl = GetDlgItem(h, 200 + i as i32 + 10 * lang as i32);
            let mut buf = vec![0; GetWindowTextLengthW(ctl) as usize + 1];
            let n = GetWindowTextW(ctl, buf.as_mut_ptr(), buf.len() as i32);
            *s = String::from_utf16(&buf[..n as usize])?.replace("\r\n", "\n");
        }
    }
    p.guards.clear();
    for (i, (guid, ..)) in form.update.agents().into_iter().enumerate() {
        if send(h, 300, LB_GETSEL, i, 0) > 0 {
            p.guards.insert(guid);
        }
    }
    Ok(())
}
struct State<'a> {
    form: HouseForm,
    doc: &'a Document,
    output: Option<PathBuf>,
}
unsafe extern "system" fn property_proc(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
        let state = &*(l as *const RefCell<State>);
        if let Err(e) = populate(h, &state.borrow().form) {
            message(h, &e.to_string(), MB_ICONWARNING);
            EndDialog(h, 0);
        }
        return 1;
    }
    if msg == WM_CLOSE || msg == WM_COMMAND && w as u16 as i32 == IDCANCEL {
        EndDialog(h, 0);
        return 1;
    }
    if msg != WM_COMMAND || w as u16 as i32 != IDOK {
        return 0;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<State>;
    if ptr.is_null() {
        return 0;
    }
    let Ok(mut state) = (*ptr).try_borrow_mut() else {
        return 0;
    };
    match read_listing(h, &mut state.form).and_then(|_| state.form.export(state.doc)) {
        Ok(Some(path)) => {
            state.output = Some(path);
            EndDialog(h, 1);
        }
        Ok(None) => {}
        Err(e) => {
            message(h, &format!("{e:#}"), MB_ICONWARNING);
        }
    }
    1
}
impl Editor {
    pub(super) fn export_house(&mut self) -> Result<Option<PathBuf>> {
        let Some(form) = HouseForm::open(&mut self.doc)? else {
            return Ok(None);
        };
        let state = RefCell::new(State {
            form,
            doc: &self.doc,
            output: None,
        });
        let template = property_template();
        // Synchronous modal call. Both state and template outlive its callbacks.
        let result = unsafe {
            DialogBoxIndirectParamW(
                GetModuleHandleW(null()),
                template.as_ptr().cast(),
                self.hwnd,
                Some(property_proc),
                &state as *const _ as _,
            )
        };
        ensure!(result != -1, "{}", std::io::Error::last_os_error());
        Ok(state.into_inner().output)
    }
}

#[cfg(test)]
pub(super) unsafe fn check_property_dialog(
    editor: &mut Editor,
    snapshot: unsafe fn(HWND, usize) -> Result<()>,
) -> Result<()> {
    let d = &mut editor.doc;
    let p = palette::objects(&mut d.assets)
        .into_iter()
        .find(|p| p.id == 3044)
        .context("No chest")?;
    let m = d.map.as_mut().unwrap();
    let mut brush = m.prototype_brush(&mut d.assets, &p, None, 50)?;
    brush.position((d.view.x, d.view.y), (0, 0));
    m.commit_brush(&mut d.assets, brush)?;
    let form = HouseForm::open(d)?.context("Missing catalogue")?;
    let state = RefCell::new(State {
        form,
        doc: d,
        output: None,
    });
    let template = property_template();
    let h = CreateDialogIndirectParamW(
        GetModuleHandleW(null()),
        template.as_ptr().cast(),
        editor.hwnd,
        Some(property_proc),
        &state as *const _ as _,
    );
    ensure!(!h.is_null(), "{}", std::io::Error::last_os_error());
    assert_eq!(field(h, 101), "10000");
    assert_eq!(field(h, IDOK), "Export for review...");
    snapshot(h, 105)?;
    label(h, 100, "maison");
    label(h, 210, "Résidence");
    read_listing(h, &mut state.borrow_mut().form)?;
    assert_eq!(state.borrow().form.data.text[1][0], "Résidence");
    DestroyWindow(h);
    Ok(())
}

impl Editor {
    pub(super) fn mode_labels(&self) {
        // Reload the resource label when returning to a module, including its accelerator.
        unsafe {
            let original = LoadMenuW(self.reference.module, wide("TIGMENU").as_ptr());
            if original.is_null() {
                return;
            }
            let menu = GetMenu(self.hwnd);
            let mut original_text = [0u16; 256];
            let cmd = 40005;
            {
                let n = GetMenuStringW(
                    original,
                    cmd,
                    original_text.as_mut_ptr(),
                    original_text.len() as i32,
                    MF_BYCOMMAND,
                );
                if n <= 0 {
                    DestroyMenu(original);
                    return;
                }
                let raw = String::from_utf16_lossy(&original_text[..n as usize]);
                let caption = if self.doc.campaign() {
                    let accelerator = raw.find('\t').map_or("", |i| &raw[i..]);
                    let action = if self.house {
                        "Export Edwin Harrow property..."
                    } else {
                        "Export Renaissance update..."
                    };
                    format!("{action}{accelerator}")
                } else {
                    raw
                };
                ModifyMenuW(
                    menu,
                    cmd,
                    MF_BYCOMMAND | MF_STRING,
                    cmd as usize,
                    wide(&caption).as_ptr(),
                );
            }
            DestroyMenu(original);
            DrawMenuBar(self.hwnd);
        }
    }
}
