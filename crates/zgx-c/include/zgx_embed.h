/* zgx's `embed` area (crates/zgx-c/src/embed.rs): included by zgx.h. */
#ifndef ZGX_EMBED_H
#define ZGX_EMBED_H

#ifdef __cplusplus
extern "C" {
#endif

/* Terminals: a session (zgx_term_new) shown by a tree's terminal node (its
 * TERM property's `a` zgx_term_terminal's), its state read field by field
 * (each read followed alone), its events told. */
typedef struct zgx_term_options {
    zgx_str command, cwd; /* empty: the login shell, home ("~" is home) */
    const zgx_str *env;   /* env_len names and values, in turn */
    size_t env_len;
    float font_size; /* 0: the configured one */
} zgx_term_options;
/* kind: 0 title (text), 1 working directory (text), 2 process (text, code
 * its pid), 3 bell, 4 command finished (code if has_code, duration_ms), 5
 * notification (text, body), 6 asks to close (alive), 7 exited (code). */
typedef struct zgx_term_event {
    uint32_t kind;
    zgx_str text, body;
    int64_t code;
    bool has_code, alive;
    double duration_ms;
} zgx_term_event;
typedef void (*zgx_term_event_fn)(void *data, void *user, const zgx_term_event *event);
typedef void (*zgx_clipboard_read_fn)(void *data, void *user, void *request);
/* state: idle, working, done, blocked, error; progress 0 to 100, -1 none. */
typedef struct zgx_program_status {
    uint32_t state;
    int32_t progress;
    bool child_blocked;
    uint64_t since_ms;
    zgx_str kind, app, title, msg;
} zgx_program_status;
typedef void (*zgx_status_fn)(void *data, void *user, const zgx_program_status *status);
typedef void (*zgx_pixels_fn)(void *data, void *user, uint32_t width, uint32_t height, const uint8_t *rgba, size_t len);

const void *zgx_term_new(const zgx_runtime *runtime, const zgx_term_options *options);
void zgx_term_release(const void *term);
const void *zgx_term_terminal(const void *term);
uint64_t zgx_term_id(const void *term);
void zgx_term_on_event(const void *term, zgx_term_event_fn f, void *data, void *user, zgx_free free);
void zgx_term_on_clipboard_read(const void *term, zgx_clipboard_read_fn f, void *data, void *user, zgx_free free);
void zgx_term_clipboard_answer(void *request, bool allow);
/* Texts: 0 title, 1 working directory, 2 process. Numbers: 0 pid, 1
 * columns, 2 rows, 3 progress (NaN none), 4 exit code (NaN running), 5
 * focused, 6 bell, 7 progress error. */
void zgx_term_text(const void *term, uint32_t which, zgx_text_fn f, void *data, void *user);
double zgx_term_num(const void *term, uint32_t which);
bool zgx_term_status(const void *term, zgx_status_fn f, void *data, void *user);
bool zgx_term_pointer(const void *term, float out[2]);
/* 0 focus, 1 blur, 2 close. Send: 0 typed, 1 pasted, 2 a binding action. */
void zgx_term_do(const void *term, uint32_t what);
void zgx_term_send(const void *term, uint32_t how, const uint8_t *text, size_t len);
bool zgx_term_needs_confirm(const void *term);
bool zgx_term_snapshot(const void *term, uint32_t max_width, zgx_pixels_fn f, void *data, void *user);

/* An app keeping shells in a session server of its own says what is in
 * front of each terminal (given the pid the terminal sees): true with `out`
 * filled replaces what the terminal reports. */
typedef struct zgx_foreground {
    zgx_str name;
    uint32_t pid;
    bool idle, has_status;
    zgx_program_status status;
} zgx_foreground;
typedef bool (*zgx_resolve_fn)(void *data, void *user, uint32_t pid, zgx_foreground *out);
void zgx_term_resolve_processes(zgx_resolve_fn f, void *data, void *user, zgx_free free);
void zgx_term_processes_pushed(bool pushed);
void zgx_term_processes_changed(void);

/* Web views: a page (zgx_web_new) shown by a tree's web view node (its WEB
 * property's `a` zgx_web_view's, WEB_SRC its URL), read and told as a
 * terminal is. Options: `profile` empty (the app's store), "ephemeral" or a
 * name; `user_agent` empty for the platform's; inspectable, messages,
 * new_windows, accelerated each 0 default, 1 off, 2 on; engine 0 the
 * platform's, 1 Ladybird. */
typedef struct zgx_web_options {
    zgx_str profile, user_agent;
    bool transparent, favicons;
    uint8_t inspectable, messages, new_windows, accelerated;
    uint32_t engine;
} zgx_web_options;
/* kind: 0 started, 1 committed, 2 finished, 3 failed (text the error), 4
 * URL changed, 5 title (text), 6 message (text its JSON, origin,
 * main_frame), 7 new window asked for, 8 process ended, 9 icon changed, 10
 * unresponsive, 11 responsive, 12 visited (text the title). */
typedef struct zgx_web_event {
    uint32_t kind;
    zgx_str url, text, origin;
    bool main_frame;
} zgx_web_event;
typedef void (*zgx_web_event_fn)(void *data, void *user, const zgx_web_event *event);
typedef void (*zgx_download_fn)(void *data, void *user, void *request, zgx_str url, zgx_str name, zgx_str mime);
/* state: 0 progress (received of total, -1 unknown), 1 finished, 2 failed. */
typedef void (*zgx_download_status_fn)(void *data, void *user, uint32_t state, uint64_t received, int64_t total, zgx_str error);
typedef void (*zgx_reply_fn)(void *data, void *user, bool ok, zgx_str text);
typedef void (*zgx_snapshot_fn)(void *data, void *user, bool ok, uint32_t width, uint32_t height, const uint8_t *rgba, size_t len);

const void *zgx_web_new(const zgx_runtime *runtime, const zgx_web_options *options);
void zgx_web_release(const void *web);
const void *zgx_web_view(const void *web);
uint64_t zgx_web_id(const void *web);
void zgx_web_on_event(const void *web, zgx_web_event_fn f, void *data, void *user, zgx_free free);
/* Texts (false: none): 0 URL, 1 title, 2 error, 3 hovered link, 4 theme
 * colour, 5 termination. Numbers: 0 loading, 1 progress, 2 can go back, 3
 * can go forward, 4 focused, 5 full screen, 6 unresponsive. */
bool zgx_web_text(const void *web, uint32_t which, zgx_text_fn f, void *data, void *user);
double zgx_web_num(const void *web, uint32_t which);
bool zgx_web_pointer(const void *web, float out[2]);
bool zgx_web_favicon(const void *web, zgx_pixels_fn f, void *data, void *user);
/* 0 back, 1 forward, 2 reload, 3 stop, 4 focus, 5 blur, 6 inspector, 7 end
 * full screen, 8 close, 9 reload ignoring cache, 10 copy, 11 cut, 12
 * paste, 13 select all, 14 undo, 15 redo; false where the engine can't.
 * Send: 0 load the URL, 1 show the HTML (base), 2 run the script. */
bool zgx_web_do(const void *web, uint32_t what);
void zgx_web_send(const void *web, uint32_t how, zgx_str text, zgx_str base);
void zgx_web_zoom(const void *web, double zoom);
void zgx_web_eval(const void *web, zgx_str js, zgx_reply_fn f, void *data, void *user, zgx_free free);
void zgx_web_clear_site_data(const void *web, zgx_str url, zgx_reply_fn f, void *data, void *user, zgx_free free);
void zgx_web_snapshot(const void *web, bool full_page, zgx_snapshot_fn f, void *data, void *user, zgx_free free);
void zgx_web_on_download(const void *web, zgx_download_fn f, void *data, void *user, zgx_free free);
void zgx_web_download_save(void *request, zgx_str path, zgx_download_status_fn f, void *data, void *user, zgx_free free);
void zgx_web_download_cancel(void *request);

/* Terminal sessions of the app's own, with no view: a shell on a
 * pseudoterminal and its screen. `wake` comes from the session's thread. */
typedef struct zgx_session_options {
    zgx_str command, cwd;
    const zgx_str *env;
    size_t env_len;
    size_t scrollback; /* 0: 10,000 lines */
} zgx_session_options;
typedef struct zgx_grid_size {
    uint16_t columns, rows, cell_width, cell_height;
} zgx_grid_size;
/* Each 0xRRGGBB. */
typedef struct zgx_palette {
    uint32_t ansi[16];
    uint32_t foreground, background, cursor;
} zgx_palette;
/* kind: 0 title (text), 1 working directory (text), 2 bell, 3 progress
 * (progress 0 over, 1 set, 2 error, 3 indeterminate, 4 paused; value 0 to
 * 100 or -1), 4 command finished (code if has_code, duration_ms), 5
 * notification (text, body), 6 clipboard store (text), 7 clipboard read
 * (request: answer once), 8 exited (code). */
typedef struct zgx_session_event {
    uint32_t kind;
    zgx_str text, body;
    int64_t code;
    bool has_code;
    uint32_t progress;
    int32_t value;
    double duration_ms;
    void *request;
} zgx_session_event;
typedef void (*zgx_session_event_fn)(void *data, void *user, const zgx_session_event *event);

const void *zgx_session_spawn(const zgx_session_options *options, const zgx_grid_size *size, zgx_free wake, void *data, void *user, zgx_free free, zgx_text_fn error, void *error_data);
void zgx_session_release(const void *session);
void zgx_session_write(const void *session, const uint8_t *bytes, size_t len);
void zgx_session_resize(const void *session, const zgx_grid_size *size);
void zgx_session_size(const void *session, zgx_grid_size *out);
void zgx_session_set_palette(const void *session, const zgx_palette *palette);
void zgx_session_events(const void *session, zgx_session_event_fn f, void *data, void *user);
void zgx_session_answer_clipboard(const void *session, void *request, bool allow, zgx_str text);
/* 0 pid, 1 foreground pid, 2 idle, 3 exit code (NaN running), 4 pictures. */
double zgx_session_num(const void *session, uint32_t which);
void zgx_session_screen(const void *session, zgx_text_fn f, void *data, void *user);
void zgx_process_name(uint32_t pid, zgx_text_fn f, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
