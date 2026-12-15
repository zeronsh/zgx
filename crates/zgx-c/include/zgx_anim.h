/* zgx's `anim` area (crates/zgx-c/src/anim.rs): included by zgx.h. */
#ifndef ZGX_ANIM_H
#define ZGX_ANIM_H

#ifdef __cplusplus
extern "C" {
#endif

/* A binding's curve, for a ZGX_EXTRA_ANIM property's `b`: made once for its
 * parameters, kept for the thread (nothing releases it). `from` and `to`
 * are what 0 and 1 map to (a number, a colour or a token; tag 0 for none).
 * Null, `why` told, for an ease or duration that isn't one. */
typedef struct {
	uint32_t curve; /* 0 tween, 1 spring, 2 loop */
	float ms, stiffness, damping;
	uint32_t yoyo;
	double fps;
	const uint8_t *ease;
	size_t ease_len;
	zgx_prop from, to;
} zgx_raw_anim;
const void *zgx_anim(const zgx_raw_anim *raw, zgx_text_fn why, void *data, void *user);
/* A number state following `state` (of the type `tag` says) along `spec`'s
 * tween or spring, eased in Rust a frame at a time: for what follows a number
 * with no view (a sound's gain). The caller's until zgx_state_num_release. */
const void *zgx_eased(uint8_t tag, const void *state, const void *spec, zgx_text_fn why, void *data, void *user);

/* A number state run to `target` on a spring, frame by frame in Rust; `done`
 * as it rests. `from` NaN: where the state is. The run is the caller's until
 * zgx_spring_stop, which gives its speed. */
typedef struct {
	float stiffness, damping, response, bounce;
	double velocity, from;
	float delay, most;
} zgx_raw_spring_to;
typedef struct zgx_spring_run zgx_spring_run;
const zgx_spring_run *zgx_spring_to(const void *state, double target, const zgx_raw_spring_to *params, zgx_callback done, void *data, void *user);
double zgx_spring_stop(const zgx_spring_run *run);

/* anime: animations of named elements (`#id`, `.class`), played in Rust as
 * a script's anime.animate are. Parameters are tables: zgx_anime_table_new
 * makes one, zgx_anime_put fills it (a null key adds to its list), and
 * zgx_animate (or a table it's put in) takes it. */
typedef struct zgx_anime_table zgx_anime_table;
typedef struct zgx_animation zgx_animation;
enum {
	ZGX_ANIME_NIL = 0,
	ZGX_ANIME_BOOL = 1,   /* num: 0 false */
	ZGX_ANIME_NUM = 2,
	ZGX_ANIME_TEXT = 3,   /* text, len (copied) */
	ZGX_ANIME_TABLE = 4,  /* ptr: a zgx_anime_table, taken */
	ZGX_ANIME_CALLBACK = 5,  /* ptr: a zgx_anime_clip_fn */
	ZGX_ANIME_NUM_FN = 6,    /* ptr: a zgx_anime_num_fn (an ease, a modifier) */
	ZGX_ANIME_TARGET_FN = 7, /* ptr: a zgx_anime_target_fn (a value per target) */
	ZGX_ANIME_STAGGER = 8,   /* ptr: a zgx_anime_table, taken: `value` and the stagger's parameters */
	ZGX_ANIME_ROUND = 9,     /* num: decimals, a modifier rounding in Rust (utils.round(n)) */
	ZGX_ANIME_DRAG_FN = 16,  /* ptr: a zgx_draggable_fn (a draggable's callback) */
	ZGX_ANIME_PATH = 17,     /* ptr: a zgx_motion_path (lent); num: 0 x, 1 y, 2 its angle */
	ZGX_ANIME_SCROLL = 18    /* ptr: a zgx_anime_table, taken: autoplay following the scroll (onScroll) */
};
typedef struct {
	uint32_t tag;
	double num;
	const uint8_t *text;
	size_t len;
	const void *ptr;
	void *data, *user;
} zgx_anime_value;
/* The animation is lent for the call. */
typedef void (*zgx_anime_clip_fn)(const zgx_animation *animation, void *data, void *user);
typedef double (*zgx_anime_num_fn)(double n, void *data, void *user);
/* Writes target `index` of `count`'s value to `out` (its text read at once). */
typedef void (*zgx_anime_target_fn)(uint32_t index, uint32_t count, zgx_anime_value *out, void *data, void *user);

zgx_anime_table *zgx_anime_table_new(void);
void zgx_anime_table_free(zgx_anime_table *table);
void zgx_anime_put(zgx_anime_table *table, const uint8_t *key, size_t key_len, const zgx_anime_value *value);
/* The animation, the caller's until zgx_animation_release (it plays on
 * without it); null, `why` told, where nothing shows or a parameter isn't one. */
/* Makes the showing interface's animation engine now if it has none: what
 * is built after names elements animations find at once. Whether one is
 * there (none before an interface shows). */
bool zgx_anime_ready(void);
const zgx_animation *zgx_animate(const uint8_t *targets, size_t len, zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
/* Sets `props` (taken) now (anime.utils.set). */
bool zgx_anime_set(const uint8_t *targets, size_t len, zgx_anime_table *props, zgx_text_fn why, void *data, void *user);
/* Number states animated as a Luau state or table is: each state a target
 * of its own, its number animated whatever the property is named (`fields`
 * false), or one target whose properties are the states, each by `name`
 * (`fields` true). */
typedef struct zgx_anime_state {
    zgx_str name;
    const void *state;
} zgx_anime_state;
const zgx_animation *zgx_animate_states(const zgx_anime_state *states, size_t count, bool fields, zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
bool zgx_anime_set_states(const zgx_anime_state *states, size_t count, bool fields, zgx_anime_table *props, zgx_text_fn why, void *data, void *user);
enum {
	ZGX_ANIME_PLAY = 0, ZGX_ANIME_PAUSE = 1, ZGX_ANIME_RESUME = 2, ZGX_ANIME_RESTART = 3,
	ZGX_ANIME_REVERSE = 4, ZGX_ANIME_ALTERNATE = 5, ZGX_ANIME_COMPLETE = 6, ZGX_ANIME_CANCEL = 7,
	ZGX_ANIME_REVERT = 8, ZGX_ANIME_RESET = 9, ZGX_ANIME_REFRESH = 10, ZGX_ANIME_INIT = 11,
	ZGX_ANIME_SEEK = 12,          /* arg: ms */
	ZGX_ANIME_STRETCH = 13,       /* arg: ms */
	ZGX_ANIME_SET_SPEED = 14,
	ZGX_ANIME_SET_PROGRESS = 15,  /* arg: 0 to 1 */
	ZGX_ANIME_SET_PAUSED = 16,    /* arg: 0 resumes */
	/* What it reads: */
	ZGX_ANIME_CURRENT_TIME = 32, ZGX_ANIME_DURATION = 33, ZGX_ANIME_ITERATION_DURATION = 34,
	ZGX_ANIME_PROGRESS = 35, ZGX_ANIME_ITERATION_PROGRESS = 36, ZGX_ANIME_ITERATION_CURRENT_TIME = 37,
	ZGX_ANIME_CURRENT_ITERATION = 38, ZGX_ANIME_PAUSED = 39, ZGX_ANIME_BEGAN = 40,
	ZGX_ANIME_COMPLETED = 41, ZGX_ANIME_REVERSED = 42, ZGX_ANIME_SPEED = 43, ZGX_ANIME_ID = 44
};
/* Does `op` with `arg`, or reads it: what it read (a boolean 0 or 1). */
double zgx_animation_do(const zgx_animation *animation, uint32_t op, double arg);
/* Calls `f` once it completes, at once if it has. */
void zgx_animation_then(const zgx_animation *animation, zgx_anime_clip_fn f, void *data, void *user);
void zgx_animation_release(const zgx_animation *animation);

/* An animatable (anime.createAnimatable) of what `targets` names: each
 * property `params` (taken) names (a table of its own parameters, or a
 * number, its duration) animated to a value by zgx_animatable_to;
 * duration, ease, modifier and composition are every property's. The
 * caller's until zgx_animatable_release; null, `why` told, for a parameter
 * that isn't one. */
typedef struct zgx_animatable zgx_animatable;
const zgx_animatable *zgx_anime_animatable(const uint8_t *targets, size_t len, zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
/* To `value`, in `duration` ms and by `ease` where given (NaN, null: its own). */
bool zgx_animatable_to(const zgx_animatable *animatable, const uint8_t *name, size_t len, const zgx_anime_value *value, double duration, const uint8_t *ease, size_t ease_len, zgx_text_fn why, void *data, void *user);
/* As zgx_anime_get, of its first target. */
uint32_t zgx_animatable_get(const zgx_animatable *animatable, const uint8_t *name, size_t len, double *num, zgx_text_fn text, void *data, void *user);
/* Stops what it plays where it is, or (`revert`) as it was before. */
void zgx_animatable_stop(const zgx_animatable *animatable, bool revert);
void zgx_animatable_release(const zgx_animatable *animatable);

/* A scope (anime.createScope): the animations made in zgx_scope_add take
 * `defaults` (taken, or null) and revert together. The caller's until
 * zgx_scope_release. */
typedef struct zgx_scope zgx_scope;
typedef void (*zgx_scope_fn)(const zgx_scope *scope, void *data, void *user);
const zgx_scope *zgx_anime_scope(zgx_anime_table *defaults);
/* Calls `f`; false where nothing shows yet. */
bool zgx_scope_add(const zgx_scope *scope, zgx_scope_fn f, void *data, void *user);
void zgx_scope_revert(const zgx_scope *scope);
void zgx_scope_release(const zgx_scope *scope);

/* anime.spring({ bounce, duration }) (duration ms): writes the mass,
 * stiffness, damping and velocity of the "spring(m,k,c,v)" ease it is. */
void zgx_anime_spring(double bounce, double duration, double out[4]);

/* Timelines and timers (anime.createTimeline, createTimer): `params` taken,
 * or null. A timeline plays what is added to it at `at` (null: after what it
 * has; a number, "+=100", "<", "label"...). Null targets add a timer of
 * `params`; `set` sets them at once there. */
const zgx_animation *zgx_anime_timeline(zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
const zgx_animation *zgx_anime_timer(zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
bool zgx_timeline_add(const zgx_animation *timeline, const uint8_t *targets, size_t len, zgx_anime_table *params, const zgx_anime_value *at, bool set, zgx_text_fn why, void *data, void *user);
/* zgx_timeline_add of number states, as zgx_animate_states takes them. */
bool zgx_timeline_add_states(const zgx_animation *timeline, const zgx_anime_state *states, size_t count, bool fields, zgx_anime_table *params, const zgx_anime_value *at, bool set, zgx_text_fn why, void *data, void *user);
bool zgx_timeline_call(const zgx_animation *timeline, zgx_anime_clip_fn f, void *data, void *user, const zgx_anime_value *at);
bool zgx_timeline_label(const zgx_animation *timeline, const uint8_t *name, size_t len, const zgx_anime_value *at);
bool zgx_timeline_sync(const zgx_animation *timeline, const zgx_animation *animation, const zgx_anime_value *at);
bool zgx_timeline_remove(const zgx_animation *timeline, const uint8_t *targets, size_t len);
/* Where label `name` is, in the engine's time unit; NaN for none. */
double zgx_animation_label(const zgx_animation *animation, const uint8_t *name, size_t len);

/* The shown interface's engine (anime.engine): NaN where nothing shows. */
enum {
	ZGX_ANIME_ENGINE_SPEED = 0, ZGX_ANIME_ENGINE_SET_SPEED = 1,
	ZGX_ANIME_ENGINE_FPS = 2, ZGX_ANIME_ENGINE_SET_FPS = 3, /* 0: every display frame */
	ZGX_ANIME_ENGINE_SECONDS = 4, ZGX_ANIME_ENGINE_SET_SECONDS = 5, /* times in seconds (1) or ms */
	ZGX_ANIME_ENGINE_CURRENT_TIME = 6, ZGX_ANIME_ENGINE_PAUSED = 7,
	ZGX_ANIME_ENGINE_PAUSE = 8, ZGX_ANIME_ENGINE_RESUME = 9
};
double zgx_anime_engine(uint32_t op, double arg);
/* utils.get: the first target's `property`, ZGX_ANIME_NUM in `num` or
 * ZGX_ANIME_TEXT told `text`; ZGX_ANIME_NIL for none. */
uint32_t zgx_anime_get(const uint8_t *targets, size_t len, const uint8_t *property, size_t prop_len, double *num, zgx_text_fn text, void *data, void *user);
/* utils.remove: stops every animation of what `targets` names. */
bool zgx_anime_remove(const uint8_t *targets, size_t len);
/* utils.cleanInlineStyles: of `targets`, or (null targets) `animation`'s;
 * only the `count` properties named if any. */
bool zgx_anime_clean(const uint8_t *targets, size_t len, const zgx_animation *animation, const uint8_t *const *props, const size_t *lens, size_t count);

/* Draggables (anime.createDraggable): the first element `target` names
 * dragged by `params` (taken, or null; `container` a selector or four
 * limits); the caller's until zgx_draggable_release, dragging on without it.
 * Null, `why` told, where nothing shows or a parameter isn't one. */
typedef struct zgx_draggable zgx_draggable;
/* The draggable is lent for the call. */
typedef void (*zgx_draggable_fn)(const zgx_draggable *draggable, void *data, void *user);
const zgx_draggable *zgx_anime_draggable(const uint8_t *target, size_t len, zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
enum {
	ZGX_DRAG_ENABLE = 0, ZGX_DRAG_DISABLE = 1, ZGX_DRAG_STOP = 2,
	ZGX_DRAG_RESET = 3,   /* back where it began, dragging on */
	ZGX_DRAG_REVERT = 4,  /* back where it began, dragging no more */
	ZGX_DRAG_SET_X = 5, ZGX_DRAG_SET_Y = 6, /* arg: where */
	/* What it reads: */
	ZGX_DRAG_X = 32, ZGX_DRAG_Y = 33, ZGX_DRAG_DRAGGING = 34, ZGX_DRAG_ENABLED = 35,
	ZGX_DRAG_VELOCITY = 36 /* px/ms */
};
double zgx_draggable_do(const zgx_draggable *draggable, uint32_t op, double arg);
void zgx_draggable_release(const zgx_draggable *draggable);

/* Motion paths (svg.createMotionPath): SVG path data `d`, for
 * ZGX_ANIME_PATH values; the caller's until zgx_motion_path_release
 * (animations along it keep theirs). Null, `why` told, for data that isn't
 * a path. */
typedef struct zgx_motion_path zgx_motion_path;
const zgx_motion_path *zgx_motion_path_new(const uint8_t *d, size_t len, zgx_text_fn why, void *data, void *user);
double zgx_motion_path_length(const zgx_motion_path *path);
void zgx_motion_path_release(const zgx_motion_path *path);

#ifdef __cplusplus
}
#endif

#endif
