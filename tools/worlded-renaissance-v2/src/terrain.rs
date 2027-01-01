//! Modeless terrain overview, with the original DIALOG_TERRAINED toolbar.
use super::*;

#[derive(Default)]
pub(super) struct TerrainWindow {
    hwnd: HWND,
    bar: HWND,
    zoom: i32,
    types: Vec<(u32, String)>,
    colors: [u32; 32],
}

impl TerrainWindow {
    pub(super) unsafe fn update(&self, map: Option<&Map>) {
        if self.hwnd.is_null() {
            return;
        }
        if let Some(m) = map {
            SetScrollRange(self.hwnd, SB_HORZ, 0, m.width / 64 - 1, 1);
            SetScrollRange(self.hwnd, SB_VERT, 0, m.height / 64 - 1, 1);
        }
        invalidate(self.hwnd);
    }
    unsafe fn coords(&self, px: i32, py: i32) -> (i32, i32) {
        let size = rect(self.hwnd);
        let y = rect(self.bar).bottom;
        (
            GetScrollPos(self.hwnd, SB_HORZ) + (size.right / 2 - px).div_euclid(self.zoom),
            GetScrollPos(self.hwnd, SB_VERT) + (py - (size.bottom + y) / 2).div_euclid(self.zoom),
        )
    }
    unsafe fn draw(&self, m: &Map) {
        let mut ps = PAINTSTRUCT::default();
        let dc = BeginPaint(self.hwnd, &mut ps);
        let size = rect(self.hwnd);
        let y = rect(self.bar).bottom;
        let w = size.right;
        let h = size.bottom - y;
        if w > 0 && h > 0 {
            let mut pixels = vec![0u32; w as usize * h as usize];
            let (cx, cy) = (
                GetScrollPos(self.hwnd, SB_HORZ),
                GetScrollPos(self.hwnd, SB_VERT),
            );
            for row in 0..h {
                let sy = cy + (row - h / 2).div_euclid(self.zoom);
                for col in 0..w {
                    let sx = cx + (w / 2 - col).div_euclid(self.zoom);
                    if let Some(cell) = m.terrain(sx, sy) {
                        let color = self.colors[(cell >> 11) as usize];
                        pixels[(row * w + col) as usize] = if m.has_sector(sx, sy) {
                            ((color & 0xfefefe) >> 1) + 0x7f7f7f
                        } else {
                            color
                        };
                    }
                }
            }
            dib(dc, 0, y, w, h, &pixels);
        }
        EndPaint(self.hwnd, &ps);
    }
}

impl Editor {
    pub(super) unsafe fn open_terrain(&mut self) -> Result<()> {
        let t = &mut self.terrain;
        if !t.hwnd.is_null() {
            ShowWindow(t.hwnd, SW_RESTORE);
            SetForegroundWindow(t.hwnd);
            return Ok(());
        }
        let Some(m) = &self.doc.map else {
            return Ok(());
        };
        t.colors = render::terrain_colors(&mut self.doc.assets)?;
        t.types = palette::terrains(&mut self.doc.assets);
        t.zoom = self.reference.word(0x1a2c40) as i32;
        let class = wide(&self.reference.text(0x1a2c9c));
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        RegisterClassW(&wc);
        t.hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(&self.reference.text(0x1a2c8c)).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_HSCROLL | WS_VSCROLL | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            400,
            400,
            self.hwnd,
            null_mut(),
            instance,
            null(),
        );
        ensure!(!t.hwnd.is_null(), "{}", std::io::Error::last_os_error());
        t.bar = CreateDialogParamW(
            self.reference.module,
            wide("DIALOG_TERRAINED").as_ptr(),
            t.hwnd,
            Some(toolbar),
            0,
        );
        ensure!(!t.bar.is_null(), "Missing DIALOG_TERRAINED");
        combo(t.bar, 1000, &t.types, usize::MAX);
        let widths: Vec<_> = (1..=25).step_by(2).map(|i| (i, i.to_string())).collect();
        combo(t.bar, 1001, &widths, 0);
        t.update(Some(m));
        SetScrollPos(t.hwnd, SB_HORZ, m.width / 128, 1);
        SetScrollPos(t.hwnd, SB_VERT, m.height / 128, 1);
        ShowWindow(t.hwnd, SW_SHOW);
        Ok(())
    }
}

unsafe extern "system" fn toolbar(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    if msg == WM_COMMAND {
        PostMessageW(GetParent(h), msg, w, l);
        return 1;
    }
    0
}

unsafe extern "system" fn procedure(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    let handled = EDITOR.with(|cell| {
        let Ok(mut guard) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(e) = guard.as_mut() else {
            return false;
        };
        let t = &mut e.terrain;
        if msg == WM_DESTROY {
            *t = Default::default();
            return true;
        }
        let Some(m) = &mut e.doc.map else {
            return false;
        };
        match msg {
            WM_PAINT => t.draw(m),
            WM_SIZE => invalidate(h),
            WM_HSCROLL | WM_VSCROLL => {
                let bar = if msg == WM_HSCROLL { SB_HORZ } else { SB_VERT };
                let old = GetScrollPos(h, bar);
                let delta = match w as u16 as i32 {
                    SB_LINEUP => -1,
                    SB_LINEDOWN => 1,
                    SB_PAGEUP => -10,
                    SB_PAGEDOWN => 10,
                    SB_THUMBTRACK | SB_THUMBPOSITION => (w >> 16) as i32 - old,
                    _ => 0,
                };
                SetScrollPos(h, bar, old + delta, 1);
                invalidate(h);
            }
            WM_COMMAND | WM_MOUSEWHEEL => {
                let delta = if msg == WM_MOUSEWHEEL {
                    ((w >> 16) as i16).signum() as i32
                } else {
                    match w as u16 {
                        1004 => 1,
                        1005 => -1,
                        _ => 0,
                    }
                };
                t.zoom = match delta.signum() {
                    1 => (t.zoom * 2).min(8),
                    -1 => (t.zoom / 2).max(2),
                    _ => t.zoom,
                };
                invalidate(h);
            }
            WM_LBUTTONUP => {
                ReleaseCapture();
            }
            WM_RBUTTONUP | WM_LBUTTONDOWN | WM_MOUSEMOVE if msg != WM_MOUSEMOVE || w & 1 != 0 => {
                let (sx, sy) = t.coords(l as i16 as i32, (l >> 16) as i16 as i32);
                if msg == WM_RBUTTONUP {
                    e.doc.center(sx * 64 + 32, sy * 64 + 32);
                } else {
                    if msg == WM_LBUTTONDOWN {
                        SetCapture(h);
                    }
                    let ix = choice(t.bar, 1000);
                    if let Some((kind, _)) = t.types.get(ix) {
                        let radius = choice(t.bar, 1001).min(12) as i32;
                        for y in sy - radius..=sy + radius {
                            for x in sx - radius..=sx + radius {
                                if m.terrain(x, y).is_some() {
                                    m.paint_terrain(&mut e.doc.assets, x, y, *kind);
                                }
                            }
                        }
                    }
                }
                e.refresh();
            }
            _ => return false,
        }
        true
    });
    if handled {
        0
    } else {
        DefWindowProcW(h, msg, w, l)
    }
}
