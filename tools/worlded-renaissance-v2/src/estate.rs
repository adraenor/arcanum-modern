use super::*;
use map::updates::housing::FIELDS;
pub(super) type Form = crate::document::HouseForm;
impl Editor {
    pub(super) fn open_listing(&mut self) -> Result<()> {
        self.listing = Form::open(&mut self.d)?;
        Ok(())
    }
    pub(super) fn draw_listing(&mut self, ctx: &Ctx) {
        let Some(form) = self.listing.as_mut() else {
            return;
        };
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
