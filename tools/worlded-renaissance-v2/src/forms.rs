use super::*;
use crate::document::{JumpDialog, ScriptData, ScriptDialog};

// Original dynamic edit/spinner pairs begin at 5350 (00557360/005573D0).
unsafe fn script_number(h: HWND, anchor: i32, id: i32, value: i32, max: i32) {
    spinner(h, anchor, id, value, 0..=max, 42)
}

pub(super) unsafe fn spinner(
    h: HWND,
    anchor: i32,
    id: i32,
    value: i32,
    range: std::ops::RangeInclusive<i32>,
    width: i32,
) {
    let mut r = RECT::default();
    GetWindowRect(GetDlgItem(h, anchor), &mut r);
    let mut size = RECT {
        left: 0,
        top: 0,
        right: width,
        bottom: 13,
    };
    MapDialogRect(h, &mut size);
    let mut p = POINT {
        x: r.right,
        y: r.top - (size.bottom / 10).max(1),
    };
    ScreenToClient(h, &mut p);
    spinner_at(h, id, value, range, [p.x, p.y, size.right, size.bottom]);
}

pub(super) unsafe fn spinner_at(
    h: HWND,
    id: i32,
    value: i32,
    range: std::ops::RangeInclusive<i32>,
    [x, y, width, height]: [i32; 4],
) {
    let edit = CreateWindowExW(
        WS_EX_CLIENTEDGE,
        wide("EDIT").as_ptr(),
        wide(&value.to_string()).as_ptr(),
        WS_CHILD
            | WS_VISIBLE
            | WS_TABSTOP
            | ES_RIGHT as u32
            | if (5350..5360).contains(&id) {
                ES_NUMBER as u32
            } else {
                0
            },
        x,
        y,
        width,
        height,
        h,
        id as usize as _,
        null_mut(),
        null(),
    );
    SendMessageW(edit, WM_SETFONT, SendMessageW(h, WM_GETFONT, 0, 0) as _, 1);
    let spin = CreateWindowExW(
        0,
        wide("msctls_updown32").as_ptr(),
        null(),
        WS_CHILD
            | WS_VISIBLE
            | (UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS | UDS_NOTHOUSANDS),
        0,
        0,
        0,
        0,
        h,
        (id + 1) as usize as _,
        null_mut(),
        null(),
    );
    SendMessageW(spin, UDM_SETBUDDY, edit as usize, 0);
    SendMessageW(
        spin,
        UDM_SETRANGE32,
        *range.start() as usize,
        *range.end() as isize,
    );
    SendMessageW(spin, UDM_SETPOS32, 0, value as isize);
}

// Store the game ID on each sorted Windows row, as in 004064E0 and 0040AB60.
fn select_value(h: HWND, control: i32, choices: &[(u32, String)], value: i32) {
    let current = choices
        .iter()
        .position(|v| v.0 as i32 == value)
        .unwrap_or(0);
    combo(h, control, choices, current);
    for row in 0..choices.len() {
        let index = send(h, control, CB_GETITEMDATA, row, 0) as usize;
        if let Some((id, _)) = choices.get(index) {
            send(h, control, CB_SETITEMDATA, row, *id as i32 as isize);
        }
    }
}

enum Form {
    Name {
        mode: Option<u32>,
        delete: bool,
        title: String,
        list: String,
        edit: String,
        check: String,
        start: Option<String>,
        multiplayer: bool,
        names: Vec<String>,
        value: String,
    },
    Size {
        choices: Vec<(u32, String)>,
        width: i32,
        height: i32,
        terrain: u32,
    },
    Destination(JumpDialog),
    Script(ScriptDialog),
    Sector {
        cmd: u32,
        props: map::SectorProperties,
        options: Vec<(u32, String)>,
        generate: Option<String>,
    },
    About(String),
}

impl Form {
    unsafe fn init(&self, h: HWND) {
        match self {
            Form::Name {
                title,
                list,
                edit,
                check,
                start,
                mode,
                delete,
                multiplayer: _,
                names,
                value,
            } => {
                SetWindowTextW(h, wide(title).as_ptr());
                if mode.is_some() {
                    super::renaissance::add_modes(h);
                }
                label(h, 1095, list);
                label(h, 1096, edit);
                label(h, 1094, value);
                let open = title == "Open Map";
                ShowWindow(GetDlgItem(h, 1109), if open { SW_SHOW } else { SW_HIDE });
                enable(h, 1109, open && *delete && !names.is_empty());
                enable(h, 1094, !open);
                ShowWindow(GetDlgItem(h, 1097), SW_HIDE);
                if !check.is_empty() {
                    label(h, 1097, check);
                    ShowWindow(GetDlgItem(h, 1097), SW_SHOW);
                    enable(h, 1097, !open);
                }
                for name in names {
                    send(h, 1091, LB_ADDSTRING, 0, wide(name).as_ptr() as _);
                }
                if !names.is_empty() {
                    send(h, 1091, LB_SETCURSEL, 0, 0);
                    select_name(h, open, start.as_deref());
                }
                SetFocus(GetDlgItem(h, if names.is_empty() { 1094 } else { 1091 }));
            }
            Form::Size {
                choices,
                width,
                height,
                ..
            } => {
                combo(h, 1045, choices, usize::MAX);
                label(h, 1020, &width.to_string());
                label(h, 1021, &height.to_string());
            }
            Form::Destination(j) => {
                select_value(h, 1030, &j.choices, j.dest.map);
                label(h, 1028, &j.x);
                label(h, 1021, &j.y);
            }
            Form::Script(s) => {
                if let Some(id) = s.number {
                    script_number(h, 1096, 5350, id, 32767);
                } else {
                    label(h, 1075, &s.data.id.to_string());
                    for i in 0..32 {
                        CheckDlgButton(
                            h,
                            1104 + i,
                            (s.data.flags & ScriptDialog::mask(i as u32) != 0) as u32,
                        );
                    }
                    for (i, n) in s.data.counters.iter().enumerate() {
                        script_number(h, 1172 + i as i32, 5350 + 2 * i as i32, i32::from(*n), 255);
                    }
                }
            }
            Form::Sector {
                cmd,
                props,
                options,
                generate,
            } => {
                let select = |id, value| select_value(h, id, options, value);
                match cmd {
                    40171 => {
                        send(h, 1088, TBM_SETRANGE, 1, (200 << 16) | 0xff38);
                        send(h, 1088, TBM_SETPOS, 1, props.aptitude as _);
                        label(h, 1090, &props.aptitude.to_string());
                    }
                    40159 => {
                        select(1082, props.townmap);
                        enable(h, 1083, generate.is_some() && props.townmap != 0);
                    }
                    40158 | 40160 => {
                        let title = crate::document::lighting_title(*cmd);
                        SetWindowTextW(h, wide(title).as_ptr());
                        select(1078, props.light);
                        for id in 1079..=1081 {
                            enable(h, id, *cmd == 40158);
                        }
                        if *cmd == 40158 {
                            label(h, 1079, &props.aptitude.to_string());
                        }
                    }
                    40161 => {
                        for (i, current) in [(0, props.music), (1, props.ambient)] {
                            // 00560860 anchors each combo to its label's upper-right corner.
                            let mut bounds = RECT {
                                left: 0,
                                top: -2,
                                right: 128,
                                bottom: 180,
                            };
                            MapDialogRect(h, &mut bounds);
                            let mut anchor = RECT::default();
                            GetWindowRect(GetDlgItem(h, 1084 + i), &mut anchor);
                            let mut origin = POINT {
                                x: anchor.right,
                                y: anchor.top,
                            };
                            ScreenToClient(h, &mut origin);
                            let handle = CreateWindowExW(
                                WS_EX_CLIENTEDGE,
                                wide("COMBOBOX").as_ptr(),
                                null(),
                                WS_VISIBLE
                                    | WS_CHILD
                                    | WS_TABSTOP
                                    | CBS_DROPDOWNLIST as u32
                                    | WS_VSCROLL,
                                origin.x,
                                origin.y + bounds.top,
                                bounds.right,
                                bounds.bottom,
                                h,
                                (1900 + i) as _,
                                null_mut(),
                                null(),
                            );
                            SendMessageW(
                                handle,
                                WM_SETFONT,
                                SendMessageW(h, WM_GETFONT, 0, 0) as _,
                                1,
                            );
                            select(1900 + i, current);
                        }
                    }
                    _ => {}
                }
            }
            Form::About(text) => label(h, 1010, text),
        }
    }
    unsafe fn accept(&mut self, h: HWND) -> Result<()> {
        match self {
            Form::Name {
                value, multiplayer, ..
            } => {
                *multiplayer = send(h, 1097, BM_GETCHECK, 0, 0) == 1;
                *value = field(h, 1094).trim().to_owned();
                ensure!(valid_name(value), "Invalid name");
            }
            Form::Size {
                choices,
                width,
                height,
                terrain,
            } => {
                *width = field(h, 1020).parse()?;
                *height = field(h, 1021).parse()?;
                ensure!(
                    (1..=4096).contains(width) && (1..=4096).contains(height),
                    "Invalid dimensions"
                );
                *terrain = choices.get(choice(h, 1045)).context("Invalid terrain")?.0;
            }
            Form::Destination(j) => {
                j.dest.map = choice(h, 1030) as i32;
                j.x = field(h, 1028);
                j.y = field(h, 1021);
                j.destination()?;
            }
            Form::Script(s) => {
                if let Some(n) = &mut s.number {
                    let id = field(h, 5350).parse::<i32>()?;
                    ensure!((0..=32767).contains(&id), "0..32767");
                    *n = id;
                } else {
                    s.data.flags = (0..32).fold(0, |bits, i| {
                        bits | (IsDlgButtonChecked(h, 1104 + i) * ScriptDialog::mask(i as u32))
                    });
                    for (i, n) in s.data.counters.iter_mut().enumerate() {
                        *n = field(h, 5350 + i as i32 * 2).parse()?;
                    }
                }
            }
            Form::Sector { cmd, props, .. } => {
                let selected = |id| {
                    let value = choice(h, id) as i32;
                    ensure!(value >= 0, "No selection");
                    Ok::<_, anyhow::Error>(value)
                };
                match cmd {
                    40171 => props.aptitude = send(h, 1088, WM_USER /* TBM_GETPOS */, 0, 0) as i32,
                    40159 => props.townmap = selected(1082)?,
                    40158 | 40160 => {
                        props.light = selected(1078)?;
                        if *cmd == 40158 {
                            props.aptitude = field(h, 1079).parse::<i32>().unwrap_or(0);
                            ensure!(
                                (0..=23).contains(&props.aptitude),
                                "Hour must be between 0 and 23"
                            );
                        }
                    }
                    40161 => {
                        props.music = selected(1900)?;
                        props.ambient = selected(1901)?;
                    }
                    _ => {}
                }
            }
            Form::About(_) => {}
        }
        Ok(())
    }
}
pub(super) fn valid_name(s: &str) -> bool {
    !s.is_empty()
        && s.len() < 256
        && !s.ends_with(['.', ' '])
        && !s.contains(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
        && !s.contains(char::is_control)
}
fn select_name(h: HWND, open: bool, start: Option<&str>) {
    let index = send(h, 1091, LB_GETCURSEL, 0, 0);
    let len = send(h, 1091, LB_GETTEXTLEN, index as usize, 0);
    if !(0..512).contains(&len) {
        return;
    }
    let mut buf = [0u16; 513];
    send(h, 1091, LB_GETTEXT, index as usize, buf.as_mut_ptr() as _);
    let entry = String::from_utf16_lossy(&buf[..len as usize]);
    let value = if open {
        entry.split_once(" - ").map_or(entry.as_str(), |(_, s)| s)
    } else {
        entry.as_str()
    };
    label(h, 1094, value);
    if open {
        send(
            h,
            1097,
            BM_SETCHECK,
            start.is_some_and(|s| s.eq_ignore_ascii_case(value)) as usize,
            0,
        );
    }
}

unsafe extern "system" fn dialog(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_INITDIALOG {
        SetWindowLongPtrW(h, GWLP_USERDATA, l);
        let form = &*(l as *const RefCell<Form>);
        form.borrow().init(h);
        return (!matches!(*form.borrow(), Form::Name { .. } | Form::Destination(_))) as isize;
    }
    if msg == WM_CLOSE {
        EndDialog(h, 0);
        return 1;
    }
    if msg == WM_HSCROLL && l != 0 && l as HWND == GetDlgItem(h, 1088) {
        label(
            h,
            1090,
            &send(h, 1088, WM_USER /* TBM_GETPOS */, 0, 0).to_string(),
        );
        return 1;
    }
    if msg != WM_COMMAND {
        return 0;
    }
    if w as u16 == 1089 && !GetDlgItem(h, 1088).is_null() {
        send(h, 1088, TBM_SETPOS, 1, 0);
        label(h, 1090, "0");
        return 1;
    }
    let id = w as u16 as i32;
    if matches!(id, 1080 | 1081) && !GetDlgItem(h, 1078).is_null() && !GetDlgItem(h, 1079).is_null()
    {
        let hour = field(h, 1079).parse::<i32>().unwrap_or(0);
        label(
            h,
            1079,
            &crate::document::step_hour(hour, id == 1080).to_string(),
        );
        return 1;
    }
    if id == IDCANCEL {
        EndDialog(h, 0);
        return 1;
    }
    let ptr = GetWindowLongPtrW(h, GWLP_USERDATA) as *const RefCell<Form>;
    if ptr.is_null() {
        return 0;
    }
    let Ok(mut form) = (*ptr).try_borrow_mut() else {
        return 0;
    };
    if let Form::Sector {
        cmd: 40159,
        generate,
        ..
    } = &*form
    {
        if id == 1082 && (w >> 16) as u32 == CBN_SELCHANGE {
            enable(h, 1083, generate.is_some() && choice(h, 1082) as i32 > 0);
            return 1;
        }
        if id == 1083 {
            let Some(prompt) = generate else { return 1 };
            if choice(h, 1082) as i32 <= 0
                || MessageBoxW(
                    h,
                    wide(prompt).as_ptr(),
                    wide("Generate Data?").as_ptr(),
                    MB_YESNO | MB_ICONQUESTION,
                ) != IDYES
            {
                return 1;
            }
        }
    }
    if let Form::Script(s) = &mut *form {
        if id == 1251 && s.number.is_some() {
            label(h, 5350, "0");
            return 1;
        }
    }
    if matches!(id, 41001 | 41002) {
        if let Form::Name {
            mode: Some(mode), ..
        } = &mut *form
        {
            *mode = id as u32;
            EndDialog(h, 1);
        }
        return 1;
    }
    if id == 1091 && matches!((w >> 16) as u32, LBN_SELCHANGE | LBN_DBLCLK) {
        if let Form::Name { title, start, .. } = &*form {
            select_name(h, title == "Open Map", start.as_deref());
        }
        if w >> 16 == LBN_SELCHANGE as usize {
            return 1;
        }
    } else if id != IDOK
        && !(id == 1109 && matches!(*form, Form::Name { delete: true, .. }))
        && !(id == 1075 && matches!(*form, Form::Script(_)))
        && !(id == 1083 && matches!(*form, Form::Sector { cmd: 40159, .. }))
    {
        return 0;
    }
    match form.accept(h) {
        Ok(()) => {
            if let Form::Name { mode, .. } = &mut *form {
                if id == 1109 {
                    *mode = Some(1109);
                }
            }
            if id == 1075 {
                if let Form::Script(s) = &mut *form {
                    s.change_number();
                }
            }
            if id == 1083 {
                if let Form::Sector { cmd, .. } = &mut *form {
                    *cmd = 1083;
                }
            }
            EndDialog(h, 1);
        }
        Err(e) => {
            if matches!(*form, Form::Sector { cmd: 40158, .. }) {
                MessageBoxW(
                    h,
                    wide(&e.to_string()).as_ptr(),
                    wide("Invalid hour").as_ptr(),
                    MB_ICONWARNING,
                );
            } else {
                message(h, &e.to_string(), MB_ICONWARNING);
            }
        }
    }
    1
}
impl Editor {
    fn ask(&self, form: Form) -> Result<Option<Form>> {
        let name = wide(if matches!(&form, Form::Script(s) if s.number.is_some()) {
            "DLG_SCRIPT_ID"
        } else {
            "DLG_SCRIPT_DATA"
        });
        let template = match form {
            Form::Name { .. } => resource(176),
            Form::Size { .. } => resource(136),
            Form::Destination(_) => resource(149),
            Form::Script(_) => name.as_ptr(),
            Form::Sector { cmd, .. } => resource(match cmd {
                40159 => 170,
                40158 | 40160 => 169,
                40161 => 171,
                _ => 174,
            }),
            Form::About(_) => resource(104),
        };
        let cell = RefCell::new(form);
        // DialogBoxParamW runs synchronously. Its callbacks share this stack
        // value only until EndDialog returns control to the caller.
        let result = unsafe {
            DialogBoxParamW(
                self.reference.module,
                template,
                self.hwnd,
                Some(dialog),
                &cell as *const _ as _,
            )
        };
        ensure!(result != -1, "{}", std::io::Error::last_os_error());
        Ok((result == 1).then(|| cell.into_inner()))
    }
    pub(super) fn pick_name(&mut self, cmd: u32) -> Result<Option<(String, bool, u32)>> {
        let r = &self.reference;
        let (names, title, list, edit, check) = if cmd == 40179 {
            let mut names = std::collections::BTreeMap::new();
            for entry in fs::read_dir(self.doc.root.join("modules"))? {
                let path = entry?.path();
                let name = if path.is_dir() {
                    path.file_name()
                } else if path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("dat"))
                {
                    path.file_stem()
                } else {
                    continue;
                };
                if let Some(name) = name.and_then(|s| s.to_str()) {
                    let key = name.to_lowercase();
                    if key != "arcanum" && valid_name(name) {
                        names.insert(key, name.to_owned());
                    }
                }
            }
            (
                names.into_values().collect(),
                0x178d50,
                0x178d40,
                0x178d2c,
                r.text(0x178d18),
            )
        } else {
            (
                self.doc
                    .maps
                    .iter()
                    .map(|m| {
                        if cmd == 40004 {
                            format!("{:04} - {}", if m.id > 0 { m.id + 4999 } else { 0 }, m.name)
                        } else {
                            m.name.clone()
                        }
                    })
                    .collect(),
                if cmd == 40006 { 0x178404 } else { 0x1782b8 },
                0x1782ac,
                0x17829c,
                if cmd == 40006 {
                    String::new()
                } else {
                    r.text(0x178290)
                },
            )
        };
        let form = Form::Name {
            mode: (cmd == 40179).then_some(0),
            delete: cmd == 40004 && !self.doc.campaign(),
            title: r.text(title),
            list: r.text(list),
            edit: r.text(edit),
            check,
            multiplayer: false,
            start: if cmd == 40004 {
                map::registry::start_map(&mut self.doc.assets)?
            } else {
                None
            },
            names,
            value: String::new(),
        };
        Ok(
            if let Some(Form::Name {
                value,
                multiplayer,
                mode,
                ..
            }) = self.ask(form)?
            {
                Some((value, multiplayer, mode.unwrap_or_default()))
            } else {
                None
            },
        )
    }
    pub(super) fn about(&self) -> Result<()> {
        self.ask(Form::About(self.reference.text(0x17853c)))?;
        Ok(())
    }
    pub(super) fn new_map(&mut self) -> Result<()> {
        let choices = palette::terrains(&mut self.doc.assets);
        if let Some(Form::Size {
            width,
            height,
            terrain,
            ..
        }) = self.ask(Form::Size {
            choices,
            width: 64,
            height: 64,
            terrain: 0,
        })? {
            let info = MapInfo {
                id: 0,
                name: self.reference.text(0x178248),
                x: width * 32,
                y: height * 32,
            };
            let map = Map::new(info, width * 64, height * 64, terrain)?;
            self.doc.select(map, true);
        }
        Ok(())
    }
    pub(super) fn jump(&mut self, x: i32, y: i32, placing: bool) -> Result<()> {
        let d = &mut self.doc;
        if let Some(j) = d.map.as_ref().and_then(|m| m.jump(x, y)) {
            d.remembered = Some(j);
        }
        let mut dialog = JumpDialog::new(&mut d.assets, d.remembered, placing)?;
        dialog.choices[0].1 = self.reference.text(0x1768d0);
        let dest = match self.ask(Form::Destination(dialog))? {
            Some(Form::Destination(j)) => Some(j.destination()?),
            _ => None,
        };
        self.doc.finish_jump((x, y), placing, dest)
    }
    fn edit_script(&mut self, data: ScriptData) -> Result<Option<ScriptData>> {
        let mut s = ScriptDialog::new(data);
        loop {
            let was_number = s.number.is_some();
            let result = if let Some(Form::Script(next)) = self.ask(Form::Script(s))? {
                s = next;
                if !was_number && s.number.is_some() {
                    continue;
                }
                s.accept(&mut self.doc.assets)
            } else {
                s.cancel()
            };
            if let Some(save) = result {
                return Ok(save.then_some(s.data));
            }
        }
    }
    pub(super) fn script(&mut self, x: i32, y: i32) -> Result<()> {
        if let Some(script) = self.edit_script(self.doc.last_script)? {
            let d = &mut self.doc;
            script.apply(d.map.as_mut().unwrap(), &mut d.assets, x, y)?;
            d.last_script = script.remember();
        }
        Ok(())
    }
    pub(super) fn export(&mut self) -> Result<()> {
        let Some(map) = &self.doc.map else {
            return Ok(());
        };
        let filter = wide("Bitmap\0*.bmp\0");
        let ext = wide("bmp");
        let mut path = [0u16; 1024];
        let mut dialog = OPENFILENAMEW {
            lStructSize: size_of::<OPENFILENAMEW>() as _,
            hwndOwner: self.hwnd,
            lpstrFile: path.as_mut_ptr(),
            nMaxFile: path.len() as _,
            lpstrFilter: filter.as_ptr(),
            lpstrDefExt: ext.as_ptr(),
            Flags: OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST,
            ..Default::default()
        };
        if unsafe { GetSaveFileNameW(&mut dialog) } != 0 {
            let len = path.iter().position(|&n| n == 0).unwrap_or(path.len());
            let file = PathBuf::from(String::from_utf16(&path[..len])?);
            ensure!(
                file.extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("bmp")),
                "Expected .bmp"
            );
            render::export_terrain(&file, map, &mut self.doc.assets)?;
        }
        Ok(())
    }
    pub(super) fn tint(&mut self, indoor: bool) {
        let dst = if indoor {
            &mut self.doc.view.indoor
        } else {
            &mut self.doc.view.outdoor
        };
        let mut colors = [0xffffff; 16];
        let mut chooser = CHOOSECOLORW {
            lStructSize: size_of::<CHOOSECOLORW>() as _,
            hwndOwner: self.hwnd,
            rgbResult: dst.swap_bytes() >> 8,
            lpCustColors: colors.as_mut_ptr(),
            Flags: CC_RGBINIT | CC_FULLOPEN,
            ..Default::default()
        };
        if unsafe { ChooseColorW(&mut chooser) } != 0 {
            *dst = chooser.rgbResult.swap_bytes() >> 8;
        }
    }
}

impl Editor {
    pub(super) fn sector_menu(&mut self, cmd: u32, x: i32, y: i32) -> Result<()> {
        let d = &mut self.doc;
        let m = d.map.as_mut().context("No map")?;
        let mut generate = false;
        let mut props = if cmd == 40158 {
            map::SectorProperties {
                aptitude: self.hour,
                ..Default::default()
            }
        } else {
            m.sector_properties(&mut d.assets, x, y)?
        };
        match cmd {
            40155 => {
                let data = ScriptData {
                    id: props.script,
                    flags: props.flags,
                    counters: props.counters,
                };
                let Some(edited) = self.edit_script(data)? else {
                    return Ok(());
                };
                props.script = edited.id;
                props.flags = edited.flags;
                props.counters = edited.counters;
            }
            40176 => props.blocked_on_world_map = !props.blocked_on_world_map,
            _ => {
                let default_light = if cmd == 40160 {
                    map::lighting::map_default(&mut d.assets, &m.info.name)?
                } else {
                    0
                };
                if cmd == 40160 && props.light == default_light {
                    props.light = 0;
                }
                let prompt = (cmd == 40159 && !d.view.top_down && !d.campaign())
                    .then(|| self.reference.text(0x177284));
                let options = crate::document::sector_choices(
                    &mut d.assets,
                    cmd,
                    props,
                    self.reference.text(0x1770ec),
                )?;
                if let Some(Form::Sector {
                    props: edited,
                    cmd: action,
                    ..
                }) = self.ask(Form::Sector {
                    cmd,
                    props,
                    options,
                    generate: prompt,
                })? {
                    if cmd == 40160
                        && edited.light != default_light
                        && unsafe {
                            MessageBoxW(
                                self.hwnd,
                                wide(&self.reference.text(0x176d50)).as_ptr(),
                                wide(&self.reference.text(0x176d9c)).as_ptr(),
                                MB_YESNO | MB_ICONWARNING,
                            )
                        } != IDYES
                    {
                        return Ok(());
                    }
                    generate = action == 1083;
                    props = edited;
                } else {
                    return Ok(());
                }
            }
        }
        let d = &mut self.doc;
        if cmd == 40158 {
            let colors = map::lighting::map_scheme(
                &mut d.assets,
                &d.map.as_ref().unwrap().info.name,
                props.light,
                props.aptitude,
            )?;
            self.hour = props.aptitude;
            (d.view.indoor, d.view.outdoor) = colors;
            return Ok(());
        }
        d.map
            .as_mut()
            .unwrap()
            .set_sector_properties(&mut d.assets, x, y, props)?;
        if generate {
            self.townmaps(Some((x, y)))?;
        }
        Ok(())
    }
}

impl Editor {
    pub(super) fn townmaps(&mut self, point: Option<(i32, i32)>) -> Result<()> {
        ensure!(!self.doc.campaign(), "Campaign resources are read-only");
        use map::townmaps::Prompt;
        let mut overwrite = false;
        if point.is_none() {
            if self.doc.map.as_ref().is_some_and(Map::dirty) && !self.ask_to_save()? {
                return Ok(());
            }
            let ask = |prompt: Prompt| {
                let (title, question) = prompt.offsets();
                unsafe {
                    MessageBoxW(
                        self.hwnd,
                        wide(&self.reference.text(question)).as_ptr(),
                        wide(&self.reference.text(title)).as_ptr(),
                        MB_YESNO,
                    ) == IDYES
                }
            };
            if !ask(Prompt::Start) {
                return Ok(());
            }
            overwrite = ask(Prompt::Overwrite);
            if overwrite && !ask(Prompt::Replace) {
                return Ok(());
            }
        }
        let status = batch_dialog::Status::show(self.hwnd, &self.reference, "");
        let d = &mut self.doc;
        let progress = |_: &str, i, n| {
            if i == n {
                // A later town can fail after earlier plans were published.
                d.pending_pack = true;
            } else {
                status.set(&map::townmaps::progress_text(&self.reference.bytes, i, n));
            }
        };
        let dir = d.root.join("modules").join(&d.module);
        if let Some((x, y)) = point {
            map::townmaps::generate_one(
                d.map.as_mut().context("No map")?,
                &mut d.assets,
                &dir,
                x,
                y,
                &d.view,
                progress,
            )?;
        } else if map::townmaps::generate(&mut d.assets, &dir, overwrite, progress)? == 0 {
            return Ok(());
        }
        d.pending_pack = true;
        Ok(())
    }
}

#[cfg(test)]
pub(super) unsafe fn check_start(
    editor: &Editor,
    snapshot: unsafe fn(HWND, usize) -> Result<()>,
) -> Result<()> {
    let r = &editor.reference;
    let form = RefCell::new(Form::Name {
        mode: Some(0),
        delete: false,
        title: r.text(0x178d50),
        list: r.text(0x178d40),
        edit: r.text(0x178d2c),
        check: r.text(0x178d18),
        start: None,
        multiplayer: false,
        names: vec!["Vormantown".to_owned(), "Vormantown (Français)".to_owned()],
        value: String::new(),
    });
    let h = CreateDialogParamW(
        r.module,
        resource(176),
        editor.hwnd,
        Some(dialog),
        &form as *const _ as _,
    );
    ensure!(!h.is_null(), "Missing start window");
    for (id, name) in crate::document::START_CHOICES {
        assert_eq!(field(h, id as i32), name);
        assert_eq!(
            send(h, id as i32, WM_GETFONT, 0, 0),
            send(h, 1, WM_GETFONT, 0, 0)
        );
    }
    assert_eq!(send(h, 1091, LB_GETCOUNT, 0, 0), 2);
    snapshot(h, 102)?;
    DestroyWindow(h);
    Ok(())
}
