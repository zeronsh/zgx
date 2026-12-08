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
	ZGX_ANIME_TARGET_FN = 7  /* ptr: a zgx_anime_target_fn (a value per target) */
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
const zgx_animation *zgx_animate(const uint8_t *targets, size_t len, zgx_anime_table *params, zgx_text_fn why, void *data, void *user);
/* Sets `props` (taken) now (anime.utils.set). */
bool zgx_anime_set(const uint8_t *targets, size_t len, zgx_anime_table *props, zgx_text_fn why, void *data, void *user);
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

#ifdef __cplusplus
}
#endif

#endif
