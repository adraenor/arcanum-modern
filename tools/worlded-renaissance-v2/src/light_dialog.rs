//! Native Edit Light dialog (00406830). Keep the original flags that have no control.
use super::*;
use map::lighting::Light;
struct Dialog<'a> {
    editor: &'a mut Editor,
    light: Light,
    entries: Vec<(u32, String)>,
}
impl Dialog<'_> {
    unsafe fn refresh(&self, h: HWND) {
        let flags = self.light.flags;
        for (id, mask) in [(1039, 2), (1002, 32), (1044, 64)] {
            CheckDlgButton(h, id, (flags & mask != 0) as u32);
        }
        CheckRadioButton(
            h,
            1035,
            1037,
            match flags & 24 {
                8 => 1035,
                16 => 1036,
                _ => 1037,
            },
        );
        enable(h, 1038, flags & 24 == 0);
        if let Some((_, name)) = self
            .entries
            .iter()
            .find(|p| p.0 >> 19 == self.light.art >> 19)
        {
            label(h, 1043, name);
        }
        invalidate(GetDlgItem(h, 1041));
        invalidate(GetDlgItem(h, 1038));
    }
    unsafe fn command(&mut self, h: HWND, id: i32) -> Result<()> {
        match id {
            1 | 2 => {
                EndDialog(h, (id == 1) as isize);
                return Ok(());
            }
            1035..=1037 => {
                self.light.flags = (self.light.flags & !24)
                    | match id {
                        1035 => 8,
                        1036 => 16,
                        _ => 0,
                    }
            }
            1002 | 1039 | 1044 => {
                self.light.flags ^= match id {
                    1002 => 32,
                    1039 => 2,
                    _ => 64,
                }
            }
            1038 => choose_color(h, &mut self.light.color),
            1040 => {
                if let Some(i) = self.editor.art_picker(h, Some(&self.entries))? {
                    self.light.art = self.entries[i].0;
                }
            }
            _ => return Ok(()),
        }
        self.refresh(h);
        Ok(())
    }
}
pub(super) fn choose_color(h: HWND, dst: &mut u32) {
    let mut colors = [0xffffff; 16];
    let mut cc = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as _,
        hwndOwner: h,
        rgbResult: dst.swap_bytes() >> 8,
        lpCustColors: colors.as_mut_ptr(),
        Flags: CC_RGBINIT | CC_FULLOPEN,
        ..Default::default()
    };
    if unsafe { ChooseColorW(&mut cc) } != 0 {
        *dst = cc.rgbResult.swap_bytes() >> 8;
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
    match msg {
        WM_INITDIALOG => {
            let preview = GetDlgItem(h, 1041);
            SetWindowLongPtrW(
                preview,
                GWL_STYLE,
                (GetWindowLongPtrW(preview, GWL_STYLE) & !31) | SS_OWNERDRAW as isize,
            );
            state.refresh(h);
        }
        WM_CLOSE => {
            EndDialog(h, 0);
        }
        WM_COMMAND => {
            if let Err(e) = state.command(h, w as u16 as i32) {
                message(h, &format!("{e:#}"), MB_ICONWARNING);
            }
        }
        WM_DRAWITEM if l != 0 && matches!(w, 1038 | 1041) => {
            let item = &*(l as *const DRAWITEMSTRUCT);
            let (width, height) = (item.rcItem.right as usize, item.rcItem.bottom as usize);
            let light = state.light;
            let d = &mut state.editor.doc;
            let pixels = if w == 1041 {
                render::light_thumbnail(
                    &mut d.assets,
                    light,
                    &d.view,
                    width,
                    height,
                    GetSysColor(COLOR_BTNFACE).swap_bytes() >> 8,
                )
            } else {
                vec![light.color; width * height]
            };
            dib(item.hDC, 0, 0, width as _, height as _, &pixels);
        }
        _ => return 0,
    }
    1
}
impl Editor {
    pub(super) fn light_dialog(&mut self, h: HWND, light: Light) -> Result<Option<Light>> {
        let module = self.reference.module;
        let entries = palette::art_choices(&mut self.doc.assets, 6);
        let state = RefCell::new(Dialog {
            editor: self,
            light,
            entries,
        });
        let answer = unsafe {
            DialogBoxParamW(
                module,
                resource(157),
                h,
                Some(procedure),
                &state as *const _ as _,
            )
        };
        ensure!(answer != -1, "{}", std::io::Error::last_os_error());
        Ok((answer == 1).then(|| state.into_inner().light))
    }
    pub(super) fn edit_light(&mut self, light: Light, delete: bool) -> Result<()> {
        let value = if delete {
            None
        } else if let Some(value) = self.light_dialog(self.hwnd, light)? {
            Some(value)
        } else {
            return Ok(());
        };
        let d = &mut self.doc;
        d.map
            .as_mut()
            .unwrap()
            .replace_light(&mut d.assets, light, value)
    }
}
