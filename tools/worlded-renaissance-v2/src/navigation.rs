//! Windows delivers a WM_KEYDOWN for the initial press and each keyboard
//! repeat. WorldEd 0040CE70 → 00411D90 → 004877A0, speed table 00488040.
use super::*;

pub(super) use crate::document::{keypad, pan};

// Record only editor navigation outcomes. Never log text input, key codes,
// module names or map coordinates. A held key produces one summary.
#[derive(Default)]
pub(super) struct Motion {
    started: Option<std::time::Instant>,
    repeat: u32,
    moved: bool,
    overhead: bool,
    speed: i32,
}
impl Motion {
    pub fn step(&mut self, v: &mut View, map: &Map, delta: (i32, i32), count: u16, speed: i32) {
        self.started.get_or_insert_with(std::time::Instant::now);
        self.overhead = v.top_down;
        self.speed = speed;
        let before = (v.x, v.y, v.shift);
        let count = count.max(1);
        for _ in 0..count {
            pan(v, map.width, map.height, delta);
        }
        self.repeat = self.repeat.saturating_add(count.into());
        self.moved |= before != (v.x, v.y, v.shift);
    }
    pub fn finish(&mut self) {
        if self.started.is_some() {
            let _ = self.report(&env::temp_dir().join("worlded-renaissance-v2-navigation.log"));
        }
    }
    fn report(&mut self, path: &Path) -> std::io::Result<()> {
        let Some(start) = self.started.take() else {
            return Ok(());
        };
        let line = format!(
            "{} keypad overhead={} speed={} steps={} moved={} duration_ms={}\n",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
            self.overhead,
            self.speed,
            self.repeat,
            self.moved,
            start.elapsed().as_millis()
        );
        *self = Self::default();
        write_log(path, &line)
    }
}
#[test]
fn held_key_aggregates_repeats_and_release_is_inert() -> Result<()> {
    let path = env::temp_dir().join(format!("worlded-nav-test-{}.log", std::process::id()));
    fs::write(&path, vec![0; 65535])?;
    let mut m = Motion::default();
    let map = Map::new(
        MapInfo {
            id: 1,
            name: "sample".into(),
            x: 65,
            y: 65,
        },
        128,
        128,
        0,
    )?;
    let mut v = View {
        x: 65,
        y: 65,
        ..Default::default()
    };
    let step = keypad(VK_NUMPAD9, 2).unwrap();
    let p = v.origin(65, 65);
    m.step(&mut v, &map, step, 1, 2);
    std::thread::sleep(std::time::Duration::from_millis(32));
    m.step(&mut v, &map, step, 6, 2);
    std::thread::sleep(std::time::Duration::from_millis(25));
    m.report(&path)?;
    m.report(&path)?;
    assert_eq!(v.origin(65, 65), (p.0 + step.0 * 7, p.1 + step.1 * 7));
    let report = fs::read_to_string(&path)?;
    assert!(report.contains("speed=2 steps=7 moved=true"));
    assert_eq!(report.lines().count(), 1);
    assert!(report.len() < 160);
    fs::remove_file(path)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_eight_directions_and_repeat() {
        let keys = [
            VK_NUMPAD8, VK_NUMPAD9, VK_NUMPAD6, VK_NUMPAD3, VK_NUMPAD2, VK_NUMPAD1, VK_NUMPAD4,
            VK_NUMPAD7,
        ];
        let shifts = [
            (0, 28),
            (-60, 30),
            (-56, 0),
            (-60, -30),
            (0, -28),
            (60, -30),
            (56, 0),
            (60, 30),
        ];
        for top_down in [true, false] {
            for (i, key) in keys.iter().enumerate() {
                assert_eq!(keypad(*key, 3), Some(shifts[i]));
                for speed in 0..4 {
                    let mut view = View {
                        x: 512,
                        y: 512,
                        width: 800,
                        height: 600,
                        top_down,
                        ..Default::default()
                    };
                    let start = view.origin(512, 512);
                    let step = keypad(*key, speed).unwrap();
                    for t in 1..=31 {
                        pan(&mut view, 1024, 1024, step);
                        assert_eq!(
                            view.origin(512, 512),
                            (start.0 + t * step.0, start.1 + t * step.1)
                        );
                    }
                    for _ in 1..=31 {
                        pan(
                            &mut view,
                            1024,
                            1024,
                            keypad(keys[(i + 4) % 8], speed).unwrap(),
                        );
                    }
                    assert_eq!((view.x, view.y, view.shift), (512, 512, (0, 0)));
                }
            }
        }
        for key in [VK_NUMPAD5, VK_HOME, VK_END, VK_PRIOR, VK_NEXT, 0x38] {
            assert!(keypad(key, 3).is_none());
        }
    }
    #[test]
    fn slow_step_keeps_fraction_and_clamps_at_edges() {
        let mut v = View {
            x: 1,
            y: 1,
            ..Default::default()
        };
        for _ in 0..12 {
            pan(&mut v, 64, 64, keypad(VK_NUMPAD8, 0).unwrap());
        }
        assert_eq!((v.x, v.y, v.shift), (0, 0, (0, 0)));
        pan(&mut v, 64, 64, keypad(VK_NUMPAD2, 0).unwrap());
        assert_eq!(v.shift, (0, -4));
    }
}
