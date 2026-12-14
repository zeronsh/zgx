#!/usr/bin/env python3
"""Survey what AT-SPI and Orca get from an app's text fields and controls:
zgx's `atspi_text` example, a GTK4 window (through ctypes: the container has
GTK4's library but not its typelib) or a GTK3 one with the same fields.

  atspi_text_survey.py --app zgx --binary target/debug/examples/atspi_text --output out/zgx
  atspi_text_survey.py --app gtk4 --output out/gtk4
  atspi_text_survey.py --app gtk4 --backend wayland --output out/gtk4-wayland
  atspi_text_survey.py --compare out/zgx/survey.json out/gtk4/survey.json

Writes survey.json: the tree (roles, states, interfaces, attributes,
relations), per field the events and Orca's speech for each key, then the
Text and EditableText answers, the list's rows through the keys (focus,
states and selection) and the scrolled area through the wheel, and a Tab
walk over the controls. On X11 (Xvfb and Openbox) or on Wayland (Sway on
Xvfb, keys and clicks through its host window)."""
import argparse
import json
import os
import pathlib
import re
import select
import subprocess
import sys
import tempfile
import time
import types

ENTRY = "Hello world. Second sentence here."
TEXT_VIEW = "First line of text.\nSecond line, which is a little longer than the first.\nThird."
FIELDS = ("Survey entry", "Survey text view", "Survey password")


def gtk4_app():
    import ctypes
    g = ctypes.CDLL("libgtk-4.so.1")
    glib = ctypes.CDLL("libglib-2.0.so.0")
    gio = ctypes.CDLL("libgio-2.0.so.0")
    P, D = ctypes.c_void_p, ctypes.c_double
    for name in ("gtk_window_new", "gtk_box_new", "gtk_entry_new", "gtk_password_entry_new", "gtk_text_view_new",
                 "gtk_text_view_get_buffer", "gtk_button_new_with_label", "gtk_check_button_new_with_label",
                 "gtk_scale_new_with_range", "gtk_label_new", "gtk_spin_button_new_with_range",
                 "gtk_drop_down_new_from_strings", "gtk_progress_bar_new", "gtk_switch_new", "gtk_notebook_new",
                 "g_object_new", "gtk_builder_new_from_string", "gtk_builder_get_object"):
        getattr(g, name).restype = P
    g.gtk_scale_new_with_range.argtypes = [ctypes.c_int, D, D, D]
    g.gtk_spin_button_new_with_range.argtypes = [D, D, D]
    g.gtk_range_set_value.argtypes = [P, D]
    g.gtk_spin_button_set_value.argtypes = [P, D]
    g.gtk_progress_bar_set_fraction.argtypes = [P, D]
    g.gtk_builder_new_from_string.argtypes = [ctypes.c_char_p, ctypes.c_ssize_t]
    g.gtk_builder_get_object.argtypes = [P, ctypes.c_char_p]
    g.gtk_init()
    win = P(g.gtk_window_new())
    g.gtk_window_set_title(win, b"GTK4 text survey")
    g.gtk_window_set_default_size(win, 1000, 760)
    sides = P(g.gtk_box_new(0, 0))
    # The menu bar above them all (GtkPopoverMenuBar), its items' actions
    # real so that none shows dimmed.
    for name in ("gtk_popover_menu_bar_new_from_model", "g_simple_action_group_new", "g_simple_action_new"):
        (getattr(g, name) if name.startswith("gtk") else getattr(gio, name)).restype = P
    menus = P(g.gtk_builder_new_from_string(GTK4_MENUS.encode(), -1))
    group = P(gio.g_simple_action_group_new())
    gio.g_simple_action_new.argtypes = [ctypes.c_char_p, P]
    gio.g_action_map_add_action.argtypes = [P, P]
    for action in (b"new", b"open", b"first", b"second", b"undo", b"redo"):
        gio.g_action_map_add_action(group, P(gio.g_simple_action_new(action, None)))
    g.gtk_widget_insert_action_group.argtypes = [P, ctypes.c_char_p, P]
    g.gtk_widget_insert_action_group(win, b"s", group)
    g.gtk_popover_menu_bar_new_from_model.argtypes = [P]
    menu_bar = P(g.gtk_popover_menu_bar_new_from_model(P(g.gtk_builder_get_object(menus, b"menubar"))))
    whole = P(g.gtk_box_new(1, 0))
    g.gtk_box_append(whole, menu_bar)
    g.gtk_box_append(whole, sides)
    box = P(g.gtk_box_new(1, 8))
    g.gtk_widget_set_size_request(box, 460, -1)
    g.gtk_widget_set_margin_start(box, 16)
    g.gtk_widget_set_margin_top(box, 16)
    g.gtk_box_append(sides, box)
    g.gtk_window_set_child(win, whole)
    # Beside them, as zgx's example has them: a list view of rows with a
    # single selection and a scrolled window of lines.
    builder = P(g.gtk_builder_new_from_string(GTK4_SIDE.encode(), -1))
    g.gtk_box_append(sides, P(g.gtk_builder_get_object(builder, b"side")))
    # Rows as tall as their label, 28 pixels, as zgx's: six show.
    for name in ("gtk_css_provider_new", "gdk_display_get_default", "gtk_event_controller_key_new"):
        getattr(g, name).restype = P
    css = P(g.gtk_css_provider_new())
    g.gtk_css_provider_load_from_string(css, b"listview > row { padding: 0; min-height: 0; }")
    g.gtk_style_context_add_provider_for_display(P(g.gdk_display_get_default()), css, 800)
    # Delete removes the typed-into list's chosen row, as an app's handler.
    fruits = P(g.gtk_builder_get_object(builder, b"fruits_selection"))
    strings = P(g.gtk_builder_get_object(builder, b"fruits_strings"))
    g.gtk_single_selection_get_selected.argtypes = [P]
    g.gtk_single_selection_get_selected.restype = ctypes.c_uint
    g.gtk_string_list_remove.argtypes = [P, ctypes.c_uint]

    # Removed once the key is handled: a row taken away under its own key
    # press crashes the list.
    @ctypes.CFUNCTYPE(ctypes.c_int, P)
    def remove(data):
        at = g.gtk_single_selection_get_selected(fruits)
        if at != 0xFFFFFFFF:  # GTK_INVALID_LIST_POSITION
            g.gtk_string_list_remove(strings, at)
        return 0  # G_SOURCE_REMOVE

    @ctypes.CFUNCTYPE(ctypes.c_int, P, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, P)
    def pressed(controller, keyval, keycode, state, data):
        if keyval != 0xFFFF:  # GDK_KEY_Delete
            return 0
        glib.g_idle_add(remove, None)
        return 1
    glib.g_idle_add.argtypes = [P, P]
    gtk4_app.callbacks = (pressed, remove)  # alive as long as the app
    controller = P(g.gtk_event_controller_key_new())
    gobject_ = ctypes.CDLL("libgobject-2.0.so.0")
    gobject_.g_signal_connect_data.argtypes = [P, ctypes.c_char_p, P, P, P, ctypes.c_int]
    gobject_.g_signal_connect_data(controller, b"key-pressed", ctypes.cast(pressed, P), None, None, 0)
    g.gtk_widget_add_controller(P(g.gtk_builder_get_object(builder, b"fruits_view")), controller)

    # A third column, as zgx's: a tree (a list view of a GtkTreeListModel,
    # each row a GtkTreeExpander) of two closed branches and a leaf, and a
    # notebook of three tabs.
    for name in ("gtk_string_list_new", "gtk_tree_list_model_new", "gtk_single_selection_new", "gtk_list_view_new",
                 "gtk_builder_list_item_factory_new_from_bytes", "gtk_scrolled_window_new", "gtk_string_object_get_string"):
        getattr(g, name).restype = P
    glib.g_bytes_new.restype = P
    glib.g_bytes_new.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    g.gtk_string_list_new.argtypes = [P]
    g.gtk_string_object_get_string.argtypes = [P]
    g.gtk_string_object_get_string.restype = ctypes.c_char_p

    def strings(*names):
        array = (ctypes.c_char_p * (len(names) + 1))(*[n.encode() for n in names], None)
        return P(g.gtk_string_list_new(array))
    branches = {b"Fruits": ("Lychee", "Persimmon"), b"Vegetables": ("Carrot", "Leek")}

    @ctypes.CFUNCTYPE(P, P, P)
    def children(item, data):
        leaves = branches.get(g.gtk_string_object_get_string(item))
        # An address: ctypes takes no c_void_p back from a callback.
        return strings(*leaves).value if leaves else None
    gtk4_app.tree_callbacks = children
    g.gtk_tree_list_model_new.argtypes = [P, ctypes.c_int, ctypes.c_int, P, P, P]
    model = P(g.gtk_tree_list_model_new(strings("Fruits", "Vegetables", "Grains"), 0, 0, ctypes.cast(children, P), None, None))
    g.gtk_single_selection_new.argtypes = [P]
    template = GTK4_TREE_ROW.encode()
    g.gtk_builder_list_item_factory_new_from_bytes.argtypes = [P, P]
    factory = P(g.gtk_builder_list_item_factory_new_from_bytes(None, P(glib.g_bytes_new(template, len(template)))))
    g.gtk_list_view_new.argtypes = [P, P]
    tree = P(g.gtk_list_view_new(P(g.gtk_single_selection_new(model)), factory))
    third = P(g.gtk_box_new(1, 16))
    g.gtk_widget_set_margin_start(third, 16)
    g.gtk_widget_set_margin_top(third, 16)
    scrolled = P(g.gtk_scrolled_window_new())
    g.gtk_widget_set_size_request(scrolled, 200, 168)
    g.gtk_widget_set_halign(scrolled, 1)
    g.gtk_scrolled_window_set_child(scrolled, tree)
    g.gtk_box_append(third, scrolled)
    g.gtk_box_append(sides, third)

    def label(widget, name):
        g.gtk_accessible_update_property(widget, 4, name.encode(), -1)  # GTK_ACCESSIBLE_PROPERTY_LABEL

    def add(widget, name=None, width=None, height=None):
        widget = P(widget)
        if name:
            label(widget, name)
        if width:
            g.gtk_widget_set_size_request(widget, width, height or -1)
            g.gtk_widget_set_halign(widget, 1)  # START
        g.gtk_box_append(box, widget)
        return widget

    # A heading as GTK4 makes one: a label with the heading role, level 1.
    gobject = ctypes.CDLL("libgobject-2.0.so.0")

    class EnumValue(ctypes.Structure):
        _fields_ = [("value", ctypes.c_int), ("name", ctypes.c_char_p), ("nick", ctypes.c_char_p)]
    g.gtk_accessible_role_get_type.restype = ctypes.c_size_t
    g.gtk_label_get_type.restype = ctypes.c_size_t
    gobject.g_type_class_ref.restype = P
    gobject.g_type_class_ref.argtypes = [ctypes.c_size_t]
    gobject.g_enum_get_value_by_nick.restype = ctypes.POINTER(EnumValue)
    gobject.g_enum_get_value_by_nick.argtypes = [P, ctypes.c_char_p]
    roles = gobject.g_type_class_ref(g.gtk_accessible_role_get_type())
    heading_role = gobject.g_enum_get_value_by_nick(roles, b"heading").contents.value
    g.g_object_new.argtypes = [ctypes.c_size_t, ctypes.c_char_p, ctypes.c_char_p, ctypes.c_char_p, ctypes.c_int, P]
    heading = add(g.g_object_new(g.gtk_label_get_type(), b"label", b"Survey", b"accessible-role", heading_role, None))
    g.gtk_widget_set_halign(heading, 1)
    g.gtk_accessible_update_property(heading, 5, 1, -1)  # GTK_ACCESSIBLE_PROPERTY_LEVEL
    entry = add(g.gtk_entry_new(), "Survey entry", 420)
    g.gtk_editable_set_text(entry, ENTRY.encode())
    view = add(g.gtk_text_view_new(), "Survey text view", 420, 96)
    g.gtk_text_view_set_wrap_mode(view, 2)  # WORD
    g.gtk_text_buffer_set_text(P(g.gtk_text_view_get_buffer(view)), TEXT_VIEW.encode(), -1)
    password = add(g.gtk_password_entry_new(), "Survey password", 420)
    g.gtk_editable_set_text(password, b"secret")
    add(g.gtk_button_new_with_label(b"Survey button"), width=140)
    add(g.gtk_check_button_new_with_label(b"Survey check"))
    scale = add(g.gtk_scale_new_with_range(0, 0., 100., 1.), "Survey scale", 300)
    g.gtk_range_set_value(scale, 40.)
    spin = add(g.gtk_spin_button_new_with_range(0., 10., 1.), "Survey spin", 120)
    g.gtk_spin_button_set_value(spin, 3.)
    one = add(g.gtk_check_button_new_with_label(b"One"))
    two = add(g.gtk_check_button_new_with_label(b"Two"))
    g.gtk_check_button_set_group(two, one)
    g.gtk_check_button_set_active(one, 1)
    strings = (ctypes.c_char_p * 3)(b"Apple", b"Pear", None)
    add(g.gtk_drop_down_new_from_strings(strings), "Survey drop down", 160)
    bar = add(g.gtk_progress_bar_new(), "Survey progress", 300)
    g.gtk_progress_bar_set_fraction(bar, .5)
    notebook = add(g.gtk_notebook_new(), None, 300, 60)
    for tab in (b"Tab one", b"Tab two"):
        g.gtk_notebook_append_page(notebook, P(g.gtk_label_new(tab + b" page")), P(g.gtk_label_new(tab)))
    strip = P(g.gtk_notebook_new())
    label(strip, "Survey tab strip")
    g.gtk_widget_set_size_request(strip, 200, 80)
    g.gtk_widget_set_halign(strip, 1)
    for tab in (b"Alpha", b"Beta", b"Gamma"):
        g.gtk_notebook_append_page(strip, P(g.gtk_label_new(tab + b" page")), P(g.gtk_label_new(tab)))
    g.gtk_box_append(third, strip)
    label(tree, "Survey tree")
    g.gtk_window_present(win)
    print("READY", flush=True)
    while True:
        glib.g_main_context_iteration(None, 1)


# A tree's row: an expander (its row's branch opens and closes) around a
# label of the row's string, 28 pixels tall as zgx's.
GTK4_TREE_ROW = """<?xml version="1.0" encoding="UTF-8"?>
<interface>
 <template class="GtkListItem">
  <property name="child">
   <object class="GtkTreeExpander" id="expander">
    <binding name="list-row"><lookup name="item">GtkListItem</lookup></binding>
    <property name="child">
     <object class="GtkLabel">
      <property name="xalign">0</property>
      <property name="height-request">28</property>
      <binding name="label"><lookup name="string" type="GtkStringObject"><lookup name="item">expander</lookup></lookup></binding>
     </object>
    </property>
   </object>
  </property>
 </template>
</interface>"""
# The menus every survey's reference has: File (New, Open, Recent with two)
# and Edit (Undo, Redo).
GTK4_MENUS = """<interface>
 <menu id="menubar">
  <submenu><attribute name="label">File</attribute>
   <item><attribute name="label">New</attribute><attribute name="action">s.new</attribute></item>
   <item><attribute name="label">Open</attribute><attribute name="action">s.open</attribute></item>
   <submenu><attribute name="label">Recent</attribute>
    <item><attribute name="label">First</attribute><attribute name="action">s.first</attribute></item>
    <item><attribute name="label">Second</attribute><attribute name="action">s.second</attribute></item>
   </submenu>
  </submenu>
  <submenu><attribute name="label">Edit</attribute>
   <item><attribute name="label">Undo</attribute><attribute name="action">s.undo</attribute></item>
   <item><attribute name="label">Redo</attribute><attribute name="action">s.redo</attribute></item>
  </submenu>
 </menu>
</interface>"""
# Each control through its keys, as windows_uia_survey.py's CONTROL_KEYS:
# how it starts (a click on the named element, or focus given to the
# control) and the keys after (xdotool's names in KEYS).
CONTROL_KEYS = {
    "Survey tree": ("click", "Fruits", ["right", "right", "down", "down", "right", "down", "left", "left", "end", "home",
                                        "left"]),
    "Survey tab strip": ("click", "Alpha", ["right", "right", "right", "left", "end", "home"]),
    "Survey scale": ("focus", "Survey scale", ["right", "up", "pageup", "pagedown", "end", "home", "left"]),
    "Survey spin": ("focus", "Survey spin", ["up", "up", "down", "pageup", "pagedown", "end", "home"]),
    "Survey drop down": ("focus", "Survey drop down", ["down", "up", "alt+down", "down", "enter", "space", "escape"]),
    "Survey menu bar": ("click", "Survey entry", ["f10", "down", "down", "down", "right", "escape", "right", "escape",
                                                  "escape"]),
}
# F10 by its keycode (evdev's FK10): xdotool's "F10" finds the keysym on a
# level of the key Alt reaches in Xvfb's map and sends Alt+F10.
KEYS = {"right": "Right", "left": "Left", "up": "Up", "down": "Down", "pageup": "Page_Up", "pagedown": "Page_Down",
        "end": "End", "home": "Home", "alt+down": "alt+Down", "enter": "Return", "space": "space", "escape": "Escape",
        "f10": "76"}
# The rows of the lists typed into and choosing several, as zgx's example's.
FRUITS = ("Apple", "Apricot", "Avocado", "Banana", "Blackberry", "Blueberry", "Cherry", "Coconut", "Cranberry", "Date",
          "Dragonfruit", "Elderberry", "Fig", "Grape", "Guava", "Kiwi", "Lemon", "Lime", "Mango", "Melon", "Nectarine",
          "Orange", "Papaya", "Peach", "Pear", "Plum", "Quince", "Raspberry", "Strawberry", "Watermelon")
# Keys through the lists, as windows_uia_survey.py's LIST_KEYS (xdotool's
# names): "pause" lets type-ahead's search end, "type x" types. The list
# choosing several goes before the one rows are removed from: GTK4's
# reference app exits on a removal.
LIST_KEYS = {
    "Survey list": ["Page_Down", "Page_Down", "Page_Up", "End", "Page_Up", "Page_Up", "Home", "Page_Up", "End",
                    "Page_Down"],
    "Survey multi": ["shift+Down", "shift+Down", "shift+Up", "ctrl+Down", "ctrl+Down", "ctrl+space", "shift+Down",
                     "Down", "shift+End", "shift+Home", "ctrl+a", "Home"],
    "Survey fruits": ["type b", "pause", "type b", "pause", "type b", "pause", "type cr", "pause", "type pe", "pause",
                      "type pear", "pause", "type z", "pause", "type m", "Delete", "End", "Delete", "Home", "Delete"],
}
# A list typed into (Delete removes its chosen row: the key controller
# gtk4_app adds) or choosing several, rows 28 pixels tall as the first's.
GTK4_LIST = """
  <child>
   <object class="GtkScrolledWindow">
    <property name="width-request">200</property>
    <property name="height-request">168</property>
    <property name="hscrollbar-policy">never</property>
    <property name="halign">start</property>
    <child>
     <object class="GtkListView" id="%(id)s_view">
      <accessibility><property name="label">%(name)s</property></accessibility>
      <property name="model">
       <object class="%(selection)s" id="%(id)s_selection">
        <property name="model">
         <object class="GtkStringList" id="%(id)s_strings"><items>%(items)s</items></object>
        </property>
       </object>
      </property>
      <property name="factory">
       <object class="GtkBuilderListItemFactory">
        <property name="bytes"><![CDATA[<?xml version="1.0" encoding="UTF-8"?>
<interface>
 <template class="GtkListItem">
  <property name="child">
   <object class="GtkLabel">
    <property name="xalign">0</property>
    <property name="height-request">28</property>
    <binding name="label"><lookup name="string" type="GtkStringObject"><lookup name="item">GtkListItem</lookup></lookup></binding>
   </object>
  </property>
 </template>
</interface>]]></property>
       </object>
      </property>
     </object>
    </child>
   </object>
  </child>"""
# The list's rows are labels bound to a string list's items (no callback:
# GtkBuilderListItemFactory's template), each a list item, the one
# reached chosen (GtkSingleSelection).
GTK4_SIDE = """<interface>
 <object class="GtkBox" id="side">
  <property name="orientation">vertical</property>
  <property name="spacing">16</property>
  <property name="margin-start">16</property>
  <property name="margin-top">16</property>
  <child>
   <object class="GtkScrolledWindow">
    <property name="width-request">200</property>
    <property name="height-request">168</property>
    <property name="hscrollbar-policy">never</property>
    <property name="halign">start</property>
    <child>
     <object class="GtkListView">
      <accessibility><property name="label">Survey list</property></accessibility>
      <property name="model">
       <object class="GtkSingleSelection">
        <property name="model">
         <object class="GtkStringList"><items>%s</items></object>
        </property>
       </object>
      </property>
      <property name="factory">
       <object class="GtkBuilderListItemFactory">
        <property name="bytes"><![CDATA[<?xml version="1.0" encoding="UTF-8"?>
<interface>
 <template class="GtkListItem">
  <property name="child">
   <object class="GtkLabel">
    <property name="xalign">0</property>
    <property name="height-request">28</property>
    <binding name="label"><lookup name="string" type="GtkStringObject"><lookup name="item">GtkListItem</lookup></lookup></binding>
   </object>
  </property>
 </template>
</interface>]]></property>
       </object>
      </property>
     </object>
    </child>
   </object>
  </child>
  <child>
   <object class="GtkScrolledWindow">
    <accessibility><property name="label">Survey scrolled</property></accessibility>
    <property name="width-request">200</property>
    <property name="height-request">120</property>
    <property name="hscrollbar-policy">never</property>
    <property name="halign">start</property>
    <child>
     <object class="GtkBox">
      <property name="orientation">vertical</property>%s
     </object>
    </child>
   </object>
  </child>%s
 </object>
</interface>""" % ("".join(f"<item>Row {n}</item>" for n in range(1, 31)),
                   "".join(f'<child><object class="GtkLabel"><property name="label">Line {n}</property>'
                           f'<property name="xalign">0</property></object></child>' for n in range(1, 13)),
                   "".join(GTK4_LIST % dict(name=name, id=id, selection=selection, items="".join(f"<item>{f}</item>" for f in FRUITS))
                           for name, id, selection in (("Survey fruits", "fruits", "GtkSingleSelection"),
                                                       ("Survey multi", "multi", "GtkMultiSelection"))))


def gtk3_app():
    import gi
    gi.require_version("Gtk", "3.0")
    from gi.repository import Gtk
    win = Gtk.Window(title="GTK3 text survey")
    win.set_default_size(640, 620)
    box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, spacing=8, margin=16)
    win.add(box)

    def add(widget, name=None, width=None, height=-1):
        if name:
            widget.get_accessible().set_name(name)
        if width:
            widget.set_size_request(width, height)
            widget.set_halign(Gtk.Align.START)
        box.pack_start(widget, False, False, 0)
        return widget

    add(Gtk.Label(label="Survey", xalign=0))
    add(Gtk.Entry(text=ENTRY), "Survey entry", 420)
    view = add(Gtk.TextView(wrap_mode=Gtk.WrapMode.WORD), "Survey text view", 420, 96)
    view.get_buffer().set_text(TEXT_VIEW)
    add(Gtk.Entry(text="secret", visibility=False, input_purpose=Gtk.InputPurpose.PASSWORD), "Survey password", 420)
    add(Gtk.Button(label="Survey button"), width=140)
    add(Gtk.CheckButton(label="Survey check"))
    scale = add(Gtk.Scale.new_with_range(Gtk.Orientation.HORIZONTAL, 0, 100, 1), "Survey scale", 300)
    scale.set_value(40)
    spin = add(Gtk.SpinButton.new_with_range(0, 10, 1), "Survey spin", 120)
    spin.set_value(3)
    one = add(Gtk.RadioButton(label="One"))
    add(Gtk.RadioButton(label="Two", group=one))
    combo = add(Gtk.ComboBoxText(), "Survey drop down", 160)
    for item in ("Apple", "Pear"):
        combo.append_text(item)
    combo.set_active(0)
    bar = add(Gtk.ProgressBar(fraction=.5), "Survey progress", 300)
    win.show_all()
    print("READY", flush=True)
    Gtk.main()


def survey(args):
    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi, Gio, GLib
    owned = []
    out = args.output
    runtime = tempfile.mkdtemp(prefix="zgx-survey-")
    os.chmod(runtime, 0o700)
    env = os.environ
    try:
        with (out / "xvfb.log").open("w") as log:
            xvfb = subprocess.Popen(["Xvfb", "-r", "-noreset", "-displayfd", "1", "-screen", "0", "1280x960x24", "-ac"],
                                    stdout=subprocess.PIPE, stderr=log, text=True)
        owned.append(xvfb)
        if not select.select([xvfb.stdout], [], [], 30)[0]:
            raise RuntimeError("Xvfb never started")
        env.update(DISPLAY=":" + xvfb.stdout.readline().strip(), XDG_RUNTIME_DIR=runtime, WINIT_X11_SCALE_FACTOR="1",
                   XDG_CONFIG_HOME=runtime + "/config", XDG_CACHE_HOME=runtime + "/cache", XDG_DATA_HOME=runtime + "/data",
                   GSETTINGS_BACKEND="memory", GDK_BACKEND="x11", GSK_RENDERER="cairo", LANG="C.UTF-8")
        for name in ("WAYLAND_DISPLAY", "AT_SPI_BUS_ADDRESS", "NO_AT_BRIDGE", "GTK_A11Y"):
            env.pop(name, None)
        from sway_host import openbox_command, sway_config, wait_for_openbox, wait_for_sway_host
        host = None
        with (out / "openbox.log").open("w") as log:
            openbox = subprocess.Popen(openbox_command(out), stdout=log, stderr=log)
        owned.append(openbox)
        wait_for_openbox(env, out, openbox)
        if args.backend == "wayland":
            # Sway on Xvfb, the app fullscreen on its one output: keys and
            # clicks go to Sway's host window through XTEST, which wlroots'
            # X11 backend reads.
            config = pathlib.Path(runtime, "sway.conf")
            sway_config(config, "xwayland disable\nseat seat0 fallback true\noutput * mode 1200x800\ndefault_border none\n"
                                "for_window [title=\".*survey.*\"] fullscreen enable\n")
            env.update(WLR_BACKENDS="x11", WLR_X11_OUTPUTS="1", WLR_RENDERER="pixman")
            with (out / "sway.log").open("w") as log:
                compositor = subprocess.Popen(["sway", "--unsupported-gpu", "--config", str(config)], stdout=log, stderr=log)
            owned.append(compositor)
            deadline = time.monotonic() + 15
            while True:
                sockets = list(pathlib.Path(runtime).glob("sway-ipc*.sock"))
                displays = [p for p in pathlib.Path(runtime).glob("wayland-*") if p.suffix != ".lock"]
                if sockets and displays:
                    break
                if time.monotonic() > deadline or compositor.poll() is not None:
                    raise RuntimeError("Sway never started")
                time.sleep(.05)
            host = wait_for_sway_host(env, out, compositor)
            subprocess.run(["xdotool", "windowfocus", "--sync", host], check=False)
            wayland = dict(WAYLAND_DISPLAY=displays[0].name, SWAYSOCK=str(sockets[0]))
        with (out / "a11y-bus.log").open("w") as log:
            owned.append(subprocess.Popen(["/usr/libexec/at-spi-bus-launcher", "--launch-immediately", "--a11y=1", "--screen-reader=1"],
                                          stdout=log, stderr=log, start_new_session=True))
        session = Gio.bus_get_sync(Gio.BusType.SESSION, None)

        def call(interface, method, parameters):
            return session.call_sync("org.a11y.Bus", "/org/a11y/bus", interface, method, parameters, None,
                                     Gio.DBusCallFlags.NO_AUTO_START, 2000, None)
        deadline = time.monotonic() + 10
        while True:
            try:
                for name in ("IsEnabled", "ScreenReaderEnabled"):
                    call("org.freedesktop.DBus.Properties", "Set", GLib.Variant("(ssv)", ("org.a11y.Status", name, GLib.Variant("b", True))))
                address = call("org.a11y.Bus", "GetAddress", None).unpack()[0]
                break
            except GLib.Error:
                if time.monotonic() > deadline:
                    raise
                time.sleep(.05)
        subprocess.run(["gdbus", "call", "--session", "--dest", "org.freedesktop.DBus", "--object-path", "/org/freedesktop/DBus",
                        "--method", "org.freedesktop.DBus.UpdateActivationEnvironment", "{'NO_AT_BRIDGE': '1', 'GTK_A11Y': 'none'}"],
                       capture_output=True)
        env["AT_SPI_BUS_ADDRESS"] = address
        debug = out / "orca-debug.log"
        if args.orca:
            with (out / "orca.log").open("w") as log:
                owned.append(subprocess.Popen([sys.executable, str(pathlib.Path(__file__).with_name("orca_line_buffered.py")), "--replace",
                                               "--debug-file=" + str(debug)], stdout=log, stderr=log))

        def spoken():
            text = debug.read_text(errors="replace") if debug.exists() else ""
            return [m.group(1) for m in re.finditer(r"SPEECH OUTPUT: '([^']*)'", text)]
        if args.orca:
            deadline = time.monotonic() + 30
            while "Screen reader on." not in spoken():
                if time.monotonic() > deadline:
                    raise RuntimeError("Orca never started")
                time.sleep(.2)
        Atspi.init()
        context = GLib.MainContext.default()

        def pump():
            while context.pending():
                context.iteration(False)
        events = []

        def describe(node):
            try:
                return f"{node.get_role_name()}:{node.get_name()}"
            except Exception:
                return "?"

        def record(event, *_):
            data = None
            try:
                value = event.any_data
                if isinstance(value, str):
                    data = value
                elif isinstance(value, Atspi.Accessible):
                    data = describe(value)
            except Exception:
                pass
            events.append(dict(type=event.type, source=describe(event.source), detail1=event.detail1, detail2=event.detail2, data=data))
        listener = Atspi.EventListener.new(record)
        for kind in ("object:state-changed", "object:property-change", "object:text-changed", "object:text-caret-moved",
                     "object:text-selection-changed", "object:text-attributes-changed", "object:active-descendant-changed",
                     "object:selection-changed", "object:value-changed", "object:announcement", "object:children-changed",
                     "object:visible-data-changed", "window:activate", "focus:"):
            listener.register(kind)
        if args.app == "zgx":
            command = [str(args.binary), "--smoke-test"]
        else:
            command = ["/usr/bin/python3", str(pathlib.Path(__file__).resolve()), "--run-" + args.app]
        app_env = dict(env)
        if host:
            app_env.update(wayland, GDK_BACKEND="wayland", WINIT_UNIX_BACKEND="wayland")
            app_env.pop("DISPLAY", None)
        with (out / "application.log").open("w") as log:
            app = subprocess.Popen(command, stdout=log, stderr=log, env=app_env)
        owned.append(app)

        def tree(root=None):
            result = []

            def visit(node, depth):
                if node is None or depth > 40:
                    return
                node.clear_cache()
                result.append((node, depth))
                for index in range(node.get_child_count()):
                    visit(node.get_child_at_index(index), depth + 1)
            if root is None:
                desktop = Atspi.get_desktop(0)
                for index in range(desktop.get_child_count()):
                    child = desktop.get_child_at_index(index)
                    if child is not None and child.get_process_id() == app.pid:
                        visit(child, 0)
            else:
                visit(root, 0)
            return result

        def wait_for(function, what, timeout=20):
            deadline = time.monotonic() + timeout
            while time.monotonic() < deadline:
                pump()
                try:
                    value = function()
                    if value:
                        return value
                except GLib.Error:
                    pass
                time.sleep(.1)
            raise AssertionError("timed out: " + what)

        def find(name):
            return next((node for node, _ in tree() if node.get_name() == name), None)
        wait_for(lambda: all(find(name) for name in FIELDS), "the survey's fields", 40)
        time.sleep(1.5)

        def attempt(function):
            try:
                return function()
            except Exception as error:
                return {"error": f"{type(error).__name__}: {error}"}

        def states(node):
            node.clear_cache()
            return sorted(s.value_nick for s in node.get_state_set().get_states())

        def info(node):
            relations = []
            for relation in attempt(node.get_relation_set) or []:
                if isinstance(relation, dict):
                    break
                relations.append(dict(type=relation.get_relation_type().value_nick,
                                      targets=[describe(relation.get_target(i)) for i in range(relation.get_n_targets())]))
            record = dict(role=node.get_role_name(), name=node.get_name(), description=attempt(node.get_description),
                          help=attempt(node.get_help_text) if hasattr(node, "get_help_text") else None,
                          states=states(node), interfaces=sorted(node.get_interfaces()), attributes=attempt(node.get_attributes),
                          relations=relations, children=node.get_child_count())
            if "Text" in record["interfaces"]:
                record["text"] = attempt(lambda: Atspi.Text.get_text(node, 0, -1))
            if "Value" in record["interfaces"]:
                record["value"] = attempt(lambda: [Atspi.Value.get_minimum_value(node), Atspi.Value.get_current_value(node),
                                                   Atspi.Value.get_maximum_value(node), Atspi.Value.get_minimum_increment(node),
                                                   Atspi.Value.get_text(node) if hasattr(Atspi.Value, "get_text") else None])
            if "Action" in record["interfaces"]:
                record["actions"] = attempt(lambda: [Atspi.Action.get_action_name(node, i) for i in range(Atspi.Action.get_n_actions(node))])
            return record
        result = dict(app=args.app, tree=[dict(depth=depth, **info(node)) for node, depth in tree()], fields={}, tab=[])

        def settle(quiet=.6, limit=4.):
            deadline = time.monotonic() + limit
            seen = (len(events), len(spoken()))
            last = time.monotonic()
            while time.monotonic() < deadline:
                pump()
                now = (len(events), len(spoken()))
                if now != seen:
                    seen, last = now, time.monotonic()
                elif time.monotonic() - last > quiet:
                    break
                time.sleep(.05)

        def focused():
            return next((node for node, _ in tree() if "focused" in states(node)), None)

        def step(label, action):
            mark, said = len(events), len(spoken())
            action()
            settle()
            node = focused()
            entry = dict(step=label, events=events[mark:][:60], speech=spoken()[said:], focused=describe(node) if node else None)
            if node is not None and "Text" in node.get_interfaces():
                entry["caret"] = attempt(lambda: Atspi.Text.get_caret_offset(node))
                entry["selections"] = attempt(lambda: [(r.start_offset, r.end_offset) for r in
                                                       (Atspi.Text.get_selection(node, i) for i in range(Atspi.Text.get_n_selections(node)))])
            return entry

        def key(*keys):
            return lambda: subprocess.run(["xdotool", "key", "--delay", "60", *keys], check=True)

        def extents(node):
            """Where `node` is on the screen. GTK4 on X11 doesn't know where
            its window is: its screen extents are 0, 0, and a click there
            lands on the root window, which takes its focus. Its window
            extents are right, so those, from where the window is."""
            if args.app != "gtk4" and not host:
                return Atspi.Component.get_extents(node, Atspi.CoordType.SCREEN)
            box = Atspi.Component.get_extents(node, Atspi.CoordType.WINDOW)
            # On Wayland no client knows where its window is: fullscreen, it
            # is at the corner of Sway's host window.
            window = host or subprocess.run(["xdotool", "search", "--sync", "--onlyvisible", "--pid", str(app.pid), "--name", "GTK4 text survey"],
                                    capture_output=True, text=True, check=True).stdout.split()[0]
            # The window's own corner: xdotool's is its frame's, above the title bar.
            info = subprocess.run(["xwininfo", "-id", window], capture_output=True, text=True, check=True).stdout
            at = dict(re.findall(r"Absolute upper-left ([XY]):\s+(-?\d+)", info))
            return types.SimpleNamespace(x=box.x + int(at["X"]), y=box.y + int(at["Y"]), width=box.width, height=box.height)

        def text_node(name):
            node = find(name)
            if "Text" in node.get_interfaces():
                return node
            return next((n for n, _ in tree(node) if "Text" in n.get_interfaces()), node)

        for name in FIELDS:
            try:
                node = wait_for(lambda: find(name), name, 10)
            except AssertionError:
                result["fields"][name] = dict(missing=[(n.get_role_name(), n.get_name(), d) for n, d in tree()])
                continue
            box = extents(node)
            x, y = box.x + box.width // 2, box.y + min(box.height // 2, 14)
            steps = [step("click", lambda: subprocess.run(["xdotool", "mousemove", str(x), str(y), "click", "1"], check=True))]
            keys = [("ctrl+Home",), ("Right",), ("Right",), ("ctrl+Right",), ("ctrl+Right",), ("shift+Right",), ("shift+Right",),
                    ("shift+ctrl+Right",), ("Left",), ("End",), ("type", "!"), ("BackSpace",)]
            if name == "Survey text view":
                keys += [("ctrl+Home",), ("Down",), ("Down",), ("Up",), ("shift+Down",), ("End",), ("ctrl+End",), ("ctrl+Home",)]
            keys += [("ctrl+a",), ("Home",)]
            if args.orca:
                keys += [("KP_Enter",)]
            for k in keys:
                if k[0] == "type":
                    steps.append(step("type " + k[1], lambda k=k: subprocess.run(["xdotool", "type", "--delay", "60", k[1]], check=True)))
                else:
                    steps.append(step(k[0], key(*k)))
            target = text_node(name)
            field = dict(node=info(target), steps=steps)
            if "Text" in target.get_interfaces():
                text = Atspi.Text.get_text(target, 0, -1)
                n = len(text)
                offsets = sorted({0, 3, 5, 6, 12, 13, 20, 25, n - 1, n} & set(range(n + 1)))
                battery = dict(count=attempt(lambda: Atspi.Text.get_character_count(target)), caret=attempt(lambda: Atspi.Text.get_caret_offset(target)), text=text)
                battery["granularity"] = {g: {o: attempt(lambda o=o, g=g: (lambda r: (r.content, r.start_offset, r.end_offset))(
                    Atspi.Text.get_string_at_offset(target, o, getattr(Atspi.TextGranularity, g)))) for o in offsets}
                    for g in ("CHAR", "WORD", "SENTENCE", "LINE", "PARAGRAPH")}
                legacy = {}
                for which in ("at", "before", "after"):
                    function = getattr(Atspi.Text, f"get_text_{which}_offset", None)
                    if function is None:
                        legacy[which] = "absent"
                        continue
                    legacy[which] = {b: {o: attempt(lambda o=o, b=b: (lambda r: (r.content, r.start_offset, r.end_offset))(
                        function(target, o, getattr(Atspi.TextBoundaryType, b)))) for o in offsets}
                        for b in ("CHAR", "WORD_START", "WORD_END", "SENTENCE_START", "SENTENCE_END", "LINE_START", "LINE_END")}
                battery["legacy"] = legacy
                battery["default_attributes"] = attempt(lambda: Atspi.Text.get_default_attributes(target))
                battery["attributes_0"] = attempt(lambda: list(Atspi.Text.get_text_attributes(target, 0)))
                battery["run_0"] = attempt(lambda: list(Atspi.Text.get_attribute_run(target, 0, True)))
                battery["extents_0"] = attempt(lambda: (lambda r: (r.x, r.y, r.width, r.height))(Atspi.Text.get_character_extents(target, 0, Atspi.CoordType.SCREEN)))
                battery["extents_end"] = attempt(lambda: (lambda r: (r.x, r.y, r.width, r.height))(Atspi.Text.get_character_extents(target, n, Atspi.CoordType.SCREEN)))
                battery["range_0_5"] = attempt(lambda: (lambda r: (r.x, r.y, r.width, r.height))(Atspi.Text.get_range_extents(target, 0, 5, Atspi.CoordType.SCREEN)))
                battery["window_extents_0"] = attempt(lambda: (lambda r: (r.x, r.y, r.width, r.height))(Atspi.Text.get_character_extents(target, 0, Atspi.CoordType.WINDOW)))
                mark = len(events)
                battery["set_caret_7"] = attempt(lambda: Atspi.Text.set_caret_offset(target, 7))
                settle(.4, 2)
                battery["set_caret_7_caret"] = attempt(lambda: Atspi.Text.get_caret_offset(target))
                battery["set_selection"] = attempt(lambda: Atspi.Text.set_selection(target, 0, 2, 5))
                # GTK4's text view (4.22) crashes on AddSelection (SIGSEGV).
                battery["add_selection"] = (attempt(lambda: Atspi.Text.add_selection(target, 2, 5))
                                            if args.app != "gtk4" or name != "Survey text view" else "crashes GTK4")
                settle(.4, 2)
                battery["selections_after"] = attempt(lambda: [(r.start_offset, r.end_offset) for r in
                                                               (Atspi.Text.get_selection(target, i) for i in range(Atspi.Text.get_n_selections(target)))])
                battery["remove_selection"] = attempt(lambda: Atspi.Text.remove_selection(target, 0))
                battery["scroll_substring"] = attempt(lambda: Atspi.Text.scroll_substring_to(target, 0, 3, Atspi.ScrollType.ANYWHERE))
                settle(.4, 2)
                battery["api_events"] = events[mark:][:40]
                editable = {"interface": "EditableText" in target.get_interfaces()}
                if editable["interface"] and name != "Survey password":
                    mark = len(events)
                    editable["insert"] = attempt(lambda: Atspi.EditableText.insert_text(target, 0, "AB", 2))
                    settle(.4, 2)
                    editable["after_insert"] = Atspi.Text.get_text(target, 0, -1)
                    editable["delete"] = attempt(lambda: Atspi.EditableText.delete_text(target, 0, 2))
                    settle(.4, 2)
                    editable["after_delete"] = Atspi.Text.get_text(target, 0, -1)
                    editable["set_contents"] = attempt(lambda: Atspi.EditableText.set_text_contents(target, text + "?"))
                    settle(.4, 2)
                    editable["after_set"] = Atspi.Text.get_text(target, 0, -1)
                    editable["copy"] = attempt(lambda: Atspi.EditableText.copy_text(target, 0, 5))
                    editable["paste"] = attempt(lambda: Atspi.EditableText.paste_text(target, 0))
                    settle(.4, 2)
                    editable["after_paste"] = Atspi.Text.get_text(target, 0, -1)
                    editable["cut"] = attempt(lambda: Atspi.EditableText.cut_text(target, 0, 5))
                    settle(.4, 2)
                    editable["after_cut"] = Atspi.Text.get_text(target, 0, -1)
                    attempt(lambda: Atspi.EditableText.set_text_contents(target, text))
                    settle(.4, 2)
                    editable["events"] = events[mark:][:60]
                battery["editable"] = editable
                field["battery"] = battery
            result["fields"][name] = field
        # The list's rows through the keys, from a click on its first: where
        # focus is (the row's role, what it reads as and its states), what
        # is chosen (the Selection interface) and what is told.
        def reads(node):
            """A row's name, or its text where it has none (a label in it)."""
            if node is None:
                return None
            name = node.get_name()
            if name:
                return name
            for child, _ in tree(node):
                text = child.get_name() or (Atspi.Text.get_text(child, 0, -1) if "Text" in child.get_interfaces() else "")
                if text:
                    return text
            return ""

        def chosen(lst):
            if lst is None or "Selection" not in lst.get_interfaces():
                return None
            return attempt(lambda: [reads(Atspi.Selection.get_selected_child(lst, i))
                                    for i in range(Atspi.Selection.get_n_selected_children(lst))])

        # Each control through CONTROL_KEYS: where focus is, what the focused
        # node is now (open or closed, chosen, checked, its value) and what is
        # told.
        result["controls"] = {}

        # GTK4's AT-SPI takes no grab_focus: a click on it instead that
        # changes nothing, a slider's on its knob, a drop-down's closed again.
        def focus(target):
            try:
                if Atspi.Component.grab_focus(target):
                    return
            except GLib.Error:
                pass
            box = extents(target)
            x, y = box.x + min(box.width // 2, 30), box.y + box.height // 2
            if target.get_role_name() == "slider" and "Value" in target.get_interfaces():
                low, high = Atspi.Value.get_minimum_value(target), Atspi.Value.get_maximum_value(target)
                at = (Atspi.Value.get_current_value(target) - low) / (high - low) if high > low else 0
                x = box.x + 12 + int(at * max(box.width - 24, 0))
            subprocess.run(["xdotool", "mousemove", str(x), str(y), "click", "1"], check=True)
            if target.get_role_name() == "combo box":
                settle()
                key("Escape")()
        shown_states = {"expandable", "expanded", "collapsed", "selected", "checked", "pressed", "focused"}
        for name, (how, start, keys) in CONTROL_KEYS.items():
            target = find(start)
            if target is None:
                result["controls"][name] = dict(error="no " + start)
                continue

            def control_step(label, action):
                entry = step(label, action)
                node = focused()
                if node is not None:
                    now = dict(states=sorted(set(states(node)) & shown_states))
                    if "Value" in node.get_interfaces():
                        now["value"] = attempt(lambda: Atspi.Value.get_current_value(node))
                    attributes = attempt(node.get_attributes) or {}
                    if isinstance(attributes, dict):
                        now.update({k: v for k, v in attributes.items() if k in ("posinset", "setsize", "level")})
                    entry["focused_state"] = now
                return entry
            if how == "click":
                box = extents(target)
                x, y = box.x + min(box.width // 2, 30), box.y + min(box.height // 2, 12)
                steps = [control_step("click " + start, lambda x=x, y=y: subprocess.run(
                    ["xdotool", "mousemove", str(x), str(y), "click", "1"], check=True))]
            else:
                steps = [control_step("focus " + start, lambda target=target: focus(target))]
            for k in keys:
                steps.append(control_step(k, key(KEYS[k])))
            # A menu or a drop-down left open closes before the next.
            key("Escape")()
            settle()
            result["controls"][name] = dict(steps=steps)

        # Each list through LIST_KEYS, from a click on its first row: the
        # focused row and the rows chosen after each.
        result["lists"] = {}
        for name in LIST_KEYS:
            lst = find(name)
            if lst is None:
                result["lists"][name] = dict(error="no " + name)
                continue
            rows = [n for n, d in tree(lst) if d and n.get_role_name() in ("list item", "list box option", "table row", "table cell")]
            # Not a grid's header row: its first row of data.
            rows = [r for r in rows if not any(n.get_role_name() == "column header" for n, _ in tree(r))]
            box = extents(rows[0] if rows else lst)
            x, y = box.x + min(box.width // 2, 40), box.y + min(box.height // 2, 12)
            steps = []

            def list_entry(label, action, lst=lst, name=name):
                entry = step(label, action)
                node = focused()
                entry["row"] = dict(role=node.get_role_name(), reads=reads(node)) if node is not None else None
                entry["chosen"] = chosen(find(name))
                return entry
            steps.append(list_entry("click", lambda: subprocess.run(["xdotool", "mousemove", str(x), str(y), "click", "1"], check=True)))
            for k in LIST_KEYS[name]:
                if k == "pause":
                    time.sleep(1.5)
                elif k.startswith("type "):
                    steps.append(list_entry(k, lambda k=k: subprocess.run(["xdotool", "type", "--delay", "80", k[5:]], check=True)))
                else:
                    steps.append(list_entry(k, key(k)))
            result["lists"][name] = dict(steps=steps)
        def list_step(label, action):
            entry = step(label, action)
            node, lst = focused(), find("Survey list")
            entry["row"] = dict(role=node.get_role_name(), reads=reads(node), states=states(node),
                                attributes=attempt(node.get_attributes),
                                index=attempt(node.get_index_in_parent)) if node is not None else None
            entry["chosen"] = chosen(lst)
            entry["children"] = attempt(lst.get_child_count) if lst is not None else None
            return entry
        lst = find("Survey list")
        result["list"] = dict(steps=[])
        if lst is not None:
            rows = [n for n, d in tree(lst) if d and n.get_role_name() in ("list item", "list box option")]
            result["list"]["rows"] = [dict(depth=d, **info(n)) for n, d in tree(lst)][:12]
            first = rows[0] if rows else lst
            box = extents(first)
            x, y = box.x + min(box.width // 2, 40), box.y + min(box.height // 2, 12)
            result["list"]["steps"].append(list_step("click", lambda: subprocess.run(
                ["xdotool", "mousemove", str(x), str(y), "click", "1"], check=True)))
            for k in ("Down", "Down", "End", "Home", "Page_Down", "Up", "ctrl+Down", "space"):
                result["list"]["steps"].append(list_step(k, key(k)))
        # The scrolled area: three notches of the wheel over it, then back.
        scrolled = find("Survey scrolled")
        result["scrolled"] = dict(steps=[])
        if scrolled is not None:
            result["scrolled"]["tree"] = [dict(depth=d, **info(n)) for n, d in tree(scrolled)][:20]
            box = extents(scrolled)
            x, y = box.x + box.width // 2, box.y + box.height // 2

            def wheel(button):
                return lambda: subprocess.run(["xdotool", "mousemove", str(x), str(y), "click", "--repeat", "3",
                                               "--delay", "80", button], check=True)
            for label, button in (("wheel down", "5"), ("wheel up", "4")):
                entry = step(label, wheel(button))
                entry["showing"] = [reads(n) for n, d in tree(scrolled) if d and "showing" in states(n)
                                    and n.get_role_name() in ("label", "static")]
                result["scrolled"]["steps"].append(entry)
        # Over the controls, from the password field.
        try:
            password = wait_for(lambda: find("Survey password"), "the password field", 10)
        except AssertionError:
            (out / "survey.json").write_text(json.dumps(result, indent=1, ensure_ascii=False) + "\n")
            raise
        box = extents(password)
        subprocess.run(["xdotool", "mousemove", str(box.x + 20), str(box.y + box.height // 2), "click", "1"], check=True)
        settle()
        for index in range(18):
            entry = step(f"Tab {index + 1}", key("Tab"))
            node = focused()
            entry["node"] = info(node) if node is not None else None
            result["tab"].append(entry)
            # Not a toggle button: GTK4's drop-down is one, and Space opens it.
            if node is not None and node.get_role_name() in ("check box", "radio button", "switch"):
                result["tab"].append(step("space on " + describe(node), key("space")))
            if node is not None and node.get_role_name() in ("slider", "spin button"):
                result["tab"].append(step("Right on " + describe(node), key("Right")))
        result["tree_after"] = [dict(depth=depth, **info(node)) for node, depth in tree()]
        (out / "survey.json").write_text(json.dumps(result, indent=1, ensure_ascii=False) + "\n")
        print("SURVEY written", out / "survey.json")
    finally:
        for process in reversed(owned):
            if process.poll() is None:
                process.terminate()
                try:
                    process.wait(5)
                except subprocess.TimeoutExpired:
                    process.kill()


# The controls compared, by name: GTK4's own and zgx's alike.
COMPARED = ("Survey", "Survey entry", "Survey text view", "Survey password", "Survey button", "Survey check",
            "Survey scale", "Survey spin", "One", "Two", "Tab one", "Tab two", "Survey drop down", "Survey progress",
            "Survey list", "Survey scrolled", "Survey tree", "Fruits", "Grains", "Survey tab strip", "Alpha", "Beta",
            "File", "Edit")
# States that follow where focus and the pointer are, not what a control is.
PASSING = {"focused", "active", "showing", "visible", "selectable-text"}


def compare(zgx, gtk):
    """Where zgx's AT-SPI node for each control differs from GTK4's."""
    def named(survey, name):
        return next((n for n in survey["tree"] if n["name"] == name), None)
    for name in COMPARED:
        z, g = named(zgx, name), named(gtk, name)
        print(f"\n== {name}")
        if z is None or g is None:
            print(f"   zgx {z and z['role']}   gtk4 {g and g['role']}")
            continue
        for key in ("role", "description", "children", "text", "value", "actions"):
            if z.get(key) != g.get(key):
                print(f"   {key}: zgx {z.get(key)!r}  gtk4 {g.get(key)!r}")
        for key in ("states", "interfaces"):
            sz, sg = set(z[key]) - PASSING, set(g[key]) - PASSING
            if sz != sg:
                print(f"   {key}: only zgx {sorted(sz - sg)}  only gtk4 {sorted(sg - sz)}")
        az, ag = z.get("attributes") or {}, g.get("attributes") or {}
        for key in sorted((set(az) | set(ag)) - {"toolkit", "id"}):
            if az.get(key) != ag.get(key):
                print(f"   attribute {key}: zgx {az.get(key)!r}  gtk4 {ag.get(key)!r}")
        rz = sorted((r["type"], tuple(r["targets"])) for r in z.get("relations", []))
        rg = sorted((r["type"], tuple(r["targets"])) for r in g.get("relations", []))
        if rz != rg:
            print(f"   relations: zgx {rz}  gtk4 {rg}")
    # The keys: per field and key, what was told (each event's kind, and
    # where a caret moved or text changed) and where the caret and selection
    # ended, where zgx's differ from GTK4's.
    def told(step):
        def one(e):
            kind = e["type"].removeprefix("object:")
            if "caret" in kind or "text-changed" in kind or "state-changed" in kind:
                kind += f" {e['detail1']}"
            if "children-changed" in kind or "text-changed" in kind:
                kind += f" {e.get('data')!r}"
            return kind
        return [one(e) for e in step["events"]]
    for name in FIELDS:
        zs, gs = (survey["fields"].get(name, {}).get("steps", []) for survey in (zgx, gtk))
        print(f"\n== keys in {name}")
        for a, b in zip(zs, gs):
            if a["step"] != b["step"]:
                print(f"   steps differ from {a['step']!r} (zgx) and {b['step']!r} (gtk4)")
                break
            if told(a) != told(b) or (a.get("caret"), a.get("selections")) != (b.get("caret"), b.get("selections")):
                print(f"   {a['step']}: zgx {told(a)} caret {a.get('caret')} {a.get('selections')}")
                print(f"   {' ' * len(a['step'])}  gtk4 {told(b)} caret {b.get('caret')} {b.get('selections')}")
    # The list's rows: where focus is, what is chosen and what is told.
    print("\n== rows of Survey list")
    for who, survey in (("zgx", zgx), ("gtk4", gtk)):
        for row in (survey.get("list") or {}).get("rows", [])[:3]:
            print(f"   {who} row: {row['role']} {row['name']!r} states {sorted(set(row['states']) - PASSING)} "
                  f"interfaces {row['interfaces']} children {row['children']}")
    zs, gs = ((survey.get("list") or {}).get("steps", []) for survey in (zgx, gtk))
    for a, b in zip(zs, gs):
        def seen(entry):
            row = entry.get("row") or {}
            return (row.get("role"), row.get("reads"), sorted(set(row.get("states") or []) - {"showing", "visible"}),
                    entry.get("chosen"))
        if seen(a) != seen(b) or told(a) != told(b):
            print(f"   {a['step']}: zgx {seen(a)} {told(a)}")
            print(f"   {' ' * len(a['step'])}  gtk4 {seen(b)} {told(b)}")
    for name in LIST_KEYS:
        print(f"\n== {name}, key by key: the focused row and the rows chosen")
        zs, gs = (((survey.get("lists") or {}).get(name) or {}).get("steps", []) for survey in (zgx, gtk))
        for a, b in zip(zs, gs):
            def seen(s):
                return ((s.get("row") or {}).get("reads"), sorted(s.get("chosen") or []))
            mark = "" if seen(a) == seen(b) else "   <- differs"
            print(f"   {a['step']:12} zgx {seen(a)}  gtk4 {seen(b)}{mark}")
    print("\n== wheel over Survey scrolled")
    for a, b in zip(*((survey.get("scrolled") or {}).get("steps", []) for survey in (zgx, gtk))):
        print(f"   {a['step']}: zgx {told(a)} showing {a.get('showing')}")
        print(f"   {' ' * len(a['step'])}  gtk4 {told(b)} showing {b.get('showing')}")
    for name in CONTROL_KEYS:
        print(f"\n== {name}, key by key: focus, the focused node's state, and what is told")
        zs, gs = (((survey.get("controls") or {}).get(name) or {}).get("steps", []) for survey in (zgx, gtk))
        if not zs or not gs:
            print(f"   zgx {((zgx.get('controls') or {}).get(name) or {}).get('error')}  "
                  f"gtk4 {((gtk.get('controls') or {}).get(name) or {}).get('error')}")
        for a, b in zip(zs, gs):
            def seen(s):
                return s.get("focused"), s.get("focused_state")
            mark = "" if seen(a) == seen(b) else "   <- differs"
            print(f"   {a['step']:14} zgx  {seen(a)}{mark}")
            print(f"   {'':14} gtk4 {seen(b)}")
            if told(a) != told(b):
                print(f"   {'':14} told: zgx  {told(a)}")
                print(f"   {'':14}       gtk4 {told(b)}")
    # Tab from the password field: the controls in the order focus reached them.
    print("\n== Tab from the password field")
    for survey, who in ((zgx, "zgx"), (gtk, "gtk4")):
        print(f"   {who}: " + ", ".join(t["focused"] or "none" for t in survey["tab"] if t["step"].startswith("Tab ")))


def main():
    if "--compare" in sys.argv:
        a, b = sys.argv[sys.argv.index("--compare") + 1:][:2]
        return compare(json.loads(pathlib.Path(a).read_text()), json.loads(pathlib.Path(b).read_text()))
    if "--run-gtk4" in sys.argv:
        return gtk4_app()
    if "--run-gtk3" in sys.argv:
        return gtk3_app()
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--app", choices=("zgx", "gtk4", "gtk3"), required=True)
    parser.add_argument("--binary", type=pathlib.Path)
    parser.add_argument("--output", type=pathlib.Path, required=True)
    parser.add_argument("--orca", action="store_true")
    parser.add_argument("--backend", choices=("x11", "wayland"), default="x11")
    parser.add_argument("--session", action="store_true", help=argparse.SUPPRESS)
    args = parser.parse_args()
    args.output = args.output.resolve()
    args.output.mkdir(parents=True, exist_ok=True)
    if args.binary:
        args.binary = args.binary.resolve()
    if not args.session:
        env = dict(os.environ)
        for name in ("AT_SPI_BUS_ADDRESS", "DBUS_SESSION_BUS_ADDRESS", "DISPLAY", "WAYLAND_DISPLAY"):
            env.pop(name, None)
        raise SystemExit(subprocess.run(["dbus-run-session", "--", "/usr/bin/python3", str(pathlib.Path(__file__).resolve()), *sys.argv[1:], "--session"], env=env).returncode)
    survey(args)


if __name__ == "__main__":
    main()
