#include "game/scroll.h"

#include <string.h>

#include "ui/follower_ui.h"

#include "game/gamelib.h"
#include "game/gsound.h"
#include "game/location.h"
#include "game/name.h"
#include "game/object.h"
#include "game/player.h"
#include "game/stat.h"
#include "game/tc.h"
#include "game/ui.h"

#define SCROLL_DIAG_X 4
#define SCROLL_DIAG_Y 2

// Even panning: a pass counts for at most this long, and a longer gap than the
// idle limit is a new pan rather than a slow pass.
#define SCROLL_EVEN_FIRST_NS ((Uint64)SDL_NS_PER_SECOND / 60)
#define SCROLL_EVEN_PASS_MAX_NS ((Uint64)50 * SDL_NS_PER_MS)
#define SCROLL_EVEN_IDLE_NS ((Uint64)250 * SDL_NS_PER_MS)
#define SCROLL_EVEN_RATE_MAX 1000

// Even panning at the perception limit follows the mean position of the actor
// over this time, because walking poses are uneven. A longer jump is not a walk.
// The engine never makes a pose shorter than 30 ms, so the poses kept suffice.
#define SCROLL_ANCHOR_JUMP 48
#define SCROLL_ANCHOR_MEAN_NS ((Uint64)300 * SDL_NS_PER_MS)
#define SCROLL_ANCHOR_POSES 16

static void scroll_origin_changed(int64_t loc);
static void scroll_speed_changed(void);
static bool scroll_cursor_art_set(tig_art_id_t art_id);

/**
 * The minimum time (in milliseconds) between scroll updates.
 *
 * 0x59F050
 */
static unsigned int scroll_fps = 1000;

/**
 * The configured number of scroll updates per second.
 */
static int scroll_rate = 1;

/**
 * State of an even pan in progress. The remainder is the part of a pixel not
 * yet scrolled, in units of 1 / (100 * SDL_NS_PER_SECOND).
 */
static struct {
    bool active;
    int direction;
    unsigned int ping_time;
    Uint64 time;
    Uint64 remainder;
} scroll_even;

/**
 * The actor the perception limit of an even pan is measured from, with the
 * latest poses in world pixels, newest last, and the times each axis last had
 * room to move.
 */
static struct {
    int64_t actor;
    int direction;
    Uint64 time;
    int count;
    struct {
        Uint64 time;
        int64_t x;
        int64_t y;
    } poses[SCROLL_ANCHOR_POSES];
    Uint64 moved_x;
    Uint64 moved_y;
} scroll_anchor;

/**
 * A copy of initialization info.
 *
 * 0x5D1168
 */
static GameInitInfo scroll_init_info;

/**
 * The current scrolling center location.
 *
 * 0x5D1180
 */
static int64_t scroll_center;

/**
 * Scroll speed.
 *
 * 0x5D1188
 */
static ScrollSpeed scroll_speed;

/**
 * Parent window bounds.
 *
 * 0x5D1190
 */
static TigRect scroll_iso_content_rect;

/**
 * Vertical scroll speed (in pixels per update).
 *
 * 0x5D11A0
 */
static int scroll_speed_y;

/**
 * Horizontal scroll speed (in pixels per update).
 *
 * 0x5D11A4
 */
static int scroll_speed_x;

/**
 * Editor view options.
 *
 * 0x5D11A8
 */
static ViewOptions scroll_view_options;

/**
 * Last known listener location for sound positioning.
 *
 * 0x5D11B8
 */
static int64_t scroll_origin;

/**
 * Flag indicating if scrolling is active.
 *
 * 0x5D11C0
 */
static bool is_scrolling;

/**
 * The maximum scroll distance from the scroll center.
 *
 * See `scroll_distance_set` for actual meaning.
 *
 * 0x5D11C4
 */
static int scroll_distance;

/**
 * Custom scroll function callback.
 *
 * 0x5D11C8
 */
static ScrollFunc scroll_func;

/**
 * Called when the game is initialized.
 *
 * 0x40DF50
 */
bool scroll_init(GameInitInfo* init_info)
{
    TigWindowData window_data;

    if (tig_window_data(init_info->iso_window_handle, &window_data) != TIG_OK) {
        return false;
    }

    scroll_iso_content_rect.width = window_data.rect.width;
    scroll_iso_content_rect.height = window_data.rect.height;
    scroll_iso_content_rect.y = 0;
    scroll_iso_content_rect.x = 0;

    // Keep a copy of initialization info for later use. All props are being
    // used, so there is no point splitting it into individual variables.
    scroll_init_info = *init_info;

    scroll_view_options.type = VIEW_TYPE_ISOMETRIC;

    // Set the default scroll speed.
    scroll_speed = SCROLL_SPEED_NORMAL;
    scroll_speed_changed();

    location_origin_significant_change_callback_set(scroll_origin_changed);

    return true;
}

/**
 * Called when the game shuts down.
 *
 * 0x40E000
 */
void scroll_exit(void)
{
}

/**
 * Called when the game is being reset.
 *
 * 0x40E010
 */
void scroll_reset(void)
{
    scroll_func = NULL;
    scroll_even.active = false;
}

/**
 * Called when the window size has changed.
 *
 * 0x40E020
 */
void scroll_resize(GameResizeInfo* resize_info)
{
    scroll_iso_content_rect = resize_info->content_rect;
    scroll_init_info.iso_window_handle = resize_info->window_handle;
}

/**
 * Called when view settings have changed.
 *
 * 0x40E060
 */
void scroll_update_view(ViewOptions* view_options)
{
    scroll_view_options = *view_options;
    scroll_speed_changed();
}

/**
 * Sets the scroll speed.
 *
 * 0x40E080
 */
void scroll_speed_set(ScrollSpeed value)
{
    scroll_speed = value;
    scroll_speed_changed();
}

/**
 * Retrieves the scroll speed.
 *
 * 0x40E090
 */
ScrollSpeed scroll_speed_get(void)
{
    return scroll_speed;
}

/**
 * Checks that a step along one axis ends inside the limit, or at least does not
 * move further out of it.
 */
static bool scroll_axis_allows(int offset, int step, int limit)
{
    int next = abs(offset - step);
    return next < limit || next <= abs(offset);
}

/**
 * Scroll by a step enlarged to the chosen speed. Fall back to the plain step
 * at the perception limit or map edge so the camera reaches the same extent.
 */
static void scroll_by_scaled(int dx, int dy, int fast_dx, int fast_dy, int offset_x, int offset_y, int distance)
{
    if ((fast_dx != dx || fast_dy != dy)
        && (distance == 0
            || (scroll_axis_allows(offset_x, fast_dx, 80 * distance)
                && scroll_axis_allows(offset_y, fast_dy, 40 * distance)))) {
        int64_t old_x;
        int64_t old_y;
        int64_t new_x;
        int64_t new_y;

        location_origin_get(&old_x, &old_y);
        scroll_by(fast_dx, fast_dy);
        location_origin_get(&new_x, &new_y);
        if (new_x != old_x || new_y != old_y) {
            return;
        }
    }

    scroll_by(dx, dy);
}

/**
 * Replace a native step by the distance due since the previous main loop pass.
 *
 * The speed is the native step times the configured rate, whatever the display
 * refresh rate. Only whole pixels are scrolled and the remainder is carried.
 *
 * Returns `false` if there is nothing to scroll in this pass.
 */
static bool scroll_even_step(int direction, int percent, int* dx, int* dy, int* fast_dx, int* fast_dy)
{
    const Uint64 unit = 100 * (Uint64)SDL_NS_PER_SECOND;
    Uint64 now;
    Uint64 elapsed;
    int step;
    int fast;

    // Held keys are handled once per message and the pointer once more after
    // them. The first request owns the pass, so the two never add up.
    if (scroll_even.active && scroll_even.ping_time == gamelib_ping_time) {
        return false;
    }

    // Diagonal steps follow the vertical distance to keep their exact slope.
    step = abs(*dy != 0 ? *dy : *dx);
    if (step == 0) {
        return false;
    }

    now = SDL_GetTicksNS();
    elapsed = now - scroll_even.time;
    if (!scroll_even.active || scroll_even.direction != direction || elapsed > SCROLL_EVEN_IDLE_NS) {
        elapsed = SCROLL_EVEN_FIRST_NS;
        scroll_even.remainder = unit / 2;
    }

    scroll_even.active = true;
    scroll_even.direction = direction;
    scroll_even.ping_time = gamelib_ping_time;
    scroll_even.time = now;

    scroll_even.remainder += SDL_min(elapsed, SCROLL_EVEN_PASS_MAX_NS)
        * (Uint64)(step * percent) * (Uint64)SDL_min(scroll_rate, SCROLL_EVEN_RATE_MAX);
    fast = (int)(scroll_even.remainder / unit);
    scroll_even.remainder %= unit;
    if (fast == 0) {
        return false;
    }

    *fast_dx = fast * *dx / step;
    *fast_dy = fast * *dy / step;
    fast = fast * 100 / percent;
    *dx = fast * *dx / step;
    *dy = fast * *dy / step;
    return true;
}

/**
 * The distance from the actor to the center of the view: from the exact
 * position and from the mean one.
 */
typedef struct {
    int x;
    int y;
    int mean_x;
    int mean_y;
} ScrollAnchorOffset;

/**
 * Divide the time-weighted sum of positions, rounding down on both sides of 0.
 */
static int64_t scroll_anchor_mean(int64_t sum)
{
    const int64_t window = (int64_t)SCROLL_ANCHOR_MEAN_NS;
    return sum / window - (sum % window < 0 ? 1 : 0);
}

/**
 * Follow the actor who limits the pan. Called in every pass of an even pan.
 */
static void scroll_anchor_update(int direction, ScrollAnchorOffset* offset)
{
    Uint64 now = SDL_GetTicksNS();
    int64_t actor = modern_party_selected();
    int64_t origin_x;
    int64_t origin_y;
    int64_t x;
    int64_t y;
    int64_t sum_x = 0;
    int64_t sum_y = 0;
    Uint64 covered = 0;
    bool idle;
    int last;

    if (actor == OBJ_HANDLE_NULL) {
        actor = player_get_local_pc_obj();
    }

    location_origin_get(&origin_x, &origin_y);
    location_xy(obj_field_int64_get(actor, OBJ_F_LOCATION), &x, &y);
    x += 40 + obj_field_int32_get(actor, OBJ_F_OFFSET_X) - origin_x;
    y += 20 + obj_field_int32_get(actor, OBJ_F_OFFSET_Y) - origin_y;

    idle = scroll_anchor.count == 0 || now - scroll_anchor.time > SCROLL_EVEN_IDLE_NS;
    last = scroll_anchor.count - 1;
    if (idle
        || scroll_anchor.actor != actor
        || llabs(x - scroll_anchor.poses[last].x) > SCROLL_ANCHOR_JUMP
        || llabs(y - scroll_anchor.poses[last].y) > SCROLL_ANCHOR_JUMP) {
        scroll_anchor.count = 0;
    }

    if (idle || scroll_anchor.direction != direction) {
        scroll_anchor.moved_x = now;
        scroll_anchor.moved_y = now;
    }

    scroll_anchor.actor = actor;
    scroll_anchor.direction = direction;
    scroll_anchor.time = now;

    last = scroll_anchor.count - 1;
    if (last < 0 || x != scroll_anchor.poses[last].x || y != scroll_anchor.poses[last].y) {
        if (scroll_anchor.count == SCROLL_ANCHOR_POSES) {
            memmove(scroll_anchor.poses, scroll_anchor.poses + 1, sizeof(scroll_anchor.poses) - sizeof(scroll_anchor.poses[0]));
            scroll_anchor.count--;
        }
        last = scroll_anchor.count++;
        scroll_anchor.poses[last].time = now;
        scroll_anchor.poses[last].x = x;
        scroll_anchor.poses[last].y = y;
    }

    // Weigh each pose by the time it was held, back from now. The oldest pose
    // stands for everything before it.
    for (int index = last; index >= 0 && covered < SCROLL_ANCHOR_MEAN_NS; index--) {
        Uint64 until = index == 0 ? SCROLL_ANCHOR_MEAN_NS : SDL_min(now - scroll_anchor.poses[index].time, SCROLL_ANCHOR_MEAN_NS);

        sum_x += scroll_anchor.poses[index].x * (int64_t)(until - covered);
        sum_y += scroll_anchor.poses[index].y * (int64_t)(until - covered);
        covered = until;
    }

    origin_x = scroll_iso_content_rect.width / 2 - origin_x;
    origin_y = scroll_iso_content_rect.height / 2 - origin_y;
    offset->x = (int)(origin_x - x);
    offset->y = (int)(origin_y - y);
    offset->mean_x = (int)(origin_x - scroll_anchor_mean(sum_x));
    offset->mean_y = (int)(origin_y - scroll_anchor_mean(sum_y));
}

/**
 * Shorten a step along one axis to the room left inside the limit, both from
 * the exact and from the mean position. The room is never negative: a view left
 * outside the limit is not pulled back.
 */
static int scroll_axis_shorten(int offset, int mean, int step, int limit)
{
    int out = step > 0 ? -SDL_min(offset, mean) : SDL_max(offset, mean);
    int room = SDL_max(limit - 1 - out, 0);

    return SDL_clamp(step, -room, room);
}

/**
 * Apply the perception limit to a step of an even pan.
 *
 * What does not fit is dropped. An axis counts as blocked, and leaves the
 * direction shown by the cursor, only after it had no room for a while.
 *
 * Returns `false` if every axis of the pan is blocked.
 */
static bool scroll_even_limit(int* direction, const ScrollAnchorOffset* offset, int distance, int* dx, int* dy, int* fast_dx, int* fast_dy)
{
    bool has_x = *fast_dx != 0;
    bool has_y = *fast_dy != 0;
    bool open_x;
    bool open_y;

    *dx = scroll_axis_shorten(offset->x, offset->mean_x, *dx, 80 * distance);
    *dy = scroll_axis_shorten(offset->y, offset->mean_y, *dy, 40 * distance);
    *fast_dx = scroll_axis_shorten(offset->x, offset->mean_x, *fast_dx, 80 * distance);
    *fast_dy = scroll_axis_shorten(offset->y, offset->mean_y, *fast_dy, 40 * distance);

    if (*fast_dx != 0) {
        scroll_anchor.moved_x = scroll_anchor.time;
    }
    if (*fast_dy != 0) {
        scroll_anchor.moved_y = scroll_anchor.time;
    }

    open_x = has_x && scroll_anchor.time - scroll_anchor.moved_x < SCROLL_EVEN_IDLE_NS;
    open_y = has_y && scroll_anchor.time - scroll_anchor.moved_y < SCROLL_EVEN_IDLE_NS;
    if (!open_x && !open_y) {
        return false;
    }

    if (has_x && !open_x) {
        *direction = *direction == SCROLL_DIRECTION_UP_RIGHT || *direction == SCROLL_DIRECTION_UP_LEFT
            ? SCROLL_DIRECTION_UP
            : SCROLL_DIRECTION_DOWN;
    } else if (has_y && !open_y) {
        *direction = *direction == SCROLL_DIRECTION_UP_RIGHT || *direction == SCROLL_DIRECTION_DOWN_RIGHT
            ? SCROLL_DIRECTION_RIGHT
            : SCROLL_DIRECTION_LEFT;
    }
    return true;
}

// 0x40E0A0
static void scroll_start_scaled(int direction, int percent)
{
    // 0x5D117C
    static unsigned int scroll_ping_time;

    int dx;
    int dy;
    int fast_dx;
    int fast_dy;
    bool even;
    tig_art_id_t art_id;
    TigArtFrameData art_frame_data;
    int distance;
    int64_t center_x;
    int64_t center_y;
    int viewport_center_x;
    int viewport_center_y;
    int hor;
    int vert;
    int offset_x;
    int offset_y;
    ScrollAnchorOffset anchor = { 0 };
    bool blocked;
    int64_t viewport_center_loc;
    int rot;

    // Custom scroll functions count native steps.
    even = scroll_func == NULL && scroll_even_get();

    // In non-editor mode, enforce scroll rate limit.
    if (!scroll_init_info.editor && !even) {
        if ((unsigned int)tig_timer_between(scroll_ping_time, gamelib_ping_time) < scroll_fps) {
            return;
        }

        scroll_ping_time = gamelib_ping_time;
    }

    // Delegate to custom scroll function if set.
    if (scroll_func != NULL) {
        scroll_func(direction);
        return;
    }

    dx = 0;
    dy = 0;

    // Calculate scroll deltas based on direction.
    switch (direction) {
    case SCROLL_DIRECTION_UP:
        dy = scroll_speed_y;
        break;
    case SCROLL_DIRECTION_UP_RIGHT:
        dx = -(scroll_speed_x + SCROLL_DIAG_X);
        dy = scroll_speed_y + SCROLL_DIAG_Y;
        break;
    case SCROLL_DIRECTION_RIGHT:
        dx = -scroll_speed_x;
        break;
    case SCROLL_DIRECTION_DOWN_RIGHT:
        dx = -(scroll_speed_x + SCROLL_DIAG_X);
        dy = -(scroll_speed_y + SCROLL_DIAG_Y);
        break;
    case SCROLL_DIRECTION_DOWN:
        dy = -scroll_speed_y;
        break;
    case SCROLL_DIRECTION_DOWN_LEFT:
        dx = scroll_speed_x + SCROLL_DIAG_X;
        dy = -(scroll_speed_y + SCROLL_DIAG_Y);
        break;
    case SCROLL_DIRECTION_LEFT:
        dx = scroll_speed_x;
        break;
    case SCROLL_DIRECTION_UP_LEFT:
        dx = scroll_speed_x + SCROLL_DIAG_X;
        dy = scroll_speed_y + SCROLL_DIAG_Y;
        break;
    default:
        break;
    }

    // In editor mode, perform the scroll immediately.
    if (scroll_init_info.editor) {
        scroll_by(dx, dy);
        return;
    }

    // Begin continuous scrolling.
    is_scrolling = true;

    fast_dx = dx * percent / 100;
    fast_dy = dy * percent / 100;
    if (even && scroll_distance_get() != 0 && !(scroll_even.active && scroll_even.ping_time == gamelib_ping_time)) {
        // Also in passes without a step, so that no pose is seen late.
        scroll_anchor_update(direction, &anchor);
    }
    if (even && !scroll_even_step(direction, percent, &dx, &dy, &fast_dx, &fast_dy)) {
        return;
    }

    // Retrieve the effective scroll distance.
    distance = scroll_distance_get();
    if (distance == 0) {
        // No distance limit.
        tig_art_interface_id_create(direction + 679, 0, 0, 0, &art_id);
        scroll_cursor_art_set(art_id);
        scroll_by_scaled(dx, dy, fast_dx, fast_dy, 0, 0, 0);
        return;
    }

    // Manual control uses the companion as the perception-limited camera anchor.
    int64_t selected=modern_party_selected();
    int64_t center=selected ? obj_field_int64_get(selected,OBJ_F_LOCATION) : scroll_center;
    location_xy(center, &center_x, &center_y);
    center_x += 40;
    center_y += 20;

    // Calculate viewport center.
    viewport_center_x = scroll_iso_content_rect.width / 2;
    viewport_center_y = scroll_iso_content_rect.height / 2;

    // Calculate horizontal and vertical distance (in pixels) from the scroll
    // center.
    hor = abs(viewport_center_x - dx - (int)center_x);
    vert = abs(viewport_center_y - dy - (int)center_y);

    offset_x = viewport_center_x - (int)center_x;
    offset_y = viewport_center_y - (int)center_y;

    if (even) {
        // Both positions of the actor and the step about to be made.
        offset_x = anchor.x;
        offset_y = anchor.y;
        hor = SDL_max(abs(anchor.x - fast_dx), abs(anchor.mean_x - fast_dx));
        vert = SDL_max(abs(anchor.y - fast_dy), abs(anchor.mean_y - fast_dy));
    }

    // Check if scrolling is within perception-based limits.
    if (hor < 80 * distance && vert < 40 * distance) {
        scroll_anchor.moved_x = scroll_anchor.moved_y = scroll_anchor.time;
        tig_art_interface_id_create(direction + 679, 0, 0, 0, &art_id);
        scroll_cursor_art_set(art_id);
        scroll_by_scaled(dx, dy, fast_dx, fast_dy, offset_x, offset_y, distance);
        return;
    }

    location_at(viewport_center_x, viewport_center_y, &viewport_center_loc);

    rot = location_rot(viewport_center_loc, center);
    if (rot == (direction - 1) % 8
        || rot == (direction + 1) % 8
        || rot == direction) {
        scroll_anchor.moved_x = scroll_anchor.moved_y = scroll_anchor.time;
        tig_art_interface_id_create(direction + 679, 0, 0, 0, &art_id);
        scroll_cursor_art_set(art_id);
        scroll_by_scaled(dx, dy, fast_dx, fast_dy, offset_x, offset_y, distance);
        return;
    }

    blocked = false;

    if (even) {
        blocked = !scroll_even_limit(&direction, &anchor, distance, &dx, &dy, &fast_dx, &fast_dy);
        if (!blocked) {
            tig_art_interface_id_create(direction + 679, 0, 0, 0, &art_id);
            scroll_cursor_art_set(art_id);
            if (fast_dx != 0 || fast_dy != 0) {
                // The limit is already applied; only the map edge is left.
                scroll_by_scaled(dx, dy, fast_dx, fast_dy, 0, 0, 0);
            }
            return;
        }
        hor = vert = 0;
    }

    // Adjust direction if horizontal distance exceeds scroll distance limit.
    if (hor >= 80 * distance) {
        switch (direction) {
        case SCROLL_DIRECTION_UP_RIGHT:
            direction = SCROLL_DIRECTION_UP;
            dx = fast_dx = 0;
            break;
        case SCROLL_DIRECTION_RIGHT:
        case SCROLL_DIRECTION_LEFT:
            blocked = true;
            break;
        case SCROLL_DIRECTION_DOWN_RIGHT:
            direction = SCROLL_DIRECTION_DOWN;
            dx = fast_dx = 0;
            break;
        case SCROLL_DIRECTION_DOWN_LEFT:
            direction = SCROLL_DIRECTION_DOWN;
            dx = fast_dx = 0;
            break;
        case SCROLL_DIRECTION_UP_LEFT:
            direction = SCROLL_DIRECTION_UP;
            dx = fast_dx = 0;
            break;
        }
    }

    // Adjust direction if vertical distance exceeds scroll distance limit.
    if (vert >= 40 * distance) {
        switch (direction) {
        case SCROLL_DIRECTION_UP:
        case SCROLL_DIRECTION_DOWN:
            blocked = true;
            break;
        case SCROLL_DIRECTION_UP_RIGHT:
            direction = SCROLL_DIRECTION_RIGHT;
            dy = fast_dy = 0;
            break;
        case SCROLL_DIRECTION_DOWN_RIGHT:
            direction = SCROLL_DIRECTION_RIGHT;
            dy = fast_dy = 0;
            break;
        case SCROLL_DIRECTION_DOWN_LEFT:
            direction = SCROLL_DIRECTION_LEFT;
            dy = fast_dy = 0;
            break;
        case SCROLL_DIRECTION_UP_LEFT:
            direction = SCROLL_DIRECTION_LEFT;
            dy = fast_dy = 0;
            break;
        }
    }

    // Perform scroll unless blocked.
    if (!blocked) {
        tig_art_interface_id_create(direction + 679, 0, 0, 0, &art_id);
        scroll_cursor_art_set(art_id);
        scroll_by_scaled(dx, dy, fast_dx, fast_dy, offset_x, offset_y, distance);
        return;
    }

    // Scrolling is blocked. Update the mouse cursor and set appropriate offsets
    // so it appears sticked to the relevant edge.
    tig_art_interface_id_create(678, 0, 0, 0, &art_id);
    if (scroll_cursor_art_set(art_id)
        && tig_art_frame_data(art_id, &art_frame_data) == TIG_OK) {
        switch (direction) {
        case SCROLL_DIRECTION_UP:
            tig_mouse_cursor_set_offset(art_frame_data.width / 2, 0);
            break;
        case SCROLL_DIRECTION_UP_RIGHT:
            tig_mouse_cursor_set_offset(art_frame_data.width - 1, 0);
            break;
        case SCROLL_DIRECTION_RIGHT:
            tig_mouse_cursor_set_offset(art_frame_data.width - 1, art_frame_data.height / 2);
            break;
        case SCROLL_DIRECTION_DOWN_RIGHT:
            tig_mouse_cursor_set_offset(art_frame_data.width - 1, art_frame_data.height - 1);
            break;
        case SCROLL_DIRECTION_DOWN:
            tig_mouse_cursor_set_offset(art_frame_data.width / 2, art_frame_data.height - 1);
            break;
        case SCROLL_DIRECTION_DOWN_LEFT:
            tig_mouse_cursor_set_offset(art_frame_data.width / 2, art_frame_data.height - 1);
            break;
        case SCROLL_DIRECTION_LEFT:
            tig_mouse_cursor_set_offset(0, art_frame_data.height / 2);
            break;
        case SCROLL_DIRECTION_UP_LEFT:
            tig_mouse_cursor_set_offset(0, 0);
            break;
        }
    }
}

void scroll_start(int direction)
{
    scroll_start_scaled(direction, SCROLL_EDGE_SPEED_DEFAULT);
}

/**
 * Start scrolling because the pointer is at a screen edge.
 */
void scroll_start_edge(int direction)
{
    scroll_start_scaled(direction, scroll_edge_speed_get());
}

/**
 * Retrieve the native-speed percentage, defaulting to 100 if unset.
 * Registering the setting would write the default as a player choice.
 */
int scroll_edge_speed_get(void)
{
    int value = settings_get_value(&settings, SCROLL_EDGE_SPEED_KEY);
    if (value == 0) {
        return SCROLL_EDGE_SPEED_DEFAULT;
    }
    return SDL_clamp(value, SCROLL_EDGE_SPEED_MIN, SCROLL_EDGE_SPEED_MAX);
}

/**
 * Whether manual panning follows elapsed time instead of fixed steps. Off
 * unless the setting is present.
 */
bool scroll_even_get(void)
{
    return settings_get_value(&settings, SCROLL_EVEN_KEY) == 1;
}

/**
 * Ends scrolling and resets the cursor.
 *
 * 0x40E610
 */
void scroll_stop(void)
{
    // The pointer handler also stops scrolling in passes where a held key has
    // just scrolled. Only a pass without any scrolling ends an even pan.
    if (scroll_even.ping_time != gamelib_ping_time) {
        scroll_even.active = false;
    }

    if (is_scrolling) {
        ui_refresh_cursor();
        is_scrolling = false;
    }
}

/**
 * Scrolls the game view by the specified offsets.
 *
 * 0x40E630
 */
void scroll_by(int64_t dx, int64_t dy)
{
    int64_t old_origin_x;
    int64_t old_origin_y;
    int64_t new_origin_x;
    int64_t new_origin_y;
    TigRect rect;

    // Redraw the view to prepare for scrolling.
    scroll_init_info.draw_func();

    // Update the view origin and check for actual movement.
    location_origin_get(&old_origin_x, &old_origin_y);
    location_origin_scroll(dx, dy);
    location_origin_get(&new_origin_x, &new_origin_y);

    // Exit if no actual movement occurred (at map edges).
    if (old_origin_x == new_origin_x && old_origin_y == new_origin_y) {
        return;
    }

    // Calculate effective scroll offsets.
    dx = new_origin_x - old_origin_x;
    dy = new_origin_y - old_origin_y;

    // Scroll the window content.
    tig_window_scroll(scroll_init_info.iso_window_handle, (int)dx, (int)dy);

    // Invalidate newly revealed areas (horizontal scroll).
    if (dx > 0) {
        rect = scroll_iso_content_rect;
        rect.width = (int)dx;
        scroll_init_info.invalidate_rect_func(&rect);
    } else if (dx < 0) {
        rect = scroll_iso_content_rect;
        rect.x = rect.width + (int)dx;
        rect.width = -((int)dx);
        scroll_init_info.invalidate_rect_func(&rect);
    }

    // Force redraw when scrolling in both directions.
    if (dx != 0 && dy != 0) {
        scroll_init_info.draw_func();
    }

    // Invalidate newly revealed areas (vertical scroll).
    if (dy < 0) {
        rect = scroll_iso_content_rect;
        rect.y += rect.height + (int)dy;
        rect.height = -(int)dy;
        scroll_init_info.invalidate_rect_func(&rect);
    } else if (dy > 0) {
        rect = scroll_iso_content_rect;
        rect.height = (int)dy;
        scroll_init_info.invalidate_rect_func(&rect);
    }

    // Notify text conversation system of the scroll, so it can update it's
    // dimming overlay.
    tc_scroll((int)dx, (int)dy);

    if (!scroll_init_info.editor) {
        int64_t loc;

        // Update the sound listener position.
        location_at(scroll_iso_content_rect.width / 2, scroll_iso_content_rect.height / 2, &loc);
        if (loc != scroll_origin) {
            gsound_listener_set(loc);
            scroll_origin = loc;
        }
    }
}

/**
 * Sets the scroll frame rate.
 *
 * 0x40E890
 */
void scroll_fps_set(int fps)
{
    // FIX: Make sure `fps` is positive.
    if (fps <= 0) {
        return;
    }

    scroll_fps = 1000 / fps;
    scroll_rate = fps;
}

/**
 * Sets the maximum scroll distance.
 *
 * The value of `0` indicates that there is no scrolling limit. Any other value
 * indicates that scrolling limit is in effect, subject to player's perception
 * level.
 *
 * 0x40E8A0
 */
void scroll_distance_set(int distance)
{
    scroll_distance = distance;
}

/**
 * Retrieves the effective scrolling distance (in tiles), factoring in player
 * perception.
 *
 * The maximum scrolling distance is 13 tiles from the scrolling center
 * location.
 *
 * Returns `0` if there is no scrolling distance limit.
 *
 * 0x40E8B0
 */
int scroll_distance_get(void)
{
    int64_t pc_obj;

    if (scroll_distance == 0) {
        return 0;
    }

    pc_obj = modern_party_selected();
    if (!pc_obj) pc_obj = player_get_local_pc_obj();
    if (pc_obj == OBJ_HANDLE_NULL) {
        return 0;
    }

    return stat_level_get(pc_obj, STAT_PERCEPTION) / 2 + 3;
}

/**
 * Sets the center location which is used to determine maximum allowed scrolling
 * distance.
 *
 * 0x40E8E0
 */
void scroll_set_center(int64_t location)
{
    scroll_center = location;
}

/**
 * Sets a custom scroll function to override default behaviour.
 *
 * 0x40E900
 */
void scroll_set_scroll_func(ScrollFunc func)
{
    scroll_func = func;
}

/**
 * Called when location origin suddenly changes.
 *
 * 0x40E910
 */
void scroll_origin_changed(int64_t loc)
{
    if (!scroll_init_info.editor) {
        // Update listener location.
        gsound_listener_set(loc);
        scroll_origin = loc;
    }
}

/**
 * Internal helper to update scroll speeds based on view options and zoom level.
 *
 * 0x40E940
 */
void scroll_speed_changed(void)
{
    if (scroll_view_options.type == VIEW_TYPE_ISOMETRIC) {
        switch (scroll_speed) {
        case SCROLL_SPEED_SLOW:
            scroll_speed_x = 8;
            scroll_speed_y = 4;
            break;
        case SCROLL_SPEED_NORMAL:
            scroll_speed_x = 20;
            scroll_speed_y = 10;
            break;
        case SCROLL_SPEED_FAST:
            scroll_speed_x = 28;
            scroll_speed_y = 14;
            break;
        case SCROLL_SPEED_VERY_FAST:
            scroll_speed_x = 56;
            scroll_speed_y = 28;
            break;
        }
    } else {
        switch (scroll_speed) {
        case SCROLL_SPEED_SLOW:
            scroll_speed_x = scroll_view_options.zoom / 2;
            scroll_speed_y = scroll_view_options.zoom / 4;
            break;
        case SCROLL_SPEED_NORMAL:
            scroll_speed_x = scroll_view_options.zoom;
            scroll_speed_y = scroll_view_options.zoom / 2;
            break;
        case SCROLL_SPEED_FAST:
            scroll_speed_x = scroll_view_options.zoom * 2;
            scroll_speed_y = scroll_view_options.zoom;
            break;
        case SCROLL_SPEED_VERY_FAST:
            scroll_speed_x = scroll_view_options.zoom * 4;
            scroll_speed_y = scroll_view_options.zoom * 2;
            break;
        }
    }
}

/**
 * Internal helper to set the mouse cursor art.
 *
 * 0x40EA50
 */
bool scroll_cursor_art_set(tig_art_id_t art_id)
{
    // Check if the desired cursor is already set.
    if (name_normalize_aid(art_id) == name_normalize_aid(tig_mouse_cursor_get_art_id())) {
        return true;
    }

    // Attempt to set the new cursor art.
    if (tig_mouse_cursor_set_art_id(art_id) == TIG_OK) {
        return true;
    }

    return false;
}
