/* zgx's C interface (crates/zgx-c): what the Odin bindings call, for any
 * language that calls C. Every function's contract is its documentation in
 * crates/zgx-c/src/lib.rs; the numbers (styles, words, tokens, kinds, tags)
 * are bindings/odin/zgx/generated.odin's. ABI 5 adds composition: owners
 * adding at, and filtering, the elements selectors name (docs/plugins.md).
 * ABI 6 adds inputs (kind 6: a string state both ways, a placeholder,
 * several lines, a submit), text states, and zgx_post from any thread.
 * An area's kinds and properties (0xF000 + area * 0x100 on) work once the
 * app enables the area: zgx_area_containers, zgx_area_events,
 * zgx_area_controls, zgx_area_overlays and zgx_area_editing (the others
 * always work), so a statically linked app links only the areas it uses;
 * markdown nodes draw once it calls zgx_markdown_view_on (zgx_text.h). */
#ifndef ZGX_H
#define ZGX_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define ZGX_ABI 6
#define ZGX_NODE_STYLED 1
#define ZGX_NODE_NAMED 2

/* A tree: nodes after their children, the last the root. */
typedef struct {
	uint16_t kind;
	uint16_t flags; /* ZGX_NODE_STYLED (1): a property has a slot, or a variant;
	                 * ZGX_NODE_NAMED (2): one is a selector's (0xF010-0xF014) */
	uint32_t props, props_len; /* into the tree's props */
	uint32_t kids, kids_len;   /* into the tree's kids: the children's nodes */
} zgx_node;

/* A property: a style (its index) or one past them (0xF000 on), its value
 * as its tag says: NUM, PERCENT as f64 bits in a; COLOR as 0xRRGGBBAA,
 * TOKEN, BOOL and WORD in word; STR as UTF-8 at a, b bytes long; PAIR as
 * two f64s' bits in a and b; CORNERS as four f32s' bits, as a script lists
 * them, the first two in a (low half first) and the last two in b; a
 * state's handle in a; FN a function in a, called with b and c. */
typedef struct {
	uint16_t prop;
	uint8_t tag;
	uint8_t slot; /* 0 its own; 1 hover, 2 active, 3 focus, 4 disabled */
	uint32_t word;
	uint64_t a, b, c;
} zgx_prop;

typedef struct {
	const zgx_node *nodes;
	size_t nodes_len;
	const zgx_prop *props;
	size_t props_len;
	const uint32_t *kids;
	size_t kids_len;
} zgx_tree;

/* A recipe's layer: axis 0xFFFF its base, 0xFFFE a compound rule (applying
 * where each axis's option is in when[axis], a mask; 0 any), else an axis's
 * option. */
typedef struct {
	uint16_t axis, option;
	uint32_t props, props_len;
	uint32_t when[4];
} zgx_layer;

typedef struct {
	const zgx_layer *layers;
	size_t layers_len;
	const zgx_prop *props;
	size_t props_len;
	uint16_t options[4]; /* options on each axis; 0, no such axis */
} zgx_recipe;

typedef struct zgx_view zgx_view;
typedef struct zgx_runtime zgx_runtime;
typedef struct zgx_app zgx_app;
typedef struct zgx_headless zgx_headless;

typedef void (*zgx_callback)(void *data, void *user);
/* Text by place and length (UTF-8). */
typedef struct zgx_str {
    const uint8_t *at;
    size_t len;
} zgx_str;
/* Each function zgx calls takes the two words it was given with it (a
 * property's b and c; a computed value's data and user). */
typedef void (*zgx_row)(void *data, void *user, uint64_t index, zgx_tree *out);
/* A keyed list's keys, one a row: count written at out. */
typedef void (*zgx_keys)(void *data, void *user, uint64_t count, uint64_t *out);
/* A keyed list's row: its item's key and place, and its place as an int
 * state, set as the item moves and live as long as the row. */
typedef void (*zgx_keyed_row)(void *data, void *user, uint64_t key, uint64_t index, const void *at,
                              zgx_tree *out);
typedef int64_t (*zgx_compute_int)(void *data, void *user);
typedef double (*zgx_compute_num)(void *data, void *user);
typedef bool (*zgx_compute_bool)(void *data, void *user);
/* A text: f writes it to out as a literal text prop (tag STR, its bytes lent
 * until f is called again). A text node's TEXT part as a FN (a = f, b = data,
 * c = user) is shown as f writes it, asked again as a state it read changes. */
typedef void (*zgx_compute_text)(void *data, void *user, zgx_prop *out);
typedef void (*zgx_setup)(void *data, zgx_app *app);
/* An input's submit: its text, UTF-8, len long, live for the call. */
typedef void (*zgx_submit)(void *data, void *user, const uint8_t *text, size_t len);

typedef struct {
	const uint8_t *title;
	size_t title_len;
	double width, height;
} zgx_window;

uint32_t zgx_abi(void);
zgx_view *zgx_view_build(const zgx_tree *tree);
void zgx_view_free(zgx_view *view);
/* A FN property whose a is ZGX_FN_RESOLVED is called through the function
 * resolve gives for its kind (asked once a kind; null for none), its b and c
 * that function's data and user: for a host whose functions aren't native
 * pointers (a wasm module's, a VM's). A kind is named by its module and
 * type in zgx-script's native trees ("native_Callback", "components_RowFn":
 * zgx_script::native::KINDS lists them). Set once: false for null, or if
 * one was set before (which stays). ZGX_FN_RESOLVED is no function's
 * address, nor a wasm module's function index. */
#define ZGX_FN_RESOLVED UINT64_MAX
typedef const void *(*zgx_fn_resolve)(const char *kind);
bool zgx_fn_resolver(zgx_fn_resolve resolve);

const void *zgx_state_int_new(const zgx_runtime *runtime, int64_t value);
int64_t zgx_state_int_get(const void *state);
void zgx_state_int_set(const void *state, int64_t value);
void zgx_state_int_release(const void *state);
const void *zgx_state_num_new(const zgx_runtime *runtime, double value);
double zgx_state_num_get(const void *state);
void zgx_state_num_set(const void *state, double value);
void zgx_state_num_release(const void *state);
const void *zgx_state_f32_new(const zgx_runtime *runtime, float value);
float zgx_state_f32_get(const void *state);
void zgx_state_f32_set(const void *state, float value);
void zgx_state_f32_release(const void *state);
const void *zgx_state_bool_new(const zgx_runtime *runtime, bool value);
bool zgx_state_bool_get(const void *state);
void zgx_state_bool_set(const void *state, bool value);
void zgx_state_bool_release(const void *state);
/* Text states, UTF-8: get copies up to cap bytes into out and returns the
 * whole length (more than cap: call again with room). */
const void *zgx_state_str_new(const zgx_runtime *runtime, const uint8_t *text, size_t len);
size_t zgx_state_str_get(const void *state, uint8_t *out, size_t cap);
void zgx_state_str_set(const void *state, const uint8_t *text, size_t len);
void zgx_state_str_release(const void *state);

/* States holding what f returns, called again as a state it read changes. */
const void *zgx_computed_int_new(const zgx_runtime *runtime, zgx_compute_int f, void *data, void *user);
const void *zgx_computed_num_new(const zgx_runtime *runtime, zgx_compute_num f, void *data, void *user);
const void *zgx_computed_bool_new(const zgx_runtime *runtime, zgx_compute_bool f, void *data, void *user);
const void *zgx_computed_str_new(const zgx_runtime *runtime, zgx_compute_text f, void *data, void *user);
void zgx_computed_release(const void *state);
/* A state following source once it has stayed unchanged for ms (every: told
 * at each rest, even at the value it held); released by zgx_computed_release. */
const void *zgx_debounced_int(const zgx_runtime *runtime, const void *source, double ms, bool every);
const void *zgx_debounced_num(const zgx_runtime *runtime, const void *source, double ms, bool every);
const void *zgx_debounced_bool(const zgx_runtime *runtime, const void *source, double ms, bool every);
const void *zgx_debounced_str(const zgx_runtime *runtime, const void *source, double ms, bool every);

const void *zgx_recipe_new(const zgx_recipe *recipe);
void zgx_recipe_release(const void *recipe);

uint32_t zgx_token(const uint8_t *name, size_t len);
bool zgx_theme_declare(const zgx_runtime *runtime, uint32_t token, const uint8_t *expr, size_t len);
bool zgx_theme_load(const zgx_runtime *runtime, const uint8_t *path, size_t len);
bool zgx_theme_set(const zgx_runtime *runtime, const uint8_t *name, size_t len);

int32_t zgx_app_run(const zgx_window *window, zgx_setup setup, void *data);
const zgx_runtime *zgx_app_runtime(zgx_app *app);
void zgx_app_render(zgx_app *app, zgx_view *view);

/* Composition: owners adding at the elements selectors name, in every tree
 * and script host on the runtime, at once. A call's code: */
#define ZGX_COMPOSE_OK 0
#define ZGX_COMPOSE_STALE_OWNER (-1)
#define ZGX_COMPOSE_BAD_TARGET (-2)
#define ZGX_COMPOSE_BAD_PROP (-3)
#define ZGX_COMPOSE_FAILED (-4)
/* Where a contribution goes: beside the element, in its place, as its first
 * or last child; ZGX_REMOVE builds nothing and hides the element as if it
 * weren't there (no room in layout, accessible node, focus, tab stop, hits
 * or paint, and none of it laid out or walked a frame). A native tree's
 * element is made once: as its owner is taken back it shows again, its
 * state kept, where a script's element is built fresh. ZGX_WRAP puts the
 * element inside what build makes, at its node of kind 7 (ORIGINAL); wraps
 * stack by priority, the lowest innermost, and the element moves between
 * them as they come and go, its state kept. */
#define ZGX_BEFORE 0
#define ZGX_AFTER 1
#define ZGX_REPLACE 2
#define ZGX_PREPEND 3
#define ZGX_APPEND 4
#define ZGX_REMOVE 5
#define ZGX_WRAP 6
typedef struct zgx_text_out zgx_text_out;
typedef struct zgx_items_out zgx_items_out;
typedef zgx_view *(*zgx_build)(void *data, void *user);
/* Called once, as what holds data and user is taken back or the runtime ends. */
typedef void (*zgx_free)(void *data, void *user);
typedef void (*zgx_filter_text_fn)(void *data, void *user, const uint8_t *text, size_t len, zgx_text_out *out);
typedef bool (*zgx_filter_bool_fn)(void *data, void *user, bool value);
/* A style's number as it is, a native tree's element's read back (NaN where
 * it has none); returns what it becomes. */
typedef double (*zgx_filter_number_fn)(void *data, void *user, double value);
/* Whether the element's handler runs, with what it was called with. */
typedef bool (*zgx_filter_handler_fn)(void *data, void *user);
/* A list's words as they are (a native tree's list's items, keys or places
 * from 0; a script's list's numbers, or its items' places from 0);
 * zgx_items_out_set gives those that show, in order. */
typedef void (*zgx_filter_items_fn)(void *data, void *user, const uint64_t *words, size_t n, zgx_items_out *out);

uint64_t zgx_owner_new(const zgx_runtime *runtime, const uint8_t *name, size_t len);
int32_t zgx_contribute(const zgx_runtime *runtime, uint64_t owner, const uint8_t *target, size_t len, uint32_t place,
	int32_t priority, zgx_build build, void *data, void *user, zgx_free free);
int32_t zgx_filter_text(const zgx_runtime *runtime, uint64_t owner, const uint8_t *target, size_t len,
	const uint8_t *prop, size_t prop_len, int32_t priority, zgx_filter_text_fn f, void *data, void *user, zgx_free free);
int32_t zgx_filter_bool(const zgx_runtime *runtime, uint64_t owner, const uint8_t *target, size_t len,
	const uint8_t *prop, size_t prop_len, int32_t priority, zgx_filter_bool_fn f, void *data, void *user, zgx_free free);
/* Text filters take text, label, tooltip, class, styles written as text
 * (a colour's "#rrggbbaa", "50%") and order (the children's keys, each its
 * id or else its place from 1, apart by spaces, given back in the order they
 * go); bool filters hidden and disabled; number filters a style's number;
 * handler filters any of the 17 handlers (on_click, on_press, on_key…).
 * Every element takes them, a native tree's and a Rust view's (named by id, class or hook) too, a
 * style's filter given the element's own value. */
int32_t zgx_filter_number(const zgx_runtime *runtime, uint64_t owner, const uint8_t *target, size_t len,
	const uint8_t *prop, size_t prop_len, int32_t priority, zgx_filter_number_fn f, void *data, void *user, zgx_free free);
int32_t zgx_filter_handler(const zgx_runtime *runtime, uint64_t owner, const uint8_t *target, size_t len,
	const uint8_t *prop, size_t prop_len, int32_t priority, zgx_filter_handler_fn f, void *data, void *user, zgx_free free);
void zgx_text_out_set(zgx_text_out *out, const uint8_t *text, size_t len);
int32_t zgx_filter_items(const zgx_runtime *runtime, uint64_t owner, const uint8_t *target, size_t len, int32_t priority,
	zgx_filter_items_fn f, void *data, void *user, zgx_free free);
void zgx_items_out_set(zgx_items_out *out, const uint64_t *words, size_t n);
int32_t zgx_retract(const zgx_runtime *runtime, uint64_t owner);

/* Runs f(data, user) on the app's UI thread at its next turn, from any
 * thread, in order; free(data, user) is called exactly once: after f, or
 * instead of it once the app has ended (no app running: at once). */
void zgx_post(zgx_callback f, void *data, void *user, zgx_free free);

zgx_headless *zgx_headless_new(float width, float height);
const zgx_runtime *zgx_headless_runtime(zgx_headless *headless);
void zgx_headless_mount(zgx_headless *headless, zgx_view *view);
void zgx_headless_frame(zgx_headless *headless);
/* Moves its time on by `ms` milliseconds, each timer due by then firing in
 * order; lays out. */
void zgx_headless_wait(zgx_headless *headless, double ms);
/* Its display's refreshes a second, `hz` (0: 60, as by default): what
 * waits for frames (an animation, a frame measure) is given one each
 * refresh as zgx_headless_wait moves time on. */
void zgx_headless_frames(zgx_headless *headless, double hz);
bool zgx_headless_has_text(zgx_headless *headless, const uint8_t *text, size_t len);
bool zgx_headless_click_text(zgx_headless *headless, const uint8_t *text, size_t len);
/* Clicks it with mouse button `button`: 0 the primary, 1 the middle, 2 the
 * secondary, 4 back, 5 forward. */
bool zgx_headless_click_button(zgx_headless *headless, const uint8_t *text, size_t len, uint32_t button);
bool zgx_headless_hover_text(zgx_headless *headless, const uint8_t *text, size_t len);
/* Turns the wheel over the middle of the text showing exactly `text` by
 * `dx`, `dy` points (positive `dy` scrolls content up), then lays out. */
bool zgx_headless_wheel_text(zgx_headless *headless, const uint8_t *text, size_t len, float dx, float dy);
/* Reports the system's display settings (zgx_prefers' bits) and the modifier
 * keys held (zgx_modifiers'), as a desktop host does. */
void zgx_headless_system(zgx_headless *headless, uint32_t prefers, uint32_t held);
/* Pastes its clipboard (zgx_clipboard_write's) into the focused input (else
 * the first, clicked), its on_paste first; false if there is no input. */
bool zgx_headless_paste(zgx_headless *headless);
/* Presses and lets go the key named `name` ("Tab", "ArrowDown", "F5", a
 * character), `held` shift 1, ctrl 2, alt 4, meta 8, 16 the platform's
 * shortcut key (meta on macOS, ctrl elsewhere); false if no key's. */
bool zgx_headless_key(zgx_headless *headless, const uint8_t *name, size_t len, uint32_t held);
/* Steps back (or forward) over the text `text`, as a trackpad swipe between
 * pages there does; whether something took it. */
bool zgx_headless_swipe_text(zgx_headless *headless, const uint8_t *text, size_t len, bool forward);
/* Drags from the text `from` to the text `to` and lets go there. */
bool zgx_headless_drag_text(zgx_headless *headless, const uint8_t *from, size_t from_len, const uint8_t *to, size_t to_len);
/* From the text `from` to (x, y), let go there: outside the interface, over
 * none of the app's windows (a tab torn off). */
bool zgx_headless_drag_out(zgx_headless *headless, const uint8_t *from, size_t from_len, float x, float y);
bool zgx_headless_bounds(zgx_headless *headless, const uint8_t *text, size_t len, uint32_t up, float *out);
/* The first scrollbar shown: its track's box, then its thumb's as drawn
 * (0 tall while hidden), x, y, width, height each; false if none. */
bool zgx_headless_scrollbar(zgx_headless *headless, float *out);
/* What assistive technology hears of the node holding the text `text`, `up`
 * levels above it; its texts lent until the next call. `states`: 1 checked,
 * 2 checked known, 4 selected, 8 selected known, 16 expanded, 32 expanded
 * known, 64 pressed, 128 pressed known, 256 hidden, 512 modal, 1024 one of a
 * group, 2048 a numeric value. `live`: 0 not announced, 1 politely, 2 at
 * once. */
typedef struct zgx_semantics {
    zgx_str role, name, value, description, error;
    uint32_t states, level, live;
    double numeric;
} zgx_semantics;
bool zgx_headless_semantics(zgx_headless *headless, const uint8_t *text, size_t len, uint32_t up, zgx_semantics *out);
/* The same of the first element holding the ref `r` (an input). */
bool zgx_headless_semantics_ref(zgx_headless *headless, const void *r, zgx_semantics *out);
/* How the text showing exactly `text` reads and shows a selection: the
 * language its text is in (lent until the next call), whether a selection is
 * drawn on it, its highlight's colour and its selected glyphs' (0xRRGGBBAA, 0
 * keeping theirs), and its corners' radius; false if no text shows it. */
typedef struct zgx_text_look {
    zgx_str lang;
    uint32_t highlighted, color, text_color;
    float radius;
} zgx_text_look;
bool zgx_headless_text_look(zgx_headless *headless, const uint8_t *text, size_t len, zgx_text_look *out);
/* Types into the focused input (else the first, clicked): "\n" is Enter. */
bool zgx_headless_type(zgx_headless *headless, const uint8_t *text, size_t len);
void zgx_headless_free(zgx_headless *headless);

#ifdef __cplusplus
}
#endif
/* zgx's interface by area: each its own header. */
#include "zgx_containers.h"
#include "zgx_events.h"
#include "zgx_controls.h"
#include "zgx_overlays.h"
#include "zgx_reactive.h"
#include "zgx_platform.h"
#include "zgx_media.h"
#include "zgx_text.h"
#include "zgx_anim.h"
#include "zgx_windows.h"
#include "zgx_components.h"
#include "zgx_embed.h"
#include "zgx_editing.h"

#endif
