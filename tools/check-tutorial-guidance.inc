/* Run with --party-fixture and ARCANUM_CHECK_TUTORIAL_GUIDANCE=1.
 * Where the lesson's sentence is drawn, whether it stays on screen, and
 * what the halo surrounds, with one capture per lesson and panel. */
static void guidance_frame(int64_t guide,int step,const char* name)
{
    script_local_counter_set(guide,SAP_DIALOG,0,step);
    /* Away from every control, so that no lesson completes by a hover. */
    mouse_x=canvas_w-3;mouse_y=canvas_h*.45f;
    /* The first frame adopts the step; the second draws its sentence. */
    capture_frame(NULL);capture_frame(NULL);
    char file[96];snprintf(file,sizeof(file),"guidance-%s",name);
    capture_frame(file);
}

/* The sentence keeps to the bottom of the screen, whatever is open. */
static void guidance_note(bool covered)
{
    SDL_FRect note=tutorial_note_rect;
    SDL_FRect bar=bottom_bar_rect(0,0,BOTTOM_BAR_SOURCE_WIDTH,BOTTOM_BAR_SOURCE_HEIGHT);
    assert(note.w>0 && note.h>0);
    assert(note.y>canvas_h*.6f && note.y+note.h<=canvas_h);
    assert(note.x>=0 && note.x+note.w<=canvas_w);
    /* In the world it leaves the bottom bar and its quick slots clear. */
    if(!covered)assert(note.y+note.h<=bar.y);
}

/* The halo surrounds something, and the sentence does not hide it. */
static void guidance_target(bool expected)
{
    SDL_FRect target=tutorial_target_rect,note=tutorial_note_rect;
    if(!expected){assert(target.w<=0);return;}
    assert(target.w>0 && target.h>0);
    assert(target.y+target.h<=note.y || target.y>=note.y+note.h
        || target.x+target.w<=note.x || target.x>=note.x+note.w);
}

static bool guidance_same(SDL_FRect a,SDL_FRect b)
{
    return SDL_fabsf(a.x-b.x)<1 && SDL_fabsf(a.y-b.y)<1 && SDL_fabsf(a.w-b.w)<1 && SDL_fabsf(a.h-b.h)<1;
}

static void check_tutorial_guidance(int64_t pc)
{
    int64_t follower,stranger;
    assert(modern_followers_get(&follower,1)==1);
    ObjectID id;
    assert(objid_id_from_str(&id,"G_9446D492_810B_D640_A404_25CBFAC90F01"));
    Script script={0};script.num=48874;
    tutorial_checked=tutorial_available=true;
    tutorial_invite=tutorial_starting=tutorial_new_session=false;
    assert(SDL_SetWindowSize(window,1360,768));
    button_scale=text_scale=100;

    /* Before he joins, the guard himself is what the first lesson points at. */
    assert(object_create(sub_4685A0(BP_BASIC_MALE_NPC),location_make(33,31),&stranger));
    obj_pool_perm_oid_set(id,stranger);
    obj_arrayfield_script_set(stranger,OBJ_F_SCRIPTS_IDX,SAP_DIALOG,&script);
    guidance_frame(stranger,TUTORIAL_GUIDE,"world-guide");
    guidance_note(false);guidance_target(true);
    SDL_FRect world=tutorial_note_rect;
    assert(tutorial_next_rect.w<=0);
    object_destroy(stranger);

    int64_t guide=follower;
    obj_pool_perm_oid_set(id,guide);
    obj_arrayfield_script_set(guide,OBJ_F_SCRIPTS_IDX,SAP_DIALOG,&script);
    /* The guard's gifts, as the island hands them out. */
    script_local_counter_set(guide,SAP_DIALOG,1,31);
    int64_t loc=obj_field_int64_get(pc,OBJ_F_LOCATION),dagger,sword,boots,potion,guard_sword;
    assert(object_create(sub_4685A0(BP_DAGGER),loc,&dagger) && item_transfer(dagger,pc));
    assert(item_wield_set(dagger,ITEM_INV_LOC_WEAPON));
    assert(object_create(sub_4685A0(BP_BALANCED_SWORD),loc,&guard_sword) && item_transfer(guard_sword,guide));
    assert(item_wield_set(guard_sword,ITEM_INV_LOC_WEAPON));
    assert(object_create(sub_4685A0(BP_BALANCED_SWORD),loc,&sword) && item_transfer(sword,pc));
    assert(object_create(sub_4685A0(BP_BOOTS),loc,&boots) && item_transfer(boots,pc));
    int64_t coins=item_gold_create(20,loc);
    assert(coins && item_transfer(coins,pc));
    assert(object_create(sub_4685A0(BP_GREATER_HEALING),loc,&potion) && item_transfer(potion,pc));

    /* In the world: one place, whatever the lesson. */
    const struct {int step;const char* name;bool target;} outside[]={
        {TUTORIAL_MOVE,"world-move",true},{TUTORIAL_BAG,"world-bag",true},
        {TUTORIAL_DETACH,"world-detach",true},{TUTORIAL_MAP,"world-map",true},
        {TUTORIAL_SERVICES,"world-services",false},{TUTORIAL_SEARCH,"world-search",true}};
    for(size_t i=0;i<SDL_arraysize(outside);i++){
        guidance_frame(guide,outside[i].step,outside[i].name);
        guidance_note(false);guidance_target(outside[i].target);
        assert(SDL_fabsf(tutorial_note_rect.y+tutorial_note_rect.h-world.y-world.h)<1);
    }

    /* In the inventory: above its quick slots, and the halo finds the item. */
    click_action(2);capture_frame(NULL);assert(native_panel()==2);
    guidance_frame(guide,TUTORIAL_SEARCH,"bag-search");
    guidance_note(true);guidance_target(true);
    SDL_FRect bag=tutorial_note_rect;
    assert(binding_dock.w>0 && bag.y+bag.h<=binding_dock.y);
    inventory_compare=true;
    const struct {int step;const char* name;int64_t item;} pack[]={
        {TUTORIAL_COMPARE,"bag-compare",sword},
        {TUTORIAL_EQUIP,"bag-equip",sword},{TUTORIAL_TRANSFER,"bag-transfer",coins},
        {TUTORIAL_HOTBAR,"bag-hotbar",potion}};
    for(size_t i=0;i<SDL_arraysize(pack);i++){
        guidance_frame(guide,pack[i].step,pack[i].name);
        guidance_note(true);guidance_target(true);
        assert(guidance_same(tutorial_note_rect,bag));
        /* The very cell of that item, not the whole pack. */
        SDL_FRect halo=tutorial_target_rect;
        assert(guidance_same(halo,tutorial_item_spot(pack[i].item)) && halo.w<tutorial_pack_rect().w/2);
        for(int n=0;n<panel_region_count;n++){
            PanelRegion* r=&panel_regions[n];
            if(r->kind!=2 || !r->w)continue;
            float cx=halo.x+halo.w/2,cy=halo.y+6;
            assert(modern_inventory_at(r->x+(int)((cx-r->rect.x)*r->w/r->rect.w),
                r->y+(int)((cy-r->rect.y)*r->h/r->rect.h))==pack[i].item);
        }
    }
    /* Filtered out of sight, the item gives way to the pack. */
    inventory_filter=3;
    guidance_frame(guide,TUTORIAL_EQUIP,"bag-equip-filtered");
    guidance_target(true);assert(guidance_same(tutorial_target_rect,tutorial_pack_rect()));
    inventory_filter=0;
    /* A lesson that belongs elsewhere is still read from the inventory. */
    guidance_frame(guide,TUTORIAL_MAP,"bag-map");
    guidance_note(true);assert(guidance_same(tutorial_note_rect,bag));
    /* Large text: the sentence grows upwards, away from the quick slots. */
    text_scale=150;
    guidance_frame(guide,TUTORIAL_TRANSFER,"bag-transfer-150");
    guidance_note(true);guidance_target(true);
    assert(tutorial_note_rect.y+tutorial_note_rect.h<=binding_dock.y);
    text_scale=100;
    inven_ui_destroy();capture_frame(NULL);assert(native_panel()==0);

    /* On the map, in the journal and on the sheet: the bottom edge. */
    wmap_ui_open();panels_tick();modern_map_action(1);capture_frame(NULL);assert(native_panel()==3);
    guidance_frame(guide,TUTORIAL_ZOOM,"map-zoom");
    guidance_note(true);guidance_target(true);
    SDL_FRect edge=tutorial_note_rect;
    guidance_frame(guide,TUTORIAL_NOTE,"map-note");
    guidance_note(true);guidance_target(true);
    guidance_frame(guide,TUTORIAL_ROUTE,"map-route");
    guidance_note(true);guidance_target(true);
    assert(SDL_fabsf(tutorial_note_rect.y+tutorial_note_rect.h-edge.y-edge.h)<1);
    wmap_ui_close();capture_frame(NULL);assert(native_panel()==0);

    modern_ui_journal_open();capture_frame(NULL);assert(journal);
    guidance_frame(guide,TUTORIAL_JOURNAL_FILTER,"journal-filter");
    guidance_note(true);guidance_target(true);
    assert(SDL_fabsf(tutorial_note_rect.y+tutorial_note_rect.h-edge.y-edge.h)<1);
    /* Not on the quests yet: their tab is what to click. */
    assert(chapter!=1);
    guidance_frame(guide,TUTORIAL_TRACK,"journal-track");
    guidance_note(true);guidance_target(true);
    assert(tutorial_track_target()==101);
    modern_ui_journal_close();capture_frame(NULL);

    assert(charedit_open(pc,CHAREDIT_MODE_ACTIVE));capture_frame(NULL);assert(native_panel()==1);
    guidance_frame(guide,TUTORIAL_PORTRAIT,"sheet-portrait");
    guidance_note(true);guidance_target(true);
    assert(SDL_fabsf(tutorial_note_rect.y+tutorial_note_rect.h-edge.y-edge.h)<1);
    charedit_close();capture_frame(NULL);

    /* While talking, the sentence stays: it used to vanish. The narration
     * waits, nothing completes, and there is no lesson to skip from there. */
    guidance_frame(guide,TUTORIAL_BAG,"world-bag-again");
    char said[sizeof(tutorial_hint)];SDL_strlcpy(said,tutorial_hint,sizeof(said));
    assert(*said);
    dialog_ui_start_dialog(pc,guide,1079,0,1);capture_frame(NULL);capture_frame(NULL);
    assert(native_panel()==4);
    capture_frame("guidance-dialogue-bag");
    guidance_note(true);
    assert(!strcmp(tutorial_hint,said) && tutorial_next_rect.w<=0 && !tutorial_voice_id);
    assert(SDL_fabsf(tutorial_note_rect.y+tutorial_note_rect.h-edge.y-edge.h)<1);
    assert((script_local_counter_get(guide,SAP_DIALOG,0)&255)==TUTORIAL_BAG);
    /* Below the replies, never over them. */
    assert(dialogue_view.h>0 && tutorial_note_rect.y>=dialogue_view.y+dialogue_view.h+16);
    /* The smallest window with large text: the sentence takes two rows. */
    assert(SDL_SetWindowSize(window,800,600));text_scale=150;
    capture_frame(NULL);capture_frame("guidance-dialogue-bag-800x600-150");
    assert(tutorial_note_rect.w>0 && tutorial_note_rect.x>=0 && tutorial_note_rect.x+tutorial_note_rect.w<=canvas_w);
    assert(tutorial_note_rect.y+tutorial_note_rect.h<=canvas_h);
    assert(dialogue_view.h>0 && tutorial_note_rect.y>=dialogue_view.y+dialogue_view.h+16);
    dialog_ui_end_dialog(pc,0);capture_frame(NULL);
    for(int i=0;i<30;i++){SDL_Delay(20);tig_ping();gamelib_ping();}
    guidance_frame(guide,TUTORIAL_BAG,"world-bag-800x600-150");
    assert(native_panel()==0);
    guidance_target(true);
    {
        SDL_FRect bar=bottom_bar_rect(0,0,BOTTOM_BAR_SOURCE_WIDTH,BOTTOM_BAR_SOURCE_HEIGHT);
        assert(tutorial_note_rect.w>0 && tutorial_note_rect.y+tutorial_note_rect.h<=bar.y);
        assert(tutorial_note_rect.x>=0 && tutorial_note_rect.x+tutorial_note_rect.w<=canvas_w);
    }
    assert(SDL_SetWindowSize(window,1360,768));text_scale=100;capture_frame(NULL);

    /* The options lesson is read in the pause menu and in the options it
     * sends to: first the Options button, then the way back to the game. */
    guidance_frame(guide,TUTORIAL_SERVICES,"world-services-again");
    SDL_strlcpy(said,tutorial_hint,sizeof(said));
    tutorial_camera_options_seen=false;
    mainmenu_ui_start(MM_TYPE_IN_PLAY);capture_frame(NULL);capture_frame(NULL);
    capture_frame("guidance-pause-services");
    assert(mainmenu_ui_is_active() && !strcmp(tutorial_hint,said));
    assert(tutorial_note_rect.w>0 && tutorial_note_rect.y+tutorial_note_rect.h<=canvas_h && tutorial_next_rect.w<=0);
    guidance_target(true);
    SDL_FRect options=tutorial_target_rect;
    mainmenu_ui_close(false);capture_frame(NULL);
    mainmenu_ui_window_type_set(MM_WINDOW_OPTIONS);mainmenu_ui_open();capture_frame(NULL);capture_frame(NULL);
    capture_frame("guidance-options-services");
    assert(tutorial_note_rect.w>0 && tutorial_camera_options_seen);
    /* Already on Graphics: nothing more to point at. Elsewhere, its tab. */
    guidance_target(false);
    /* The sentence hides none of the options' buttons. */
    for(int i=0;i<button_count;i++){
        SDL_FRect r=buttons[i].rect,note=tutorial_note_rect;
        assert(r.y+r.h<=note.y || r.x>=note.x+note.w || r.x+r.w<=note.x);
    }
    options_tab=1;capture_frame(NULL);capture_frame("guidance-options-other-tab");
    guidance_target(true);
    options_tab=-1;
    mainmenu_ui_close(false);capture_frame(NULL);
    mainmenu_ui_start(MM_TYPE_IN_PLAY);capture_frame(NULL);capture_frame(NULL);
    capture_frame("guidance-pause-services-seen");
    guidance_target(true);
    assert(!guidance_same(tutorial_target_rect,options));
    mainmenu_ui_close(false);capture_frame(NULL);
    /* Another game's pause menu says nothing. */
    script_local_counter_set(guide,SAP_DIALOG,0,TUTORIAL_IDLE);capture_frame(NULL);capture_frame(NULL);
    assert(!*tutorial_hint && tutorial_note_rect.w<=0);
    mainmenu_ui_start(MM_TYPE_IN_PLAY);capture_frame(NULL);capture_frame(NULL);
    assert(tutorial_note_rect.w<=0 && tutorial_target_rect.w<=0);
    mainmenu_ui_close(false);capture_frame(NULL);

    /* A click beyond the sealed walls is answered for a while. */
    guidance_frame(guide,TUTORIAL_MOVE,"world-move-again");
    assert(tutorial_sealed && !strstr(tutorial_hint,tr("La maison reste fermée","The house stays closed")));
    tutorial_sealed_said=SDL_GetTicks()+8000;
    capture_frame(NULL);capture_frame("guidance-world-sealed");
    guidance_note(false);
    assert(strstr(tutorial_hint,tr("La maison reste fermée","The house stays closed")));
    tutorial_sealed_said=0;
    guidance_frame(guide,TUTORIAL_FIGHT,"world-fight");
    assert(!tutorial_sealed);

    /* In turn-based combat: above the same bar, clear of the turn order. */
    combat_tactical_enable();combat_critter_activate_combat_mode(pc);
    combat_turn_based_whos_turn_set(pc);capture_frame(NULL);assert(tactical_active());
    guidance_frame(guide,TUTORIAL_TURN,"combat-turn");
    guidance_note(false);
    assert(SDL_fabsf(tutorial_note_rect.y+tutorial_note_rect.h-world.y-world.h)<1);
    guidance_frame(guide,TUTORIAL_LOG,"combat-log");
    guidance_note(false);guidance_target(true);
    tutorial_voice_stop();
    puts("PASS: one place for the sentence in the world, the panels, a dialogue and the menus; a halo for each lesson");
}
