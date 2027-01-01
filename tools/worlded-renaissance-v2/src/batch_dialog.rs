//! Tools menu confirmations, temporary status window and search cursors.
use super::*;
use map::batch;

#[derive(Default)]
pub(super) struct Searches {
    scenery: Cursor,
    containers: Cursor,
}

#[derive(Default)]
struct Cursor {
    key: Option<(PathBuf, String, u64)>,
    points: Vec<(i32, i32)>,
    index: usize,
}
impl Cursor {
    fn select(&mut self, back: bool, first: bool) -> Option<(i32, i32)> {
        let n = self.points.len();
        if n == 0 {
            return None;
        }
        self.index = if first {
            0
        } else if back {
            (self.index + n - 1) % n
        } else {
            (self.index + 1) % n
        };
        Some(self.points[self.index])
    }
}

// 004159e0 / 00415d60, dialog 138, static 1077.
pub(super) struct Status(HWND);
impl Status {
    pub(super) fn show(hwnd: HWND, r: &Reference, text: &str) -> Self {
        unsafe {
            let h = CreateDialogParamW(r.module, resource(138), hwnd, None, 0);
            let status = Self(h);
            if !h.is_null() {
                status.set(text);
                ShowWindow(h, SW_SHOWNOACTIVATE);
                UpdateWindow(h);
            }
            status
        }
    }
    pub(super) fn set(&self, text: &str) {
        if !self.0.is_null() {
            label(self.0, 1077, text);
            unsafe {
                UpdateWindow(GetDlgItem(self.0, 1077));
            }
        }
    }
}
impl Drop for Status {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                DestroyWindow(self.0);
            }
        }
    }
}

fn alert(hwnd: HWND, r: &Reference, title: usize, text: &str, flags: u32) -> i32 {
    unsafe {
        MessageBoxW(
            hwnd,
            wide(text).as_ptr(),
            wide(&r.text(title)).as_ptr(),
            flags,
        )
    }
}

impl Editor {
    pub(super) fn batch_command(&mut self, cmd: u32) -> Result<()> {
        if cmd == 40156 {
            // 00412f80 invokes 0040e270 (Save Map As) before either pass.
            if !self.save(true)? {
                return Ok(());
            }
            let d = &mut self.doc;
            let r = &self.reference;
            let map = d.map.as_mut().context("No map")?;
            let prompt=format!("Purge all destroyed objects from \"{}\", including the contents of destroyed containers and creatures? The map will be saved.",map.info.name);
            if message(
                self.hwnd,
                &prompt,
                MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
            ) != IDYES
            {
                return Ok(());
            }
            let status = Status::show(self.hwnd, r, &r.text(0x178984));
            let count = map.purge_destroyed(&mut d.assets)?;
            if count != 0 {
                self.searches = Searches::default();
                status.set(&r.text(0x1789dc));
                d.save(None)?;
            }
            drop(status);
            alert(
                self.hwnd,
                r,
                0x178080,
                &r.text(0x17809b).replace("%u", &count.to_string()),
                MB_OK,
            );
            return Ok(());
        }
        if matches!(cmd, 40197 | 40198 | 40200 | 40201) {
            return self.find_object(cmd);
        }
        if cmd == 40168 {
            let d = &mut self.doc;
            let r = &self.reference;
            let cleared = batch::check_waypoints(d.map.as_mut().context("No map")?, &mut d.assets)?;
            let msg = cleared
                .last()
                .map(|(x, y)| {
                    r.text(0x178910).replacen("%d", &x.to_string(), 1).replacen(
                        "%d",
                        &y.to_string(),
                        1,
                    )
                })
                .unwrap_or_else(|| r.text(0x17884c));
            alert(self.hwnd, r, 0x17884c, &msg, MB_OK);
            return Ok(());
        }
        let all_maps = cmd < 40203;
        if all_maps && !self.leave()? {
            return Ok(());
        }
        let r = &self.reference;
        let (body, title, style) = match cmd {
            40182 => (0x1790dc, 0x17916c, 0),
            40195 => (0x17955c, 0x1795bc, 0),
            40191 | 40202 => (0x178188, 0x1794e4, 0),
            40192 => (0x178110, 0x1794e4, 0),
            40194 => (0x1780c0, 0x1794e4, 0),
            40196 => (0x177fb4, 0x1794e4, 0),
            40203 => (0x177f04, 0x177f60, MB_ICONQUESTION),
            40204 => (0x177e94, 0x177ef0, MB_ICONQUESTION),
            40205 => (0x177e18, 0x177e7c, MB_ICONQUESTION),
            40206 => (0x177d98, 0x177dfc, MB_ICONQUESTION),
            _ => return Ok(()),
        };
        let mut prompt = r.text(body);
        if title == 0x1794e4 {
            prompt.push_str(&r.text(0x1794f4));
        }
        if alert(self.hwnd, r, title, &prompt, MB_YESNO | style) != IDYES {
            return Ok(());
        }
        let d = &mut self.doc;
        let dir = if cmd == 40196 {
            d.root.clone()
        } else {
            d.root.join("modules").join(&d.module)
        };
        let status = all_maps.then(|| Status::show(self.hwnd, r, &r.text(0x1794e4)));
        // A report only needs the on-disk maps. Preserve unsaved edits if
        // saving was declined. Unnamed documents never belong to the scan.
        let mut saved;
        let report = matches!(cmd, 40195 | 40196);
        let map = if all_maps && (d.untitled || (report && d.map.as_ref().is_some_and(Map::dirty)))
        {
            let Some(info) = d.maps.first().cloned() else {
                return Ok(());
            };
            saved = Map::open(&mut d.assets, info)?;
            &mut saved
        } else {
            if all_maps && d.map.as_ref().is_some_and(Map::dirty) {
                let name = d.map.as_ref().unwrap().info.name.clone();
                d.load(&name)?;
            }
            d.map.as_mut().context("No map")?
        };
        if cmd == 40194 {
            let result = batch::remove_invalid(map, &mut d.assets, &dir);
            drop(status);
            if !matches!(result, Ok((0, 0, _))) {
                d.pending_pack = true;
                self.searches = Searches::default();
            }
            let (sectors, objects, maps) = result?;
            if sectors != 0 || objects != 0 {
                let msg = r
                    .text(0x178088)
                    .replacen("%u", &sectors.to_string(), 1)
                    .replacen("%u", &objects.to_string(), 1)
                    .replacen("%u", &maps.to_string(), 1);
                alert(self.hwnd, r, 0x178080, &msg, MB_OK);
            }
            return Ok(());
        }
        let result = batch::run(map, &mut d.assets, &dir, cmd);
        drop(status);
        if matches!(cmd, 40182 | 40191 | 40192 | 40202) && !matches!(result, Ok(0)) {
            d.pending_pack = true;
            self.searches = Searches::default();
        }
        let count = result?;
        match cmd {
            40195 => {
                alert(
                    self.hwnd,
                    r,
                    0x178080,
                    &r.text(0x17806c).replace("%u", &count.to_string()),
                    MB_OK,
                );
            }
            40196 => {
                // The original message names .txt, while 0040ce70 opens .log.
                let path = dir.join("badart.log");
                let msg = r
                    .text(0x177f70)
                    .replace("badart.txt", &path.to_string_lossy());
                alert(self.hwnd, r, 0x178080, &msg, MB_ICONINFORMATION);
            }
            _ => {}
        }
        Ok(())
    }

    fn find_object(&mut self, cmd: u32) -> Result<()> {
        let container = cmd >= 40200;
        let back = matches!(cmd, 40198 | 40201);
        let r = &self.reference;
        let d = &mut self.doc;
        let m = d.map.as_mut().context("No map")?;
        let (cursor, progress, position, empty) = if container {
            (&mut self.searches.containers, 0x179744, 0x1797a0, 0x1797dc)
        } else {
            (&mut self.searches.scenery, 0x179674, 0x1796cc, 0x179704)
        };
        let key = (
            d.root.join("modules").join(&d.module),
            m.info.name.clone(),
            batch::revision(m),
        );
        let first = cursor.key.as_ref() != Some(&key);
        let status = Status::show(self.hwnd, r, &r.text(progress));
        if first {
            cursor.points = batch::search(m, &mut d.assets, container)?;
            cursor.key = Some(key);
        }
        if let Some((x, y)) = cursor.select(back, first) {
            let text = r
                .text(position)
                .replacen("%u", &(cursor.index + 1).to_string(), 1)
                .replacen("%u", &cursor.points.len().to_string(), 1);
            status.set(&text);
            d.center(x, y);
        } else {
            drop(status);
            alert(self.hwnd, r, 0x179734, &r.text(empty), MB_ICONINFORMATION);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires original 1.0.7.4 resources"]
    fn installed_status_dialog() -> Result<()> {
        let r = Reference::load(&PathBuf::from(env::var("WORLDED_REFERENCE")?).canonicalize()?)?;
        let parent = Status(unsafe {
            CreateWindowExW(
                0,
                wide("STATIC").as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                640,
                480,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        });
        ensure!(!parent.0.is_null(), "{}", std::io::Error::last_os_error());
        let status = Status::show(parent.0, &r, &r.text(0x1794e4));
        ensure!(!status.0.is_null(), "{}", std::io::Error::last_os_error());
        for offset in [0x179674, 0x179744, 0x1797a0, 0x1796cc] {
            let text = r.text(offset);
            assert!(!text.is_empty());
            status.set(&text);
            assert_eq!(field(status.0, 1077), text);
        }
        Ok(())
    }

    #[test]
    fn search_wraps_both_directions() {
        let mut c = Cursor::default();
        assert_eq!(c.select(true, true), None);
        c.points = vec![(20, 10), (30, 14), (17, 19)];
        assert_eq!(c.select(true, true), Some((20, 10)));
        assert_eq!(c.select(true, false), Some((17, 19)));
        assert_eq!(c.select(false, false), Some((20, 10)));
        assert_eq!(c.select(false, false), Some((30, 14)));
        assert_eq!(c.select(false, true), Some((20, 10)));
    }
}
