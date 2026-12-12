/* zgx's `components` area (crates/zgx-c/src/components.rs): included by zgx.h. */
#ifndef ZGX_COMPONENTS_H
#define ZGX_COMPONENTS_H

#ifdef __cplusplus
extern "C" {
#endif

/* The components are nodes of a tree (zgx_script::native::areas::components:
 * tree, data grid, calendar, date picker, time field, command palette); the
 * functions and lists their properties take. Text a function returns is read
 * as it returns. */
typedef struct zgx_tree_item {
    zgx_str id, label; /* label empty: the id */
    bool parent;
} zgx_tree_item;
/* An item's children (len 0: the roots) written as far as cap allows: how
 * many there are (more than cap: called again with room), or -1 while they
 * load. */
typedef int64_t (*zgx_tree_children_fn)(void *data, void *user, const uint8_t *parent, size_t len, zgx_tree_item *out,
                                        size_t cap);
/* flags: 1 sortable, 2 editable, 4 aligned to the end. */
typedef struct zgx_grid_column {
    zgx_str id, title;
    float width, min_width;
    uint32_t flags;
} zgx_grid_column;
typedef zgx_str (*zgx_cell_fn)(void *data, void *user, uint64_t row, const uint8_t *column, size_t column_len);
typedef void (*zgx_edit_fn)(void *data, void *user, uint64_t row, const uint8_t *column, size_t column_len,
                            const uint8_t *text, size_t len);
typedef void (*zgx_grid_row_fn)(void *data, void *user, uint64_t row);
typedef void (*zgx_columns_fn)(void *data, void *user, const zgx_grid_column *columns, size_t len);
typedef bool (*zgx_day_fn)(void *data, void *user, const uint8_t *day, size_t len, uint32_t weekday);
typedef zgx_str (*zgx_day_text_fn)(void *data, void *user, const uint8_t *day, size_t len);
typedef struct zgx_palette_command {
    zgx_str id, title, detail, keys;
} zgx_palette_command;

uint8_t zgx_days_in_month(int32_t year, uint8_t month);
bool zgx_is_leap_year(int32_t year);
/* Seconds since 1970 here: the system's clock in the local time zone, what
 * a calendar's today and a time field's now are. */
int64_t zgx_local_seconds(void);
int32_t zgx_utc_offset(void);
bool zgx_fuzzy_score(const uint8_t *query, size_t query_len, const uint8_t *candidate, size_t candidate_len,
                     int32_t *score);

/* Editors (an input's or text area's), through a ref one holds. Step: 0
 * undo, 1 redo, 2 whether it can undo, 3 redo. Align: 0 start, 1 center, 2
 * end, else nearest. Offsets in bytes from 0. */
bool zgx_editor_step(const void *ref, uint32_t which);
bool zgx_editor_scroll_to_line(const void *ref, uint64_t line, uint32_t align);
bool zgx_editor_offset_at(const void *ref, float x, float y, uint64_t *out);
/* An atom: its key, bytes from..to, data (JSON), bg and the name a reader
 * hears (empty: none). Inserted with from past to: at the caret. */
typedef struct zgx_atom {
    zgx_str key;
    uint64_t from, to;
    zgx_str data, bg, name;
} zgx_atom;
bool zgx_editor_insert_atom(const void *ref, const uint8_t *label, size_t label_len, const zgx_atom *atom,
                            zgx_text_fn key, void *data, void *user);
typedef void (*zgx_atoms_fn)(void *data, void *user, const zgx_atom *atoms, size_t len);
bool zgx_editor_atoms(const void *ref, zgx_atoms_fn f, void *data, void *user);

#ifdef __cplusplus
}
#endif

#endif
