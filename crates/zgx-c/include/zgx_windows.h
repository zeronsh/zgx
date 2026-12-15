/* zgx's `windows` area (crates/zgx-c/src/windows.rs): included by zgx.h. */
#ifndef ZGX_WINDOWS_H
#define ZGX_WINDOWS_H

#ifdef __cplusplus
extern "C" {
#endif

/* A window by number: the app's own, one opened, or a headless interface's;
 * 0 none. Its record, and the states lent for it, live while it is open. */
typedef uint64_t zgx_window_id;
zgx_window_id zgx_window_main(void);
bool zgx_window_open_now(zgx_window_id window);

/* Its states, lent while it is open (null if it isn't). Booleans: 0 active,
 * 1 shown, 2 in full screen, 3 maximized (followed, read-only), 4 visible,
 * 5 zoomable (set: shows or hides it, turns its zoom keys on or off).
 * Numbers: 0 its zoom (set: zooms it), 1 its width, 2 its height (points). */
const void *zgx_window_bool(zgx_window_id window, uint32_t which);
const void *zgx_window_num(zgx_window_id window, uint32_t which);
/* Followed where read in a computed value or an effect. Rects (x, y, width,
 * height): 0 the title bar's free area, 1 its buttons (points), 2 its
 * client area (physical pixels; x and y NaN where unknown). */
bool zgx_window_rect(zgx_window_id window, uint32_t which, float out[4]);
/* 0 none, 1 going into full screen, 2 coming out; its seconds. */
uint32_t zgx_window_transition(zgx_window_id window, double *duration);
typedef struct zgx_popup {
    float rect[4];
    uint32_t kind; /* 0 menu, 1 popover, 2 tooltip, 3 unsaid */
} zgx_popup;
size_t zgx_window_popups(zgx_window_id window, zgx_popup *out, size_t cap);
typedef struct zgx_window_info {
    int32_t display; /* -1 unknown */
    double corner_radius;
    bool global_position, placement, interactive_drag, native_fullscreen, blur_behind, popup_blur_behind;
    uint16_t blur_pass;
    uint8_t blur_lift;
} zgx_window_info;
bool zgx_window_info_get(zgx_window_id window, zgx_window_info *out);
bool zgx_window_last_error(zgx_window_id window, zgx_text_fn f, void *data, void *user);
typedef struct zgx_display {
    uint32_t index;
    zgx_str name;
    int32_t x, y;
    uint32_t width, height;
    double scale, refresh_hz;
    bool primary;
} zgx_display;
typedef void (*zgx_displays_fn)(void *data, void *user, const zgx_display *at, size_t count);
bool zgx_window_displays(zgx_window_id window, zgx_displays_fn f, void *data, void *user);
/* `ms` 0 releases. */
void zgx_window_hold_frames(zgx_window_id window, double ms);
bool zgx_window_find(zgx_window_id window, uint32_t op, const uint8_t *query, size_t len);
typedef struct zgx_find_status {
  bool open;
  bool done;
  uint64_t count;
  int64_t current;
} zgx_find_status;
bool zgx_window_find_status(zgx_window_id window, zgx_find_status *out, zgx_text_fn f, void *data, void *user);
bool zgx_window_selected_text(zgx_window_id window, bool html, zgx_text_fn f, void *data, void *user);
bool zgx_window_selection(zgx_window_id window, bool look_up);

/* What it does. Flags: 0 full screen, 1 minimized, 2 maximized, 3 shown,
 * 4 frame and title bar, 5 shadow, 6 pointer passes through, 7 always on
 * top. Sizes: 0 its content's, 1 smallest, 2 largest (0 by 0: no limit).
 * Do: 0 focus, 1 native move, 2 close as its button does, 3 close at once,
 * 4 read its bounds again, 5 repaint all of it next frame. Appearance: 0 the system's, 1 light, 2 dark. */
void zgx_window_set_flag(zgx_window_id window, uint32_t which, bool on);
void zgx_window_set_size(zgx_window_id window, uint32_t which, double width, double height);
void zgx_window_set_bounds(zgx_window_id window, int32_t x, int32_t y, uint32_t width, uint32_t height, bool placed);
void zgx_window_set_title(zgx_window_id window, const uint8_t *at, size_t len);
void zgx_window_set_glass(zgx_window_id window, uint32_t glass, bool plain);
void zgx_window_set_appearance(zgx_window_id window, uint32_t appearance);
void zgx_window_set_frame_rate(zgx_window_id window, double hz);
void zgx_window_do(zgx_window_id window, uint32_t what);

/* A window's options: 0 or empty is the default. */
enum {
    ZGX_WINDOW_TRANSPARENT = 1,
    ZGX_WINDOW_FIXED = 2,
    ZGX_WINDOW_UNDECORATED = 4,
    ZGX_WINDOW_FULLSCREEN = 8,
    ZGX_WINDOW_NO_SHADOW = 16,
    ZGX_WINDOW_COVERS_DISPLAY = 32,
    ZGX_WINDOW_HIDDEN = 64,
    ZGX_WINDOW_GLASS_PLAIN = 128,
    ZGX_WINDOW_PLACED = 256,
    ZGX_WINDOW_UNDER_POINTER = 512,
    ZGX_WINDOW_ALWAYS_ON_TOP = 1024,
};
typedef struct zgx_window_options {
    zgx_str title;
    double width, height;
    double min_width, min_height, max_width, max_height;
    int32_t x, y;
    double under_x, under_y;
    double max_frame_rate, caption_height;
    zgx_str frame_autosave, tabbing_id;
    int32_t display; /* -1 any, -2 primary, -3 by name, else its place */
    zgx_str display_name;
    uint32_t flags;
    uint32_t titlebar; /* 0 standard, 1 inset, 2 hidden */
    uint32_t glass;    /* 0 none, else a material's place + 1 */
    uint32_t tabbing;  /* 0 automatic, 1 preferred, 2 disallowed */
    const void *visible; /* a boolean state it shows while true, or null */
} zgx_window_options;

/* A window's content, given its number: a view of zgx_view_build's. */
typedef zgx_view *(*zgx_window_build)(void *data, void *user, zgx_window_id window);
zgx_window_id zgx_window_open(const zgx_window_options *options, zgx_window_build build, void *data, void *user, zgx_free free);
/* Open while `open` (a boolean state) is; closing it sets `open` false. */
uint64_t zgx_window_declare(const void *open, const zgx_window_options *options, zgx_window_build build, void *data,
                            void *user, zgx_free free);
void zgx_window_forget(uint64_t declared);
/* A window for each of `count` items, by key. */
typedef void (*zgx_item_options)(void *data, void *user, uint64_t key, zgx_window_options *out);
typedef zgx_view *(*zgx_item_build)(void *data, void *user, uint64_t key, zgx_window_id window);
typedef void (*zgx_item_closed)(void *data, void *user, uint64_t key);
typedef struct zgx_item_windows {
    const void *count;
    zgx_keys keys;
    zgx_item_options options;
    zgx_item_build build;
    zgx_item_closed closed;
    void *data, *user;
    zgx_free free;
} zgx_item_windows;
uint64_t zgx_windows_follow(const zgx_item_windows *items);

/* Menus. An entry: kind 0 item (flags 1 disabled, 2 a toggle, 4 checked;
 * keys "cmd+shift+n"), 1 submenu, 2 separator, 3 standard (undo, redo, cut,
 * copy, paste, select all, toggle full screen: 0 to 6). */
typedef struct zgx_menu_entry zgx_menu_entry;
typedef struct zgx_menu {
    zgx_str label;
    const zgx_menu_entry *entries;
    size_t entries_len;
} zgx_menu;
struct zgx_menu_entry {
    uint32_t kind, flags, standard;
    zgx_str label, action, keys;
    zgx_menu submenu;
};
typedef void (*zgx_menu_action_fn)(void *data, void *user, const uint8_t *action, size_t len);
void zgx_on_menu_action(zgx_menu_action_fn f, void *data, void *user);
bool zgx_set_menus(const zgx_menu *menus, size_t len, zgx_text_fn error, void *data, void *user);
/* enabled, checked: 0 off, 1 on, else unchanged. */
bool zgx_set_menu_state(const uint8_t *action, size_t len, uint32_t enabled, uint32_t checked);
bool zgx_has_native_app_menu(void);
/* `menu`'s entries as a native pop-up menu at x, y (points in the window's
 * content; macOS, elsewhere nothing), a chosen item's action going to the
 * menu action handler. False without the window. */
bool zgx_window_context_menu(zgx_window_id window, const zgx_menu *menu, double x, double y);

/* While a window's content is built (its build function, or the first
 * window's): `f` is asked as it is asked to close (false keeps it open),
 * in place of one before; `on_closed`'s runs once as it closes, each in
 * order. `free` is called once the window has closed. False, `free` called
 * at once, outside a window's build. */
typedef bool (*zgx_close_fn)(void *data, void *user);
bool zgx_window_on_close_request(zgx_close_fn f, void *data, void *user, zgx_free free);
bool zgx_window_on_closed(zgx_callback f, void *data, void *user, zgx_free free);

/* The app's commands (ui.command): items in its menus (menu empty: "File")
 * with their keys, what a command palette lists without its own. Flags: 1
 * a separator line instead, 2 its key the app's before a focused page or
 * terminal. `run` runs it until `free` lets it go (it is removed or
 * replaced, or the app ends). */
typedef struct zgx_app_command {
    zgx_str id, title, menu, key;
    uint32_t flags;
    /* A text state holding its key, followed (the menus rebound as it
     * changes), in place of key; null: key. */
    const void *key_state;
} zgx_app_command;
bool zgx_command_add(const zgx_app_command *command, zgx_callback run, void *data, void *user, zgx_free free);
bool zgx_command_remove(const uint8_t *id, size_t len);
bool zgx_command_run(const uint8_t *id, size_t len);
/* The id of the command holding the shortcut `keys` now (its parts in any
 * order), lent to `f`: a rebinding's conflict; false when none holds it. */
bool zgx_shortcut_owner(const uint8_t *keys, size_t len, zgx_text_fn f, void *data, void *user);

/* A native prompt over `window` (0: the main one): level 0 information, 1 a
 * warning, 2 an error; buttons 0 OK, 1 OK and Cancel, 2 Yes and No, 3 Yes,
 * No and Cancel. `done` hears once: 0 OK, 1 Cancel, 2 Yes, 3 No, 4 a
 * button the platform labelled otherwise (its label), 5 it couldn't show
 * (why), the text lent for the call. Off screen it answers Cancel. */
typedef void (*zgx_prompt_fn)(void *data, void *user, uint32_t answer, const uint8_t *at, size_t len);
void zgx_prompt(zgx_window_id window, zgx_str title, zgx_str description, uint32_t level, uint32_t buttons,
                zgx_prompt_fn done, void *data, void *user);

/* The app: its first window's options and its own. Events: kind 0 open
 * these URLs, 1 show a window again. Runs to 0; 1 couldn't start; 2 the
 * application id isn't reverse-DNS. */
typedef void (*zgx_app_event_fn)(void *data, void *user, uint32_t kind, const zgx_str *urls, size_t count);
typedef struct zgx_app_options {
    zgx_window_options window;
    zgx_str application_id, desktop_id;
    bool keep_running;
    zgx_app_event_fn on_event;
    void *data, *user;
} zgx_app_options;
int32_t zgx_app_run_with(const zgx_app_options *options, zgx_setup setup, void *data);
void zgx_app_quit(void);
void zgx_release_thread_heap(void);

/* What went wrong that an app goes on through (zgx::issues): a window's
 * host shows an error (kind 0) in its banner, a degraded one (kind 1: the
 * app went on with less than asked) in debug builds only. Every listener
 * hears each once, as it is reported; the message is lent for the call. */
typedef void (*zgx_issue_fn)(void *data, void *user, uint32_t kind, const uint8_t *at, size_t len);
void zgx_issue_report(const zgx_runtime *runtime, uint32_t kind, const uint8_t *at, size_t len);
/* Hears until let go. */
void *zgx_issue_listen(const zgx_runtime *runtime, zgx_issue_fn f, void *data, void *user);
void zgx_issue_listener_release(void *listener);

#ifdef __cplusplus
}
#endif

#endif
