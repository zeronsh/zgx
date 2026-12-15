#!/usr/bin/env python3
"""An IBus engine for `linux_ime_survey.py`: it composes the same way for
every app and writes every call an app's input context makes of it (one JSON
line each, to the file given), so GTK4's IBus module and zgx's IBus client
can be compared call for call: the cursor location told, the surrounding
text, focus in and out, resets.

Keys (lowercase letters compose; nothing else of the keyboard is taken but
these):
  a-z     add to the composition, underlined, caret at its end
  Left    move the composition's caret one back (Right: on)
  space   convert: the composition becomes 日本 (any letters), its first
          clause highlighted (background) and underlined, the rest underlined
  Return  commit what is composed
  Escape  cancel the composition
  q       with nothing composed: ask for the surrounding text, delete the
          character before the caret (`DeleteSurroundingText(-1, 1)`) and
          commit "Q" in its place, as Hangul's and typing-booster's
          reconversion do
The composition is shown in IBus's commit mode (`IBUS_ENGINE_PREEDIT_COMMIT`):
an input context losing focus commits it, as Pinyin's and Anthy's do.

    survey_engine.py LOG     # registers org.zgx.SurveyEngine on IBus's bus
"""
import json
import sys
import time

import gi

gi.require_version("IBus", "1.0")
from gi.repository import GLib, GObject, IBus  # noqa: E402

LOG = open(sys.argv[1], "a", buffering=1)


def log(call, **args):
    LOG.write(json.dumps(dict(t=round(time.monotonic(), 3), call=call, **args), ensure_ascii=False) + "\n")


class SurveyEngine(IBus.Engine):
    __gtype_name__ = "SurveyEngine"

    def __init__(self):
        super().__init__()
        self.letters = ""
        self.converted = False
        self.cursor = 0

    def shown(self):
        return "日本" if self.converted else self.letters

    def show(self):
        text = self.shown()
        if not text:
            self.hide_preedit_text()
            self.update_preedit_text_with_mode(IBus.Text.new_from_string(""), 0, False, IBus.PreeditFocusMode.COMMIT)
            log("sent", preedit="")
            return
        preedit = IBus.Text.new_from_string(text)
        attrs = IBus.AttrList()
        if self.converted:
            # The clause being converted: highlighted; the rest underlined.
            attrs.append(IBus.attr_background_new(0x3584E4, 0, 1))
            attrs.append(IBus.attr_foreground_new(0xFFFFFF, 0, 1))
            attrs.append(IBus.attr_underline_new(IBus.AttrUnderline.SINGLE, 0, 1))
            attrs.append(IBus.attr_underline_new(IBus.AttrUnderline.SINGLE, 1, len(text)))
        else:
            attrs.append(IBus.attr_underline_new(IBus.AttrUnderline.SINGLE, 0, len(text)))
        preedit.set_attributes(attrs)
        cursor = len(text) if self.converted else self.cursor
        self.update_preedit_text_with_mode(preedit, cursor, True, IBus.PreeditFocusMode.COMMIT)
        log("sent", preedit=text, cursor=cursor, converted=self.converted)

    def clear(self):
        self.letters, self.converted, self.cursor = "", False, 0

    def do_process_key_event(self, keyval, keycode, state):
        if state & IBus.ModifierType.RELEASE_MASK:
            return False
        name = IBus.keyval_name(keyval)
        log("key", key=name, state=state)
        composing = bool(self.shown())
        if name == "q" and not composing:
            self.get_surrounding_text()
            self.delete_surrounding_text(-1, 1)
            self.commit_text(IBus.Text.new_from_string("Q"))
            log("sent", delete_surrounding=[-1, 1], commit="Q")
            return True
        if len(name) == 1 and "a" <= name <= "z" and not self.converted:
            self.letters = self.letters[:self.cursor] + name + self.letters[self.cursor:]
            self.cursor += 1
            self.show()
            return True
        if not composing:
            return False
        if name == "Left" and not self.converted:
            self.cursor = max(0, self.cursor - 1)
            self.show()
        elif name == "Right" and not self.converted:
            self.cursor = min(len(self.letters), self.cursor + 1)
            self.show()
        elif name == "space":
            self.converted = True
            self.show()
        elif name in ("Return", "KP_Enter"):
            text = self.shown()
            self.clear()
            self.update_preedit_text_with_mode(IBus.Text.new_from_string(""), 0, False, IBus.PreeditFocusMode.COMMIT)
            self.commit_text(IBus.Text.new_from_string(text))
            log("sent", commit=text)
        elif name == "Escape":
            self.clear()
            self.show()
        else:
            return True
        return True

    def do_focus_in(self):
        log("focus_in")

    def do_focus_out(self):
        log("focus_out", composing=self.shown())
        # IBus commits a composition shown in commit mode itself (the
        # daemon, on the context's focus out); the engine starts afresh.
        self.clear()

    def do_reset(self):
        log("reset", composing=self.shown())
        self.clear()

    def do_enable(self):
        log("enable")

    def do_disable(self):
        log("disable")

    def do_set_cursor_location(self, x, y, w, h):
        log("cursor_location", rect=[x, y, w, h])

    def do_set_capabilities(self, caps):
        log("capabilities", caps=caps)

    def do_set_surrounding_text(self, text, cursor, anchor):
        log("surrounding", text=text.get_text(), cursor=cursor, anchor=anchor)

    def do_set_content_type(self, purpose, hints):
        log("content_type", purpose=purpose, hints=hints)


def main():
    IBus.init()
    bus = IBus.Bus()
    if not bus.is_connected():
        sys.exit("IBus isn't running")
    factory = IBus.Factory.new(bus.get_connection())
    factory.add_engine("survey", GObject.type_from_name("SurveyEngine"))
    component = IBus.Component(name="org.zgx.SurveyEngine", description="zgx IME survey", version="1",
                               license="MIT", author="zgx", homepage="", command_line="", textdomain="")
    component.add_engine(IBus.EngineDesc(name="survey", longname="Survey", description="zgx IME survey",
                                         language="zh", license="MIT", author="zgx", icon="", layout="us"))
    bus.register_component(component)
    bus.request_name("org.zgx.SurveyEngine", 0)
    log("ready")
    print("READY", flush=True)
    GLib.MainLoop().run()


if __name__ == "__main__":
    main()
