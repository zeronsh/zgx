/* zgx's `controls` area (crates/zgx-c/src/controls.rs): included by zgx.h. */
#ifndef ZGX_CONTROLS_H
#define ZGX_CONTROLS_H

#ifdef __cplusplus
extern "C" {
#endif

/* A combobox's items: its function (COMBO_ITEMS) lists each into `out`,
 * run again as the states it reads change. A label empty shows its value. */
typedef struct zgx_combo_items zgx_combo_items;
typedef void (*zgx_items_fn)(void *data, void *user, zgx_combo_items *out);
void zgx_combo_item(zgx_combo_items *out, zgx_str value, zgx_str label, zgx_str detail, bool has_detail);

/* Tabs (TABS_LABEL): what the tab `word` shows and whether it closes,
 * written to `out`, run again as the states it reads change. */
typedef struct zgx_tab_out zgx_tab_out;
typedef void (*zgx_tab_label_fn)(void *data, void *user, uint64_t word, zgx_tab_out *out);
void zgx_tab_label(zgx_tab_out *out, zgx_str label, bool closable);
/* A select's options as they change (SELECT_OPTIONS): listed into `out`,
 * run again as the states it reads change. A label empty shows its value. */
typedef struct zgx_select_items zgx_select_items;
typedef void (*zgx_select_fn)(void *data, void *user, zgx_select_items *out);
void zgx_select_option(zgx_select_items *out, zgx_str value, zgx_str label, bool disabled);
/* A controlled control's change (ON_CHANGE), or an adjustment asked for
 * (ADJUST): a number, or a select's text, lent for the call. */
typedef void (*zgx_changed_fn)(void *data, void *user, double number, zgx_str text);
/* A form's field (FIELD, tag INDEX), kept by its form as long as it lives:
 * its value (a state of `value_tag`'s type), whether it was left, its
 * error (empty for none), its ref (or null), and what submits the form. */
typedef struct zgx_form_field {
    uint8_t value_tag;
    const void *value, *touched, *error, *ref;
    zgx_free submit;
    void *data, *user;
} zgx_form_field;
/* Told a tab went to the strip labelled `strip` of its group (TABS_ON_MOVE). */
typedef void (*zgx_moved_fn)(void *data, void *user, uint64_t word, zgx_str strip);

/* Makes this area's kinds and properties work: call it before building
 * one. An app that never calls it doesn't link the area (its views and
 * their code); a kind or property of it built before is not made. */
void zgx_area_controls(void);

#ifdef __cplusplus
}
#endif

#endif
