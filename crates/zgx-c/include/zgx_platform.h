/* zgx's `platform` area (crates/zgx-c/src/platform.rs): included by zgx.h. */
#ifndef ZGX_PLATFORM_H
#define ZGX_PLATFORM_H

#ifdef __cplusplus
extern "C" {
#endif

/* Text lent for the call. */
typedef void (*zgx_text_fn)(void *data, void *user, const uint8_t *at, size_t len);
/* The clipboard's text, lent to `f`; false (and `f` not called) when none. */
bool zgx_clipboard_read(zgx_text_fn f, void *data, void *user);
bool zgx_clipboard_write(const uint8_t *at, size_t len);
/* A file as a script's `File` is: its path, name, size in bytes (0 for a
 * folder) and media type by extension ("" when not known), lent. */
typedef struct zgx_file {
    zgx_str path, name;
    uint64_t size;
    zgx_str media_type;
} zgx_file;
typedef void (*zgx_file_list_fn)(void *data, void *user, const zgx_file *files, size_t count);
/* The files on the clipboard (a file manager's copy), lent to `f`, as a
 * script's `on_paste` hears them; false (and `f` not called) when none. */
bool zgx_clipboard_files(zgx_file_list_fn f, void *data, void *user);
/* The clipboard's HTML, or its text of an app's own MIME type, lent to
 * `f`; false (and `f` not called) when none. */
bool zgx_clipboard_read_html(zgx_text_fn f, void *data, void *user);
bool zgx_clipboard_read_type(const uint8_t *mime, size_t len, zgx_text_fn f, void *data, void *user);
/* A bitmap later (the receiver's, to release), NULL for none; and whether
 * something asked went. */
typedef void (*zgx_bitmap_fn)(void *data, void *user, const void *bitmap);
typedef void (*zgx_done_fn)(void *data, void *user, bool ok);
/* What goes on the clipboard in one change: text, HTML if `has_html`,
 * `type_count` pairs of MIME type and text of the app's own, and a PNG's
 * bytes (`image_len` 0: none). */
typedef struct zgx_clipboard {
    zgx_str text, html;
    bool has_html;
    const zgx_str *types;
    size_t type_count;
    const uint8_t *image;
    size_t image_len;
} zgx_clipboard;
/* Whether it took it; with an image, whether it was asked, `done` told
 * later whether it went (NULL: not told). */
bool zgx_clipboard_write_content(const zgx_clipboard *content, zgx_done_fn done, void *data, void *user);
bool zgx_clipboard_write_html(zgx_str text, zgx_str html);
void zgx_clipboard_read_image(zgx_bitmap_fn f, void *data, void *user);
void zgx_clipboard_write_image(const void *bitmap, zgx_done_fn done, void *data, void *user);
bool zgx_open_url(const uint8_t *at, size_t len);
/* A count on the app's icon; `len` 0 takes it off. */
bool zgx_badge(const uint8_t *at, size_t len);
/* How a notification went: 0 shown, 1 unsupported, 2 denied, 3 failed. */
typedef void (*zgx_notified_fn)(void *data, void *user, uint32_t outcome, const uint8_t *why, size_t why_len);
void zgx_notify(const uint8_t *title, size_t title_len, const uint8_t *body, size_t body_len,
                const uint8_t *tag, size_t tag_len, zgx_notified_fn done, void *data, void *user);
/* From now on a click on the notification tagged `tag` calls `f` (with
 * `data` and `user`), the app brought forward first, in place of the tag's
 * last handler. */
void zgx_notification_clicked(const uint8_t *tag, size_t tag_len, zgx_callback f, void *data, void *user);

/* File dialogs: what one shows (empty texts for none; each filter's
 * extensions split by commas), and what the person picked (none if they
 * cancelled) or why it couldn't ask, lent for the call. */
typedef struct zgx_filter {
    zgx_str name, extensions;
} zgx_filter;
typedef struct zgx_picker {
    zgx_str title, directory, file_name;
    const zgx_filter *filters;
    size_t filters_len;
    bool multiple;
} zgx_picker;
typedef void (*zgx_paths_fn)(void *data, void *user, const zgx_str *paths, size_t count, const uint8_t *error, size_t error_len);
void zgx_open_files(const zgx_picker *picker, zgx_paths_fn done, void *data, void *user);
void zgx_save_file(const zgx_picker *picker, zgx_paths_fn done, void *data, void *user);
void zgx_open_folder(const zgx_picker *picker, zgx_paths_fn done, void *data, void *user);

/* HTTP requests (feature `fetch`, on by default): each on a thread of its
 * own, told on the interface's thread. A request's method is empty for GET;
 * its headers are `header_count` pairs of name and value; its body is sent
 * if `has_body`. Each lent for the call. */
/* A field of a multipart form: text, or the path of a file sent
 * (`is_file`), its type the file's. */
typedef struct zgx_form_part {
    zgx_str name, value;
    bool is_file;
} zgx_form_part;
/* Or a file sent as the body (its path; empty for none), or `part_count`
 * fields sent as multipart/form-data: the files read off the window's
 * thread, a GET made a POST. */
typedef struct zgx_request {
    zgx_str url, method;
    const zgx_str *headers;
    size_t header_count;
    zgx_str body;
    bool has_body;
    zgx_str file;
    const zgx_form_part *parts;
    size_t part_count;
} zgx_request;
/* An answer, lent for the call: status 0 when none came (`error` says why,
 * `cancelled` after zgx_fetch_cancel); header names in lower case; the body
 * empty when it was told as it arrived. */
typedef struct zgx_response {
    uint16_t status;
    const zgx_str *headers;
    size_t header_count;
    zgx_str body, error;
} zgx_response;
typedef struct zgx_server_event {
    zgx_str event, data, id;
    bool has_id;
} zgx_server_event;
typedef void (*zgx_fetched_fn)(void *data, void *user, const zgx_response *response);
typedef void (*zgx_chunk_fn)(void *data, void *user, zgx_str text);
typedef void (*zgx_server_event_fn)(void *data, void *user, const zgx_server_event *event);
typedef void (*zgx_progress_fn)(void *data, void *user, uint64_t sent, uint64_t total);
/* What hears a request: `done` once; `chunk` (text in whole characters) and
 * `event` (server-sent events) as the body arrives, either keeping it from
 * `done`; `progress` as the request's body goes out. */
typedef struct zgx_fetch_calls {
    zgx_fetched_fn done;
    zgx_chunk_fn chunk;
    zgx_server_event_fn event;
    zgx_progress_fn progress;
    void *data, *user;
} zgx_fetch_calls;
/* Its id, for zgx_fetch_cancel. */
uint64_t zgx_fetch(const zgx_runtime *runtime, const zgx_request *request, const zgx_fetch_calls *calls);
void zgx_fetch_cancel(uint64_t id);

/* The system's display settings: 1 reduced motion, 2 more contrast, 4
 * reduced transparency. The modifier keys held now, one alone included:
 * shift 1, control 2, alt 4, meta 8 (all up as the window loses focus).
 * Each read in a computed value or an effect is followed. */
uint32_t zgx_prefers(const zgx_runtime *runtime);
uint32_t zgx_modifiers(const zgx_runtime *runtime);

/* What the system asks the app to open (ui.on_open): the files' paths and
 * the other URLs, lent for the call. Several handlers may listen; what comes
 * before the first is added waits for it. */
typedef void (*zgx_open_fn)(void *data, void *user, const zgx_str *files, size_t file_count, const zgx_str *urls, size_t url_count);
/* Its id, for zgx_on_open_release. */
uint64_t zgx_on_open(zgx_open_fn f, void *data, void *user);
bool zgx_on_open_release(uint64_t id);
/* Hands the handlers `count` URLs (file:// ones, or paths of files, as
 * files), as the system does: the files an app's command line names. */
void zgx_open_urls(const zgx_str *urls, size_t count);

/* Folders kept past a run (ui.open_folder's remember): the platform's
 * grant to a folder the person picked (a bookmark on macOS; its path
 * elsewhere), lent to `f` for the call, for the app to keep; false when it
 * makes none. On a later run, the folder a kept grant names, lent to `f`
 * with the grant to keep instead if it went stale, its access begun until
 * zgx_folder_release; false when it no longer resolves. */
typedef void (*zgx_resolved_fn)(void *data, void *user, zgx_str path, zgx_str renewed, bool has_renewed);
bool zgx_folder_grant(zgx_str path, zgx_text_fn f, void *data, void *user);
bool zgx_folder_resolve(const uint8_t *grant, size_t len, zgx_resolved_fn f, void *data, void *user);
void zgx_folder_release(zgx_str path);

/* WebSockets (ui.socket), ws:// and wss://: open with its options (each
 * lent for the call); its handler hears, on the interface's thread, kind 0
 * it opened, 1 a text message, 2 a binary one, 3 it ended (the bytes why
 * if it failed, else none), each lent for the call; `free` (if given) as
 * it is released. What is sent while it isn't open waits and goes in
 * order once it is; past max_buffered (0: 16 MB) a send is refused, as it
 * is once the socket is closed for good. An ended connection opens again
 * after a wait if `reconnect`: `min` ms, `factor` times longer each
 * attempt, at most `max`, give or take `jitter`, `attempts` times. */
typedef struct zgx_socket zgx_socket;
/* With `url_of`, the URL is what it writes to `out` (lent until it
 * returns), called with the socket's data and user and followed: a state
 * it reads changing opens the socket again at once; `url` is then unread. */
typedef void (*zgx_url_fn)(void *data, void *user, zgx_str *out);
typedef struct zgx_socket_options {
    zgx_str url;
    const zgx_str *protocols;
    size_t protocol_count;
    bool reconnect;
    double min, max, factor, jitter, attempts, max_buffered;
    zgx_url_fn url_of;
} zgx_socket_options;
typedef void (*zgx_socket_fn)(void *data, void *user, uint32_t kind, const uint8_t *at, size_t len);
zgx_socket *zgx_socket_open(const zgx_runtime *runtime, const zgx_socket_options *options, zgx_socket_fn f, void *data, void *user, zgx_free free);
/* Its states, lent while it lives: 0 status (int: 0 connecting, 1 open,
 * 2 reconnecting, 3 closed), 1 attempts since last open (int), 2 the wait
 * before it opens again in ms (num), 3 the bytes queued (num). */
const void *zgx_socket_state(const zgx_socket *socket, uint32_t which);
bool zgx_socket_send(const zgx_socket *socket, const uint8_t *at, size_t len, bool binary);
void zgx_socket_close(const zgx_socket *socket);
void zgx_socket_reconnect(const zgx_socket *socket);
/* Why it last ended, if it failed (followed where read in an effect). */
bool zgx_socket_error(const zgx_socket *socket, zgx_text_fn f, void *data, void *user);
/* Closes it and lets go of it; not from its own handler. */
void zgx_socket_release(zgx_socket *socket);

/* Headless tests: save dialogs answer as if the person took the suggested
 * name in folder `dir` ("": no dialog again). A download as a page starts
 * one, for zgx_web_download_save or _cancel: `f` hears where it was saved,
 * or "" if cancelled. */
void zgx_headless_save_into(zgx_headless *headless, zgx_str dir);
/* The clipboard holds `count` files at `paths`, as a file manager's copy. */
void zgx_headless_clipboard_files(zgx_headless *headless, const zgx_str *paths, size_t count);
/* Headless tests: drops the files at `paths` on the middle of the text
 * showing exactly `text`, as a file manager's drag does; false if no text
 * shows it. */
bool zgx_headless_drop_files(zgx_headless *headless, const uint8_t *text, size_t len, const zgx_str *paths, size_t count);

/* As if the person clicked the notification tagged `tag`. */
void zgx_headless_click_notification(zgx_headless *headless, zgx_str tag);
void *zgx_headless_download(zgx_text_fn f, void *data, void *user);
/* Sockets opened from now on reach a peer echoing each message (the text
 * "end" ends the connection, "fail" fails it), not the network; false: the
 * network again. */
void zgx_headless_sockets(zgx_headless *headless, bool echo);

/* Themes, read, registered and followed (zgx.h declares, loads and sets
 * them). `zgx_theme_current` lends the applied theme's name and returns its
 * kind (0 dark, 1 light, 2 high contrast, 3 high contrast light), both
 * followed; `zgx_theme_get` a token's value: 0 unset, 1 a colour (into
 * `color`), 2 a number, 3 a font's name or 5 text (lent to `text`), 4
 * shadows (lent to `shadows`). A null `dark` stops following the system. */
typedef struct zgx_token_shadow {
    float x, y, blur, spread;
    uint32_t color;
} zgx_token_shadow;
typedef void (*zgx_token_shadows_fn)(void *data, void *user, const zgx_token_shadow *at, size_t len);
bool zgx_theme_default(const zgx_runtime *runtime, const uint8_t *name, size_t len);
bool zgx_theme_register(const zgx_runtime *runtime, const uint8_t *json, size_t len, zgx_text_fn f, void *data, void *user);
void zgx_theme_names(const zgx_runtime *runtime, zgx_text_fn f, void *data, void *user);
uint32_t zgx_theme_current(const zgx_runtime *runtime, zgx_text_fn f, void *data, void *user);
void zgx_theme_follow_system(const zgx_runtime *runtime, const uint8_t *dark, size_t dark_len, const uint8_t *light, size_t light_len);
uint32_t zgx_theme_get(const zgx_runtime *runtime, uint32_t token, uint32_t *color, double *number, zgx_text_fn text, zgx_token_shadows_fn shadows, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
