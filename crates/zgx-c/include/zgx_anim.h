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

#ifdef __cplusplus
}
#endif

#endif
