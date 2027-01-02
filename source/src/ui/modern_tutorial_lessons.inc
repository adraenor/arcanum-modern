#include "game/rumor.h"
#include "game/mp_utils.h"
#include "modern_tutorial_gamepad.inc"

/* Observe the same character, panel and combat state that drives the HUD. */
static int64_t tutorial_actor(const char* guid)
{
    ObjectID id;
    return objid_id_from_str(&id,guid)?obj_pool_perm_lookup(id):OBJ_HANDLE_NULL;
}

static bool tutorial_wolves_defeated(void)
{
    static const char* const ids[]={
        "G_3088ABCB_B0F1_324F_8474_BE7A8195CE9D",
        "G_FD902837_6278_2F49_AA8A_E397622F6BD3",
        "G_886E4ED5_6090_7D4D_AA2A_E26D8F582DC4"
    };
    for (size_t i=0;i<SDL_arraysize(ids);i++) {
        int64_t wolf=tutorial_actor(ids[i]);
        if (!wolf || !critter_is_dead(wolf)) return false;
    }
    return true;
}

static unsigned tutorial_bound_slot(void)
{
    unsigned result=0;
    for (int i=0;i<20;i++) {
        Hotkey* slot=modern_hotkey_get(i);
        if(slot)result=result*31u+(unsigned)slot->type*17u+(unsigned)slot->data+(unsigned)slot->item_obj.obj;
    }
    return result;
}

/* The guide can still be controlled after regrouping or skipping a lesson.
 * The hero owns the gifts, the editable portrait and the plotted route. */
static bool tutorial_needs_player(enum TutorialStep step)
{
    return step==TUTORIAL_MOVE || (step>=TUTORIAL_BAG && step<=TUTORIAL_HOTBAR)
        || step==TUTORIAL_REGROUP || step==TUTORIAL_SHEET || step==TUTORIAL_PORTRAIT
        || step==TUTORIAL_SPELLS || step==TUTORIAL_ROUTE;
}

/* The house stays sealed for the lessons taught inside it. */
static bool tutorial_house_sealed(enum TutorialStep step,bool services_done)
{
    return (step==TUTORIAL_HELLO || step==TUTORIAL_PORTRAIT || step<TUTORIAL_FIGHT)
        && !(step==TUTORIAL_ROUTE && services_done);
}

/* A click on the ground beyond the sealed walls does nothing. The sentence
 * then says why, so that the refusal does not read as a fault. */
static bool tutorial_click_leaves_house(int64_t hero,int64_t clicked)
{
    int64_t hx=LOCATION_GET_X(hero)-400*64,hy=LOCATION_GET_Y(hero)-786*64;
    int64_t x=LOCATION_GET_X(clicked)-400*64,y=LOCATION_GET_Y(clicked)-786*64;
    return hx>17 && hx<27 && hy>25 && hy<35 && (x<=17 || x>=27 || y<=25 || y>=35);
}

/* The sentence keeps to the bottom of the screen whatever is open. It used to
 * sit under the top bar in the world and jump to the bottom edge with a
 * panel. In the world it rests on the bottom bar; over a panel, a dialogue
 * or a menu it takes the bottom edge, above the quick slots of the inventory. */
static float tutorial_note_y(float screen,float height,float bar_top,float dock_top,bool covered,float gap)
{
    if(!covered)return bar_top-height-8;
    if(dock_top>0)return fminf(dock_top-8,screen-gap)-height;
    return screen-height-gap;
}

/* Three thin lines in the colour of every frame were lost among the frames:
 * a solid edge of a brighter gold, then a glow that fades outwards. */
static Uint8 tutorial_halo_alpha(int ring,float pulse)
{
    if(ring<3)return 255;
    float fade=1.0f-(float)(ring-3)/9.0f;
    return (Uint8)(190.0f*fade*fade*(0.55f+0.45f*pulse));
}

static void tutorial_halo(SDL_FRect r)
{
    float pulse=0.5f+0.5f*sinf((float)(SDL_GetTicks()%1600)*6.2831853f/1600.0f);
    float expand=2.0f+3.0f*pulse;
    tutorial_target_rect=r;
    r.x-=expand;r.y-=expand;r.w+=expand*2;r.h+=expand*2;
    for(int ring=0;ring<12;ring++){
        outline(r,(SDL_Color){255,214,112,tutorial_halo_alpha(ring,pulse)});
        r.x--;r.y--;r.w+=2;r.h+=2;
    }
}

/* Lessons about a character or an object point at it too, not only at buttons. */
static SDL_FRect tutorial_world_rect(int64_t actor)
{
    TigRect rect;
    int width=hrp_iso_window_width_get(),height=hrp_iso_window_height_get();
    if(width<=0 || height<=0 || !health_actor_visible(actor,&rect))return (SDL_FRect){0};
    float sx=canvas_w/width,sy=canvas_h/height;
    return (SDL_FRect){rect.x*sx,rect.y*sy,rect.width*sx,rect.height*sy};
}

static SDL_FRect tutorial_pack_rect(void)
{
    for(int i=0;i<panel_region_count;i++)
        if(panel_regions[i].kind==2 && panel_regions[i].w)return panel_regions[i].rect;
    return (SDL_FRect){0};
}

/* Where the inventory drew an item: its cells in a pack. Read from the
 * regions the inventory registers for the mouse, so that the inventory
 * itself knows nothing of the lessons. */
static SDL_FRect tutorial_item_spot(int64_t item)
{
    SDL_FRect spot={0};
    if(!item || item==inven_ui_drag_item_obj_get() || !inventory_match(item))return spot;
    for(int i=0;i<panel_region_count && spot.w<=0;i++){
        PanelRegion* r=&panel_regions[i];
        if(r->kind!=2 || !r->w)continue;
        float cell=r->rect.w/10;
        for(int row=0;row<r->h/32;row++)for(int col=0;col<10;col++){
            if(modern_inventory_at(r->x+col*32+16,r->y+row*32+16)!=item)continue;
            SDL_FRect one={r->rect.x+col*cell,r->rect.y+row*cell,cell,cell};
            if(spot.w>0)SDL_GetRectUnionFloat(&spot,&one,&spot);else spot=one;
        }
    }
    return spot;
}

/* Star any entry, then pin the wolves: one control at a time. */
static int tutorial_track_target(void)
{
    if(!journal)return 0;
    if(chapter!=1)return 101;
    if(!journal_mark_count)return journal_target_count?2000:-1;
    for(int i=0;i<journal_target_count;i++)
        if(journal_targets[i].chapter==1 && journal_targets[i].id==1980)return 2001+i*2;
    return -1;
}

static bool tutorial_halo_action(int action)
{
    for(int i=0;i<button_count;i++)if(buttons[i].action==action && buttons[i].enabled){
        tutorial_halo(buttons[i].rect);
        return true;
    }
    return false;
}

static void tutorial_draw_note(const char* hint,bool optional,bool covered,float gap)
{
    int panel=native_panel();
    float width=fminf(tutorial_gamepad && journal?1240:1050,canvas_w-32);
    const char* skip_label=tutorial_gamepad?tr("Passer [View]","Skip [View]"):tr("Passer","Skip");
    char skip_icons[128];
    if(tutorial_gamepad) {
        pad_format_prompt(skip_icons,sizeof(skip_icons),skip_label);
        skip_label=skip_icons;
    }
    float skip_width=fmaxf(106,text_measure(1,skip_label)+34);
    float text_width=width-(optional?skip_width+39:24);
    int rows=menu_paragraph(hint,(SDL_FRect){0,0,text_width,0},0,GOLD);
    float height=fmaxf(60.0f,rows*text_line_height()+16.0f);
    float y;
    // A connected controller can still show its HUD during keyboard lessons.
    if(tutorial_gamepad || (gamepad.active && gamepad.enabled && gamepad.device)){
        float top=tactical_active()?240:top_bar_rect(0,0,0,TOP_BAR_SOURCE_HEIGHT).h+92;
        /* Journal filters sit below the book. Other panels put their controls
         * at the bottom of the screen, including the map's route button. */
        float footer=tutorial_gamepad && panel && !journal?128:5;
        /* Leave the quick slots and the inventory confirmation button accessible. */
        if(panel==2 && !journal && binding_dock.w>0)
            footer=fmaxf(5,canvas_h-binding_dock.y+8);
        y=panel||journal?canvas_h-height-footer:top;
    }else{
        float bar=bottom_bar_rect(0,0,BOTTOM_BAR_SOURCE_WIDTH,BOTTOM_BAR_SOURCE_HEIGHT).y;
        float dock=panel==2 && !journal && binding_dock.w>0?binding_dock.y:0;
        y=tutorial_note_y(canvas_h,height,bar,dock,covered,gap);
    }
    SDL_FRect note={(canvas_w-width)/2,y,width,height};
    tutorial_note_rect=note;
    tutorial_pad_visible=tutorial_gamepad;
    if(tutorial_gamepad)hud_panel(note);
    else {fill(note,(SDL_Color){28,21,15,245});outline(note,GOLD);}
    menu_paragraph(hint,(SDL_FRect){note.x+12,note.y+(height-rows*text_line_height())/2,text_width,rows*text_line_height()},0,GOLD);
    if(optional){
        tutorial_next_rect=(SDL_FRect){note.x+note.w-skip_width-11,note.y+(height-42)/2,skip_width,42};
        menu_plaque(tutorial_next_rect,true,false);
        button_label(1,skip_label,tutorial_next_rect,true,GOLD);
    }
}

/* The pause menu and the options keep the sentence of the lesson in progress:
 * the one that sends the player there used to vanish as soon as it was obeyed. */
static void tutorial_draw_menu_note(void)
{
    tutorial_next_rect=tutorial_note_rect=tutorial_target_rect=(SDL_FRect){0};
    if(tutorial_gamepad || !*tutorial_hint || confirming_menu || !modern_tutorial_active())return;
    MainMenuWindowType type=mainmenu_ui_window_type_get();
    bool pause=type==MM_WINDOW_MAINMENU_IN_PLAY || type==MM_WINDOW_MAINMENU_IN_PLAY_LOCKED;
    if(!pause && type!=MM_WINDOW_OPTIONS)return;
    if(tutorial_step==TUTORIAL_SERVICES){
        if(type==MM_WINDOW_OPTIONS){
            if(options_tab>=0)tutorial_halo_action(options_actions[0]);
        }else{
            /* To the options first, then back to the game. */
            MainMenuWindowInfo* info=sub_5496C0(type);
            int target=tutorial_camera_options_seen?500+info->num_buttons-1:-1;
            if(target<0)for(int i=0;i<info->num_buttons;i++)
                if(info->buttons[i].field_10==MM_WINDOW_OPTIONS)target=500+i;
            tutorial_halo_action(target);
        }
    }
    /* Flush with the edge: the options keep their last row of buttons there. */
    tutorial_draw_note(tutorial_hint,false,true,0);
}

/* Called for a left click that reached the world. */
static void tutorial_world_click(float x,float y)
{
    if(!tutorial_sealed || tutorial_note_rect.w<=0 || journal || native_panel() || hud_region(x,y))return;
    int64_t pc=player_get_local_pc_obj(),clicked;
    int width=hrp_iso_window_width_get(),height=hrp_iso_window_height_get();
    if(!pc || width<=0 || height<=0
        || !location_at((int64_t)(x*width/canvas_w),(int64_t)(y*height/canvas_h),&clicked))return;
    if(tutorial_click_leaves_house(obj_field_int64_get(pc,OBJ_F_LOCATION),clicked))
        tutorial_sealed_said=SDL_GetTicks()+8000;
}

static void tutorial_draw_lesson(void)
{
    static int previous=-1;
    static int64_t last_pc,initial_guide_loc,initial_weapon,initial_armor;
    static int initial_count;
    static unsigned initial_slot;
    static float initial_zoom;
    static bool initial_toggle,portrait_seen,search_seen;
    tutorial_next_rect=tutorial_note_rect=tutorial_target_rect=(SDL_FRect){0};
    /* Another game: nothing of the last lesson is left for its menus. */
    if(!tutorial_available){tutorial_hint[0]=0;tutorial_sealed=false;return;}
    if(tutorial_starting || !visible())return;
    int64_t pc=player_get_local_pc_obj();
    int64_t guide=tutorial_actor("G_9446D492_810B_D640_A404_25CBFAC90F01");
    if(!pc || !guide){tutorial_voice_stop();tutorial_hint[0]=0;tutorial_sealed=false;return;}
    int saved=script_local_counter_get(guide,SAP_DIALOG,0)&255;
    if(tutorial_new_session){
        tutorial_new_session=false;previous=-1;
        script_local_counter_set(guide,SAP_DIALOG,0,TUTORIAL_HELLO);
        saved=TUTORIAL_HELLO;
    }
    if(saved<TUTORIAL_GUIDE || saved>TUTORIAL_PORTRAIT){tutorial_hint[0]=0;tutorial_sealed=false;return;}
    tutorial_departure=false;tutorial_step=(enum TutorialStep)saved;
    int64_t loc=obj_field_int64_get(pc,OBJ_F_LOCATION);
    int64_t weapon=item_wield_get(pc,ITEM_INV_LOC_WEAPON),armor=item_wield_get(pc,ITEM_INV_LOC_ARMOR);
    int panel=native_panel();
    // Persistent gift flags also repair sessions started before supplies existed.
    int gifts=script_local_counter_get(guide,SAP_DIALOG,1);
    if(critter_leader_get(guide)==pc){
        if(!(gifts&1)){
            int64_t model=item_wield_get(guide,ITEM_INV_LOC_WEAPON),gift=0;
            if(model)obj_create_inst(obj_field_handle_get(model,OBJ_F_PROTOTYPE_HANDLE),loc,&gift);
            if(gift){item_transfer(gift,pc);gifts|=1;}
        }
        if(!(gifts&2)){
            int64_t gift=item_gold_create(20,loc);
            if(gift){item_transfer(gift,pc);gifts|=2;}
        }
        if(!(gifts&4)){
            int64_t gift=0;
            if(mp_object_create(11079,loc,&gift) && gift){item_transfer(gift,pc);gifts|=4;}
        }
        if(!(gifts&16)){
            int64_t gift=0;
            if(mp_object_create(10134,loc,&gift) && gift){item_transfer(gift,pc);gifts|=16;}
        }
        if(!(gifts&8)){
            const int states[]={QUEST_STATE_ACCEPTED,QUEST_STATE_COMPLETED,QUEST_STATE_BOTCHED,QUEST_STATE_MENTIONED};
            for(int i=0;i<4;i++){
                char error[128];
                int before=states[i]==QUEST_STATE_MENTIONED?QUEST_STATE_MENTIONED:QUEST_STATE_ACCEPTED;
                quest_state_set(pc,1980+i,before,guide);
                quest_state_migrate(pc,1980+i,before,states[i],false,error,sizeof(error));
            }
            for(int i=0;i<4;i++)rumor_known_set(pc,2980+i);
            gifts|=8;dirty=true;
        }
        script_local_counter_set(guide,SAP_DIALOG,1,gifts);
    }
    if(previous!=saved || last_pc!=pc){
        if(tutorial_gamepad)modern_pad_log("tutorial-step",saved,panel);
        previous=saved;last_pc=pc;tutorial_origin=loc;
        tutorial_voice_stop();
        /* Never the sentence of another lesson over a dialogue or a menu. */
        tutorial_hint[0]=0;
        portrait_seen=search_seen=false;
        if(tutorial_step==TUTORIAL_HELLO)tutorial_hello_started=SDL_GetTicks();
        if(tutorial_step==TUTORIAL_ROUTE)tutorial_route_started=false;
        if(tutorial_step==TUTORIAL_SERVICES)tutorial_camera_options_seen=false;
        /* The preceding weapon lesson may still be filtering out the coins. */
        if(tutorial_step==TUTORIAL_TRANSFER && panel==2){
            if(inventory_searching)inventory_search_focus(false);
            inventory_query[0]=0;
            inventory_filter=stock_first=0;
        }
        initial_guide_loc=obj_field_int64_get(guide,OBJ_F_LOCATION);
        initial_weapon=weapon;initial_armor=armor;initial_slot=tutorial_bound_slot();
        initial_zoom=tutorial_step==TUTORIAL_CAMERA?world_zoom:map_camera.scale;
        initial_count=tutorial_step==TUTORIAL_TRANSFER?item_gold_get(guide):tutorial_step==TUTORIAL_NOTE?map_memo_count:tutorial_step==TUTORIAL_TURN?combat_turn_based_turn_get():quest_filter;
        initial_toggle=tutorial_step==TUTORIAL_COMPARE?inventory_compare:tutorial_step==TUTORIAL_AI?combat_companion_ai_get():journal_favorites;
        bool locked=tutorial_house_sealed(tutorial_step,script_local_counter_get(guide,SAP_DIALOG,2));
        tutorial_sealed=locked;
        // The map has open wall segments as well as portal objects. Seal the
        // complete exterior ring so diagonal routes cannot bypass a doorway.
        for(int y=25;y<=35;y++)for(int x=17;x<=27;x++){
            if(x!=17 && x!=27 && y!=25 && y!=35)continue;
            int64_t edge=location_make(400*64+x,786*64+y);
            if(tileblock_is_tile_blocked(edge)!=locked)tileblock_set_tile_blocked(edge,locked);
        }
        if(obj_field_int32_get(guide,OBJ_F_CRITTER_PORTRAIT)!=1005)
            obj_field_int32_set(guide,OBJ_F_CRITTER_PORTRAIT,1005);
    }
    if(panel==4){
        tutorial_voice_stop();
        /* The narration waits, the sentence stays: "invite him to join you"
         * is read while choosing the reply. Nothing completes meanwhile. */
        if(!tutorial_gamepad && *tutorial_hint)tutorial_draw_note(tutorial_hint,false,true,5);
        return;
    }
    int target=-1;
    /* What the halo surrounds when it is not a button: a place, or an item
     * of the inventory. */
    SDL_FRect spot={0};
    int64_t item=0;
    bool complete=false;
    const char* line=NULL;
    const char* voice=NULL;
    bool return_to_player=tutorial_needs_player(tutorial_step) && modern_party_selected();
    int64_t guard_weapon=item_wield_get(guide,ITEM_INV_LOC_WEAPON);
    int64_t gift_sword=guard_weapon?item_find_first_matching_prototype(pc,guard_weapon):OBJ_HANDLE_NULL;
    if(return_to_player){
        if(panel || journal){
            voice="TUTORIAL_RETURN_PANEL";
            line=tr("Fermez le panneau pour reprendre votre personnage.",
                    "Close the panel to return to your character.");
            if(tutorial_gamepad)line=tr("Fermez le panneau [B] pour reprendre votre personnage.",
                                       "Close the panel [B] to return to your character.");
        }else{
            target=2730;
            if(tutorial_gamepad)line=tutorial_pad_return_line(&voice);
            else{
                voice="TUTORIAL_RETURN";
                line=tr("Cliquez sur le portrait de votre héros en haut à gauche pour en reprendre le contrôle.",
                        "Click your hero’s portrait at the top left to take control again.");
            }
        }
    }else switch(tutorial_step){
    case TUTORIAL_HELLO:
        voice="TUTORIAL_HELLO";
        line=tr("Bienvenue dans Arcanum Renaissance. Ce tutoriel présente les fonctionnalités du mod. Certaines étapes nécessitent un clavier, même si vous jouez à la manette.",
                "Welcome to Arcanum Renaissance. This tutorial introduces the mod’s features. Some steps require a keyboard, even when playing with a controller.");
        complete=SDL_GetTicks()-tutorial_hello_started>=14000;
        break;
    case TUTORIAL_GUIDE:
        voice="TUTORIAL_GUIDE";
        line=tr("Parlez au garde dans la maison et invitez-le à rejoindre le groupe.",
                "Talk to the guard in the house and ask him to join you.");
        target=-1; complete=guide && critter_leader_get(guide)==pc;
        spot=tutorial_world_rect(guide);
        break;
    case TUTORIAL_MOVE:
        voice="TUTORIAL_MOVE";
        line=tr("Le portrait du garde affiche sa vie et sa fatigue. Cliquez sur le plancher pour marcher ensemble.",
                "The guard’s portrait shows his health and fatigue. Click the floor to walk together.");
        target=1800; complete=loc!=tutorial_origin;
        break;
    case TUTORIAL_CAMERA:
        voice="TUTORIAL_CAMERA";
        line=tr("Utilisez la molette pour zoomer. Dans les options graphiques, la caméra peut suivre le personnage ou rester libre.",
                "Use the wheel to zoom. Graphics options let the camera follow your character or move freely.");
        target=-1; complete=world_zoom!=initial_zoom;
        break;
    case TUTORIAL_BAG:
        voice="TUTORIAL_BAG";
        line=tr("Ouvrez votre inventaire. Les objets portés apparaissent à gauche et le sac au centre.",
                "Open your inventory. Worn equipment appears on the left and the pack in the middle.");
        target=2; complete=panel==2;
        break;
    case TUTORIAL_SEARCH:
        voice="TUTORIAL_SEARCH";
        line=tr("Cliquez sur la recherche et tapez quelques lettres. Effacez-les pour retrouver tout votre sac.",
                "Click the search field and type a few letters. Clear it to see your whole pack again.");
        target=panel==2?2400:2;
        complete=panel==2 && *inventory_query;
        if(tutorial_gamepad && panel==2){
            if(*inventory_query)search_seen=true;
            complete=search_seen && (!inventory_searching || !*inventory_query);
            if(complete || tutorial_skip){
                if(inventory_searching)inventory_search_focus(false);
                inventory_query[0]=0;
            }
        }
        break;
    case TUTORIAL_FILTER:
        voice="TUTORIAL_FILTER";
        line=tr("Choisissez une catégorie, par exemple Armes. Tous réaffiche chaque catégorie.",
                "Choose a category such as Weapons. All shows every category again.");
        target=panel==2?2402:2; complete=panel==2 && inventory_filter!=0;
        break;
    case TUTORIAL_DETAILS:
        voice="TUTORIAL_DETAILS";
        line=tr("Revenez à Tous, puis survolez un objet. Lisez sa fiche à droite ; faites défiler les détails longs.",
                "Return to All, then hover over an item. Read its card on the right and scroll through longer descriptions.");
        target=panel!=2?2:inventory_filter?2401:-1; complete=panel==2 && inventory_detail_object!=0;
        if(panel==2 && !inventory_filter)spot=tutorial_pack_rect();
        break;
    case TUTORIAL_COMPARE:
        voice=inventory_compare?"TUTORIAL_COMPARE_1":"TUTORIAL_COMPARE_2";
        line=inventory_compare?
            tr("La comparaison est activée. Survolez l’épée donnée par le garde : sa fiche apparaît avec celle de votre arme équipée.",
               "Comparison is enabled. Hover over the guard’s sword to see its details alongside your equipped weapon."):
            tr("Activez Comparer l’équipement, puis survolez l’épée donnée par le garde.",
               "Enable Compare equipment, then hover over the sword given by the guard.");
        target=panel==2?(inventory_compare?-1:2406):2; complete=panel==2 && inventory_compare && inventory_compare_rect.h>0;
        if(panel==2 && inventory_compare)item=gift_sword;
        break;
    case TUTORIAL_EQUIP:
        voice="TUTORIAL_EQUIP";
        line=tr("Équipez ou retirez une arme ou une armure. Vous pouvez ensuite remettre votre équipement préféré.",
                "Equip or remove a weapon or armour. You can then restore your preferred equipment.");
        target=panel==2?-1:2; complete=panel==2 && (weapon!=initial_weapon || armor!=initial_armor);
        if(panel==2)item=gift_sword;
        break;
    case TUTORIAL_TRANSFER:
        voice="TUTORIAL_TRANSFER";
        line=tr("Dans l’inventaire, faites un clic droit sur la pile de pièces d’or. Sous « Envoyer à », choisissez le garde. Réglez la quantité et validez.",
                "In your inventory, right-click the stack of gold coins. Under Send to, choose the guard. Set the amount and confirm.");
        target=panel==2?-1:2; complete=item_gold_get(guide)>initial_count;
        /* The item menu and the amount box then take over from the halo. */
        if(panel==2 && !item_menu_valid() && intgame_mode_get()!=INTGAME_MODE_QUANTITY)item=obj_field_handle_get(pc,OBJ_F_CRITTER_GOLD);
        break;
    case TUTORIAL_HOTBAR: {
        voice="TUTORIAL_HOTBAR";
        line=tr("Dans l’inventaire d’Erwin, faites glisser la potion donnée par le garde vers la case 1 de la barre rapide.",
                "In Merwin’s inventory, drag the potion given by the guard to quick slot 1.");
        Hotkey* slot=modern_hotkey_get(0);
        target=panel==2?300:2;
        /* The potion first, then the slot once it is in hand. */
        int64_t potion=item_find_first_of_type(pc,OBJ_TYPE_FOOD);
        if(panel==2 && potion!=inven_ui_drag_item_obj_get())item=potion;
        complete=slot && slot->type==HOTKEY_ITEM && slot->item_obj.obj
            && obj_handle_is_valid(slot->item_obj.obj)
            && obj_field_int32_get(slot->item_obj.obj,OBJ_F_TYPE)==OBJ_TYPE_FOOD;
        break;
    }
    case TUTORIAL_BANK:
        voice="TUTORIAL_BANK";
        line=tr("Fermez le panneau et maintenez Maj pour afficher la deuxième banque de dix raccourcis.",
                "Close the panel and hold Shift to see the second bank of ten quick slots.");
        target=300+hotbar_offset();
        complete=tutorial_gamepad?(pad_radial && !pad_menu_radial && pad_radial_offset==10):hotbar_offset()==10;
        break;
    case TUTORIAL_DETACH:
        voice="TUTORIAL_DETACH";
        line=tr("Sur le portrait du garde, cliquez sur le petit bouton de liaison pour le détacher du groupe.",
                "Click the small link button on the guard’s portrait to detach him from the party.");
        target=2600; complete=modern_party_detached(guide);
        break;
    case TUTORIAL_POSITION:
        voice="TUTORIAL_POSITION";
        line=tr("Sélectionnez le garde détaché et envoyez-le près de la cheminée.",
                "Select the detached guard and move him near the fireplace.");
        target=1800; complete=obj_field_int64_get(guide,OBJ_F_LOCATION)!=initial_guide_loc;
        break;
    case TUTORIAL_REGROUP:
        voice="TUTORIAL_REGROUP";
        line=tr("Utilisez le bouton de liaison pour que le garde recommence à vous suivre.",
                "Use the link button to have the guard follow you again.");
        target=2600; complete=!modern_party_detached(guide);
        break;
    case TUTORIAL_MAP:
        voice="TUTORIAL_MAP";
        line=tr("Ouvrez la carte locale de l’île. Les zones encore inexplorées restent masquées.",
                "Open the island’s local map. Unexplored areas remain covered.");
        target=3; complete=panel==3;
        break;
    case TUTORIAL_ZOOM:
        voice="TUTORIAL_ZOOM";
        line=tr("Zoomez sur la maison avec + ou la molette. Faites glisser la carte pour voir l’autre partie de l’île.",
                "Zoom in on the house with + or the wheel. Drag the map to see the other part of the island.");
        target=panel==3?750:3; complete=panel==3 && map_camera.scale!=initial_zoom;
        break;
    case TUTORIAL_NOTE:
        voice="TUTORIAL_NOTE";
        line=tr("Ouvrez Note, choisissez Par clic, puis cliquez près de la maison, écrivez un repère et enregistrez-le. Par coordonnées permet aussi de saisir un emplacement précis.",
                "Open Note, choose By click, then click near the house, write a landmark and save it. You can also choose By coordinates to enter an exact location.");
        target=panel!=3?3:memo_edit>=0?2192:memo_menu_open?2190:memo_placing?-1:2199; complete=panel==3 && map_memo_count>initial_count && memo_edit<0;
        if(panel==3 && memo_edit<0 && !memo_menu_open && memo_placing)spot=map_destination;
        break;
    case TUTORIAL_ROUTE:
        voice="TUTORIAL_ROUTE";
        line=tr("Les sorties sont ouvertes. Tracez un chemin vers la maison à l’est sur la carte, puis cliquez sur « Suivre le chemin tracé ».",
                "The exits are open. Plot a route to the house to the east on the map, then click Follow the plotted route.");
        target=panel==3?(map_local.count>0?743:-1):3; complete=tutorial_route_started && loc!=tutorial_origin;
        if(panel==3 && map_local.count<=0)spot=map_destination;
        break;
    case TUTORIAL_JOURNAL:
        voice="TUTORIAL_JOURNAL";
        line=tr("Fermez la carte et ouvrez le journal. Ses onglets séparent quêtes, rumeurs et autres découvertes.",
                "Close the map and open the journal. Its tabs separate quests, rumours and other discoveries.");
        target=0; complete=journal;
        break;
    case TUTORIAL_JOURNAL_FILTER:
        voice="TUTORIAL_JOURNAL_FILTER";
        line=tr("Essayez la recherche, les favoris ou un filtre de quêtes pour réduire la liste du journal.",
                "Try search, favourites or a quest filter to narrow the journal list.");
        target=!journal?0:tutorial_gamepad?(chapter==1?211:101):2300;
        complete=journal && (quest_filter!=initial_count || *search || journal_favorites!=initial_toggle);
        break;
    case TUTORIAL_TRACK:
        voice="TUTORIAL_TRACK";
        line=tr("Marquez une quête avec l’étoile, essayez Favoris, puis épinglez la quête des loups pour afficher son suivi sur le HUD.",
                "Star a quest, try Favourites, then pin the wolf quest to track it on the HUD.");
        target=tutorial_track_target(); complete=tracked_quest==1980 && journal_mark_count>0;
        break;
    case TUTORIAL_SHEET:
        voice="TUTORIAL_SHEET";
        line=tr("Ouvrez la fiche du personnage. Consultez ses caractéristiques, ses compétences et les points à dépenser à la montée de niveau.",
                "Open the character sheet to review attributes, skills and points available when levelling up.");
        target=1; complete=panel==1;
        break;
    case TUTORIAL_PORTRAIT:
        voice="TUTORIAL_PORTRAIT";
        line=tr("Dans votre fiche, cliquez sur la tête pour choisir ou importer un portrait. Fermez ensuite ce panneau : Annuler permet de garder votre portrait actuel.",
                "On your character sheet, click the face to choose or import a portrait. Then close this panel: Cancel keeps your current portrait.");
        if(portrait_editor.active && portrait_editor.in_game && portrait_editor.object==pc)portrait_seen=true;
        target=portrait_editor.active?514:panel==1?3000:1;
        complete=portrait_seen && !portrait_editor.active;
        break;
    case TUTORIAL_SPELLS: {
        voice="TUTORIAL_SPELLS";
        line=tr("Ouvrez Magie. Faites glisser le sort du parchemin d’Agilité du Feu vers la case 2 de la barre rapide. Le parchemin sera consommé au lancement.",
                "Open Magic. Drag the spell from the Agility of Fire scroll to quick slot 2. Casting it consumes the scroll.");
        Hotkey* slot=modern_hotkey_get(1);
        target=panel==5 && selector==1?301:6;
        complete=slot && slot->type==HOTKEY_ITEM_SPELL && slot->item_obj.obj
            && obj_handle_is_valid(slot->item_obj.obj)
            && obj_field_int32_get(slot->item_obj.obj,OBJ_F_TYPE)==OBJ_TYPE_SCROLL;
        break;
    }
    case TUTORIAL_SKILLS: {
        voice="TUTORIAL_SKILLS";
        line=tr("Ouvrez Compétences. Faites glisser Vol à la tire vers la case 3 de la barre rapide.",
                "Open Skills. Drag Pick Pocket to quick slot 3.");
        Hotkey* slot=modern_hotkey_get(2);
        target=panel==5 && selector==2?302:5;
        // Skill hotkeys store the four-button selector index, not the Skill enum.
        complete=slot && slot->type==HOTKEY_SKILL && slot->data==1;
        break;
    }
    case TUTORIAL_SCHEMATICS:
        voice="TUTORIAL_SCHEMATICS";
        line=tr("Ouvrez les schémas pour consulter les composants de fabrication.",
                "Open the schematics panel to inspect crafting components.");
        target=8; complete=panel==7;
        break;
    case TUTORIAL_REST:
        voice="TUTORIAL_REST";
        line=tr("Ouvrez le repos pour examiner les durées proposées, puis refermez le panneau.",
                "Open the rest panel to review the available durations, then close it.");
        target=9; complete=panel==6;
        break;
    case TUTORIAL_SERVICES:
        voice="TUTORIAL_SERVICES";
        line=tr("Appuyez sur Échap et ouvrez les Options. Dans Graphismes, choisissez Libre ou Vue suivie sous Mode de caméra, puis revenez au jeu.",
                "Press Escape and open Options. Under Graphics, set Camera mode to Free or Follow Camera, then return to the game.");
        target=-1; complete=tutorial_camera_options_seen;
        break;
    case TUTORIAL_FIGHT:
        voice="TUTORIAL_FIGHT";
        line=tr("Mission du garde : les sorties sont libres. Traversez vers l’est et combattez les trois loups en tour par tour.",
                "Guard’s mission: the exits are open. Cross to the east and fight the three wolves in turn-based combat.");
        target=7; complete=tactical_active();
        break;
    case TUTORIAL_TURN:
        voice="TUTORIAL_TURN";
        line=tr("L’initiative détermine l’ordre en haut. Survolez une cible pour prévisualiser le coût en PA, attaquez puis terminez le tour.",
                "Initiative sets the order at the top. Hover over a target to preview the AP cost, attack, then end the turn.");
        target=1100; complete=combat_turn_based_turn_get()!=initial_count;
        break;
    case TUTORIAL_AI:
        voice="TUTORIAL_AI";
        line=tr("Basculez le contrôle du compagnon. En manuel, deux alliés dont les tours se suivent peuvent se partager le tour.",
                "Toggle companion control. In manual mode, allies with consecutive turns can share their turn.");
        target=1109; complete=combat_companion_ai_get()!=initial_toggle;
        break;
    case TUTORIAL_LOG:
        voice="TUTORIAL_LOG";
        line=tr("Consultez le journal de combat pour lire les attaques et leurs résultats. Battez les trois loups.",
                "Open the combat log to read attacks and outcomes. Defeat all three wolves.");
        target=1106; complete=false;
        break;
    case TUTORIAL_DONE:
        voice="TUTORIAL_DONE";
        line=tr("Les deux secteurs sont sûrs. Vous pouvez explorer, ou revenir au menu pour rejouer le tutoriel.",
                "Both sectors are safe. Explore the island or return to the menu to replay the tutorial.");
        target=-1; complete=false;
        break;
    default:return;
    }
    bool optional=(tutorial_step>TUTORIAL_GUIDE && tutorial_step<TUTORIAL_FIGHT) || tutorial_step==TUTORIAL_PORTRAIT;
    bool defeated=tutorial_step>=TUTORIAL_FIGHT && tutorial_step<TUTORIAL_DONE && tutorial_wolves_defeated();
    if(defeated || complete || (optional && tutorial_skip)){
        int next=defeated?TUTORIAL_DONE:tutorial_step+1;
        if(tutorial_step==TUTORIAL_HELLO)next=TUTORIAL_GUIDE;
        if(tutorial_step==TUTORIAL_SHEET)next=TUTORIAL_PORTRAIT;
        if(tutorial_step==TUTORIAL_PORTRAIT)next=TUTORIAL_SPELLS;
        tutorial_voice_stop();
        if(tutorial_step==TUTORIAL_NOTE)next=TUTORIAL_JOURNAL;
        if(tutorial_step==TUTORIAL_SERVICES){
            script_local_counter_set(guide,SAP_DIALOG,2,1);next=TUTORIAL_ROUTE;
        }
        if(tutorial_step==TUTORIAL_ROUTE)next=script_local_counter_get(guide,SAP_DIALOG,2)?TUTORIAL_FIGHT:TUTORIAL_JOURNAL;
        script_local_counter_set(guide,SAP_DIALOG,0,next);
        if(defeated)quest_state_set(pc,1980,QUEST_STATE_COMPLETED,guide);
        if(defeated)tutorial_save_marker("completed-v1");
        tutorial_skip=false;
        return;
    }
    tutorial_skip=false;
    if(tutorial_gamepad && !return_to_player){
        const char* pad_line=tutorial_pad_line(tutorial_step,&voice);
        if(pad_line)line=pad_line;
    }
    if(tutorial_step==TUTORIAL_POSITION && modern_party_selected()==guide){
        target=-1;
        line=tutorial_gamepad?tr("Déplacez le garde vers la cheminée avec le stick gauche.",
                                 "Move the guard towards the fireplace with the left stick."):
                              tr("Cliquez près de la cheminée pour y envoyer le garde.",
                                 "Click near the fireplace to move the guard there.");
    }
    if(voice)tutorial_voice_play(voice);
    if(tutorial_gamepad && party_menu_obj)return;
    /* One halo at a time: the item a lesson names, or the pack when the
     * item is filtered out of sight; else the button; else the place. */
    if(item && !return_to_player){
        spot=tutorial_item_spot(item);
        if(spot.w<=0)spot=tutorial_pack_rect();
    }
    else if(target>=0)spot=(SDL_FRect){0};
    if(spot.w>0 && spot.h>0)tutorial_halo(spot);
    else if(target>=0)tutorial_halo_action(target);
    char hint[768];int binding=target>=0?key_for_action(target):-1;
    if(tutorial_gamepad)pad_format_prompt(hint,sizeof(hint),line);
    else if(binding>=0)snprintf(hint,sizeof(hint),"%s  [%s]",line,key_name(binding));
    else SDL_strlcpy(hint,line,sizeof(hint));
    if(!tutorial_gamepad && tutorial_sealed && SDL_GetTicks()<tutorial_sealed_said){
        SDL_strlcat(hint,"  ",sizeof(hint));
        SDL_strlcat(hint,tr("La maison reste fermée jusqu’à la fin de ces leçons.",
                            "The house stays closed until these lessons are done."),sizeof(hint));
    }
    SDL_strlcpy(tutorial_hint,hint,sizeof(tutorial_hint));
    tutorial_draw_note(hint,optional,panel || journal,5);
}
