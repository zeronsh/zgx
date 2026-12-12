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
 * platform's, 1 Ladybird; `scripts` run in each page before its own (the
 * top frame alone with main_frame_only), `schemes` the app serves (both
 * may be NULL with a count of 0). A scheme's `f` gets each request (lent
 * for the call, `headers` one "Name: value" a line) and a responder it
 * answers once, now or later from any thread: zgx_scheme_respond, or
 * zgx_scheme_fail as a network error. */
typedef struct zgx_user_script {
    zgx_str source;
    bool main_frame_only;
} zgx_user_script;
typedef struct zgx_scheme_request {
    uint64_t web_view;
    zgx_str url, main_document_url, method, headers;
    const uint8_t *body;
    size_t body_len;
} zgx_scheme_request;
typedef void (*zgx_scheme_fn)(void *data, void *user, const zgx_scheme_request *request, void *responder);
typedef struct zgx_scheme {
    zgx_str scheme;
    zgx_scheme_fn f;
    void *data, *user;
    zgx_free free;
} zgx_scheme;
typedef struct zgx_web_options {
    zgx_str profile, user_agent;
    bool transparent, favicons;
    uint8_t inspectable, messages, new_windows, accelerated;
    uint32_t engine;
    const zgx_user_script *scripts;
    size_t script_count;
    const zgx_scheme *schemes;
    size_t scheme_count;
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
 * paste, 13 select all, 14 undo, 15 redo, 16 print, 17 end a find; false
 * where the engine can't.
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
void zgx_scheme_respond(void *responder, uint16_t status, zgx_str headers, const uint8_t *body, size_t len);
void zgx_scheme_fail(void *responder);
/* Its history: go `n` pages (-1 back); the pages back (or forward), nearest
 * first, each to `f` during the call, how many returned (reactive). */
typedef void (*zgx_history_fn)(void *data, void *user, zgx_str url, zgx_str title);
void zgx_web_go_to_history(const void *web, int32_t n);
size_t zgx_web_history(const void *web, bool forward, zgx_history_fn f, void *data, void *user);
/* Find `text` as a find bar does; `f` gets whether there is a match (ok)
 * and how many (text, empty where uncounted), once, later. */
void zgx_web_find(const void *web, zgx_str text, bool backwards, bool case_sensitive, zgx_reply_fn f, void *data,
                  void *user, zgx_free free);
/* Decide each navigation before it starts (false cancels it; NULL lets all
 * go): kind 0 link, 1 form, 2 back or forward, 3 reload, 4 form again, 5
 * other. */
typedef bool (*zgx_navigation_fn)(void *data, void *user, zgx_str url, bool main_frame, uint32_t kind,
                                  zgx_str source);
void zgx_web_navigation_policy(const void *web, zgx_navigation_fn f, void *data, void *user, zgx_free free);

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

/* Sound (crates/zgx-c/src/embed/audio.rs): the thread's engine, the app's
 * (zgx-c's `audio` feature), an offline one rendered by the caller, or one
 * the caller's output pulls. Curves: 0 linear, 1 equal power, 2
 * exponential. `at`: the next call on a voice, bus or effect lands on that
 * frame (seconds on zgx_audio_now's clock). A state given in place of a
 * number is followed: one command a change. */
typedef struct zgx_audio_config {
    /* Each 0 for zgx-audio's default. */
    uint32_t rate, channels, voices;
    float limiter;                   /* master's ceiling; below 0 none */
    uint32_t interpolation;          /* 0 cubic, 1 linear */
    float gain;
} zgx_audio_config;
typedef struct zgx_mixer_stats {
    uint64_t voices, stolen, dropped, late, dry, streams, underruns, starts, stops, frames;
    uint64_t latency;                /* frames, the limiter's look-ahead */
    /* On the device's clock, in ns (0 until a device says). */
    uint64_t block_asked, block_heard, play_heard, play_asked;
    uint64_t start_micros, losses, failures;
    float peak;
    bool running;
} zgx_mixer_stats;
typedef struct zgx_play {
    const void *bus;                 /* null: the call's default */
    float gain, pan, pitch;
    const void *gain_state, *pan_state, *pitch_state; /* number states, or null */
    double at;                       /* below 0: as soon as it can */
    double loop_start, loop_end;     /* seconds; end <= start: the whole */
    double fade_in;                  /* seconds, 0 none */
    uint32_t fade_curve, law;        /* law 0 a balance, 1 equal power */
    int8_t priority;
    bool looping;
    float cutoff;                    /* its own low-pass, Hz; 0 none */
    double offset;                   /* seconds into a sound (not music) */
    const void *send_buses[2];       /* sends, or null */
    float send_levels[2];
} zgx_play;
typedef struct zgx_effect {
    uint32_t kind;                   /* 0 low pass, 1 high pass, 2 peaking, 3 delay, 4 reverb, 5 compressor */
    float values[8];                 /* by index; NaN the default */
    const void *states[8];           /* number states, or null */
    uint32_t slope;                  /* 12 or 24 */
    float longest;                   /* a delay's longest time; 0: 1 s */
} zgx_effect;
typedef struct zgx_effect_parameter {
    zgx_str name;
    float default_value, min, max;
    bool wraps;
} zgx_effect_parameter;
typedef void (*zgx_effect_prepare_fn)(void *data, void *user, uint32_t rate, uint32_t channels, size_t max_block);
typedef void (*zgx_effect_process_fn)(void *data, void *user, float *block, size_t len, const void *context);
typedef double (*zgx_effect_tail_fn)(void *data, void *user);
typedef struct zgx_custom_effect {
    const zgx_effect_parameter *parameters;
    size_t count;
    zgx_effect_prepare_fn prepare;   /* may be null */
    zgx_effect_process_fn process;
    zgx_effect_tail_fn tail;         /* may be null: none */
    void *data, *user;
    zgx_free free;
    const void *side;                /* a bus whose level it's given (zgx_effect_context_side_chain), or null */
} zgx_custom_effect;

bool zgx_audio_offline(const zgx_runtime *runtime, const zgx_audio_config *config);
bool zgx_audio_render(float *out, size_t len);
void *zgx_audio_pulled(const zgx_runtime *runtime, const zgx_audio_config *config, zgx_free wake, void *data, void *user, zgx_free free);
bool zgx_audio_pull_fill(void *pull, float *out, size_t len);
void zgx_audio_pull_release(void *pull);
bool zgx_audio_pull_running(const void *pull);
void zgx_audio_pull_set_rate(void *pull, uint32_t rate);
void zgx_audio_end(void);
void zgx_audio_update(void);
double zgx_audio_now(void);
void zgx_audio_prewarm(void);
bool zgx_audio_ui_sounds_enabled(void);
bool zgx_audio_set_ui_sounds(bool enabled);
uint32_t zgx_audio_rate(void);
/* Blocks by microseconds taken; writes up to room, returns how many entries. */
size_t zgx_audio_block_times(uint32_t *out, size_t room);
void zgx_audio_stats(zgx_mixer_stats *out);
bool zgx_audio_device_error(zgx_text_fn f, void *data, void *user);

const void *zgx_sound_load(const zgx_runtime *runtime, const uint8_t *path, size_t len, bool preload);
const void *zgx_sound_load_bytes(const zgx_runtime *runtime, const uint8_t *at, size_t len);
const void *zgx_sound_from_samples(const zgx_runtime *runtime, const float *samples, size_t len, uint32_t channels, uint32_t rate);
void zgx_sound_release(const void *sound);
bool zgx_sound_ready(const void *sound);
double zgx_sound_duration(const void *sound);
/* out: frames, channels, rate; false until decoded. */
bool zgx_sound_format(const void *sound, uint64_t out[3]);
bool zgx_sound_error(const void *sound, zgx_text_fn f, void *data, void *user);
/* A SOUND property: FN, `a` zgx_sound_activate, `b` the sound, `c` zgx_sound_level's. */
void *zgx_sound_level(float gain, float pitch);
void zgx_sound_activate(void *sound, void *level);

const void *zgx_audio_play(const void *sound, const zgx_play *play);
const void *zgx_audio_music(const uint8_t *path, size_t len, const zgx_play *play);
void zgx_voice_release(const void *voice);
bool zgx_voice_playing(const void *voice);
uint64_t zgx_voice_id(const void *voice);
void zgx_voice_at(const void *voice, double seconds);
void zgx_voice_stop(const void *voice, double seconds);
void zgx_voice_fade(const void *voice, float gain, double seconds, uint32_t curve);
/* which: 0 gain, 1 pan, 2 pitch, 3 its own low-pass's cutoff (Hz). */
void zgx_voice_set(const void *voice, uint32_t which, float value, const void *state);
void zgx_voice_send(const void *voice, const void *bus, float level, double seconds);
void zgx_voice_crossfade(const void *voice, const void *to, double seconds, float gain);

const void *zgx_audio_bus(const uint8_t *name, size_t len);
const void *zgx_audio_add_bus(const uint8_t *name, size_t name_len, const uint8_t *parent, size_t parent_len);
void zgx_bus_release(const void *bus);
void zgx_bus_name(const void *bus, zgx_text_fn f, void *data, void *user);
void zgx_bus_at(const void *bus, double seconds);
/* which: 0 gain (a number state), 1 mute, 2 solo (flag states). */
void zgx_bus_set(const void *bus, uint32_t which, float value, const void *state);
void zgx_bus_fade(const void *bus, float gain, double seconds, uint32_t curve);
void zgx_bus_level(const void *bus, float *out);
const void *zgx_bus_add_effect(const void *bus, const zgx_effect *effect);
const void *zgx_bus_duck(const void *bus, const void *side, const float *values, const void *const *states);
const void *zgx_bus_add_custom_effect(const void *bus, const zgx_custom_effect *effect);
void zgx_audio_effect_release(const void *effect);
void zgx_audio_effect_at(const void *effect, double seconds);
bool zgx_audio_effect_set(const void *effect, const uint8_t *name, size_t len, float value, const void *state);
bool zgx_audio_effect_fade(const void *effect, const uint8_t *name, size_t len, float value, double seconds, uint32_t curve);
void zgx_audio_effect_remove(const void *effect);
float zgx_effect_context_value(const void *context, size_t index);
float zgx_effect_context_value_at(const void *context, size_t index, size_t frame);
void zgx_effect_context_block(const void *context, uint64_t *out);
/* NaN for an effect added without a side chain. */
float zgx_effect_context_side_chain(const void *context);
/* Directions unit vectors (y up, -z ahead); left and right count * taps samples. */
const void *zgx_hrtf_set_new(uint32_t rate, const float (*directions)[3], size_t count, const float *left, const float *right, size_t taps, zgx_text_fn error, void *data, void *user);
void zgx_hrtf_set_release(const void *set);
/* set null: a spherical head; values azimuth, elevation (degrees; NaN 0). */
const void *zgx_bus_add_binaural(const void *bus, const void *set, const float *values, const void *const *states);

/* encoding: 0 16-bit, 1 24-bit, 2 32-bit float. */
bool zgx_wav_write(const uint8_t *path, size_t path_len, const float *samples, size_t len, uint32_t channels, uint32_t rate, uint32_t encoding, zgx_text_fn error, void *data, void *user);
typedef void (*zgx_samples_fn)(void *data, void *user, const float *at, size_t len, uint32_t channels, uint32_t rate);
bool zgx_wav_read(const uint8_t *at, size_t len, zgx_samples_fn f, zgx_text_fn error, void *data, void *user);

/* Sound in space (crates/zgx-c/src/embed/spatial.rs, zgx-audio's
 * spatial): metres, right-handed, y up, the listener looking down -z by
 * default. A falloff's kind: 0 inverse, 1 linear, 2 exponential; `curve`
 * (if given) the app's own, called on this thread. */
typedef float (*zgx_falloff_fn)(void *data, void *user, float distance);
typedef struct zgx_falloff {
    uint32_t kind;
    float reference, max, rolloff;
    zgx_falloff_fn curve;
    void *data, *user;
} zgx_falloff;
typedef struct zgx_cone {
    float inner, outer, outer_gain;  /* degrees, full angles */
} zgx_cone;
typedef struct zgx_listener {
    float position[3], forward[3], up[3], velocity[3];
} zgx_listener;
typedef struct zgx_emitter {
    zgx_falloff falloff;
    bool coned;
    zgx_cone cone;
    float facing[3];
    float gain, doppler;
} zgx_emitter;
typedef struct zgx_spatial_placement {
    float gain, pan, pitch, cutoff;
} zgx_spatial_placement;
void zgx_spatial_place(const zgx_emitter *e, const float position[3], const float velocity[3], const zgx_listener *l, zgx_spatial_placement *out);
bool zgx_spatial_update(const void *voice, const void *air, const zgx_emitter *e, const float position[3], const float velocity[3], const zgx_listener *l, double until_next, zgx_spatial_placement *out);
float zgx_spatial_falloff(const zgx_falloff *f, float distance);
float zgx_spatial_cone(const zgx_cone *c, const float facing[3], const float to_listener[3]);
float zgx_spatial_air_cutoff(float distance);
float zgx_spatial_doppler(const float emitter[3], const float emitter_velocity[3], const float listener[3], const float listener_velocity[3], float factor);
void zgx_spatial_equal_power(float pan, float out[2]);
void zgx_spatial_vbap(const float *speakers, float azimuth, float *gains, size_t len);
float zgx_spatial_pan(const zgx_listener *l, const float point[3]);

/* 3D scenes (crates/zgx-c/src/embed/scene3d.rs, zgx-c's `scene3d`
 * feature): a world of meshes, groups, lights, glTF models and an
 * environment, shown by a node of kind SCENE3D (its SCENE property's `a` the
 * scene). Objects and lights by id (0 none); colours sRGB, 0 to 1;
 * rotations degrees about X, then Y, then Z. Models and environments read
 * off the thread, delivered at an app's next turn (a headless one's at
 * zgx_scene_update). */
typedef struct zgx_camera {
    float position[3], target[3];
    float fov;                       /* degrees top to bottom; orthographic: units */
    float near, far;
    bool orthographic;
} zgx_camera;
typedef struct zgx_transform {
    float position[3], rotation[3], scale[3];
    float quaternion[4];             /* x, y, z, w: in place of rotation if use_quaternion */
    bool use_quaternion;
} zgx_transform;
typedef struct zgx_material {
    float color[4];                  /* sRGB and opacity */
    float metallic, roughness;
    float emissive[3];
    bool unlit, double_sided;
} zgx_material;
typedef struct zgx_shape {
    uint32_t kind;                   /* 0 box, 1 sphere, 2 plane, 3 cylinder, 4 cone, 5 torus */
    float size[3];
    float radius, height, tube;
    uint32_t segments;
} zgx_shape;
typedef struct zgx_triangles {
    const float *positions; size_t positions_len;
    const uint32_t *indices; size_t indices_len;     /* null: three vertices a triangle */
    const float *normals; size_t normals_len;
    const float *colors; size_t colors_len;
    const float *face_normals; size_t face_normals_len;
    const float *face_colors; size_t face_colors_len;
    const float *uvs; size_t uvs_len;
    bool flat;
    /* Of a mesh not drawn flat: */
    const float *second_uvs; size_t second_uvs_len;
    const uint16_t *joints; size_t joints_len;       /* four a vertex */
    const float *weights; size_t weights_len;        /* four a vertex */
    size_t morph_targets;
    const float *morph_positions; size_t morph_positions_len; /* three a vertex a target */
    const float *morph_normals; size_t morph_normals_len;
} zgx_triangles;
typedef struct zgx_transmission {
    float factor, ior, thickness;
    float color[3];
    float distance;
} zgx_transmission;
typedef struct zgx_placement {
    float offset[2], rotation, scale[2];
    uint32_t uv_set;
    uint32_t wrap[2];                /* 0 repeat, 1 clamp, 2 mirror */
} zgx_placement;
typedef struct zgx_light {
    uint32_t kind;                   /* 0 directional, 1 point, 2 hemisphere */
    float color[3], ground[3];
    float intensity;
    float direction[3], position[3];
    float range;
} zgx_light;
typedef struct zgx_hit {
    uint64_t object;
    float point[3];
    float distance;
} zgx_hit;

void *zgx_scene_new(void);
void zgx_scene_release(void *scene);
void zgx_scene_background(const void *scene, uint32_t rgba, bool on);
/* tone_mapping: 0 neutral, 1 ACES, 2 linear. */
void zgx_scene_look(const void *scene, bool shadows, uint32_t tone_mapping, float exposure, uint32_t samples);
void zgx_scene_exposure(const void *scene, float stops);
void zgx_scene_set_camera(const void *scene, const zgx_camera *camera);
void zgx_scene_camera(const void *scene, zgx_camera *out);
/* view and projection: 16 floats each, column by column, depth 0 near to 1 far. */
void zgx_camera_matrices(const zgx_camera *camera, float aspect, float view[16], float projection[16]);
/* shape null: a group. */
uint64_t zgx_scene_add(const void *scene, const zgx_shape *shape, const zgx_material *material, uint64_t parent, const zgx_transform *transform);
uint64_t zgx_scene_add_triangles(const void *scene, const zgx_triangles *triangles, const zgx_material *material, uint64_t parent, const zgx_transform *transform, zgx_text_fn error, void *data, void *user);
void zgx_scene_remove(const void *scene, uint64_t object);
void zgx_scene_set_transform(const void *scene, uint64_t object, const zgx_transform *transform);
void zgx_scene_set_material(const void *scene, uint64_t object, const zgx_material *material);
void zgx_scene_set_visible(const void *scene, uint64_t object, bool visible);
uint64_t zgx_scene_parent(const void *scene, uint64_t object);
/* Its transform (as a quaternion), material and visibility; false if it's gone. */
bool zgx_scene_object(const void *scene, uint64_t object, zgx_transform *transform, zgx_material *material, bool *visible);
void zgx_scene_set_parent(const void *scene, uint64_t object, uint64_t parent);
bool zgx_scene_world_matrix(const void *scene, uint64_t object, float out[16]);
bool zgx_scene_set_skin(const void *scene, uint64_t object, const uint64_t *joints, const float (*inverse_binds)[16], size_t len);
void zgx_scene_set_double_sided(const void *scene, uint64_t object, bool on);
void zgx_scene_set_alpha_cutoff(const void *scene, uint64_t object, float cutoff);
void zgx_scene_set_morph_weights(const void *scene, uint64_t object, const float *weights, size_t len);
void zgx_scene_set_transmission(const void *scene, uint64_t object, const zgx_transmission *t);
void zgx_scene_set_clearcoat(const void *scene, uint64_t object, float factor, float roughness);
void zgx_scene_set_specular(const void *scene, uint64_t object, float factor, const float color[3], float ior);
bool zgx_scene_transmission(const void *scene, uint64_t object, zgx_transmission *out);
bool zgx_scene_clearcoat(const void *scene, uint64_t object, float out[2]);
/* out: factor, colour (sRGB), index of refraction. */
bool zgx_scene_specular(const void *scene, uint64_t object, float out[5]);
void *zgx_texture_decode(const uint8_t *at, size_t len, zgx_text_fn error, void *data, void *user);
void zgx_texture_release(void *texture);
void zgx_texture_size(const void *texture, uint32_t out[2]);
/* Four bytes a pixel, sRGB and alpha, rows top to bottom. */
void *zgx_texture_from_pixels(uint32_t width, uint32_t height, const uint8_t *pixels, size_t len, zgx_text_fn error, void *data, void *user);
/* map: 0 base colour, 1 metal and roughness, 2 normal, 3 emission, 4
 * occlusion, 5 transmission, 6 thickness, 7 clear coat, 8 its roughness, 9
 * its normal. */
void zgx_scene_set_map(const void *scene, uint64_t object, uint32_t map, const void *texture, const zgx_placement *placement);
/* The caller's texture to release, or null. */
void *zgx_scene_map(const void *scene, uint64_t object, uint32_t map, zgx_placement *placement);
uint64_t zgx_scene_add_light(const void *scene, const zgx_light *light);
void zgx_scene_set_light(const void *scene, uint64_t id, const zgx_light *light);
void zgx_scene_remove_light(const void *scene, uint64_t id);
void zgx_scene_set_light_parent(const void *scene, uint64_t light, uint64_t parent);
void zgx_scene_set_spot(const void *scene, uint64_t light, const float direction[3], float inner, float outer);
bool zgx_scene_pick(const void *scene, float x, float y, float width, float height, zgx_hit *out);
void zgx_scene_update(void);
void *zgx_environment_studio(void);
void *zgx_environment_load(const uint8_t *path, size_t len);
void *zgx_environment_from_hdr(const uint8_t *at, size_t len);
/* Linear red, green, blue a pixel; a cube's faces +x, -x, +y, -y, +z, -z. */
void *zgx_environment_from_equirect(uint32_t width, uint32_t height, const float *rgb, size_t len);
void *zgx_environment_from_cube(uint32_t side, const float *const faces[6], size_t len);
bool zgx_environment_ready(const void *env);
bool zgx_environment_error(const void *env, zgx_text_fn f, void *data, void *user);
void zgx_environment_release(void *env);
void zgx_scene_set_environment(const void *scene, const void *env, float intensity, float degrees);
void *zgx_model_load(const uint8_t *path, size_t len);
void *zgx_model_from_bytes(const uint8_t *at, size_t len);
bool zgx_model_ready(const void *model);
bool zgx_model_error(const void *model, zgx_text_fn f, void *data, void *user);
void zgx_model_release(void *model);
int64_t zgx_model_clips(const void *model);
float zgx_model_clip(const void *model, size_t index, zgx_text_fn f, void *data, void *user);
/* out: lowest corner, then highest. */
bool zgx_model_bounds(const void *model, float out[6]);
uint64_t zgx_scene_add_model(const void *scene, const void *model, uint64_t parent, const zgx_transform *transform, float fit);
/* name empty: clip `index` (below 0 none); seconds below 0: played round and round. */
void zgx_scene_model_clip(const void *scene, uint64_t group, const uint8_t *name, size_t len, int64_t index, float seconds);
/* Each writes up to room and returns how many there are. */
size_t zgx_scene_model_cameras(const void *scene, uint64_t group, zgx_camera *out, size_t room);
size_t zgx_scene_model_lights(const void *scene, uint64_t group, uint64_t *out, size_t room);

/* Videos (zgx-video; the library's `video` feature): an interface played on
 * a virtual clock, a frame at a time, written to a file. A composition is a
 * Luau script's (zgx_video_render) or a view built for each stage
 * (zgx_video_render_view), its states in the stage's runtime and its time
 * the clock's frame, a number state followed where it's read. */
/* Formats: 0 by the output's extension, 1 H.264, 2 HEVC, 3 ProRes 4444,
 * 4 VP9 in WebM, 5 AV1, 6 numbered PNGs, 7 a GIF. A zero is a default. */
typedef struct {
    zgx_str output, script, composition, props; /* props: JSON */
    uint32_t format;
    float scale;
    double fps;
    bool ranged; /* keep frames first to last of the file */
    uint64_t first, last;
    bool transparent;
    uint32_t quality, samples;
    double shutter;
    bool mute;
    double hold_timeout; /* seconds */
    uint32_t concurrency;
    uint64_t every_nth;
} zgx_render_options;
typedef struct {
    uint64_t frames;
    uint32_t width, height;
    double elapsed, rate;
} zgx_render_report;
typedef bool (*zgx_render_progress_fn)(void *data, void *user, uint64_t done, uint64_t total);
bool zgx_video_render(const zgx_render_options *options, zgx_render_progress_fn progress, zgx_text_fn error, void *data, void *user, zgx_render_report *out);
/* zgx_video_render, what it did told to `done` (or why not to `error`)
 * rather than returned: on the desktop before it returns; in a page (the
 * library's `video-render`), once the file is written, its frames drawn
 * and encoded at the page's later turns. */
typedef void (*zgx_render_done_fn)(void *data, void *user, const zgx_render_report *report);
void zgx_video_render_then(const zgx_render_options *options, zgx_render_progress_fn progress, zgx_render_done_fn done, zgx_text_fn error, void *data, void *user);
typedef struct {
    float width, height;
    double fps;
    uint64_t duration;
} zgx_video_composition;
/* A sequence's time: `frame` a number state (lent while the view lives),
 * less `offset`, for `duration` frames, at `fps`. */
typedef struct {
    const void *frame;
    double offset, duration, fps;
} zgx_video_clock;
/* Builds a composition's view on its stage's `runtime`: a view
 * zgx_view_build made. */
typedef zgx_view *(*zgx_video_view_fn)(void *data, void *user, const zgx_runtime *runtime, const zgx_video_clock *clock);
bool zgx_video_render_view(const zgx_video_composition *c, const zgx_render_options *options, zgx_video_view_fn build, zgx_render_progress_fn progress, zgx_text_fn error, void *data, void *user, zgx_render_report *out);
/* zgx_video_render_view, told as zgx_video_render_then tells; `enter` (if
 * given) hears true as the render's work begins and false as it ends, and
 * `build` is called only in between: around the call on the desktop, and
 * in a page around each of the page's turns the render takes. */
typedef void (*zgx_video_enter_fn)(void *data, void *user, bool entering);
void zgx_video_render_view_then(const zgx_video_composition *c, const zgx_render_options *options, zgx_video_view_fn build, zgx_video_enter_fn enter, zgx_render_progress_fn progress, zgx_render_done_fn done, zgx_text_fn error, void *data, void *user);
typedef struct zgx_video_still zgx_video_still;
/* Null, and why to `error`, if it couldn't be drawn. */
zgx_video_still *zgx_video_render_still(const zgx_render_options *options, uint64_t frame, uint32_t max_width, zgx_text_fn error, void *data, void *user);
const uint8_t *zgx_video_still_pixels(const zgx_video_still *still, uint32_t size[2], size_t *len);
bool zgx_video_still_write_png(const zgx_video_still *still, zgx_str path, zgx_text_fn error, void *data, void *user);
void zgx_video_still_release(zgx_video_still *still);
/* zgx_video_render_still and zgx_video_still_write_png, told rather than
 * returned: on the desktop before they return; in a page (the library's
 * `video-render`), once drawn or written at the page's later turns. The
 * still `done` hears is the caller's to let go; one written may be let go
 * once the call returns. */
typedef void (*zgx_video_still_fn)(void *data, void *user, zgx_video_still *still);
typedef void (*zgx_written_fn)(void *data, void *user);
void zgx_video_render_still_then(const zgx_render_options *options, uint64_t frame, uint32_t max_width, zgx_video_still_fn done, zgx_text_fn error, void *data, void *user);
void zgx_video_still_write_png_then(const zgx_video_still *still, zgx_str path, zgx_written_fn done, zgx_text_fn error, void *data, void *user);
/* A script's composition, its texts lent for the call. */
typedef struct {
    zgx_str id;
    float width, height;
    double fps;
    uint64_t duration;
    zgx_str props, defaults, schema; /* JSON */
} zgx_composition_info;
typedef void (*zgx_composition_fn)(void *data, void *user, const zgx_composition_info *c);
bool zgx_video_compositions(zgx_str script, zgx_str selected, zgx_str props, zgx_composition_fn each, zgx_text_fn error, void *data, void *user);

/* A stage: a view on a virtual clock of its own, drawn offscreen; one a
 * thread at a time. Background 0xRRGGBBAA. */
typedef struct {
    float width, height;
    double fps;
    float scale;
    uint32_t background;
    const zgx_str *fonts;
    size_t font_count;
} zgx_stage_options;
typedef struct zgx_video_stage zgx_video_stage;
typedef zgx_view *(*zgx_stage_fn)(void *data, void *user, const zgx_runtime *runtime);
/* The GPU stages and films draw with, `done` told once it's there (or why
 * not to `error`): on the desktop at once, each stage finding its own; in
 * a page, the device asked of the browser, once given. */
void zgx_video_gpu_then(zgx_written_fn done, zgx_text_fn error, void *data, void *user);
zgx_video_stage *zgx_video_stage_new(const zgx_stage_options *options, zgx_stage_fn build, zgx_text_fn error, void *data, void *user);
uint64_t zgx_video_stage_frame(zgx_video_stage *stage);
double zgx_video_stage_time_of(zgx_video_stage *stage, uint64_t frame);
void zgx_video_stage_pixel_size(zgx_video_stage *stage, uint32_t out[2]);
/* On a frame (`to` false) or to `frame`, drawing nothing. */
bool zgx_video_stage_step(zgx_video_stage *stage, bool to, uint64_t frame, zgx_text_fn error, void *data, void *user);
void zgx_video_stage_settle(zgx_video_stage *stage);
/* RGBA, premultiplied, width * height * 4 bytes. */
bool zgx_video_stage_draw(zgx_video_stage *stage, uint8_t *out, size_t len, zgx_text_fn error, void *data, void *user);
/* zgx_video_stage_draw, `done` told once drawn into `out` (or why not to
 * `error`), `enter` told true before the view may be built and false
 * after: on the desktop around the call, in a page (the library's
 * `video-render`) around each of its turns the draw takes. `stage` and
 * `out` stay live, and the stage unused, until told. */
void zgx_video_stage_draw_then(zgx_video_stage *stage, uint8_t *out, size_t len, zgx_video_enter_fn enter, zgx_written_fn done, zgx_text_fn error, void *data, void *user);
void zgx_video_stage_release(zgx_video_stage *stage);

/* A film: a composition's frames of a file on a stage, the caller's view
 * or a script's. */
typedef struct zgx_video_film zgx_video_film;
typedef struct {
    double output_fps;
    uint32_t per_frame, samples;
} zgx_ticks;
zgx_ticks zgx_video_ticks(double fps, double file_fps, uint32_t samples, double shutter);
zgx_video_film *zgx_video_film_new(const zgx_video_composition *c, const zgx_render_options *options, zgx_video_view_fn build, zgx_text_fn error, void *data, void *user);
zgx_video_film *zgx_video_film_of_script(const zgx_render_options *options, zgx_text_fn error, void *data, void *user);
/* Its file's frames; its ticks and the frame it stands at, if asked. */
uint64_t zgx_video_film_frames(zgx_video_film *film, zgx_ticks *out, uint64_t *at);
/* Its stage, lent while it lives (not to release). */
zgx_video_stage *zgx_video_film_stage(zgx_video_film *film);
bool zgx_video_film_step_to(zgx_video_film *film, uint64_t frame, bool composition, zgx_text_fn error, void *data, void *user);
bool zgx_video_film_skips_frames(zgx_video_film *film);
bool zgx_video_film_draw(zgx_video_film *film, uint64_t frame, double hold_timeout, uint8_t *out, size_t len, zgx_text_fn error, void *data, void *user);
/* zgx_video_film_draw, told as zgx_video_stage_draw_then tells. */
void zgx_video_film_draw_then(zgx_video_film *film, uint64_t frame, double hold_timeout, uint8_t *out, size_t len, zgx_video_enter_fn enter, zgx_written_fn done, zgx_text_fn error, void *data, void *user);
bool zgx_video_film_composition(zgx_video_film *film, zgx_composition_fn f, void *data, void *user);
/* A sequence a script showed; duration -1 on to the end. */
typedef void (*zgx_track_fn)(void *data, void *user, const uint8_t *name, size_t len, uint64_t from, int64_t duration);
void zgx_video_film_tracks(zgx_video_film *film, zgx_track_fn f, void *data, void *user);
typedef struct {
    zgx_str src;
    uint64_t from;
    bool timed;
    uint64_t duration, trim;
    double volume;
    uint64_t fade_in, fade_out;
    bool looped, optional;
    const float *volumes;
    size_t volumes_len;
} zgx_audio_clip;
typedef void (*zgx_audio_clip_fn)(void *data, void *user, const zgx_audio_clip *clip);
void zgx_video_film_audio(zgx_video_film *film, zgx_audio_clip_fn f, void *data, void *user);
void zgx_video_film_release(zgx_video_film *film);

/* Formats and encoding. */
uint32_t zgx_video_format_named(zgx_str name);
uint32_t zgx_video_format_of_path(zgx_str path);
/* `which` 0 keeps alpha, 1 encoded by ffmpeg. */
bool zgx_video_format_is(uint32_t format, uint32_t which);
bool zgx_video_ffmpeg(zgx_text_fn f, void *data, void *user);
/* `parts` (segments of one encoding in `format`) joined into `output`
 * without encoding again, the WAV `audio` muxed in if given. */
bool zgx_video_concat(const zgx_str *parts, size_t len, zgx_str output, uint32_t format, zgx_str audio, zgx_text_fn error,
                      void *data, void *user);
/* zgx_video_concat, `done` told once written (or why not to `error`): on
 * the desktop before it returns; in a page (`video-render`), which reads
 * back MP4s and WebMs this library wrote and joins them itself, once
 * written where the page may write. */
void zgx_video_concat_then(const zgx_str *parts, size_t len, zgx_str output, uint32_t format, zgx_str audio, zgx_written_fn done, zgx_text_fn error, void *data, void *user);
/* The file a script starts at: `path` if a file, else its directory's
 * video.luau, app.luau, main.luau or init.luau. */
bool zgx_video_entry_of(zgx_str path, zgx_text_fn f, zgx_text_fn error, void *data, void *user);
/* A script followed as it's saved, on this thread's tasks: `listed` told as
 * each load lists its compositions (the first during the call), `failed` a
 * load's error; null, why to `error`, with no script there. `free` once
 * released and its task has ended. */
typedef struct zgx_video_watch zgx_video_watch;
zgx_video_watch *zgx_video_watch_new(zgx_str script, zgx_callback listed, zgx_text_fn failed, zgx_text_fn error, void *data,
                                     void *user, zgx_free free);
size_t zgx_video_watch_compositions(const zgx_video_watch *watch, zgx_composition_fn each, void *data, void *user);
void zgx_video_watch_release(zgx_video_watch *watch);
typedef struct {
    uint32_t format;
    zgx_str output;
    uint32_t width, height;
    double fps;
    uint32_t quality;
    zgx_str audio; /* a WAV to mux in */
    size_t first_index;
} zgx_encode_options;
typedef struct zgx_video_sink zgx_video_sink;
zgx_video_sink *zgx_video_sink_start(const zgx_encode_options *options, zgx_text_fn error, void *data, void *user);
bool zgx_video_sink_push(zgx_video_sink *sink, const uint8_t *pixels, size_t len, zgx_text_fn error, void *data, void *user);
/* Waits for the file and lets go of the sink. */
bool zgx_video_sink_finish(zgx_video_sink *sink, zgx_text_fn error, void *data, void *user);
/* The encoder, told rather than waited for: on the desktop before each
 * returns; in a page (`video-render`), the browser's encoder opened, a
 * frame taken (copied at the call; the next waits for `done`) and the file
 * written at its later turns. finish lets go of `sink` at the call. */
typedef void (*zgx_video_sink_fn)(void *data, void *user, zgx_video_sink *sink);
void zgx_video_sink_start_then(const zgx_encode_options *options, zgx_video_sink_fn done, zgx_text_fn error, void *data, void *user);
void zgx_video_sink_push_then(zgx_video_sink *sink, const uint8_t *pixels, size_t len, zgx_written_fn done, zgx_text_fn error, void *data, void *user);
void zgx_video_sink_finish_then(zgx_video_sink *sink, zgx_written_fn done, zgx_text_fn error, void *data, void *user);

/* Sounds: interleaved stereo at 48 kHz. */
typedef struct zgx_video_sound zgx_video_sound;
zgx_video_sound *zgx_video_sound_decode(zgx_str path, zgx_text_fn error, void *data, void *user);
zgx_video_sound *zgx_video_sound_new(const float *samples, size_t len);
const float *zgx_video_sound_samples(const zgx_video_sound *sound, size_t *len);
void zgx_video_sound_release(zgx_video_sound *sound);
typedef struct {
    size_t count;
    float low, high, floor_db;
} zgx_bars;
void zgx_video_bars(const zgx_video_sound *sound, double seconds, const zgx_bars *bars, float *out);
float zgx_video_level(const zgx_video_sound *sound, double seconds, float floor_db);
void zgx_video_waveform(const zgx_video_sound *sound, double seconds, double span, float *out, size_t count);
zgx_video_sound *zgx_video_mix(const zgx_audio_clip *clips, size_t count, double fps, uint64_t frames);
bool zgx_video_write_wav(zgx_str path, const float *samples, size_t len, zgx_text_fn error, void *data, void *user);
/* The same as a WAV file's bytes, lent to `f` for the call (a page has no
   disk: write them with zgx_write_file). */
void zgx_video_wav_bytes(const float *samples, size_t len, zgx_text_fn f, void *data, void *user);
typedef void (*zgx_cue_fn)(void *data, void *user, double start, double end, const uint8_t *text, size_t len);
size_t zgx_video_captions(zgx_str text, zgx_cue_fn f, void *data, void *user);

/* Time. Eases: 0 linear, 1 in quad, 2 out quad, 3 in cubic, 4 out cubic,
 * 5 in-out cubic, 6 out expo, 7 out back. */
double zgx_video_ease(uint32_t ease, double x);
typedef double (*zgx_ease_fn)(void *data, double x);
double zgx_video_interpolate(double x, const double *input, const double *output, size_t count, uint32_t ease, zgx_ease_fn own, void *data, bool clamp);
typedef struct {
    double from, to, stiffness, damping, mass, velocity, delay;
    bool overshoot;
} zgx_spring;
double zgx_video_spring(double frame, double fps, const zgx_spring *spring);

/* A player of a script's compositions, live in any app: its picture is
 * the host view zgx_video_player_name names. Events: kind 0 a frame
 * (pixels lent, or none), 1 opened (text its name), 2 tracks, 3 stopped,
 * 4 an error (text). */
typedef struct zgx_video_player zgx_video_player;
typedef struct {
    uint32_t kind;
    uint64_t frame;
    uint32_t width, height;
    const uint8_t *pixels;
    size_t pixels_len;
    zgx_str text;
} zgx_player_event;
typedef void (*zgx_player_event_fn)(void *data, void *user, const zgx_player_event *event);
zgx_video_player *zgx_video_player_new(const zgx_runtime *runtime, zgx_str path, float scale, zgx_text_fn error, void *data, void *user);
const uint8_t *zgx_video_player_name(const zgx_video_player *p, size_t *len);
void zgx_video_player_listen(const zgx_video_player *p, zgx_player_event_fn f, void *data, void *user);
bool zgx_video_player_open(const zgx_video_player *p, zgx_str id, zgx_str props, uint64_t frame, zgx_text_fn error, void *data, void *user);
void zgx_video_player_seek(const zgx_video_player *p, uint64_t frame);
/* `which` 0 play, 1 loop, 2 seen. */
void zgx_video_player_set(const zgx_video_player *p, uint32_t which, bool on);
void zgx_video_player_reload(const zgx_video_player *p);
uint64_t zgx_video_player_frame(const zgx_video_player *p, bool *playing);
bool zgx_video_player_error(const zgx_video_player *p, zgx_text_fn f, void *data, void *user);
bool zgx_video_player_composition(const zgx_video_player *p, zgx_composition_fn f, void *data, void *user);
void zgx_video_player_tracks(const zgx_video_player *p, zgx_track_fn f, void *data, void *user);
void zgx_video_player_release(zgx_video_player *p);

#ifdef __cplusplus
}
#endif

#endif
