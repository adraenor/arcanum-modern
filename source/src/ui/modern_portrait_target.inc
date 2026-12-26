/* Choose an opponent from the initiative bar instead of aiming in a crowd.
 * The first click selects and centers; clicking the same portrait again acts. */
static int64_t portrait_target,portrait_target_actor;
static ObjectID portrait_target_id;
static bool portrait_target_elsewhere; /* The pointer is on another valid target in the world. */

static void portrait_target_clear(void)
{
    portrait_target=portrait_target_actor=OBJ_HANDLE_NULL;portrait_target_elsewhere=false;
}

/* Bystanders and neutral fighters listed in the bar are never selected. */
static bool portrait_target_hostile(int64_t obj,int64_t actor)
{
    if(!obj || obj==actor || !obj_handle_is_valid(obj) || obj_field_int32_get(obj,OBJ_F_TYPE)!=OBJ_TYPE_NPC
        || critter_is_dead(obj) || player_is_local_pc_obj(critter_pc_leader_get(obj)) || ai_surrendered(obj,NULL))return false;
    return combat_attacks_party(obj,actor) || ai_shitlist_has(obj,player_get_local_pc_obj());
}

/* Also drops a target that hid, died, surrendered or left the screen. */
static void portrait_target_sync(void)
{
    TigRect rect;
    if(!portrait_target)return;
    if(gamepad.active || !tactical_active() || mainmenu_ui_is_active() || portrait_target_actor!=tactical_actor
        || !obj_handle_is_valid(portrait_target) || !objid_is_equal(portrait_target_id,obj_get_id(portrait_target))
        || !portrait_target_hostile(portrait_target,portrait_target_actor)
        || (!tactical_camera.moving && !health_actor_visible(portrait_target,&rect)))portrait_target_clear();
}

static bool portrait_target_selected(void)
{
    portrait_target_sync();
    return portrait_target!=OBJ_HANDLE_NULL;
}

/* The ring, the information panel and the preview all follow this answer. A
 * companion under the pointer never replaces the selected opponent, but another
 * character that a click there would act on does. */
int64_t modern_portrait_target(void)
{
    return portrait_target_selected() && (!portrait_target_elsewhere || tactical_region(mouse_x,mouse_y))
        ?portrait_target:OBJ_HANDLE_NULL;
}

static bool portrait_target_preview(ModernCombatPreview* preview)
{
    if(!portrait_target_selected())return modern_combat_preview(preview);
    portrait_target_elsewhere=false;
    if(!tactical_region(mouse_x,mouse_y)) {
        bool quoted=modern_combat_preview(preview);
        int mode=intgame_mode_get();
        if(quoted && !preview->target)return true; /* A click on the ground still moves. */
        if(mode==INTGAME_MODE_SKILL || mode==INTGAME_MODE_ITEM || (quoted && preview->target!=portrait_target)) {
            portrait_target_elsewhere=true;return quoted;
        }
    }
    return modern_combat_preview_at(preview,0,0,portrait_target);
}

/* Returns true when the click was an order on the target already selected. */
static bool portrait_target_click(int64_t obj)
{
    int64_t actor=combat_input_actor();
    int mode=intgame_mode_get();
    if(gamepad.active || native_panel() || !actor || actor!=tactical_actor || actor!=tactical_pressed_actor
        || !combat_input_ready(actor) || !portrait_target_hostile(obj,actor)
        || (mode!=INTGAME_MODE_MAIN && mode!=INTGAME_MODE_SPELL && mode!=INTGAME_MODE_SKILL && mode!=INTGAME_MODE_ITEM))return false;
    portrait_target_sync();
    if(portrait_target==obj) {
        /* Same route as a click on the character in the world. */
        TargetDescriptor target={.obj=obj,.is_loc=false};
        combat_log_engagement(actor,obj,"portrait_order");
        tactical_has_preview=false;tactical_preview_time=0;
        sub_54EA80(&target);
        return true;
    }
    portrait_target_clear();
    portrait_target=obj;portrait_target_actor=actor;portrait_target_id=obj_get_id(obj);
    combat_log_engagement(actor,obj,"portrait_select");
    return false;
}

static void draw_portrait_target(void)
{
    TigRect rect;
    if(!modern_portrait_target() || native_panel() || !health_actor_visible(portrait_target,&rect))return;
    const SDL_Color red={228,32,24,255};
    float sx=canvas_w/hrp_iso_window_width_get(),sy=canvas_h/hrp_iso_window_height_get();
    SDL_FPoint center=tactical_point(obj_field_int64_get(portrait_target,OBJ_F_LOCATION));
    center.x+=obj_field_int32_get(portrait_target,OBJ_F_OFFSET_X)*sx;
    center.y+=obj_field_int32_get(portrait_target,OBJ_F_OFFSET_Y)*sy;
    SDL_SetRenderDrawColor(renderer,red.r,red.g,red.b,red.a);
    for(int thickness=0;thickness<3;thickness++) {
        SDL_FPoint ring[49];
        for(int i=0;i<49;i++) {
            float angle=i*6.2831853f/48;
            ring[i]=(SDL_FPoint){center.x+cosf(angle)*(38*sx+thickness),center.y+sinf(angle)*(19*sy+thickness)};
        }
        SDL_RenderLines(renderer,ring,49);
    }
    pad_draw_silhouette(portrait_target,rect,sx,sy,red);
}
