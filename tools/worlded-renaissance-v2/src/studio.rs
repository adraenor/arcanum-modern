//! Modern desktop workspace. The classic forms remain available for the
//! original property sheets and module tools.
use super::*;
#[path = "atlas.rs"]
mod atlas;
#[path = "autosave.rs"]
mod autosave;
#[path = "construction.rs"]
mod construction;
#[path = "problems.rs"]
mod problems;
#[path = "quick.rs"]
mod quick;
#[path = "review.rs"]
mod review;
#[path = "selection.rs"]
mod selection;
use camera::{Camera, Places};
use egui::Key;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Preferences {
    pub places: BTreeMap<String, Places>,
    pub speed: f32,
    pub edge: f32,
    pub azerty: bool,
    pub brush: u8,
    test_pc: u8,
    test_hour: u8,
    dark: bool,
    scale: f32,
    library: bool,
    inspector: bool,
    bottom: bool,
    swap: bool,
    thumbs: f32,
    left: f32,
    right: f32,
    height: f32,
    pub snap: bool,
    favorites: BTreeSet<u32>,
    recent: Vec<u32>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            places: Default::default(),
            speed: 650.,
            edge: 0.,
            azerty: false,
            brush: 1,
            test_pc: 1,
            test_hour: 12,
            dark: true,
            scale: 1.,
            library: true,
            inspector: true,
            bottom: false,
            swap: false,
            thumbs: 72.,
            left: 248.,
            right: 242.,
            height: 148.,
            snap: true,
            favorites: Default::default(),
            recent: vec![],
        }
    }
}
struct Tab {
    map: map::Map,
    history: crate::history::History,
    view: render::View,
}
#[derive(Default)]
pub(super) struct Workspace {
    pub prefs: Preferences,
    pub cam: Camera,
    path: Option<PathBuf>,
    hidden: bool,
    tabs: BTreeMap<String, Tab>,
    bottom: usize,
    query: String,
    filter: usize,
    pub gesture: bool,
    selection: selection::SelectionState,
    pub terrain: terrain_tool::TerrainTool,
    tile: Option<Tile>,
    wide_map: bool,
    layer_tab: bool,
    drafts: autosave::Copies,
    pub review: review::Review,
    pub host: Option<crate::commands_api::live::Host>,
    checks: problems::Checks,
    quick: quick::Quick,
    atlas: atlas::Navigator,
    pub room: construction::Construction,
    pub(super) test: crate::playtest::Player,
    watch_global: usize,
    watch_flag: usize,
    watch_script: i32,
    paused: Option<std::sync::Arc<crate::playtest::Trace>>,
    testing: bool,
}
impl Workspace {
    pub fn open(&self, name: &str) -> bool {
        self.tabs.keys().any(|key| key.eq_ignore_ascii_case(name))
    }
    pub fn clear_module(&mut self) {
        self.host = None;
        self.test = Default::default();
        self.testing = false;
        self.paused = None;
        self.drafts.discard_session();
        self.review = Default::default();
        self.quick = Default::default();
        self.atlas = Default::default();
        self.room = Default::default();
        self.tabs.clear();
        self.selection = Default::default();
        self.terrain = Default::default();
        self.cam = Default::default();
        self.tile = None;
        self.gesture = false;
        self.query.clear();
    }
    pub fn has_edits(&self) -> bool {
        self.tabs.values().any(|t| t.map.has_edits())
    }
    pub fn persist(&self) {
        let Some(path) = &self.path else { return };
        let save = || -> Result<()> {
            let dir = path.parent().unwrap();
            std::fs::create_dir_all(dir)?;
            let mut file = tempfile::NamedTempFile::new_in(dir)?;
            serde_json::to_writer(&mut file, &self.prefs)?;
            file.persist(path)?;
            Ok(())
        };
        if let Err(e) = save() {
            eprintln!("Cannot save WorldEd preferences: {e:#}");
        }
    }
}
impl Editor {
    pub(super) fn start_studio(&mut self, ctx: &Ctx) {
        if self.shot.is_none() {
            if let Some(base) = std::env::var_os(if cfg!(windows) {
                "LOCALAPPDATA"
            } else {
                "HOME"
            }) {
                let path = PathBuf::from(base).join(".arcanum-renaissance/worlded.json");
                self.studio.prefs = std::fs::read(&path)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .unwrap_or_default();
                self.studio.path = Some(path);
            }
        }
        let p = &mut self.studio.prefs;
        p.brush = p.brush.clamp(1, 64);
        p.scale = p.scale.clamp(0.8, 1.5);
        p.speed = p.speed.clamp(100., 1800.);
        p.thumbs = p.thumbs.clamp(44., 110.);
        ctx.set_zoom_factor(p.scale);
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        ctx.style_mut(|s| {
            s.override_font_id = None;
            s.spacing.item_spacing = vec2(6., 5.);
            s.spacing.interact_size.y = 22.;
            s.spacing.button_padding = vec2(7., 4.);
        });
        self.theme(ctx);
        self.d.view.logical = true;
        self.d.view.blockers = false;
        self.d.view.sectors = false;
        if self.d.map.is_some() && self.shot.is_none() {
            self.tool(0);
        } else if self.shot.is_some() && std::env::var("WORLDED_SCREEN").as_deref() == Ok("atlas") {
            self.tool(0);
            self.open_atlas();
        }
    }
    fn theme(&self, ctx: &Ctx) {
        let mut v = if self.studio.prefs.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        if v.dark_mode {
            v.panel_fill = Color32::from_rgb(35, 39, 45);
            v.window_fill = Color32::from_rgb(43, 48, 55);
            v.extreme_bg_color = Color32::from_rgb(22, 25, 30);
            v.widgets.inactive.bg_fill = Color32::from_rgb(54, 60, 69);
            v.widgets.inactive.weak_bg_fill = v.widgets.inactive.bg_fill;
            v.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(212, 217, 224);
            v.widgets.inactive.fg_stroke.color = Color32::from_rgb(222, 227, 233);
        }
        v.selection.bg_fill = if v.dark_mode {
            Color32::from_rgb(24, 103, 103)
        } else {
            Color32::from_rgb(166, 225, 222)
        };
        v.selection.stroke = egui::Stroke::new(
            1.0_f32,
            if v.dark_mode {
                Color32::WHITE
            } else {
                Color32::BLACK
            },
        );
        ctx.set_visuals(v);
    }

    pub(super) fn switch_map(&mut self, name: &str) -> Result<()> {
        if self.d.map.as_ref().is_some_and(|m| m.info.name == name) {
            return Ok(());
        }
        ensure!(
            !self.d.history.in_transaction(),
            "Finish the active edit first"
        );
        self.studio.room.reset(&mut self.d.view);
        let d = &mut self.d;
        let next = if let Some(tab) = self.studio.tabs.remove(name) {
            tab
        } else {
            let info = d
                .maps
                .iter()
                .find(|i| i.name.eq_ignore_ascii_case(name))
                .context("Unknown map")?
                .clone();
            let map = map::Map::open(&mut d.assets, info)?;
            Tab {
                map,
                history: Default::default(),
                view: d.view.clone(),
            }
        };
        if let Some(mut map) = d.map.take().filter(|_| !d.untitled) {
            map.flush_clean();
            self.studio.tabs.insert(
                map.info.name.clone(),
                Tab {
                    map,
                    history: std::mem::take(&mut d.history),
                    view: d.view.clone(),
                },
            );
        }
        self.studio.host = None;
        self.studio.review = Default::default();
        self.studio.room = Default::default();
        d.view = next.view;
        d.select(next.map, false);
        d.history = next.history;
        self.studio.cam.sync(d, &mut self.studio.prefs.places);
        self.studio.tile = None;
        self.studio.selection.reset_tool();
        self.studio.terrain.reset();
        self.dirty = true;
        Ok(())
    }

    fn tool(&mut self, t: usize) {
        self.studio.room.reset(&mut self.d.view);
        if let Some(tab) = TABS.iter().position(|(_, tools)| tools.contains(&t)) {
            self.studio.selection.reset_tool();
            if let Some(m) = &mut self.d.map {
                m.selected = None;
                m.selected_slot = None;
            }
            self.studio.terrain.reset();
            self.palette.tab = tab;
            if self.studio.quick.preload.is_some()
                && self.palette.protos.is_empty()
                && palette::tool_kind(t).is_some()
            {
                self.palette.select_tool(t);
                self.palette.ids.clear();
                self.palette.rows.clear();
                self.palette.categories.clear();
            } else {
                self.palette.activate(&mut self.d, t);
            }
            self.studio.query.clear();
            self.studio.filter = 0;
            self.clear_drag();
        }
    }

    fn test_menu(&mut self, ui: &mut Ui) {
        if self.studio.testing {
            if ui.button("Stop test    Shift+F5").clicked() {
                self.studio.test.stop();
                ui.close_menu();
            }
        } else {
            if ui.button("Test at centre    F5").clicked() {
                self.play(false);
                ui.close_menu();
            }
            if ui.button("Test at cursor    Ctrl+F5").clicked() {
                self.play(true);
                ui.close_menu();
            }
            ui.menu_button("Test settings",|ui|{
                                    ui.add(egui::Slider::new(&mut self.studio.prefs.test_pc,1..=8).text("Preset character"));
                                    ui.add(egui::Slider::new(&mut self.studio.prefs.test_hour,0..=23).text("Start hour"));
                                    ui.label("The active map and its edits run in a temporary game copy. Saves stay separate.");
                                });
        }
        ui.separator();
    }

    fn play(&mut self, at_cursor: bool) {
        let at = if at_cursor {
            self.location
        } else {
            (self.d.view.x, self.d.view.y)
        };
        let w = &mut self.studio;
        if w.room.draft.is_some() || w.review.original() {
            self.status = "Return to the edited map and finish the preview first.".into();
            return;
        }
        match w
            .test
            .start(&self.d, at, w.prefs.test_pc, w.prefs.test_hour)
        {
            Ok(()) => {
                w.testing = true;
                w.paused = None;
                self.status = format!("Preparing a test copy at {}, {}", at.0, at.1);
            }
            Err(e) => self.status = format!("{e:#}"),
        }
    }

    fn poll_test(&mut self, ctx: &Ctx) {
        if !self.studio.testing {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(200));
        if self.studio.test.running() || self.d.history.in_transaction() {
            return;
        }
        self.studio.testing = false;
        let s = self.studio.test.status();
        if let Some(error) = s.error {
            self.status = error;
            return;
        }
        self.status = "Test stopped.".into();
        if let Some([id, x, y]) = s.position {
            if let Some(name) = self
                .d
                .maps
                .iter()
                .find(|m| m.id == id)
                .map(|m| m.name.clone())
            {
                self.studio.cam.remember(&self.d);
                if let Err(e) = self.switch_map(&name) {
                    self.status = e.to_string();
                    return;
                }
                self.d.center(x, y);
                self.dirty = true;
                self.status = format!("Last player position on {name} at {x}, {y}");
            }
        }
    }

    pub(super) fn workspace(&mut self, ctx: &Ctx) {
        self.poll_test(ctx);
        self.poll_host(ctx);
        if self.studio.testing && ctx.input(|i| i.modifiers.shift && i.key_pressed(Key::F5)) {
            self.studio.test.stop();
        }
        if self.studio.review.original() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.studio.review.working();
            self.dirty = true;
        }
        let old = (self.d.view.x, self.d.view.y);
        self.studio
            .cam
            .sync(&mut self.d, &mut self.studio.prefs.places);
        if old != (self.d.view.x, self.d.view.y) || self.d.view.hover.is_none() {
            self.location = (self.d.view.x, self.d.view.y);
        }
        self.recovery_tick(ctx);
        self.poll_checks(ctx);
        self.preload_library(ctx);
        let busy = self.studio.quick.open
            || self.studio.atlas.open
            || self.studio.drafts.showing()
            || self.studio.selection.stack.is_some()
            || self.context.busy()
            || self.listing.is_some()
            || self.edit.is_some()
            || self.pending.is_some()
            || self.palette.page.is_some()
            || self.studio.cam.jump.is_some()
            || self.terrain.is_some();
        self.check_room(ctx, busy || ctx.wants_keyboard_input());
        if !busy && !ctx.wants_keyboard_input() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                if self.d.map.as_ref().is_some_and(|m| m.patrols.placing()) {
                    self.status = self
                        .d
                        .rollback()
                        .err()
                        .map(|e| e.to_string())
                        .unwrap_or_default();
                    self.dirty = true;
                }
                if self.studio.gesture {
                    self.end_stroke(true);
                }
                self.tool(0);
            }
            if ctx.input(|i| i.key_pressed(Key::Tab)) {
                self.studio.hidden = !self.studio.hidden;
            }
            if !self.studio.gesture && !self.d.history.in_transaction() {
                let mods = ctx.input(|i| i.modifiers);
                let key = |key| ctx.input(|i| i.key_pressed(key));
                if key(Key::M) && mods.command && self.d.campaign() {
                    self.open_atlas();
                }
                if key(Key::P) && mods.command {
                    self.studio.quick.show(mods.shift);
                }
                if key(Key::F5) && !mods.shift && !self.studio.testing {
                    self.play(mods.command);
                }
                if key(Key::F7) {
                    self.validate_map();
                }
                if key(Key::F8) {
                    self.next_issue();
                }
                if self.studio.review.original() {
                    self.camera_keys(ctx);
                } else {
                    if mods.command {
                        if key(Key::Z) || key(Key::Y) {
                            self.history_action(mods.shift || key(Key::Y));
                        }
                        if key(Key::S) {
                            self.save();
                        }
                        if key(Key::O) {
                            self.execute(ctx, 40004, String::new());
                        }
                        if key(Key::N) {
                            self.request(ctx, Action::New);
                        }
                    }
                    if let Err(e) = self.selection_keys(ctx) {
                        self.status = format!("{e:#}");
                    }
                    if !(mods.alt
                        && !self.studio.selection.objects.is_empty()
                        && (key(Key::ArrowLeft) || key(Key::ArrowRight)))
                    {
                        self.camera_keys(ctx);
                    }
                }
            }
        }
        self.classic(ctx);
        self.recovery_dialog(ctx);
        self.quick_dialog(ctx);
        self.atlas_dialog(ctx);
        self.jump_dialog(ctx);
        self.pick_stack(ctx);
        if self.studio.wide_map {
            let mut open = true;
            egui::Window::new("Map overview")
                .default_width(430.)
                .open(&mut open)
                .show(ctx, |ui| self.overview(ui));
            self.studio.wide_map = open;
        }
    }

    fn history_action(&mut self, redo: bool) {
        self.studio.selection.clear();
        let result = if redo { self.d.redo() } else { self.d.undo() };
        self.status = result.err().map(|e| e.to_string()).unwrap_or_default();
        self.clear_drag();
    }

    pub(super) fn end_stroke(&mut self, cancel: bool) {
        if std::mem::take(&mut self.studio.gesture) {
            let changed = if cancel {
                self.d.rollback()
            } else {
                self.d.commit_transaction()
            };
            if let Err(e) = changed {
                self.status = format!("{e:#}");
            }
        }
        self.clear_drag();
    }
    pub(super) fn studio_stroke(
        &mut self,
        p: Tile,
        mouse: &egui::PointerState,
        mods: egui::Modifiers,
    ) {
        let pressed = mouse.primary_pressed();
        let released = mouse.primary_released();
        let t = self.palette.tool();
        let pos = self.d.view.pick(p.0, p.1);
        if !self.d.map.as_ref().is_some_and(|m| m.inside(pos.0, pos.1)) {
            if self.studio.gesture {
                self.end_stroke(true);
            }
            return;
        }
        if !self.d.map.as_ref().is_some_and(|m| m.patrols.placing()) {
            if palette::tool_kind(t).is_some() {
                if let Err(e) = self.placement_input(p, mouse, mods) {
                    self.status = format!("{e:#}");
                }
                return;
            }
            if t == 0 && self.stroke.start.is_none() {
                match self.select_input(p, mouse, mods) {
                    Ok(true) => return,
                    Err(e) => {
                        self.status = format!("{e:#}");
                        return;
                    }
                    _ => {}
                }
            }
        }
        if pressed {
            self.studio.tile = Some(pos);
            if t == 0 && self.d.renderer.hit(&self.d.view, p.0, p.1).is_none() {
                if let Some(m) = &mut self.d.map {
                    m.selected = None;
                    if m.has_script(&mut self.d.assets, pos.0, pos.1) {
                        let data = document::ScriptData::read(m, &mut self.d.assets, pos.0, pos.1);
                        self.pending = Some(Action::Marker(pos, Marker::tile(data)));
                        return;
                    }
                    if m.jump(pos.0, pos.1).is_none()
                        && m.light(&mut self.d.assets, pos.0, pos.1).is_none()
                    {
                        return;
                    }
                }
            }
            if !matches!(t, 0 | 16 | 21) {
                if let Err(e) = self.d.begin_transaction(NAMES[t]) {
                    self.status = e.to_string();
                    return;
                }
                self.studio.gesture = true;
            }
        }
        if !pressed && self.stroke.start.is_none() {
            return;
        }
        if t == 0
            && released
            && self
                .stroke
                .moving
                .as_ref()
                .is_some_and(|v| v.start != p || v.copy)
        {
            if self.d.begin_transaction("Move selection").is_err() {
                self.clear_drag();
                return;
            }
            self.studio.gesture = true;
        }
        self.dirty = true;
        if let Err(e) = self.stroke(p, pressed, released, mods) {
            self.status = format!("{e:#}");
            self.end_stroke(true);
        } else if released {
            self.end_stroke(false);
        }
    }

    pub(super) fn studio_panels(&mut self, ctx: &Ctx) {
        let wide = ctx.screen_rect().width() > 910.;
        let compact = ctx.screen_rect().width() < 740.;
        egui::TopBottomPanel::top("workspace").show(ctx, |ui| {
            if self.studio.review.original() {
                ui.horizontal(|ui| {
                    ui.heading(self.studio.review.heading());
                    if ui.button("Return to edited map   Esc").clicked() {
                        self.studio.review.working();
                        self.dirty = true;
                    }
                });
                ui.disable();
            } else {
                self.top_menu(ui);
            }
            if self.d.map.is_none() {
                return;
            }
            ui.separator();
            egui::ScrollArea::horizontal()
                .id_salt("actions")
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .button(if self.d.campaign() { "Export" } else { "Save" })
                            .on_hover_text("Ctrl+S")
                            .clicked()
                        {
                            self.save();
                        }
                        let last = self
                            .d
                            .history
                            .actions()
                            .next_back()
                            .map(|(s, _)| s.to_owned());
                        let next = self.d.history.next_redo().map(str::to_owned);
                        for (redo, name, label) in [(false, "Undo", last), (true, "Redo", next)] {
                            if ui
                                .add_enabled(label.is_some(), egui::Button::new(name))
                                .on_hover_text(label.unwrap_or_default())
                                .clicked()
                            {
                                self.history_action(redo);
                            }
                        }
                        ui.separator();
                        for (t, name) in [
                            (0, "Select"),
                            (1, "Terrain"),
                            (4, "Build"),
                            (2, "Scenery"),
                            (9, "Objects"),
                            (8, "NPCs"),
                            (6, "Lights"),
                            (21, "Scripts"),
                            (3, "Erase"),
                        ] {
                            if ui
                                .selectable_label(self.palette.tool() == t, name)
                                .on_hover_text(NAMES[t])
                                .clicked()
                            {
                                self.tool(t);
                            }
                        }
                        ui.separator();
                        if ui
                            .selectable_label(self.d.view.top_down, "Top down")
                            .clicked()
                        {
                            self.studio.cam.remember(&self.d);
                            self.d.view.top_down ^= true;
                            self.d.view.shift = (0, 0);
                            self.dirty = true;
                        }
                        if self.studio.testing {
                            let s = self.studio.test.status();
                            let label = if s.phase == "Copying" {
                                format!("Copying {}  ·  Stop", s.files)
                            } else {
                                format!("{}  ·  Stop", s.phase)
                            };
                            if ui
                                .button(label)
                                .on_hover_text("Stop test    Shift+F5")
                                .clicked()
                            {
                                self.studio.test.stop();
                            }
                        } else if ui
                            .button("Test")
                            .on_hover_text(
                                "F5 at view centre · Ctrl+F5 at cursor · Project for options",
                            )
                            .clicked()
                        {
                            self.play(false);
                        }
                        if self.d.campaign()
                            && ui
                                .button("World map")
                                .on_hover_text("Browse landmarks    Ctrl+M")
                                .clicked()
                        {
                            self.open_atlas();
                        }
                        if ui.selectable_label(self.d.view.grid, "Grid").clicked() {
                            self.d.view.grid ^= true;
                            self.dirty = true;
                        }
                    })
                });
            ui.separator();
            self.map_tabs(ui);
        });
        if self.d.map.is_none() {
            egui::CentralPanel::default().show(ctx, |_| {});
            return;
        }
        egui::TopBottomPanel::bottom("footer").show(ctx, |ui| {
            ui.horizontal(|ui| {
                let (x, y) = self.location;
                if ui
                    .button(format!("{x}, {y}"))
                    .on_hover_text("Go to tile   Ctrl+G")
                    .clicked()
                {
                    self.studio.cam.jump = Some((x, y));
                }
                if !compact {
                    ui.weak(format!("Sector {} / {}", x >> 6, y >> 6));
                }
                ui.separator();
                if ui.button("-").clicked() {
                    self.studio.cam.zoom = (self.studio.cam.zoom / 1.25).max(0.25);
                }
                if ui
                    .button(format!("{:.0}%", self.studio.cam.zoom * 100.))
                    .on_hover_text("Reset zoom   Ctrl+0")
                    .clicked()
                {
                    self.studio.cam.zoom = 1.;
                }
                if ui.button("+").clicked() {
                    self.studio.cam.zoom = (self.studio.cam.zoom * 1.25).min(4.);
                }
                ui.toggle_value(&mut self.studio.prefs.bottom, "Activity");
                if let Some(host) = &self.studio.host {
                    if ui
                        .button(if host.offer.is_some() {
                            "Review proposal"
                        } else {
                            "Sharing"
                        })
                        .clicked()
                    {
                        self.show_agents();
                    }
                }
                self.problem_button(ui);
                ui.toggle_value(&mut self.studio.prefs.library, "Library");
                if ui
                    .toggle_value(&mut self.studio.prefs.inspector, "Inspector")
                    .clicked()
                    && !wide
                    && self.studio.prefs.inspector
                {
                    self.studio.prefs.library = false;
                }
                if ui
                    .add(
                        egui::Label::new(if self.status.is_empty() {
                            NAMES[self.palette.tool()]
                        } else {
                            &self.status
                        })
                        .truncate()
                        .sense(egui::Sense::click()),
                    )
                    .on_hover_text(&self.status)
                    .clicked()
                {
                    self.status.clear();
                }
            });
        });
        if !self.studio.hidden && self.studio.prefs.bottom {
            let panel = egui::TopBottomPanel::bottom("activity")
                .resizable(true)
                .default_height(self.studio.prefs.height)
                .height_range(74.0..=320.)
                .show(ctx, |ui| self.activity(ui));
            self.studio.prefs.height = panel.response.rect.height();
        }
        if !self.studio.hidden {
            let p = &self.studio.prefs;
            let (lib, inspect, swap) = (p.library, p.inspector, p.swap);
            for (index, show) in [(0, lib), (1, inspect && (wide || !lib))] {
                if !show {
                    continue;
                }
                let left = (index == 0) ^ swap;
                let id = if left { "studio-left" } else { "studio-right" };
                let panel = if left {
                    egui::SidePanel::left(id)
                } else {
                    egui::SidePanel::right(id)
                };
                let width = if index == 0 {
                    self.studio.prefs.left
                } else {
                    self.studio.prefs.right
                };
                let response = panel
                    .default_width(width)
                    .width_range(174.0..=440.)
                    .resizable(true)
                    .show(ctx, |ui| {
                        if self.studio.review.original() {
                            ui.disable();
                        }
                        if index == 0 {
                            self.library(ui);
                        } else {
                            self.properties(ui);
                        }
                    });
                let w = response.response.rect.width();
                if index == 0 {
                    self.studio.prefs.left = w;
                } else {
                    self.studio.prefs.right = w;
                }
            }
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| self.viewport(ui));
    }
    fn top_menu(&mut self, ui: &mut Ui) {
        let mut chosen = None;
        egui::menu::bar(ui, |ui| {
            for (i, name) in [
                "File", "Edit", "View", "Tools", "Scripts", "Project", "Help",
            ]
            .iter()
            .enumerate()
            {
                ui.menu_button(*name, |ui| {
                    match i {
                        0 if self.controls.entries.is_empty() => {
                            for (id, label) in [
                                (40179, "Choose module…"),
                                (40003, "New map…"),
                                (40004, "Open map…"),
                                (40005, "Save"),
                                (40006, "Save as…"),
                            ] {
                                if ui.button(label).clicked() {
                                    chosen = Some((id, label.to_owned()));
                                    ui.close_menu();
                                }
                            }
                        }
                        1 => {
                            if ui.button("Search project   Ctrl+P").clicked() {
                                self.studio.quick.show(false);
                                ui.close_menu();
                            }
                            if ui.button("Commands   Ctrl+Shift+P").clicked() {
                                self.studio.quick.show(true);
                                ui.close_menu();
                            }
                            ui.menu_button("Clipboard and prefabs", |ui| {
                                if let Err(e) = self.prefab_menu(ui) {
                                    self.status = format!("{e:#}");
                                }
                            });
                            if ui.button("Undo     Ctrl+Z").clicked() {
                                self.history_action(false);
                                ui.close_menu();
                            }
                            if ui.button("Redo     Ctrl+Y").clicked() {
                                self.history_action(true);
                                ui.close_menu();
                            }
                            ui.separator();
                        }
                        2 => {
                            if ui.button("Go to tile…      Ctrl+G").clicked() {
                                self.studio.cam.jump = Some(self.location);
                                ui.close_menu();
                            }
                            if self.d.campaign() && ui.button("World map…    Ctrl+M").clicked() {
                                self.open_atlas();
                                ui.close_menu();
                            }
                            ui.menu_button("Bookmarks", |ui| self.bookmarks(ui));
                            ui.menu_button("Workspace", |ui| {
                                let p = &mut self.studio.prefs;
                                ui.checkbox(&mut p.library, "Library");
                                ui.checkbox(&mut p.inspector, "Inspector");
                                ui.checkbox(&mut p.bottom, "Activity");
                                ui.checkbox(&mut p.swap, "Swap side panels");
                                ui.checkbox(&mut p.dark, "Dark theme");
                                if ui
                                    .add(
                                        egui::Slider::new(&mut p.scale, 0.8..=1.5).text("UI scale"),
                                    )
                                    .changed()
                                {
                                    ui.ctx().set_zoom_factor(p.scale);
                                }
                                ui.checkbox(&mut p.azerty, "ZQSD instead of WASD");
                                ui.add(
                                    egui::Slider::new(&mut p.speed, 100.0..=1800.)
                                        .text("Pan speed"),
                                );
                                ui.add(
                                    egui::Slider::new(&mut p.edge, 0.0..=1400.).text("Edge speed"),
                                );
                            });
                            ui.separator();
                        }
                        3 => {
                            for (group, items) in TABS {
                                ui.menu_button(group, |ui| {
                                    for &t in items {
                                        if ui
                                            .selectable_label(self.palette.tool() == t, NAMES[t])
                                            .clicked()
                                        {
                                            self.tool(t);
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                            ui.separator();
                        }
                        4 => {
                            if ui.button("Open ScrEditor").clicked() {
                                if let Err(e) = self.d.launch_scripts() {
                                    self.status = e.to_string();
                                }
                                ui.close_menu();
                            }
                            if ui.button("Tile script").clicked() {
                                self.tool(21);
                                ui.close_menu();
                            }
                        }
                        5 => {
                            self.test_menu(ui);
                            if ui.button("Agent proposals…").clicked() {
                                self.show_agents();
                                ui.close_menu();
                            }
                            if ui.button("Check map    F7").clicked() {
                                self.validate_map();
                                ui.close_menu();
                            }
                            if ui.button("Next problem    F8").clicked() {
                                self.next_issue();
                                ui.close_menu();
                            }
                            if ui.button("Compare changes…").clicked() {
                                self.studio.bottom = 1;
                                self.studio.prefs.bottom = true;
                                self.studio.hidden = false;
                                ui.close_menu();
                            }
                            if ui.button("Module…").clicked() {
                                chosen = Some((40179, String::new()));
                                ui.close_menu();
                            }
                            for (id, label) in document::MODES {
                                if ui.button(label).clicked() {
                                    self.request(ui.ctx(), Action::Campaign(id == 41002));
                                    ui.close_menu();
                                }
                            }
                        }
                        6 => {
                            ui.label(TITLE);
                            ui.label("Pan with the middle button, Space + drag or the keypad.");
                            ui.label("Tab hides panels. Alt + Left / Right revisits views.");
                            ui.label("Use Ctrl + a digit to store a view.");
                        }
                        _ => {}
                    }
                    if let Some(entry) = self.controls.entries.get(i).filter(|_| i < 4) {
                        commands::tree(ui, &entry.children, self, &mut chosen);
                    }
                });
            }
            if self.studio.prefs.dark != ui.visuals().dark_mode {
                self.theme(ui.ctx());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.weak(if self.house {
                    "Edwin Harrow"
                } else {
                    &self.d.module
                });
            });
        });
        if let Some((id, name)) = chosen {
            self.execute(ui.ctx(), id, name);
        }
    }

    fn map_tabs(&mut self, ui: &mut Ui) {
        let mut choose = None;
        let mut close = None;
        let mut names = self
            .studio
            .tabs
            .iter()
            .map(|(name, tab)| (name.clone(), tab.map.has_edits(), false))
            .collect::<Vec<_>>();
        if let Some(m) = &self.d.map {
            names.push((m.info.name.clone(), m.has_edits(), true));
        }
        names.sort();
        egui::ScrollArea::horizontal()
            .id_salt("maps")
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for (name, dirty, active) in names {
                        if ui
                            .selectable_label(
                                active,
                                format!("{name}{}", if dirty { " *" } else { "" }),
                            )
                            .clicked()
                            && !active
                        {
                            choose = Some(name.clone());
                        }
                        if !active
                            && !dirty
                            && ui.small_button("x").on_hover_text("Close tab").clicked()
                        {
                            close = Some(name);
                        }
                    }
                    ui.menu_button("+  Open map", |ui| {
                        egui::ScrollArea::vertical()
                            .max_height(380.)
                            .show(ui, |ui| {
                                for m in &self.d.maps {
                                    if ui.button(&m.name).clicked() {
                                        choose = Some(m.name.clone());
                                        ui.close_menu();
                                    }
                                }
                            });
                    });
                })
            });
        if let Some(name) = close {
            self.studio.tabs.remove(&name);
        }
        if let Some(name) = choose {
            self.request(ui.ctx(), Action::Load(name));
        }
    }

    fn library(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.strong("Library");
            egui::ComboBox::from_id_salt("type")
                .width((ui.available_width() - 22.).max(96.))
                .selected_text(NAMES[self.palette.tool()])
                .show_ui(ui, |ui| {
                    for (id, name) in NAMES.iter().enumerate() {
                        if ui
                            .selectable_label(id == self.palette.tool(), *name)
                            .clicked()
                        {
                            self.tool(id);
                        }
                    }
                });
        });
        let t = self.palette.tool();
        let kind = palette::tool_kind(t);
        if kind.is_none() && !matches!(t, 1 | 4 | 12) && self.palette.rows.is_empty() {
            if t == 0 {
                ui.label("Choose a brush or click an object to inspect it.");
            }
            if matches!(t, 5 | 11 | 14) {
                ui.label("The wall style determines which openings are available.");
            }
            for (tab, items) in TABS {
                ui.separator();
                ui.strong(tab);
                ui.horizontal_wrapped(|ui| {
                    for &n in items {
                        if n != 0 && ui.selectable_label(t == n, NAMES[n]).clicked() {
                            self.tool(n);
                        }
                    }
                });
            }
            return;
        }
        let p = &mut self.palette;
        ui.add(
            egui::TextEdit::singleline(&mut self.studio.query)
                .hint_text("Name, ID or category")
                .desired_width(f32::INFINITY),
        );
        let q = self.studio.query.to_lowercase();
        let prefs = &mut self.studio.prefs;
        let mut rows: Vec<(usize, u32, u32, String)> = vec![];
        if let Some(kind) = kind {
            if p.protos.is_empty() && self.studio.quick.preload.is_some() {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label("Loading prototypes…");
                });
                return;
            }
            let mut choice = p.choices[t];
            egui::ComboBox::from_id_salt("category")
                .width(ui.available_width() - 10.)
                .selected_text(
                    p.categories
                        .get(choice.saturating_sub(1))
                        .map_or("Categories", |r| &r.1),
                )
                .show_ui(ui, |ui| {
                    for (i, (_, label)) in p.categories.iter().enumerate() {
                        ui.selectable_value(&mut choice, i + 1, label);
                    }
                });
            if choice != p.choices[t] {
                p.choices[t] = choice;
                self.studio.selection.reset_tool();
                p.variants[t] = 0;
                p.appearances[t] = None;
                p.populate(&mut self.d);
                self.studio.filter = 0;
            }
            ui.horizontal_wrapped(|ui| {
                for (i, s) in ["Category", "All", "Recent", "Stars"].iter().enumerate() {
                    ui.selectable_value(&mut self.studio.filter, i, *s);
                }
            });
            for (i, proto) in p.protos.iter().enumerate().filter(|(_, r)| r.kind == kind) {
                let show = match self.studio.filter {
                    0 => {
                        !q.is_empty()
                            || p.categories
                                .get(choice.saturating_sub(1))
                                .is_some_and(|r| r.0 == proto.category_id)
                    }
                    2 => prefs.recent.contains(&proto.id),
                    3 => prefs.favorites.contains(&proto.id),
                    _ => true,
                };
                if !show {
                    continue;
                }
                let name = format!(
                    "{} {}",
                    proto.id,
                    if proto.name.is_empty() {
                        &proto.category
                    } else {
                        &proto.name
                    }
                );
                if !q.is_empty()
                    && !name.to_lowercase().contains(&q)
                    && !proto.category.to_lowercase().contains(&q)
                    && !proto.internal.to_lowercase().contains(&q)
                {
                    continue;
                }
                rows.push((i, proto.preview, proto.id, name));
            }
            if self.studio.filter == 2 {
                rows.sort_by_key(|r| prefs.recent.iter().position(|&id| id == r.2));
            }
        } else {
            rows.extend(
                p.rows
                    .iter()
                    .enumerate()
                    .filter(|(_, r)| {
                        q.is_empty()
                            || r.1.to_lowercase().contains(&q)
                            || r.0.to_string().contains(&q)
                    })
                    .map(|(i, r)| (i, r.0, r.0, r.1.clone())),
            );
        }
        if t == 1 {
            self.studio.terrain.controls(ui);
            ui.add(
                egui::Slider::new(&mut prefs.brush, 1..=64)
                    .text("Size")
                    .suffix(" tiles"),
            )
            .on_hover_text("Ctrl + wheel");
        }
        if kind.is_some() {
            ui.checkbox(&mut prefs.snap, "Snap to tile centre");
        }
        ui.horizontal(|ui| {
            ui.weak(format!("{} results", rows.len()));
            ui.add(
                egui::Slider::new(&mut prefs.thumbs, 44.0..=110.)
                    .show_value(false)
                    .step_by(4.),
            )
            .on_hover_text("Thumbnail size");
        });
        ui.separator();
        let width = (ui.available_width() - 14.).max(96.);
        let cols = ((width / (prefs.thumbs + 4.)).floor() as usize).max(1);
        let cell = (width / cols as f32).floor();
        let height = prefs.thumbs + 23.;
        let selected = if kind.is_some() {
            p.ids.get(p.variant()).copied()
        } else {
            Some(p.variant())
        };
        let mut clicked = None;
        egui::ScrollArea::vertical()
            .id_salt(("grid", t, p.choices[t], self.studio.filter, &q))
            .show_rows(ui, height, rows.len().div_ceil(cols), |ui, range| {
                for row in range {
                    let (r, _) = ui.allocate_exact_size(vec2(width, height), egui::Sense::hover());
                    for col in 0..cols {
                        let Some((i, art, id, name)) = rows.get(row * cols + col) else {
                            break;
                        };
                        let rect = egui::Rect::from_min_size(
                            r.min + vec2(col as f32 * cell, 0.),
                            vec2(cell - 4., height),
                        );
                        let hit =
                            ui.interact(rect, ui.make_persistent_id((t, *i)), egui::Sense::click());
                        let fill = if selected == Some(*i) {
                            ui.visuals().selection.bg_fill
                        } else if hit.hovered() {
                            ui.visuals().widgets.hovered.bg_fill
                        } else {
                            ui.visuals().extreme_bg_color
                        };
                        ui.painter().rect_filled(rect, 4., fill);
                        let frame = egui::Rect::from_center_size(
                            rect.center_top() + vec2(0., prefs.thumbs * 0.5 + 2.),
                            vec2(rect.width() - 6., prefs.thumbs - 2.),
                        );
                        p.preview(ui, &mut self.d, frame, Some(*art), None);
                        let caption = egui::Rect::from_min_size(
                            rect.left_bottom() + vec2(3., -20.),
                            vec2(rect.width() - 6., 20.),
                        );
                        ui.painter()
                            .with_clip_rect(caption.intersect(ui.clip_rect()))
                            .text(
                                caption.left_center(),
                                egui::Align2::LEFT_CENTER,
                                name,
                                egui::FontId::proportional(11.),
                                ui.visuals().text_color(),
                            );
                        if kind.is_some() && prefs.favorites.contains(id) {
                            ui.painter().circle_filled(
                                rect.right_top() + vec2(-8., 8.),
                                4.,
                                Color32::GOLD,
                            );
                        }
                        if hit.clicked() {
                            clicked = Some(*i);
                        }
                        if hit.secondary_clicked() && kind.is_some() && !prefs.favorites.remove(id)
                        {
                            prefs.favorites.insert(*id);
                        }
                        hit.on_hover_text(if kind.is_some() {
                            format!(
                                "{name}\n{}\nRight-click to toggle favourite",
                                p.protos[*i].internal
                            )
                        } else {
                            name.clone()
                        });
                    }
                }
            });
        if let Some(i) = clicked {
            self.studio.selection.reset_tool();
            if kind.is_some() {
                let id = p.protos[i].id;
                if let Some(j) = p
                    .categories
                    .iter()
                    .position(|r| r.0 == p.protos[i].category_id)
                {
                    p.choices[t] = j + 1;
                    p.populate(&mut self.d);
                    p.variants[t] = p.ids.iter().position(|&v| v == i).unwrap_or_default();
                    p.appearances[t] = None;
                    prefs.recent.retain(|&n| n != id);
                    prefs.recent.insert(0, id);
                    prefs.recent.truncate(50);
                }
            } else {
                p.variants[t] = i;
                if t == 1 {
                    self.d.ground.selected = i;
                }
            }
            self.clear_drag();
        }
    }

    fn properties(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.studio.layer_tab, false, "Properties");
            ui.selectable_value(&mut self.studio.layer_tab, true, "Layers");
        });
        ui.separator();
        egui::ScrollArea::vertical()
            .id_salt("property-list")
            .show(ui, |ui| {
                if self.studio.layer_tab {
                    let v = &mut self.d.view;
                    use map::layers::Layer;
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .selectable_label(v.focus.is_none(), "All")
                            .on_hover_text("Leave single-layer view")
                            .clicked()
                        {
                            v.focus = None;
                            self.dirty = true;
                        }
                        self.dirty |= ui
                            .checkbox(&mut v.dim, "Dim others")
                            .on_hover_text(
                                "Keep other layers faintly visible while focusing a layer",
                            )
                            .changed();
                    });
                    ui.separator();
                    egui::Grid::new("layer-access")
                        .num_columns(3)
                        .spacing(vec2(8., 4.))
                        .show(ui, |ui| {
                            ui.weak("Show");
                            ui.weak("Lock");
                            ui.weak("Focus");
                            ui.end_row();
                            for l in Layer::ALL {
                                self.dirty |= ui
                                    .checkbox(v.layer(l), "")
                                    .on_hover_text(format!("Show {}", l.name()))
                                    .changed();
                                let mut locked = v.locks.has(l);
                                if ui
                                    .checkbox(&mut locked, "")
                                    .on_hover_text(format!("Protect {} from edits", l.name()))
                                    .changed()
                                {
                                    v.locks.set(l, locked);
                                }
                                if ui
                                    .selectable_label(v.focus == Some(l), l.name())
                                    .on_hover_text("Click to isolate or return to all layers")
                                    .clicked()
                                {
                                    v.focus = (v.focus != Some(l)).then_some(l);
                                    self.dirty = true;
                                }
                                ui.end_row();
                            }
                        });
                    ui.separator();
                    if ui.button("Unlock all").clicked() {
                        v.locks = Default::default();
                    }
                    if v.focus.is_some() {
                        ui.weak("Click the active layer again to restore the previous view.");
                    }
                } else {
                    let p = &mut self.palette;
                    let t = p.tool();
                    ui.heading(NAMES[t]);
                    if let Some((_, name)) = p.rows.get(p.variant()) {
                        ui.label(name);
                    }
                    let mut edit = false;
                    if let Some(&j) = p.ids.get(p.variant()) {
                        let proto = &p.protos[j];
                        ui.weak(format!("Prototype {}   /   {}", proto.id, proto.category));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Variants").clicked() {
                                p.alternates =
                                    Some(palette::appearances(&mut self.d.assets, proto));
                                if p.alternates.as_ref().is_some_and(|r| !r.is_empty()) {
                                    p.selected = 0;
                                    p.page = Some(0);
                                } else {
                                    p.alternates = None;
                                }
                            }
                            edit = ui.button("Edit prototype").clicked();
                        });
                    }
                    if edit {
                        if let Err(e) = self.prototype() {
                            self.status = e.to_string();
                        }
                    }
                    if t == 6 {
                        ui.color_edit_button_srgb(&mut self.light);
                    }
                    if t == 19 {
                        ui.add(egui::DragValue::new(&mut self.gold).range(1..=i32::MAX));
                    }
                    if t == 4 {
                        self.room_controls(ui);
                    } else if matches!(t, 5 | 11 | 14) {
                        self.opening_controls(ui);
                    }
                    ui.separator();
                    let (x, y) = self.studio.tile.unwrap_or((self.d.view.x, self.d.view.y));
                    ui.strong(format!("Tile {x}, {y}"));
                    if let Some(m) = &mut self.d.map {
                        if let Some(art) = m.tile(&mut self.d.assets, x, y) {
                            ui.monospace(format!("Art  {art:#010x}"));
                        }
                        let script = document::ScriptData::read(m, &mut self.d.assets, x, y);
                        if let Some(o) = m.selected {
                            ui.label(format!("Object #{}   {}, {}", o.proto, o.x, o.y));
                            ui.label(format!("Offset   {} / {}", o.offset_x, o.offset_y));
                        }
                        if ui
                            .button(if script.id == 0 {
                                "Attach script…".into()
                            } else {
                                format!("Script #{}…", script.id)
                            })
                            .clicked()
                        {
                            self.pending = Some(Action::Marker((x, y), Marker::tile(script)));
                        }
                    }
                }
                if !self.studio.layer_tab {
                    if let Err(e) = self.property_list(ui) {
                        ui.colored_label(ui.visuals().error_fg_color, e.to_string());
                    }
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.strong("Overview");
                    ui.toggle_value(&mut self.studio.wide_map, "Expand");
                    if self.d.campaign()
                        && ui
                            .button("World map")
                            .on_hover_text("Browse landmarks    Ctrl+M")
                            .clicked()
                    {
                        self.open_atlas();
                    }
                });
                if !self.studio.wide_map {
                    self.overview(ui);
                }
            });
    }
    fn overview(&mut self, ui: &mut Ui) {
        let (Some(tex), Some(m)) = (&self.mini, &self.d.map) else {
            return;
        };
        let w = ui.available_width().clamp(110., 620.);
        let (area, r) = ui.allocate_exact_size(vec2(w, w * 0.78), egui::Sense::click_and_drag());
        show_texture(ui, tex, area);
        let v = &self.d.view;
        let w = v.width as i32;
        let h = v.height as i32;
        let points = [(0, 0), (w, 0), (w, h), (0, h)].map(|(u, t)| {
            let (x, y) = v.pick(u, t);
            area.min
                + area.size() * vec2(1. - x as f32 / m.width as f32, y as f32 / m.height as f32)
        });
        ui.painter()
            .with_clip_rect(area)
            .add(egui::Shape::closed_line(
                points.to_vec(),
                egui::Stroke::new(1.5_f32, Color32::YELLOW),
            ));
        if let Some(p) = r
            .interact_pointer_pos()
            .filter(|_| r.clicked() || r.dragged())
        {
            if r.clicked() || r.drag_started() {
                self.studio.cam.remember(&self.d);
            }
            let pos = (p - area.min) / area.size();
            self.d.center(
                ((1. - pos.x) * m.width as f32) as i32,
                (pos.y * m.height as f32) as i32,
            );
            self.dirty = true;
        }
    }
    fn activity(&mut self, ui: &mut Ui) {
        ui.set_min_height(ui.available_height());
        ui.horizontal_wrapped(|ui| {
            for (i, label) in [
                "History",
                "Changes",
                "Scripts",
                "Problems",
                "Access",
                "Script trace",
                "Agents",
            ]
            .iter()
            .enumerate()
            {
                ui.selectable_value(&mut self.studio.bottom, i, *label);
            }
        });
        egui::ScrollArea::vertical()
            .id_salt(("activity", self.studio.bottom))
            .auto_shrink([false, false])
            .show(ui, |ui| match self.studio.bottom {
                0 => {
                    for (label, time) in self.d.history.actions().rev() {
                        ui.label(format!(
                            "{label}    •    {} s ago",
                            time.elapsed().unwrap_or_default().as_secs()
                        ));
                    }
                }
                1 => self.review_panel(ui),
                3 => self.problems(ui),
                4 => self.path_panel(ui),
                5 => self.trace_panel(ui),
                6 => self.agent_panel(ui),
                _ => {
                    if ui.button("Open ScrEditor").clicked() {
                        if let Err(e) = self.d.launch_scripts() {
                            self.status = e.to_string();
                        }
                    }
                }
            });
    }
}

impl Editor {
    fn trace_panel(&mut self, ui: &mut Ui) {
        let s = &mut self.studio;
        let trace = match s.test.trace() {
            Ok(Some(t)) => s.paused.clone().unwrap_or(t),
            Ok(None) => {
                ui.label("Start a test with F5 to inspect script execution.");
                return;
            }
            Err(e) => {
                ui.label(e.to_string());
                return;
            }
        };
        ui.horizontal_wrapped(|ui| {
            if s.paused.is_some() {
                if ui.button("Resume trace").clicked() {
                    s.paused = None;
                }
            } else if ui
                .button("Freeze trace")
                .on_hover_text("Hold this snapshot while the game continues")
                .clicked()
            {
                s.paused = Some(trace.clone());
            }
            ui.label("Global");
            ui.add(egui::DragValue::new(&mut s.watch_global).range(0..=1999));
            ui.monospace(format!(
                "= {}",
                trace.global(s.watch_global).unwrap_or_default()
            ));
            ui.label("Flag");
            ui.add(egui::DragValue::new(&mut s.watch_flag).range(0..=3199));
            ui.monospace(format!(
                "= {}",
                trace.flag(s.watch_flag).unwrap_or_default()
            ));
            ui.label("Script");
            ui.add(egui::DragValue::new(&mut s.watch_script).range(0..=99999))
                .on_hover_text("0 shows every script");
            if ui
                .add_enabled(
                    s.test.running() && s.watch_script > 0,
                    egui::Button::new("Reload"),
                )
                .clicked()
            {
                self.status = match s.test.reload(&mut self.d, s.watch_script, None) {
                    Ok(()) => format!("Queued script #{}", s.watch_script),
                    Err(e) => e.to_string(),
                };
            }
            if trace.reload > 0 {
                ui.label(format!("Reloaded #{} (v{})", trace.reload, trace.revision));
            } else if trace.reload < 0 {
                ui.colored_label(
                    ui.visuals().error_fg_color,
                    format!("Reload rejected for #{}", -trace.reload),
                );
            }
        });
        ui.separator();
        let mut shown = false;
        for e in trace
            .events
            .iter()
            .rev()
            .filter(|e| s.watch_script == 0 || e.id == s.watch_script)
        {
            shown = true;
            let name = crate::operations::ATTACHMENTS
                .get(e.attachment as usize)
                .copied()
                .unwrap_or("Script");
            ui.horizontal_wrapped(|ui| {
                if ui
                    .link(format!("#{}", e.id))
                    .on_hover_text("Open in ScrEditor")
                    .clicked()
                {
                    if let Err(err) = self.d.launch_resource(Some((e.id, false))) {
                        self.status = err.to_string();
                    }
                }
                ui.label(format!("{name} · line {}", e.line + 1));
                ui.label(crate::scripts::operation_name(0, e.condition));
                ui.strong(if e.passed { "then" } else { "else" });
                ui.label(crate::scripts::operation_name(1, e.action));
                ui.monospace(format!(
                    "Flags {:#010x}   Counters {:?}",
                    e.flags,
                    e.counters.to_le_bytes()
                ))
                .on_hover_text(format!("Local variables before the action  {:?}", e.locals));
            });
        }
        if !shown {
            ui.label("Waiting for matching script events…");
        }
    }
}
