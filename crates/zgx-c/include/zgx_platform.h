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
bool zgx_open_url(const uint8_t *at, size_t len);
/* A count on the app's icon; `len` 0 takes it off. */
bool zgx_badge(const uint8_t *at, size_t len);
/* How a notification went: 0 shown, 1 unsupported, 2 denied, 3 failed. */
typedef void (*zgx_notified_fn)(void *data, void *user, uint32_t outcome, const uint8_t *why, size_t why_len);
void zgx_notify(const uint8_t *title, size_t title_len, const uint8_t *body, size_t body_len,
                const uint8_t *tag, size_t tag_len, zgx_notified_fn done, void *data, void *user);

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
typedef struct zgx_request {
    zgx_str url, method;
    const zgx_str *headers;
    size_t header_count;
    zgx_str body;
    bool has_body;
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

/* Headless tests: save dialogs answer as if the person took the suggested
 * name in folder `dir` ("": no dialog again). A download as a page starts
 * one, for zgx_web_download_save or _cancel: `f` hears where it was saved,
 * or "" if cancelled. */
void zgx_headless_save_into(zgx_headless *headless, zgx_str dir);
void *zgx_headless_download(zgx_text_fn f, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
