//! Compare against the last saved map without replacing the document.
use super::*;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Mode {
    #[default]
    Working,
    Saved,
    Highlight,
    Proposal,
    Delta,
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
    pub(super) fn heading(&self) -> &'static str {
        match self.mode {
            Mode::Proposal => "Agent proposal",
            Mode::Delta => "Proposed changes",
            _ => "Original map",
        }
    }
    pub(super) fn working(&mut self) {
        self.mode = Mode::Working;
    }
    pub(in super::super) fn original(&self) -> bool {
        matches!(self.mode, Mode::Saved | Mode::Proposal | Mode::Delta)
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
    pub(in super::super) fn draw(
        &mut self,
        d: &mut Document,
        offer: Option<&mut crate::commands_api::live::Offer>,
    ) -> egui::ColorImage {
        let v = &d.view;
        let m = d.map.as_mut().unwrap();
        if let Some(o) = offer {
            match self.mode {
                Mode::Proposal => {
                    return pixels(
                        v.width,
                        v.height,
                        d.renderer.draw(&mut o.map, &mut d.assets, v),
                    )
                }
                Mode::Delta => {
                    let delta = d.renderer.difference(m, &mut o.map, &mut d.assets, v);
                    self.changed_pixels = delta.changed;
                    return pixels(v.width, v.height, &delta.pixels);
                }
                _ => {}
            }
        }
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

impl Editor {
    pub(super) fn show_agents(&mut self) {
        self.studio.hidden = false;
        self.studio.prefs.bottom = true;
        self.studio.bottom = 6;
    }
    pub(super) fn poll_host(&mut self, ctx: &Ctx) {
        let Some(host) = &mut self.studio.host else {
            return;
        };
        ctx.request_repaint_after(std::time::Duration::from_millis(220));
        match host.tick(&mut self.d) {
            Ok(false) => (),
            Ok(true) => {
                let pending = host.offer.is_some();
                self.studio.review.working();
                self.dirty = true;
                if pending {
                    self.status = "Agent proposal ready for review".into();
                    self.show_agents();
                } else {
                    self.status = "Map changed. The previous proposal is stale.".into();
                }
            }
            Err(e) => {
                self.studio.host = None;
                self.studio.review.working();
                self.dirty = true;
                self.status = format!("Sharing stopped. {e:#}");
            }
        }
    }

    pub(super) fn agent_panel(&mut self, ui: &mut Ui) {
        let s = &mut self.studio;
        let Some(host) = &mut s.host else {
            ui.label("Share this map and unsaved edits with local agents. Review their changes here before applying them. Switching maps ends sharing.");
            if ui.button("Share this map").clicked() {
                match crate::commands_api::live::Host::start(&self.d) {
                    Ok(h) => s.host = Some(h),
                    Err(e) => self.status = format!("{e:#}"),
                }
            }
            return;
        };
        let mut stop = false;
        ui.horizontal_wrapped(|ui| {
            ui.label("Local session");
            ui.monospace(host.name());
            if ui.button("Copy command").clicked() {
                ui.ctx().copy_text(format!(
                    "worlded-renaissance-v2 --game \"{}\" --module \"{}\" --attach {} --mcp",
                    self.d.root.display(),
                    self.d.module,
                    host.name()
                ));
            }
            stop = ui.button("Stop sharing").clicked();
        });
        if stop {
            s.host = None;
            s.review.working();
            self.dirty = true;
            return;
        }
        let Some(offer) = &host.offer else {
            ui.weak("No pending proposals");
            return;
        };
        let mut decide = None;
        ui.horizontal_wrapped(|ui| {
            ui.strong(&offer.title);
            for (mode, label) in [
                (Mode::Working, "Current"),
                (Mode::Proposal, "Proposed"),
                (Mode::Delta, "Highlight differences"),
            ] {
                if ui
                    .selectable_value(&mut s.review.mode, mode, label)
                    .changed()
                {
                    s.room.reset(&mut self.d.view);
                    self.d.view.placement = None;
                    self.d.view.terrain_preview = None;
                    self.dirty = true;
                }
            }
            if ui
                .button("Apply")
                .on_hover_text("One undoable edit. Save separately.")
                .clicked()
            {
                decide = Some(true);
            }
            if ui.button("Decline").clicked() {
                decide = Some(false);
            }
        });
        for c in &offer.changes {
            ui.horizontal_wrapped(|ui| {
                if ui.button(format!("{}, {}", c.x, c.y)).clicked() {
                    s.cam.remember(&self.d);
                    self.d.center(c.x, c.y);
                    self.dirty = true;
                }
                ui.label(format!("{} × {}", c.layer.name(), c.count));
                ui.monospace(&c.file);
            });
        }
        if let Some(accept) = decide {
            match host.decide(&mut self.d, accept) {
                Ok(()) => {
                    s.selection = Default::default();
                    s.review = Default::default();
                    self.dirty = true;
                    self.status = if accept {
                        "Proposal applied. Undo with Ctrl+Z."
                    } else {
                        "Proposal declined."
                    }
                    .into();
                }
                Err(e) => self.status = format!("{e:#}"),
            }
        }
    }
}
