use super::*;
use map::updates::housing::FIELDS;
pub(super) type Form = crate::document::HouseForm;
impl Editor {
    pub(super) fn open_listing(&mut self) -> Result<()> {
        self.listing = Form::open(&mut self.d)?;
        if self.modern && self.house {
            if let (Some(form), Some(draft)) = (&mut self.listing, &self.studio.listing_draft) {
                form.data = draft.clone();
                let agents = form.update.agents();
                form.data
                    .guards
                    .retain(|guid| agents.iter().any(|g| g.0 == *guid));
                if form.data.guards.len() != draft.guards.len() {
                    form.error = "Removed missing guards. Check the guard assignments.".into();
                }
            }
        }
        Ok(())
    }
    pub(super) fn draw_listing(&mut self, ctx: &Ctx) {
        let Some(form) = self.listing.as_mut() else {
            return;
        };
        if self.modern {
            let (mut close, export, test) = listing_modal(ctx, form);
            if let Some(language) = test {
                let listing = form.data.clone();
                let request = crate::playtest::Purchase::new(
                    &mut self.d,
                    form.catalog.clone(),
                    listing.clone(),
                    false,
                    Some(language),
                );
                match request.and_then(|request| self.test_purchase(request)) {
                    Ok(()) => {
                        self.studio.listing_draft = Some(listing);
                        self.listing = None;
                    }
                    Err(e) => self.listing.as_mut().unwrap().error = format!("{e:#}"),
                }
                return;
            }
            if export {
                match form.export(&self.d) {
                    Ok(Some(folder)) => {
                        self.status = format!("Exported {}", folder.display());
                        close = true;
                    }
                    Ok(None) => {}
                    Err(e) => form.error = format!("{e:#}"),
                }
            }
            if close {
                if self.house {
                    self.studio.listing_draft = Some(form.data.clone());
                }
                self.listing = None;
            }
            return;
        }
        let mut open = true;
        let mut cancel = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        let mut export = false;
        let title = "Edwin Harrow — New property";
        let size = vec2(606., 462.).min(ctx.screen_rect().size() - vec2(36., 88.));
        egui::Window::new(title).frame(egui::Frame::window(&ctx.style()).inner_margin(0.))
            .default_size(size+vec2(0.,30.)).default_pos(ctx.screen_rect().center()-size*0.5-vec2(0.,15.))
            .title_bar(false).resizable(false).show(ctx,|ui|{
            classic::caption_bar(ui,title,size.x,&mut open);
            egui::Frame::NONE.inner_margin(10.).show(ui,|ui|{
                egui::ScrollArea::vertical().max_height(size.y-60.).show(ui,|ui|{
                    ui.set_min_width(size.x-22.);
                    let l=&mut form.data;
                    ui.label(format!("Sector {}, {}     {}",form.sector[0],form.sector[1],form.update.summary()));
                    ui.horizontal(|ui|{
                        ui.label("Scene ID");ui.add(egui::TextEdit::singleline(&mut l.id).desired_width(200.).char_limit(63));
                        ui.label("Price");ui.add(egui::DragValue::new(&mut l.price).range(1..=i32::MAX as u32));
                        ui.label("Slot");ui.add(egui::DragValue::new(&mut l.slot).range(0..=99));
                    });
                    ui.horizontal(|ui|{
                        ui.label("Ownership global");ui.add(egui::DragValue::new(&mut l.globals[0]).range(0..=1999));
                        ui.label("Discovery global");ui.add(egui::DragValue::new(&mut l.globals[1]).range(0..=1999));
                        ui.label("Key ID");ui.add(egui::DragValue::new(&mut l.key).range(1..=65535));
                    });
                    ui.label("Check the suggested IDs against scripts and other contributions before submission.");
                    ui.separator();
                    ui.horizontal(|ui|{
                        ui.add_space(84.);
                        for lang in ["English","Français"]{
                            ui.add_sized([240.,18.],egui::Label::new(egui::RichText::new(lang).strong()));
                        }
                    });
                    for (i,key) in FIELDS.iter().enumerate(){
                        ui.horizontal(|ui|{
                            ui.add_sized([80.,18.],egui::Label::new(*key));
                            for t in &mut l.text{
                                if matches!(i,2|3){
                                    ui.add(egui::TextEdit::multiline(&mut t[i]).desired_width(232.).desired_rows(3));
                                }else{ui.add(egui::TextEdit::singleline(&mut t[i]).desired_width(232.));}
                            }
                        });
                    }
                    ui.separator();
                    ui.label("Doors and chests share the property key. Select new NPCs to act as guards.");
                    for (guid,proto,x,y) in form.update.agents(){
                        let mut guard=l.guards.contains(&guid);
                        if ui.checkbox(&mut guard,format!("Guard · {proto} ({x}, {y})")).changed(){
                            if guard{l.guards.insert(guid);}else{l.guards.remove(&guid);}
                        }
                    }
                    if !form.error.is_empty(){ui.colored_label(Color32::DARK_RED,&form.error);}
                });
                ui.separator();
                ui.horizontal(|ui|{
                    let o=ui.cursor().min;
                    export=classic::button(ui,classic::rect(o,size.x as i32-232,0,124,24),"Export for review...",true,false).clicked();
                    cancel|=classic::button(ui,classic::rect(o,size.x as i32-100,0,75,24),"Cancel",true,false).clicked();
                });
            });
        });
        if export {
            match form.export(&self.d) {
                Ok(Some(folder)) => {
                    self.status = format!("Exported {}", folder.display());
                    open = false;
                }
                Ok(None) => {}
                Err(e) => form.error = format!("{e:#}"),
            }
        }
        if !open || cancel {
            self.listing = None;
        }
    }
}

fn listing_modal(ctx: &Ctx, form: &mut Form) -> (bool, bool, Option<crate::playtest::Language>) {
    use crate::playtest::Language;
    let mut test = None;
    let mut close = false;
    let mut export = false;
    let screen = ctx.screen_rect();
    let w = (screen.width() - 42.).clamp(244., 760.);
    let modal=egui::Modal::new(egui::Id::new("harrow-listing")).show(ctx,|ui|{
        ui.set_width(w);
        ui.horizontal_wrapped(|ui|{
            ui.heading("Edwin Harrow");
            ui.strong(format!("Plot {}, {}",form.sector[0],form.sector[1]));
        });
        ui.separator();
        egui::ScrollArea::vertical().max_height((screen.height()-182.).clamp(105.,604.)).show(ui,|ui|{
            listing_fields(ui,form,w);
        });
        ui.separator();
        let valid=form.validate();
        if let Err(e)=&valid {
            ui.colored_label(ui.visuals().error_fg_color,e.to_string());
        } else {ui.label("Ready to export");}
        ui.horizontal_wrapped(|ui|{
            close=ui.button("Back to map").clicked();
            ui.label("Test purchase");
            for (name,language) in [("English",Language::En),("Français",Language::Fr)] {
                if ui.add_enabled(valid.is_ok(),egui::Button::new(name))
                    .on_hover_text("Open Edwin’s offer on this plot in a private game with a funded character. Requires Python 3.")
                    .clicked() {
                    test=Some(language);
                }
            }
            export=ui.add_enabled(valid.is_ok(),egui::Button::new("Export for review…")).clicked();
        });
    });
    (close || modal.should_close(), export, test)
}

fn listing_fields(ui: &mut Ui, form: &mut Form, w: f32) {
    ui.label(form.update.house_summary());
    let l = &mut form.data;
    ui.horizontal_wrapped(|ui| {
        ui.label("Scene ID");
        ui.add(
            egui::TextEdit::singleline(&mut l.id)
                .desired_width(168.)
                .char_limit(63)
                .hint_text("e.g. willow_cottage"),
        );
        ui.label("Price");
        ui.add(
            egui::DragValue::new(&mut l.price)
                .range(1..=i32::MAX as u32)
                .suffix(" gold"),
        );
        ui.label("Key ID");
        ui.add(egui::DragValue::new(&mut l.key).range(1..=65535));
    });
    ui.collapsing("Persistent IDs", |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label("Slot");
            ui.add(egui::DragValue::new(&mut l.slot).range(0..=99));
            ui.label("Ownership global");
            ui.add(egui::DragValue::new(&mut l.globals[0]).range(0..=1999));
            ui.label("Discovery global");
            ui.add(egui::DragValue::new(&mut l.globals[1]).range(0..=1999));
        });
        ui.weak(
            "Check the suggested IDs against scripts and other contributions before submission.",
        );
    });
    ui.separator();
    ui.strong("Listing and key name");
    ui.weak("Use one line per entry. Long text wraps automatically.");
    let columns = if w > 540. { 2 } else { 1 };
    for row in (0..2).step_by(columns) {
        ui.columns(columns, |cols| {
            for (n, col) in cols.iter_mut().enumerate() {
                let i = row + n;
                col.strong(["English", "Français"][i]);
                for (j, text) in l.text[i].iter_mut().enumerate() {
                    let label = ["Name", "Standing", "Description", "Disclosure", "Key"][j];
                    let width = (col.available_width() - 89.).max(60.);
                    col.horizontal(|ui| {
                        ui.add_sized([78., 22.], egui::Label::new(label));
                        if matches!(j, 2 | 3) {
                            ui.add(
                                egui::TextEdit::multiline(text)
                                    .desired_width(width)
                                    .desired_rows(3),
                            );
                        } else {
                            ui.add(egui::TextEdit::singleline(text).desired_width(width));
                        }
                    });
                }
            }
        });
    }
    ui.separator();
    ui.strong("Doors, chests and guards");
    ui.label("Doors and chests use the property key. Select new NPCs to act as guards.");
    let agents = form.update.agents();
    if agents.is_empty() {
        ui.weak("No new NPCs on this plot.");
    }
    for (guid, proto, x, y) in agents {
        let mut guard = l.guards.contains(&guid);
        if ui
            .checkbox(&mut guard, format!("Guard · {proto} ({x}, {y})"))
            .changed()
        {
            if guard {
                l.guards.insert(guid);
            } else {
                l.guards.remove(&guid);
            }
        }
    }
    if !form.error.is_empty() {
        ui.colored_label(ui.visuals().error_fg_color, &form.error);
    }
}
