/* Look through the party's inventories without closing the panel. Tab and the
 * portrait only borrow control: closing gives it back to whoever had it. */
static bool inventory_member_return;
static int64_t inventory_member_origin, inventory_member_shown;

static bool inventory_can_switch_member(const ModernInventory* inv)
{
    return inv->mode == INVEN_UI_MODE_INVENTORY && party_count > 0
        && intgame_mode_get() != INTGAME_MODE_QUANTITY && !inven_ui_drag_item_obj_get()
        && !combat_turn_based_is_active() && !combat_realtime_active();
}

/* Returns false when this is not a character's own inventory. */
static bool inventory_switch_member(bool next, bool temporary)
{
    ModernInventory inv;
    if (!modern_inventory_state(&inv) || inv.mode != INVEN_UI_MODE_INVENTORY) return false;
    if (intgame_mode_get() == INTGAME_MODE_QUANTITY || inven_ui_drag_item_obj_get()) return true;
    if (combat_turn_based_is_active() || combat_realtime_active()) return true;
    int64_t hero = player_get_local_pc_obj();
    if (!hero || !obj_handle_is_valid(hero)) return true;
    int64_t members[128];
    int count = modern_followers_get(members, 128);
    if (count <= 0) return true;
    int total = count + 1;
    int slot = 0;
    if (inv.pc != hero) {
        for (int i = 0; i < count; i++) {
            if (members[i] == inv.pc) { slot = i + 1; break; }
        }
    }
    int target_slot = slot;
    int64_t target_obj = inv.pc;
    int step_dir = next ? 1 : total - 1;
    for (int step = 1; step < total; step++) {
        int cand_slot = (slot + step * step_dir) % total;
        int64_t cand = cand_slot == 0 ? hero : members[cand_slot - 1];
        if (!cand || !obj_handle_is_valid(cand) || critter_is_dead(cand)) continue;
        if (cand_slot > 0) {
            if (!critter_is_active(cand)
                || (obj_field_int32_get(cand, OBJ_F_CRITTER_FLAGS) & (OCF_FLEEING | OCF_SPELL_FLEE | OCF_SURRENDERED))
                || ((obj_field_int32_get(cand, OBJ_F_SPELL_FLAGS) & OSF_MIND_CONTROLLED) && !critter_can_command_familiar(cand)))
                continue;
        }
        target_slot = cand_slot;
        target_obj = cand;
        break;
    }
    if (target_slot == slot || !target_obj) return true;
    int64_t prev_selected = modern_party_selected();
    int64_t prev_actor = inv.pc;
    inventory_search_focus(false);
    modern_inventory_action(0);
    bool selected_ok = modern_party_select(target_slot == 0 ? OBJ_HANDLE_NULL : target_obj);
    if (selected_ok && inven_ui_open(target_obj, OBJ_HANDLE_NULL, INVEN_UI_MODE_INVENTORY)) {
        location_origin_set(obj_field_int64_get(target_obj, OBJ_F_LOCATION));
        if (target_slot > 0) {
            int comp_rows = party_companion_rows();
            if (comp_rows > 0) party_page = (target_slot - 1) / comp_rows;
        }
        inventory_detail_object = 0;
        memset(&inventory_details, 0, sizeof(inventory_details));
        inventory_detail_scroll = 0;
        inventory_compare_scroll = 0;
        /* A gamepad switch hands over control for good. */
        if (!temporary) inventory_member_return = false;
        else if (!inventory_member_return) {
            inventory_member_return = true;
            inventory_member_origin = prev_selected;
        }
        inventory_member_shown = modern_party_selected();
        modern_pad_log("inv-member", target_slot, count);
    } else {
        modern_party_select(prev_selected);
        inven_ui_open(prev_actor, OBJ_HANDLE_NULL, INVEN_UI_MODE_INVENTORY);
    }
    return true;
}

static void inventory_member_tick(int panel)
{
    if (!inventory_member_return) return;
    if (mainmenu_ui_is_active() || combat_turn_based_is_active() || combat_realtime_active()
        || modern_party_selected() != inventory_member_shown) {
        inventory_member_return = false;
        return;
    }
    /* Using an item may close the panel to pick a target, then reopen it. */
    if (panel == 2 || intgame_mode_get() != INTGAME_MODE_MAIN) return;
    inventory_member_return = false;
    if (inventory_member_shown == inventory_member_origin || !modern_party_select(inventory_member_origin)) return;
    int64_t actor = combat_input_actor();
    if (actor) location_origin_set(obj_field_int64_get(actor, OBJ_F_LOCATION));
}
