//! Compare against the last saved map without replacing the document.
use super::*;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Mode {
    #[default]
    Working,
    Saved,
    Highlight,
}
#[derive(Default)]
pub(in super::super) struct Review {
    mode: Mode,
    baseline: Option<map::Map>,
    changes: Vec<map::layers::Change>,
    revision: u64,
    changed_pixels: usize,
}
impl Review {
    pub(super) fn working(&mut self) {
        self.mode = Mode::Working;
    }
    pub(in super::super) fn original(&self) -> bool {
        self.mode == Mode::Saved
    }
    fn update(&mut self, d: &mut Document) -> Result<()> {
        if self.baseline.is_none() {
            self.baseline = Some(d.saved_version()?);
        }
        self.revision = d.history.revision();
        self.changes = d
            .map
            .as_mut()
            .context("Open a map")?
            .changes_since(self.baseline.as_mut().unwrap(), &mut d.assets)?;
        Ok(())
    }
    pub(in super::super) fn draw(&mut self, d: &mut Document) -> egui::ColorImage {
        let v = &d.view;
        let m = d.map.as_mut().unwrap();
        let data = match (self.mode, self.baseline.as_mut()) {
            (Mode::Saved, Some(base)) => d.renderer.draw(base, &mut d.assets, v),
            (Mode::Highlight, Some(base)) => {
                let delta = d.renderer.difference(base, m, &mut d.assets, v);
                self.changed_pixels = delta.changed;
                return pixels(v.width, v.height, &delta.pixels);
            }
            _ => d.renderer.draw(m, &mut d.assets, v),
        };
        pixels(v.width, v.height, data)
    }
}
impl Editor {
    pub(super) fn review_panel(&mut self, ui: &mut Ui) {
        let s = &mut self.studio.review;
        if self.d.untitled {
            ui.label("Save this map once to compare later changes.");
            return;
        }
        let mut refresh = false;
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Compare")
                .on_hover_text("Read the saved map and locate edits")
                .clicked()
            {
                *s = Default::default();
                refresh = true;
            }
            if s.baseline.is_some() {
                for (mode, label) in [
                    (Mode::Working, "Edited"),
                    (Mode::Saved, "Original"),
                    (Mode::Highlight, "Highlight differences"),
                ] {
                    if ui.selectable_value(&mut s.mode, mode, label).changed() {
                        self.dirty = true;
                        self.d.view.placement = None;
                        self.d.view.terrain_preview = None;
                    }
                }
                if s.mode == Mode::Highlight {
                    ui.label(format!("{} changed pixels in view", s.changed_pixels));
                }
                if s.original() {
                    ui.weak("Read-only preview");
                }
            }
        });
        if refresh
            || (s.baseline.is_some()
                && self.d.history.revision() != s.revision
                && !self.d.history.in_transaction())
        {
            if let Err(e) = s.update(&mut self.d) {
                *s = Default::default();
                self.status = format!("{e:#}");
            }
            self.dirty = true;
        }
        if s.baseline.is_none() {
            if let Some(m) = &self.d.map {
                for file in m.pending_files() {
                    ui.monospace(file);
                }
            }
            return;
        }
        if s.changes.is_empty() {
            ui.weak("No changes");
        }
        for c in &s.changes {
            ui.horizontal(|ui| {
                if ui
                    .button(format!("{}, {}", c.x, c.y))
                    .on_hover_text("Center on this change")
                    .clicked()
                {
                    self.studio.cam.remember(&self.d);
                    self.d.center(c.x, c.y);
                    self.dirty = true;
                }
                ui.label(c.layer.name());
                if c.count > 1 {
                    ui.weak(format!("× {}", c.count));
                }
                ui.monospace(&c.file);
            });
        }
    }
}
