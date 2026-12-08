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
typedef struct zgx_tab_label zgx_tab_label;
typedef void (*zgx_tab_label_fn)(void *data, void *user, uint64_t word, zgx_tab_label *out);
void zgx_tab_label(zgx_tab_label *out, zgx_str label, bool closable);
/* Told a tab went to the strip labelled `strip` of its group (TABS_ON_MOVE). */
typedef void (*zgx_moved_fn)(void *data, void *user, uint64_t word, zgx_str strip);

#ifdef __cplusplus
}
#endif

#endif
