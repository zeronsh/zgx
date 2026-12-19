/* zgx's `text` area (crates/zgx-c/src/text.rs): included by zgx.h. */
#ifndef ZGX_TEXT_H
#define ZGX_TEXT_H

#ifdef __cplusplus
extern "C" {
#endif

/* A font file's bytes (copied) shaping text from now on, in every window
 * and with none: each family it holds told to `family`; false, `why` told,
 * if it isn't a font (`zgx_text_fn`: zgx_platform.h). */
bool zgx_load_font(const uint8_t *bytes, size_t len, zgx_text_fn family, zgx_text_fn why, void *data, void *user);
/* zgx_load_font, its families shaped with it in place of the font they had
 * (a bundled one loaded before, or the system's); a family not had before
 * is added. */
bool zgx_replace_font(const uint8_t *bytes, size_t len, zgx_text_fn family, zgx_text_fn why, void *data, void *user);
/* Milliseconds since the Unix epoch on zgx's clock: a span's fade start. */
double zgx_fade_now(void);
/* `n` as Luau's `ui.number` formats it, lent to `f`: `decimals` after the
 * point (negative: none for whole numbers, else 2); `flags` 1 a percent (`n`
 * a fraction), 2 compact (1.2K), 4 no thousands separators; `sign` 0 auto,
 * 1 always, 2 except zero, 3 never; `currency` a symbol before it. */
void zgx_number(double n, int32_t decimals, uint32_t flags, uint32_t sign, const uint8_t *currency, size_t currency_len, zgx_text_fn f, void *data, void *user);
/* Keys ("cmd+shift+s") as this platform's menus show them (⇧⌘S, or
 * Ctrl+Shift+S), lent to `f`: Luau's `ui.shortcut_text`. */
void zgx_shortcut_text(const uint8_t *keys, size_t len, zgx_text_fn f, void *data, void *user);

/* Localized messages: one catalog a thread. Loads the locale files in `dir`
 * (`en.json`, `pt-BR.json`: ICU MessageFormat, nested keys dotted), their
 * keys written in `source` ("en" if empty); false, `why` told, if `dir`
 * can't be read. Issues are told once each on stderr. */
bool zgx_i18n_load(const zgx_runtime *runtime, const uint8_t *dir, size_t dir_len, const uint8_t *source, size_t source_len, zgx_text_fn why, void *data, void *user);
/* A message's argument: its name, and a number (ZGX_TAG_NUM, `a` its
 * double's bits), text (ZGX_TAG_STR, `a` its bytes, `b` how many) or a
 * state read as it formats (ZGX_TAG_STATE_INT, _NUM, _STR, or _BOOL as
 * "true" or "false"; `a` it). */
typedef struct zgx_message_arg {
    zgx_str name;
    uint8_t tag;
    uint64_t a;
    uint64_t b;
} zgx_message_arg;
/* Message `key`'s text: a text state, kept current as its locale, its file
 * and its arguments' states change; released by zgx_computed_release. With
 * no catalog, its key. */
const void *zgx_t(const zgx_runtime *runtime, const uint8_t *key, size_t key_len, const zgx_message_arg *args, size_t len);
/* Message `state`'s key, lent to `f`; false if it is no message's. */
bool zgx_message_key(const void *state, zgx_text_fn f, void *data, void *user);
/* Asks for `locale` ("ar"); null follows the system's languages again. */
void zgx_locale_set(const uint8_t *locale, size_t len);
/* The locale asked for, lent to `f` (followed where `tracked`); false when
 * none was, or no catalog is loaded. */
bool zgx_locale_get(bool tracked, zgx_text_fn f, void *data, void *user);
/* The locale messages show (followed), lent to `f`; false with no catalog. */
bool zgx_locale_current(zgx_text_fn f, void *data, void *user);
/* The way the locale shown runs (followed): 1 right to left, 0 left to
 * right; the locales the app has, the source first, each lent to `f`. */
uint32_t zgx_locale_direction(void);
bool zgx_locales(zgx_text_fn f, void *data, void *user);

/* Makes markdown nodes (the text area's MARKDOWN kind) draw: call it
 * before an app first builds one. An app that never does doesn't link the
 * markdown parser. */
void zgx_markdown_view_on(void);
/* Markdown parsed into blocks as Luau's ui.markdown gives them, a JSON
 * array lent to `f`; `flags` 1 single newlines break lines, 2 repository
 * paths are files, 4 inline HTML's marks style text, 8 autolinks link. */
void zgx_markdown(const uint8_t *text, size_t len, uint32_t flags, zgx_text_fn f, void *data, void *user);
/* A parser for markdown that grows: each text parses only what an append
 * can have changed. */
typedef struct zgx_markdown_parser zgx_markdown_parser;
zgx_markdown_parser *zgx_markdown_parser_new(uint32_t flags);
/* The text so far; its blocks lent to `f` as zgx_markdown's. */
void zgx_markdown_parser_set(zgx_markdown_parser *parser, const uint8_t *text, size_t len, zgx_text_fn f, void *data, void *user);
/* A text landing whole: from `threshold` bytes, its blocks but the last
 * pending ({"t":"pending",…}) until zgx_markdown_parser_step parses them. */
void zgx_markdown_parser_set_lazy(zgx_markdown_parser *parser, const uint8_t *text, size_t len, size_t threshold, zgx_text_fn f, void *data, void *user);
/* About `budget` bytes of pending blocks, block `first` (from 0; -1 none)
 * first; the blocks lent to `f`, and whether any are still pending. */
bool zgx_markdown_parser_step(zgx_markdown_parser *parser, size_t budget, int64_t first, zgx_text_fn f, void *data, void *user);
void zgx_markdown_parser_free(zgx_markdown_parser *parser);

/* Selects all of the selectable region holding the text showing exactly
 * `text` and copies it, its copy handlers first: the clipboard's text, then
 * its HTML, lent to `f` (zgx_platform.h); false if no selectable text shows `text`. */
bool zgx_headless_copy(zgx_headless *headless, const uint8_t *text, size_t len, zgx_text_fn f, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
