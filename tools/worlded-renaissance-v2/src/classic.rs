//! Dialogs 117, 135 and ARTPICK_DLG in 96 dpi client coordinates.
//! Keep the 168 px control strip independent of the map projection.
use super::*;
use crate::preview;
use egui::{Align2, FontId, Pos2, Rect, Response, Sense};
use sha2::{Digest, Sha256};
const FACE: Color32 = Color32::from_gray(240);
const INK: Color32 = Color32::BLACK;
const DIM: Color32 = Color32::from_gray(120);
const SHADOW: Color32 = Color32::from_gray(160);
const DARK_SHADOW: Color32 = Color32::from_gray(105);
const LIGHT: Color32 = Color32::from_gray(227);
const WHITE: Color32 = Color32::WHITE;
pub(super) fn rect(o: Pos2, x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect::from_min_size(o + vec2(x as f32, y as f32), vec2(w as f32, h as f32))
}
fn fill(ui: &Ui, r: Rect, c: Color32) {
    ui.painter().rect_filled(r, 0., c);
}
fn edge(ui: &Ui, r: Rect, a: Color32, b: Color32) {
    let u = vec2(1., 1.);
    fill(
        ui,
        Rect::from_min_max(r.min, egui::pos2(r.max.x, r.min.y + 1.)),
        a,
    );
    fill(
        ui,
        Rect::from_min_max(r.min, egui::pos2(r.min.x + 1., r.max.y)),
        a,
    );
    fill(
        ui,
        Rect::from_min_max(egui::pos2(r.min.x, r.max.y - u.y), r.max),
        b,
    );
    fill(
        ui,
        Rect::from_min_max(egui::pos2(r.max.x - u.x, r.min.y), r.max),
        b,
    );
}
pub(super) fn bevel(ui: &Ui, r: Rect, down: bool) {
    let (a, b, c, d) = if down {
        (DARK_SHADOW, WHITE, SHADOW, LIGHT)
    } else {
        (WHITE, DARK_SHADOW, LIGHT, SHADOW)
    };
    edge(ui, r, a, b);
    edge(ui, r.shrink(1.), c, d);
}
pub(super) fn text(ui: &Ui, r: Rect, label: &str, align: Align2, color: Color32) {
    let p = if align == Align2::LEFT_CENTER {
        r.left_center()
    } else if align == Align2::RIGHT_CENTER {
        r.right_center()
    } else {
        r.center()
    };
    ui.painter()
        .with_clip_rect(r.intersect(ui.clip_rect()))
        .text(p.round(), align, label, FontId::proportional(11.0), color);
}
pub(super) fn wrapped_text(ui: &Ui, r: Rect, s: &str) {
    let layout = ui.painter().layout(
        s.to_owned(),
        FontId::proportional(11.),
        Color32::BLACK,
        r.width(),
    );
    ui.painter()
        .with_clip_rect(r.intersect(ui.clip_rect()))
        .galley(r.min, layout, Color32::BLACK);
}

// Draw the client chrome ourselves so DLU coordinates and the footer stay
// aligned regardless of the host window manager or system decorations.
// The original dialog resources draw their own black labels, white
// inputs and beveled buttons. Keep their background local to the form.
pub(super) fn dialog_frame(ctx: &Ctx) -> egui::Frame {
    egui::Frame::window(&ctx.style())
        .fill(FACE)
        .inner_margin(0.)
}
pub(super) fn caption_bar(ui: &mut Ui, title: &str, width: f32, open: &mut bool) {
    dialog_caption(ui, title, width, Some(open));
}

pub(super) fn dialog_caption(ui: &mut Ui, title: &str, width: f32, open: Option<&mut bool>) {
    ui.memory_mut(|m| m.set_modal_layer(ui.layer_id()));
    let (bar, _) = ui.allocate_exact_size(vec2(width, 27.), Sense::hover());
    fill(ui, bar, Color32::from_rgb(248, 244, 235));
    let close = Rect::from_min_size(bar.right_top() - vec2(44., 0.), vec2(44., 27.));
    if let Some(open) = open {
        let response = ui.interact(close, ui.id().with("close"), Sense::click());
        if response.hovered() {
            fill(ui, close, Color32::from_rgb(196, 43, 28));
        }
        let ink = if response.hovered() { WHITE } else { INK };
        for y in [-5., 5.] {
            ui.painter().line_segment(
                [close.center() + vec2(-5., y), close.center() + vec2(5., -y)],
                (1., ink),
            );
        }
        if response.clicked() {
            *open = false;
        }
    }
    let label = Rect::from_min_max(bar.min + vec2(8., 0.), close.left_bottom());
    ui.painter()
        .with_clip_rect(ui.clip_rect().intersect(label))
        .text(
            label.left_center(),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(12.),
            INK,
        );
    let visual = ui.visuals_mut();
    if visual.dark_mode {
        *visual = egui::Visuals::light();
        visual.panel_fill = FACE;
        visual.window_fill = FACE;
        visual.override_text_color = Some(INK);
    }
    for state in [
        &mut visual.widgets.inactive,
        &mut visual.widgets.hovered,
        &mut visual.widgets.active,
        &mut visual.widgets.open,
    ] {
        state.bg_stroke = egui::Stroke::new(1_f32, DIM);
        state.bg_fill = WHITE;
        state.weak_bg_fill = WHITE;
        state.fg_stroke.color = INK;
        state.expansion = 0.;
    }
}
fn label(ui: &Ui, r: Rect, s: &str) {
    text(ui, r, s, Align2::CENTER_CENTER, INK)
}
pub(super) fn spin_buttons(ui: &mut Ui, bounds: Rect) -> Option<bool> {
    let mid = bounds.center().y.floor();
    let mut result = None;
    for up in [true, false] {
        let mut r = bounds;
        if up {
            r.max.y = mid;
        } else {
            r.min.y = mid;
        }
        let response = button(ui, r, "", true, false);
        if response.clicked() {
            result = Some(up);
        }
        let p = r.center().round();
        let direction = if up { 1. } else { -1. };
        for row in 0..3 {
            let at = p + vec2(0., (row as f32 - 1.) * direction);
            let half = vec2(row as f32 + 0.5, 0.);
            ui.painter()
                .line_segment([at - half, at + half], (1., Color32::BLACK));
        }
    }
    result
}

pub(super) fn button(ui: &mut Ui, r: Rect, s: &str, on: bool, pressed: bool) -> Response {
    let response = ui.allocate_rect(r, if on { Sense::click() } else { Sense::hover() });
    let pushed = pressed || response.is_pointer_button_down_on();
    fill(ui, r, FACE);
    if pressed {
        // Checked buttons have a one-pixel dither. A mesh keeps each dot
        // opaque and avoids antialiasing hundreds of separate shapes.
        let mut mesh = egui::Mesh::default();
        for y in 2..r.height() as i32 - 2 {
            for x in (3 - y % 2..r.width() as i32 - 2).step_by(2) {
                mesh.add_colored_rect(rect(r.min, x, y, 1, 1), WHITE);
            }
        }
        ui.painter().add(mesh);
    }
    bevel(ui, r, pushed);
    if !on {
        text(
            ui,
            r.translate(vec2(1., 1.)),
            s,
            Align2::CENTER_CENTER,
            WHITE,
        );
    }
    text(
        ui,
        r.translate(if pushed {
            vec2(1., 1.)
        } else {
            egui::Vec2::ZERO
        }),
        s,
        Align2::CENTER_CENTER,
        if on { INK } else { DIM },
    );
    response
}
// All 26 DIBs are consecutive 4-bit resources in the certified 1.0.7.4
// image. Check the digest before interpreting offsets. No executable loader.
fn icons(path: &Path) -> Result<Vec<egui::ColorImage>> {
    let data = std::fs::read(path)?;
    ensure!(
        format!("{:x}", Sha256::digest(&data)) == crate::REFERENCE_SHA,
        "Unknown WorldEd version"
    );
    let mut at = 0x1ad0d0;
    let mut out = vec![];
    for _ in 0..26 {
        let dib = &data[at..];
        let (w, h) = (dib[4] as usize, dib[8] as usize);
        let stride = w.div_ceil(8) * 4;
        let mut pixels = Vec::with_capacity(w * h);
        let key = dib[104] >> 4;
        for y in (0..h).rev() {
            for x in 0..w {
                let b = dib[104 + y * stride + x / 2];
                let idx = if x % 2 == 0 { b >> 4 } else { b & 15 };
                let p = 40 + idx as usize * 4;
                pixels.push(if idx == key {
                    // Win32 paints the entire bitmap over the check pattern.
                    FACE
                } else {
                    Color32::from_rgb(dib[p + 2], dib[p + 1], dib[p])
                });
            }
        }
        out.push(egui::ColorImage {
            size: [w, h],
            pixels,
        });
        at += 104 + h * stride;
    }
    Ok(out)
}

impl Editor {
    pub(super) fn setup(&mut self, ctx: &Ctx, reference: Option<&Path>) {
        let mut visual = egui::Visuals::light();
        visual.panel_fill = FACE;
        visual.window_fill = FACE;
        visual.override_text_color = Some(INK);
        visual.window_corner_radius = egui::CornerRadius::ZERO;
        visual.menu_corner_radius = egui::CornerRadius::ZERO;
        visual.window_shadow = egui::Shadow::NONE;
        visual.popup_shadow = egui::Shadow::NONE;
        visual.widgets.inactive.corner_radius = egui::CornerRadius::ZERO;
        visual.widgets.hovered.corner_radius = egui::CornerRadius::ZERO;
        visual.widgets.active.corner_radius = egui::CornerRadius::ZERO;
        visual.widgets.open.corner_radius = egui::CornerRadius::ZERO;
        visual.selection.bg_fill = Color32::from_rgb(0, 95, 170);
        ctx.set_visuals(visual);
        ctx.style_mut(|s| {
            s.spacing.interact_size.y = 18.;
            s.spacing.item_spacing = vec2(4., 3.);
            s.override_font_id = Some(FontId::proportional(12.));
            s.animation_time = 0.;
        });
        if let Some(list) = reference.and_then(|path| icons(path).ok()) {
            self.icons = list
                .into_iter()
                .enumerate()
                .map(|(i, image)| {
                    ctx.load_texture(format!("tool-{i}"), image, egui::TextureOptions::NEAREST)
                })
                .collect();
        }
        self.controls.load(reference);
        if self.shot.is_some() {
            if let Ok(screen) = std::env::var("WORLDED_SCREEN") {
                let (tool, show) = match screen.as_str() {
                    "ground" => (1, true),
                    "structure" => (4, false),
                    "facade" => (12, false),
                    "containers" => (9, true),
                    "last" => (9, true),
                    "lights" => (6, true),
                    "inventory" | "npc" | "skills" | "stats" | "spells" => (8, false),
                    "armor" => (13, false),
                    "weapon" => (10, false),
                    _ => (9, false),
                };
                if screen == "house" && self.house {
                    let change = (|| -> Result<()> {
                        let d = &mut self.d;
                        let p = palette::objects(&mut d.assets)
                            .into_iter()
                            .find(|p| p.id == 3044)
                            .context("No chest")?;
                        let m = d.map.as_mut().context("No map")?;
                        let mut brush = m.prototype_brush(&mut d.assets, &p, None, 50)?;
                        brush.position((d.view.x, d.view.y), (0, 0));
                        m.commit_brush(&mut d.assets, brush)?;
                        self.open_listing()
                    })();
                    if let Err(e) = change {
                        self.status = format!("{e:#}");
                    }
                }
                if screen == "script-id" {
                    self.pending = Some(Action::Marker(
                        (0, 0),
                        Marker::tile(document::ScriptData::initial()),
                    ));
                }
                if screen == "flags" {
                    self.pending = Some(Action::Marker(
                        (0, 0),
                        Marker::Script(
                            document::ScriptDialog {
                                data: document::ScriptData {
                                    id: 70,
                                    flags: 0x10000049,
                                    counters: [1, 2, 3, 4],
                                },
                                number: None,
                                returning: false,
                            },
                            None,
                        ),
                    ));
                }
                if screen == "jump" {
                    self.pending = Some(Action::Marker(
                        (0, 0),
                        Marker::Jump(
                            document::JumpDialog::new(
                                &mut self.d.assets,
                                Some(Jump {
                                    map: -1,
                                    x: 1916,
                                    y: 134,
                                    flags: 0,
                                }),
                                false,
                            )
                            .unwrap(),
                        ),
                    ));
                }
                if let Some(id) = match screen.as_str() {
                    "sound" => Some(40161),
                    "sector-delete" => Some(40184),
                    "town" => Some(40159),
                    "scheme" => Some(40160),
                    "aptitude" => Some(40171),
                    _ => None,
                } {
                    self.pending = Marker::sector(&mut self.d.assets, id, Default::default())
                        .ok()
                        .map(|m| Action::Marker((0, 0), m));
                }
                if screen == "module" {
                    self.edit = Some(40179);
                }
                if screen == "gold" {
                    self.controls.pending_gold = self.gold;
                    self.edit = Some(19);
                }
                if screen == "color" {
                    self.controls.color = Color32::from_rgb(82, 149, 27);
                    self.edit = Some(6);
                }
                if screen == "newmap" {
                    self.edit = Some(40003);
                }
                if screen == "editlight" {
                    let art = palette::art_choices(&mut self.d.assets, 6)
                        .get(4)
                        .map_or(0x90000000, |p| p.0);
                    self.context.show_light(
                        Light {
                            art,
                            color: 0xbb8877,
                            ..Default::default()
                        },
                        &mut self.d.assets,
                    );
                }
                if screen == "map" {
                    self.edit = Some(40004);
                }
                self.palette.tab = match tool {
                    4 => 1,
                    8 => 4,
                    10 | 13 => 3,
                    _ => 2,
                };
                self.palette.activate(&mut self.d, tool);
                if matches!(
                    screen.as_str(),
                    "inventory"
                        | "npc"
                        | "skills"
                        | "stats"
                        | "spells"
                        | "script"
                        | "sheet"
                        | "armor"
                        | "weapon"
                ) {
                    if let Err(e) = self.prototype() {
                        self.status = format!("{e:#}");
                    }
                }
                self.context.open_subpage(match screen.as_str() {
                    "inventory" => 1174,
                    "skills" => 1267,
                    "stats" => 1183,
                    "spells" => 1266,
                    "script" => 1079,
                    _ => 0,
                });
                if screen == "terrain" {
                    self.terrain = Terrain::open(&mut self.d).ok();
                }
                if show {
                    let page = if screen == "last" {
                        self.palette.rows.len().saturating_sub(1) / 10 * 10
                    } else {
                        0
                    };
                    self.palette.page = Some(page);
                    self.palette.selected = page;
                }
            }
        }
    }
    fn tabs(&mut self, ui: &mut Ui, o: Pos2) {
        let active = self.palette.tab;
        let group = match active {
            0 | 1 => 0,
            2 => 1,
            _ => 2,
        };
        let frame = rect(o, 6, 56, 150, 354);
        fill(ui, frame, FACE);
        bevel(ui, frame, false);
        // The native multiline control brings the selected row forward,
        // preserving the relative order of the other two rows.
        let row = self.tab_rows.iter().position(|&id| id == group).unwrap();
        self.tab_rows[row..].rotate_left(1);
        for (row, group) in self.tab_rows.into_iter().enumerate() {
            let tabs: &[(usize, i32, i32)] = match group {
                0 => &[(0, 8, 73), (1, 81, 73)],
                1 => &[(2, 8, 146)],
                _ => &[(3, 8, 72), (4, 80, 74)],
            };
            // Draw the active tab last because it overlaps its neighbours.
            for &(idx, x, width) in tabs
                .iter()
                .filter(|t| t.0 != active)
                .chain(tabs.iter().filter(|t| t.0 == active))
            {
                let r = rect(o, x, 2 + row as i32 * 18, width, 18);
                if ui.allocate_rect(r, Sense::click()).clicked() {
                    self.palette.tab = idx;
                    self.palette.refresh(&mut self.d);
                }
                let r = if idx == active { r.expand(2.) } else { r };
                let (w, h) = (r.width() as i32, r.height() as i32);
                fill(ui, rect(r.min, 0, 2, w, h - 2), FACE);
                for (inset, c) in [(0, WHITE), (1, LIGHT)] {
                    fill(ui, rect(r.min, 2, inset, w - 4, 1), c);
                    fill(ui, rect(r.min, inset, 2, 1, h - 2), c);
                }
                fill(ui, rect(r.min, 1, 1, 1, 1), WHITE);
                fill(ui, rect(r.min, w - 2, 1, 1, 1), DARK_SHADOW);
                let height = h - if idx == active { 3 } else { 2 };
                fill(ui, rect(r.min, w - 2, 2, 1, height), SHADOW);
                fill(ui, rect(r.min, w - 1, 2, 1, height), DARK_SHADOW);
                label(
                    ui,
                    r.translate(vec2(0., if idx == active { -2. } else { -1. })),
                    TABS[idx].0,
                );
            }
        }
    }
    fn tools(&mut self, ui: &mut Ui, o: Pos2) {
        let tab = self.palette.tab;
        const SYMBOLS: [&str; 26] = [
            "↖", "◆", "♣", "⊘", "⌂", "▥", "☼", "×", "N", "▣", "†", "□", "F", "A", "∩", "?", "↗",
            "•", "%", "$", "≡", "S", "K", "¶", "T", "▧",
        ];
        for slot in 0..12 {
            let tool = Palette::slot_tool(tab, slot);
            let r = rect(
                o,
                12 + 36 * (slot as i32 % 4),
                65 + 39 * (slot as i32 / 4),
                30,
                33,
            );
            let selected = self.palette.slots[tab] == slot;
            let response = button(ui, r, "", tool.is_some(), selected);
            if let Some(t) = tool {
                let center = r.center().floor();
                if let Some(tex) = self.icons.get(t) {
                    show_texture(ui, tex, Rect::from_center_size(center, tex.size_vec2()));
                } else {
                    let color = match t {
                        1 | 2 => Color32::from_rgb(0, 125, 0),
                        3 => Color32::RED,
                        _ => INK,
                    };
                    ui.painter().text(
                        center,
                        Align2::CENTER_CENTER,
                        SYMBOLS[t],
                        FontId::proportional(15.),
                        color,
                    );
                }
                if response.on_hover_text(NAMES[t]).clicked() {
                    self.palette.slots[tab] = slot;
                    self.palette.refresh(&mut self.d);
                }
            }
        }
    }
    fn category(&mut self, ui: &mut Ui, o: Pos2) {
        let p = &mut self.palette;
        let t = p.tool();
        let r = rect(o, 12, 182, 138, 20);
        let enabled = !p.categories.is_empty();
        let response = ui.allocate_rect(
            r,
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        fill(ui, r, if enabled { WHITE } else { FACE });
        bevel(ui, r, true);
        let b = rect(o, 131, 184, 17, 16);
        fill(ui, b, FACE);
        bevel(ui, b, false);
        for i in 0..4 {
            fill(
                ui,
                rect(o, 136 + i, 190 + i, 7 - 2 * i, 1),
                if enabled { INK } else { DIM },
            );
        }
        if !enabled {
            return;
        }
        let mut ix = p.choices[t] - 1;
        text(
            ui,
            rect(o, 16, 184, 113, 16),
            &p.categories[ix].1,
            Align2::LEFT_CENTER,
            INK,
        );
        let id = ui.make_persistent_id("category");
        if response.clicked() {
            ui.memory_mut(|m| m.toggle_popup(id));
        }
        egui::popup_below_widget(
            ui,
            id,
            &response,
            egui::PopupCloseBehavior::CloseOnClick,
            |ui| {
                ui.set_min_width(134.);
                egui::ScrollArea::vertical()
                    .max_height(232.)
                    .show(ui, |ui| {
                        for (i, (_, name)) in p.categories.iter().enumerate() {
                            if ui.selectable_label(i == ix, name).clicked() {
                                ix = i;
                            }
                        }
                    });
            },
        );
        if ix + 1 != p.choices[t] {
            p.choices[t] = ix + 1;
            p.variants[t] = 0;
            p.appearances[t] = None;
            p.populate(&mut self.d);
        }
    }
    fn preview(&mut self, ui: &mut Ui, o: Pos2) {
        let p = &mut self.palette;
        let t = p.tool();
        let ix = p.variant();
        let area = rect(o, 12, 208, 138, 150);
        let art = p.appearances[t].or_else(|| p.rows.get(ix).map(|row| row.0));
        let [r, g, b] = self.light;
        p.preview(
            ui,
            &mut self.d,
            area,
            art,
            Some(u32::from_be_bytes([0, r, g, b])),
        );
        let clicked = ui.allocate_rect(area, Sense::click()).clicked();
        let desc = rect(o, 12, 358, 138, 20);
        edge(ui, desc, Color32::from_gray(170), WHITE);
        if let Some((_, name)) = p.rows.get(ix) {
            label(ui, desc.shrink(1.), name);
        }
        if !p.ids.is_empty() && ui.allocate_rect(desc, Sense::click()).clicked() {
            if let Err(e) = self.prototype() {
                self.status = format!("{e:#}");
            }
            return;
        }
        let arrows = matches!(t, 4 | 12);
        let select = t != 19 && (!p.rows.is_empty() || palette::tool_kind(t).is_some());
        let edit = matches!(t, 4 | 6 | 12) && !p.rows.is_empty() || (!p.ids.is_empty() && t != 24);
        let back = button(
            ui,
            rect(o, 12, 384, 72, 20),
            if arrows { "Previous" } else { "Select" },
            select,
            false,
        );
        let next = button(
            ui,
            rect(o, 84, 384, 66, 20),
            if arrows { "Next" } else { "Edit" },
            edit,
            false,
        );
        if arrows && (back.clicked() || next.clicked()) {
            if let Some(i) = palette::step_art(
                t,
                &p.rows,
                ix,
                next.clicked(),
                ui.input(|i| i.modifiers.ctrl),
            ) {
                p.variants[t] = i;
            }
        } else if select && !arrows && (clicked || back.clicked()) {
            // Dialog 135 starts on the first prototype even after choosing
            // an entry on a later page. Cancel leaves the brush untouched.
            p.selected = if palette::tool_kind(t).is_some() {
                0
            } else {
                ix
            };
            p.page = Some(if matches!(t, 1 | 6) {
                0
            } else {
                p.selected / 10 * 10
            });
        } else if edit && next.clicked() {
            if matches!(t, 6 | 19) {
                self.controls.pending_gold = self.gold;
                let [r, g, b] = self.light;
                self.controls.color = Color32::from_rgb(r, g, b);
                self.edit = Some(t);
            } else if let Some(&j) = p.ids.get(ix) {
                p.alternates = Some(palette::appearances(&mut self.d.assets, &p.protos[j]));
                p.page = Some(0);
            }
        }
    }

    fn side(&mut self, ui: &mut Ui) {
        let o = ui.cursor().min;
        self.tabs(ui, o);
        self.tools(ui, o);
        self.category(ui, o);
        self.preview(ui, o);
        for y in [416, 481] {
            edge(ui, rect(o, 6, y, 153, 2), Color32::from_gray(155), WHITE);
        }
        for (mode, x, w, title) in [(false, 12, 72, "Isometric"), (true, 84, 66, "Top-down")] {
            if button(
                ui,
                rect(o, x, 423, w, 26),
                title,
                true,
                self.d.view.top_down == mode,
            )
            .clicked()
            {
                self.d.view.top_down = mode;
                self.d.view.shift = (0, 0);
                self.dirty = true;
            }
        }
        if button(
            ui,
            rect(o, 12, 455, 138, 20),
            "Edit terrain...",
            true,
            false,
        )
        .clicked()
        {
            match Terrain::open(&mut self.d) {
                Ok(t) => self.terrain = Some(t),
                Err(e) => self.status = format!("{e:#}"),
            }
        }
        text(
            ui,
            rect(o, 6, 495, 58, 14),
            "Location:",
            Align2::LEFT_CENTER,
            INK,
        );
        let mut apply = button(ui, rect(o, 68, 494, 33, 15), "Set", true, false).clicked();
        for (coord, x) in [(&mut self.location.0, 6), (&mut self.location.1, 84)] {
            let r = rect(o, x, 512, 78, 20);
            fill(ui, r, WHITE);
            bevel(ui, r, true);
            let mut s = coord.to_string();
            let response = ui.put(
                r.shrink(2.),
                egui::TextEdit::singleline(&mut s)
                    .frame(false)
                    .margin(egui::Margin::ZERO)
                    .clip_text(true),
            );
            if response.changed() {
                *coord = s.parse().unwrap_or_default();
            }
            apply |= response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        }
        if apply {
            self.d.center(self.location.0, self.location.1);
            self.location = (self.d.view.x, self.d.view.y);
            self.dirty = true;
        }
        let area = rect(o, 6, 538, 156, 153);
        fill(ui, area, Color32::from_rgb(96, 96, 255));
        if let Some(mini) = &self.mini {
            show_texture(ui, mini, area);
        }
        let response = ui.allocate_rect(area, Sense::click_and_drag());
        if let Some(m) = self.d.map.as_ref() {
            if let Some(pos) = response.hover_pos().filter(|p| area.contains(*p)) {
                let p = pos - area.min;
                let (x, y) = render::minimap_pick(m, p.x as i32, p.y as i32, 156, 153);
                let sector = (x >> 6, y >> 6);
                self.minimap_hover = Some(sector);
                if response.clicked() || response.drag_stopped_by(egui::PointerButton::Primary) {
                    self.minimap_selected = Some(sector);
                    self.d.center(x, y);
                    self.dirty = true;
                }
            }
            // 00401D10 shows the selected sector above the pointed sector.
            for i in 0..4 {
                let row = if i < 2 {
                    self.minimap_selected
                } else {
                    self.minimap_hover
                };
                let value = row.map(|(x, y)| if i % 2 == 0 { x } else { y });
                let r = rect(o, 6 + 78 * (i % 2), 697 + 24 * (i / 2), 78, 20);
                edge(ui, r, Color32::from_gray(165), WHITE);
                if let Some(n) = value {
                    text(ui, r.shrink(2.), &n.to_string(), Align2::RIGHT_CENTER, INK);
                }
            }
        }
        ui.advance_cursor_after_rect(rect(o, 0, 0, 168, 742));
    }
    pub(super) fn classic(&mut self, ctx: &Ctx) {
        let m = self.d.map.as_ref();
        let changed = m.is_some_and(map::Map::dirty);
        let title = if self.d.module.is_empty() {
            TITLE.to_owned()
        } else {
            format!(
                "{} - [{} : {}{}]",
                TITLE,
                if self.house {
                    "Edwin Harrow"
                } else {
                    &self.d.module
                },
                m.map_or("untitled", |m| &m.info.name),
                if changed { "*" } else { "" }
            )
        };
        if self.previous_title != title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.previous_title = title;
        }
        if self.modern {
            self.studio_panels(ctx);
        } else {
            egui::TopBottomPanel::top("menu")
                .exact_height(20.)
                .frame(
                    egui::Frame::NONE
                        .fill(WHITE)
                        .inner_margin(egui::Margin::symmetric(4, 1)),
                )
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    self.menu(ui);
                });
            egui::SidePanel::left("tools")
                .exact_width(168.)
                .resizable(false)
                .show_separator_line(false)
                .frame(egui::Frame::NONE.fill(FACE))
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show(ui, |ui| self.side(ui));
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ctx, |ui| {
                    let o = ui.cursor().min;
                    self.viewport(ui);
                    let r = rect(o, 0, 0, 56, 56);
                    // The native default button has a sunken client edge and a
                    // one-pixel outline around the raised button.
                    edge(ui, r, SHADOW, WHITE);
                    edge(ui, r.shrink(1.), DARK_SHADOW, LIGHT);
                    fill(ui, r.shrink(2.), Color32::from_gray(100));
                    let save = button(ui, r.shrink(3.), "", changed, false);
                    let shift = if save.is_pointer_button_down_on() {
                        1.
                    } else {
                        0.
                    };
                    for (offset, c) in [(1., WHITE), (0., if changed { INK } else { DIM })] {
                        ui.painter().text(
                            r.center() + vec2(offset + shift, offset + shift),
                            Align2::CENTER_CENTER,
                            "Save",
                            FontId::proportional(14.),
                            c,
                        );
                    }
                    if save.clicked() {
                        self.save();
                    }
                });
        }
        if let Some(t) = &mut self.terrain {
            let mut open = true;
            t.draw(ctx, &mut self.d, &mut open, &mut self.dirty);
            if !open {
                self.terrain = None;
            }
        }
        let pick = self.palette.picker(ctx, &mut self.d);
        if self.palette.page.is_none() {
            if let (Some((x, y)), Some(i), Some(m)) =
                (self.context.fill.take(), pick, self.d.map.as_mut())
            {
                if let Err(e) = self.d.ground.fill(m, &mut self.d.assets, x, y, i) {
                    self.status = format!("{e:#}");
                }
                self.dirty = true;
            }
        }
        self.inspect(ctx);
        self.options(ctx);
        if !self.modern && !self.status.is_empty() {
            egui::Window::new(TITLE)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(&self.status);
                    if ui.button("OK").clicked() {
                        self.status.clear();
                    }
                });
        }
    }
}
impl Palette {
    pub(super) fn preview(
        &mut self,
        ui: &Ui,
        d: &mut Document,
        r: Rect,
        art: Option<u32>,
        panel: Option<u32>,
    ) -> Option<String> {
        let t = self.tool();
        let (w, h) = (r.width() as usize, r.height() as usize);
        let transparent = d.view.logical && panel.is_none() && self.page.is_none();
        let bg = if transparent {
            u32::MAX
        } else if panel.is_none() {
            0x3c
        } else {
            0
        };
        if art.is_none() && panel.is_none() {
            fill(ui, r, Color32::from_rgb(0, 0, bg as u8));
            return None;
        }
        if self.thumbs.len() > 128 {
            self.thumbs.clear();
        }
        let (tex, error) = self
            .thumbs
            .entry((art, w, h, panel, t, transparent))
            .or_insert_with(|| {
                let mut data = vec![bg; w * h];
                let mut error = None;
                if let Some(art) = art {
                    if t == 1 {
                        preview::ground_thumbnail(&mut d.assets, art, &mut data, w, h);
                    } else if let Some(color) = panel.filter(|_| t == 6) {
                        data = render::light_thumbnail(
                            &mut d.assets,
                            Light {
                                art,
                                color,
                                ..Default::default()
                            },
                            &d.view,
                            w,
                            h,
                            0,
                        );
                    } else if panel.is_some() {
                        preview::panel_thumbnail(&mut d.assets, art, &mut data, w, h, t);
                    } else {
                        error = preview::thumbnail(&mut d.assets, art, &mut data, w, h)
                            .err()
                            .map(|e| e.to_string());
                    }
                }
                if panel.is_some() {
                    preview::panel_frame(&mut data, w, h);
                }
                let mut image = pixels(w, h, &data);
                if transparent {
                    for (raw, pixel) in data.iter().zip(&mut image.pixels) {
                        if *raw == bg {
                            *pixel = Color32::TRANSPARENT;
                        }
                    }
                }
                let texture = ui.ctx().load_texture(
                    format!("art-{art:?}"),
                    image,
                    egui::TextureOptions::NEAREST,
                );
                (texture, error)
            });
        show_texture(ui, tex, r);
        error.clone()
    }
    pub(super) fn picker(&mut self, ctx: &Ctx, d: &mut Document) -> Option<usize> {
        let mut page = self.page?;
        let t = self.tool();
        let art = matches!(t, 1 | 6) || self.alternates.is_some();
        let count = self.alternates.as_ref().unwrap_or(&self.rows).len();
        let mut ok = false;
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let title = if art {
            "Select-O-Art".into()
        } else {
            format!("{} Prototypes", NAMES[t])
        };
        let mut open = true;
        egui::Window::new(&title)
            .id(egui::Id::new(("picker", art)))
            .title_bar(false)
            .default_pos(ctx.screen_rect().center() - vec2(235., if art { 212. } else { 175. }))
            .resizable(false)
            .collapsible(false)
            .frame(dialog_frame(ctx))
            .show(ctx, |ui| {
                let (w, h) = if art { (465, 406) } else { (462, 320) };
                caption_bar(ui, &title, w as f32, &mut open);
                let o = ui.cursor().min;
                fill(ui, rect(o, 0, 0, w, h), FACE);
                if art {
                    for slot in 0..18 {
                        let x = [9, 87, 162, 237, 312, 387][slot % 6];
                        let y = [10, 127, 241][slot / 6];
                        let r = rect(o, x, y, 68, 81);
                        let index = preview::slot_index(page, slot, count);
                        let entry = index
                            .map(|i| self.alternates.as_ref().unwrap_or(&self.rows)[i].clone());
                        let name = entry.as_ref().map_or_else(
                            || "<unknown>".into(),
                            |(_, s)| {
                                if t == 1 {
                                    format!("{s}bse0a")
                                } else {
                                    s.clone()
                                }
                            },
                        );
                        self.preview(ui, d, r, entry.map(|e| e.0), None);
                        label(ui, rect(o, x, y + 88, 69, 18), &name);
                        if ui
                            .allocate_rect(r, Sense::click())
                            .on_hover_text(&name)
                            .clicked()
                        {
                            if let Some(i) = index {
                                self.selected = i;
                                ok = true;
                            } else {
                                cancel = true;
                            }
                        }
                    }
                    edge(ui, rect(o, 9, 357, 447, 2), DIM, WHITE);
                    cancel |=
                        button(ui, rect(o, 321, 371, 75, 23), "Cancel", true, false).clicked();
                    if button(ui, rect(o, 408, 371, 23, 23), "◀", page > 0, false).clicked() {
                        page = page.saturating_sub(1);
                    }
                    if button(
                        ui,
                        rect(o, 432, 371, 23, 23),
                        "▶",
                        (page + 1) * 18 <= count,
                        false,
                    )
                    .clicked()
                    {
                        page += 1;
                    }
                } else {
                    for slot in 0..10 {
                        let i = page + slot;
                        let x = 12 + 90 * (slot as i32 % 5);
                        let y = 13 + 130 * (slot as i32 / 5);
                        let frame = rect(o, x, y, 77, 90);
                        edge(ui, frame, Color32::from_gray(160), WHITE);
                        let r = rect(o, x + 6, y + 6, 66, 78);
                        self.preview(ui, d, r, self.rows.get(i).map(|p| p.0), None);
                        if i == self.selected && i < count {
                            edge(ui, r, Color32::YELLOW, Color32::YELLOW);
                        }
                        let cap = rect(o, x, y + 98, 77, 20);
                        edge(ui, cap, Color32::from_gray(165), WHITE);
                        let response = ui.allocate_rect(frame, Sense::click());
                        if let Some((_, s)) = self.rows.get(i) {
                            label(ui, cap.shrink(1.), s);
                            if response.clicked() {
                                self.selected = i;
                                ok = response.double_clicked();
                            }
                            response.on_hover_text(s);
                        }
                    }
                    edge(ui, rect(o, 12, 273, 438, 2), Color32::from_gray(170), WHITE);
                    if button(ui, rect(o, 78, 286, 72, 23), "< Back", page > 0, false).clicked() {
                        page = page.saturating_sub(10);
                        self.selected = page;
                    }
                    if button(
                        ui,
                        rect(o, 150, 286, 72, 23),
                        "Next >",
                        page + 10 < count,
                        false,
                    )
                    .clicked()
                    {
                        page += 10;
                        self.selected = page;
                    }
                    ok |= button(
                        ui,
                        rect(o, 300, 286, 72, 23),
                        "OK",
                        self.selected < count,
                        false,
                    )
                    .clicked();
                    ok |= ctx.input(|i| i.key_pressed(egui::Key::Enter)) && self.selected < count;
                    cancel |=
                        button(ui, rect(o, 378, 286, 72, 23), "Cancel", true, false).clicked();
                }
                ui.advance_cursor_after_rect(rect(o, 0, 0, w, h));
            });
        if ok && open && !cancel {
            if let Some(choices) = &self.alternates {
                self.appearances[t] = Some(choices[self.selected].0);
            } else {
                self.variants[t] = self.selected;
                self.appearances[t] = None;
                if t == 1 {
                    d.ground.selected = self.selected;
                }
            }
        }
        self.page = (open && !cancel && !ok).then_some(page);
        if self.page.is_none() {
            self.alternates = None;
        }
        (ok && open && !cancel).then_some(self.selected)
    }
}

pub(super) struct Terrain {
    rows: Rows,
    colors: [u32; 32],
    center: Tile,
    kind: usize,
    radius: i32,
    zoom: i32,
    tex: Option<TextureHandle>,
}
impl Terrain {
    fn open(d: &mut Document) -> Result<Self> {
        let m = d.map.as_ref().context("No map")?;
        let mut rows = palette::terrains(&mut d.assets);
        ensure!(!rows.is_empty(), "No terrain types");
        rows.sort_by_cached_key(|v| v.1.to_lowercase());
        Ok(Self {
            rows,
            colors: render::terrain_colors(&mut d.assets)?,
            center: (m.width / 128, m.height / 128),
            kind: 0,
            radius: 0,
            zoom: 2,
            tex: None,
        })
    }
    fn draw(&mut self, ctx: &Ctx, d: &mut Document, open: &mut bool, dirty: &mut bool) {
        egui::Window::new("Edit Terrain")
            .open(open)
            .default_size([400., 400.])
            .show(ctx, |ui| {
                let Some(m) = &mut d.map else { return };
                ui.horizontal(|ui| {
                    egui::ComboBox::from_id_salt("type").width(114.).show_index(
                        ui,
                        &mut self.kind,
                        self.rows.len(),
                        |i| &self.rows[i].1,
                    );
                    egui::ComboBox::from_id_salt("diameter")
                        .width(57.)
                        .selected_text((2 * self.radius + 1).to_string())
                        .show_ui(ui, |ui| {
                            for i in 0..=12 {
                                ui.selectable_value(&mut self.radius, i, (2 * i + 1).to_string());
                            }
                        });
                    if ui.button("+").clicked() {
                        self.zoom = (self.zoom * 2).min(8);
                    }
                    if ui.button("-").clicked() {
                        self.zoom = (self.zoom / 2).max(2);
                    }
                });
                let (w, h) = (
                    ui.available_width().max(80.) as i32 - 18,
                    ui.available_height().max(80.) as i32 - 24,
                );
                let (area, r) =
                    ui.allocate_exact_size(vec2(w as f32, h as f32), Sense::click_and_drag());
                ui.spacing_mut().slider_width = w as f32;
                ui.add(
                    egui::Slider::new(&mut self.center.0, 0..=m.width / 64 - 1).show_value(false),
                );
                ui.spacing_mut().slider_width = h as f32;
                ui.put(
                    rect(area.min, w, 0, 18, h),
                    egui::Slider::new(&mut self.center.1, 0..=m.height / 64 - 1)
                        .vertical()
                        .show_value(false),
                );
                if r.hovered() {
                    let wheel = ui.input(|i| i.raw_scroll_delta.y);
                    if wheel != 0. {
                        self.zoom = if wheel > 0. {
                            (self.zoom * 2).min(8)
                        } else {
                            (self.zoom / 2).max(2)
                        };
                    }
                }
                let (cx, cy) = self.center;
                let locate = |x: i32, y: i32| {
                    (
                        cx + (w / 2 - x).div_euclid(self.zoom),
                        cy + (y - h / 2).div_euclid(self.zoom),
                    )
                };
                let mut center = None;
                if let Some(p) = r.interact_pointer_pos() {
                    let pos = p - area.min;
                    let (x, y) = locate(pos.x as i32, pos.y as i32);
                    if r.secondary_clicked() {
                        center = Some((x * 64 + 32, y * 64 + 32));
                    } else if r.clicked() || r.dragged_by(egui::PointerButton::Primary) {
                        for sy in y - self.radius..=y + self.radius {
                            for sx in x - self.radius..=x + self.radius {
                                if m.terrain(sx, sy).is_some() {
                                    m.paint_terrain(&mut d.assets, sx, sy, self.rows[self.kind].0);
                                }
                            }
                        }
                        *dirty = true;
                    }
                }
                let mut bitmap = Vec::with_capacity((w * h) as usize);
                for y in 0..h {
                    for x in 0..w {
                        let (sx, sy) = locate(x, y);
                        let rgb = m.terrain(sx, sy).map_or(0, |cell| {
                            let c = self.colors[(cell >> 11) as usize];
                            if m.has_sector(sx, sy) {
                                ((c & 0xfefefe) >> 1) + 0x7f7f7f
                            } else {
                                c
                            }
                        });
                        bitmap.push(rgb);
                    }
                }
                update_texture(
                    ui,
                    &mut self.tex,
                    "terrain",
                    pixels(w as usize, h as usize, &bitmap),
                );
                show_texture(ui, self.tex.as_ref().unwrap(), area);
                if let Some((x, y)) = center {
                    d.center(x, y);
                    *dirty = true;
                }
            });
    }
}

#[test]
fn legacy_controls_keep_a_readable_palette_inside_a_dark_workspace() {
    let ctx = Ctx::default();
    ctx.set_visuals(egui::Visuals::dark());
    let _ = ctx.run(Default::default(), |ctx| {
        let frame = dialog_frame(ctx);
        assert_eq!(frame.fill, FACE);
        egui::Window::new("Dialog").frame(frame).show(ctx, |ui| {
            dialog_caption(ui, "Title", 240., None);
            assert!(!ui.visuals().dark_mode);
            assert_eq!(ui.visuals().text_color(), INK);
            assert_eq!(ui.visuals().widgets.inactive.bg_fill, WHITE);
        });
        assert!(ctx.style().visuals.dark_mode);
    });
}
