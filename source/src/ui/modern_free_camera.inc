/* A bounded, logical-origin advance when the moving actor reaches an edge. */
static void free_camera_log(const char* event,int64_t actor, int64_t dx, int64_t dy, int width, int height,
    int64_t step_x, int64_t step_y,int frames,int duration)
{
    static Uint64 window;
    static int count;
    Uint64 now=SDL_GetTicks();
    if(now-window>=1000){window=now;count=0;}
    if(count++>=20)return;
    int saved_errno=errno;
    FILE* log=fopen("ArcanumModern/free-camera.log","ab+");
    if(log){
        fseek(log,0,SEEK_END);
        if(ftell(log)>=1024*1024){
            fclose(log);log=NULL;
            if(remove("ArcanumModern/free-camera.previous.log")==0 || errno==ENOENT)
                if(rename("ArcanumModern/free-camera.log","ArcanumModern/free-camera.previous.log")==0)
                    log=fopen("ArcanumModern/free-camera.log","ab");
        }
        if(log){
            int64_t after_x,after_y;
            after_x=after_y=0;
            if(obj_handle_is_valid(actor)){
                location_calc_dist_from_screen_center(obj_field_int64_get(actor,OBJ_F_LOCATION),&after_x,&after_y);
                after_x-=obj_field_int32_get(actor,OBJ_F_OFFSET_X);
                after_y-=obj_field_int32_get(actor,OBJ_F_OFFSET_Y);
            }
            fprintf(log,"ticks_ms=%llu event=%s actor=%llu viewport=%dx%d before=%lld,%lld shift=%lld,%lld after=%lld,%lld frames=%d duration_ms=%d\n",
                (unsigned long long)now,event,(unsigned long long)actor,width,height,
                (long long)dx,(long long)dy,(long long)step_x,(long long)step_y,(long long)after_x,(long long)after_y,frames,duration);
            fclose(log);
        }
    }
    errno=saved_errno;
}


static bool free_camera_context_eligible(void)
{
    return !follow_camera && world_zoom_allowed() && !menu_suspended
        && !slide_ui_is_active() && !tactical_active();
}

static bool free_camera_eligible(int64_t actor)
{
    return free_camera_context_eligible() && actor && obj_handle_is_valid(actor)
        && actor == follow_control_actor();
}


#ifndef FREE_CAMERA_ADVANCE_MS
#define FREE_CAMERA_ADVANCE_MS 250
#endif

/* Only the free camera owns this motion. It remembers the *actual* origin,
 * not the requested step, so a failed scroll is not a manual override. */
static struct {
    bool observed, held, moving;
    int64_t actor, last_x, last_y, start_x, start_y, end_x, end_y;
    int width, height, frames;
    int64_t before_x, before_y;
    Uint64 started;
} free_camera_motion;

static void free_camera_finish(const char* event)
{
    if (!free_camera_motion.moving) return;
    free_camera_motion.moving = false;
    Uint64 elapsed = SDL_GetTicks() - free_camera_motion.started;
    free_camera_log(event, free_camera_motion.actor, free_camera_motion.before_x,
        free_camera_motion.before_y, free_camera_motion.width, free_camera_motion.height,
        free_camera_motion.end_x - free_camera_motion.start_x,
        free_camera_motion.end_y - free_camera_motion.start_y,
        free_camera_motion.frames, elapsed > INT_MAX ? INT_MAX : (int)elapsed);
}

static void free_camera_cancel(void)
{
    free_camera_finish("glide_cancelled");
}

static void free_camera_observe(int64_t actor, int width, int height)
{
    int64_t x, y;
    location_origin_get(&x, &y);
    if (!free_camera_motion.observed || free_camera_motion.actor != actor) {
        free_camera_cancel();
        free_camera_motion.observed = true;
        free_camera_motion.held = false;
        free_camera_motion.actor = actor;
    } else if (free_camera_motion.width != width || free_camera_motion.height != height) {
        free_camera_cancel();
    } else if (x != free_camera_motion.last_x || y != free_camera_motion.last_y) {
        free_camera_cancel();
        free_camera_motion.held = true;
    }
    free_camera_motion.last_x = x;
    free_camera_motion.last_y = y;
    free_camera_motion.width = width;
    free_camera_motion.height = height;
}

static void free_camera_distance(int64_t actor, int64_t* dx, int64_t* dy)
{
    location_calc_dist_from_screen_center(obj_field_int64_get(actor, OBJ_F_LOCATION), dx, dy);
    *dx -= obj_field_int32_get(actor, OBJ_F_OFFSET_X);
    *dy -= obj_field_int32_get(actor, OBJ_F_OFFSET_Y);
}

static bool free_camera_inside(int64_t dx, int64_t dy, int width, int height)
{
    return llabs(dx) <= (int64_t)width * 35 / 100
        && llabs(dy) <= (int64_t)height * 30 / 100;
}

static bool free_camera_hold(int64_t dx, int64_t dy, int width, int height)
{
    if (free_camera_inside(dx, dy, width, height)) free_camera_motion.held = false;
    return free_camera_motion.held;
}

static bool free_camera_move(int64_t x, int64_t y)
{
    int64_t dx = x - free_camera_motion.last_x;
    int64_t dy = y - free_camera_motion.last_y;
    if (dx || dy) {
        if (llabs(dx) < free_camera_motion.width && llabs(dy) < free_camera_motion.height) {
            scroll_by(dx, dy);
        } else {
            location_origin_scroll(dx, dy);
            iso_invalidate_rect(NULL);
        }
        int64_t actual_x, actual_y;
        location_origin_get(&actual_x, &actual_y);
        if (actual_x != free_camera_motion.last_x || actual_y != free_camera_motion.last_y)
            free_camera_motion.frames++;
        free_camera_motion.last_x = actual_x;
        free_camera_motion.last_y = actual_y;
    }
    return free_camera_motion.last_x == x && free_camera_motion.last_y == y;
}

void modern_free_camera_keep_visible(int64_t actor)
{
    if (!free_camera_eligible(actor)) {
        if (!free_camera_context_eligible()) free_camera_cancel();
        return;
    }
    int width = hrp_iso_window_width_get(), height = hrp_iso_window_height_get();
    if (width <= 0 || height <= 0) {
        free_camera_cancel();
        return;
    }
    free_camera_observe(actor, width, height);
    int64_t dx, dy;
    free_camera_distance(actor, &dx, &dy);
    if (free_camera_hold(dx, dy, width, height)) return;
    /* Use the same virtual position as the old instantaneous advance. */
    if (free_camera_motion.moving) {
        dx -= free_camera_motion.end_x - free_camera_motion.last_x;
        dy -= free_camera_motion.end_y - free_camera_motion.last_y;
    }
    if (free_camera_inside(dx, dy, width, height)) return;
    /* Compute the next endpoint from the virtual camera, then validate the
     * actual translation without touching an existing glide on refusal. */
    int64_t shift_x = dx > width / 10 ? dx + width / 5 : dx < -width / 10 ? dx - width / 5 : 0;
    int64_t shift_y = dy > height / 10 ? dy + height * 15 / 100 : dy < -height / 10 ? dy - height * 15 / 100 : 0;
    int64_t end_x = (free_camera_motion.moving ? free_camera_motion.end_x : free_camera_motion.last_x) + shift_x;
    int64_t end_y = (free_camera_motion.moving ? free_camera_motion.end_y : free_camera_motion.last_y) + shift_y;
    int64_t actual_dx = end_x - free_camera_motion.last_x;
    int64_t actual_dy = end_y - free_camera_motion.last_y;
    if (!location_origin_can_scroll(actual_dx, actual_dy)) {
        free_camera_log("refused", actor, dx, dy, width, height, actual_dx, actual_dy, 0, 0);
        return;
    }
    free_camera_finish("glide_retargeted");
    free_camera_motion.frames = 0;
    free_camera_motion.start_x = free_camera_motion.last_x;
    free_camera_motion.start_y = free_camera_motion.last_y;
    free_camera_motion.end_x = end_x;
    free_camera_motion.end_y = end_y;
    if (FREE_CAMERA_ADVANCE_MS == 0 || llabs(actual_dx) >= width || llabs(actual_dy) >= height) {
        free_camera_move(end_x, end_y);
        free_camera_log("jump", actor, dx, dy, width, height, actual_dx, actual_dy, 1, 0);
        return;
    }
    free_camera_motion.before_x = dx;
    free_camera_motion.before_y = dy;
    free_camera_motion.started = SDL_GetTicks();
    free_camera_motion.moving = true;
}

void modern_free_camera_tick(void)
{
    if (!free_camera_context_eligible()) {
        free_camera_cancel();
        return;
    }
    int64_t actor = follow_control_actor();
    if (!free_camera_eligible(actor)) {
        free_camera_cancel();
        if (!actor || actor != free_camera_motion.actor || !obj_handle_is_valid(actor)) {
            free_camera_motion.observed = false;
            free_camera_motion.held = false;
        }
        return;
    }
    int width = hrp_iso_window_width_get(), height = hrp_iso_window_height_get();
    if (width <= 0 || height <= 0) {
        free_camera_cancel();
        return;
    }
    free_camera_observe(actor, width, height);
    int64_t dx, dy;
    free_camera_distance(actor, &dx, &dy);
    if (free_camera_hold(dx, dy, width, height) || !free_camera_motion.moving) return;
    Uint64 elapsed = SDL_GetTicks() - free_camera_motion.started;
    // The zero-duration build completes in keep_visible, never here.
    double duration = FREE_CAMERA_ADVANCE_MS;
    double t = duration <= 0 || elapsed >= duration ? 1.0 : elapsed / duration;
    double eased = t * t * (3.0 - 2.0 * t);
    int64_t x = free_camera_motion.start_x + (int64_t)llround((free_camera_motion.end_x - free_camera_motion.start_x) * eased);
    int64_t y = free_camera_motion.start_y + (int64_t)llround((free_camera_motion.end_y - free_camera_motion.start_y) * eased);
    if (!free_camera_move(x, y)) {
        // The original endpoint was admitted as one move, even if a shorter
        // intermediate step was refused by the map bounds.
        free_camera_move(free_camera_motion.end_x, free_camera_motion.end_y);
        t = 1.0;
    }
    if (t >= 1.0) {
        free_camera_finish("glide");
    }
}
