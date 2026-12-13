#!/usr/bin/env python3
"""An IBus engine for `x11_ibus_smoke.py`, registered with the running
daemon as `zgx-probe` (no component file, no registry cache).

Composing (its start): letters build a preedit, what is before its cursor
marked as the clause being converted (a background) and the rest typed (an
underline), as a conversion engine marks them; Left and Right move its
cursor, Return commits it, Escape drops it. F8 reads the text around the
client's caret, logs it, deletes the character before the caret and
commits "Z" in its place, as a reconverting engine (Hangul's, Thai's)
edits what was typed. F5 turns it direct: it takes no key but F6, which
turns it back. F7 shows its composition in commit mode from then on
(`IBUS_ENGINE_PREEDIT_COMMIT`, Pinyin's and Anthy's): a context losing focus
commits it. What it hears (focus, the content type, the caret's place, the
surrounding text)
goes to the log, a JSON object a line.
"""
import json
import sys
import time

import gi

gi.require_version('IBus', '1.0')
from gi.repository import GLib, GObject, IBus  # noqa: E402

LOG = open(sys.argv[1], 'a', buffering=1)


def log(**fields):
    LOG.write(json.dumps(dict(fields, at=round(time.monotonic(), 3))) + '\n')


class ProbeEngine(IBus.Engine):
    __gtype_name__ = 'ZgxProbeEngine'

    def __init__(self, **properties):
        super().__init__(**properties)
        self.preedit = ''
        self.cursor = 0
        self.direct = False
        self.commit_mode = False

    def do_set_capabilities(self, caps):
        log(event='capabilities', caps=caps)

    def do_set_content_type(self, purpose, hints):
        log(event='content-type', purpose=purpose, hints=hints)

    def do_focus_in(self):
        log(event='focus-in')
        # Asked once, the client is asked to tell it from now on
        # (`RequireSurroundingText`).
        self.get_surrounding_text()

    def do_focus_out(self):
        log(event='focus-out', composing=self.preedit)
        self.preedit, self.cursor = '', 0

    def do_set_cursor_location(self, x, y, w, h):
        log(event='cursor', x=x, y=y, w=w, h=h)

    def do_enable(self):
        self.get_surrounding_text()

    def do_reset(self):
        log(event='reset', composing=self.preedit)
        self.preedit, self.cursor = '', 0
        self.hide_preedit_text()

    def show(self):
        text = IBus.Text.new_from_string(self.preedit)
        attributes = IBus.AttrList()
        if self.cursor > 0:
            attributes.append(IBus.Attribute.new(IBus.AttrType.BACKGROUND, 0x00c8c8f0, 0, self.cursor))
        if self.cursor < len(self.preedit):
            attributes.append(IBus.Attribute.new(IBus.AttrType.UNDERLINE, IBus.AttrUnderline.SINGLE,
                                                 self.cursor, len(self.preedit)))
        text.set_attributes(attributes)
        mode = IBus.PreeditFocusMode.COMMIT if self.commit_mode else IBus.PreeditFocusMode.CLEAR
        self.update_preedit_text_with_mode(text, self.cursor, bool(self.preedit), mode)

    def do_process_key_event(self, keyval, keycode, state):
        if state & IBus.ModifierType.RELEASE_MASK:
            return False
        if keyval == IBus.KEY_F6:
            self.direct = False
            log(event='mode', direct=False)
            return True
        if self.direct:
            return False
        if keyval == IBus.KEY_F5:
            self.direct = True
            log(event='mode', direct=True)
            return True
        if keyval == IBus.KEY_F7:
            self.commit_mode = True
            log(event='mode', commit=True)
            return True
        if keyval == IBus.KEY_F8:
            text, cursor, anchor = self.get_surrounding_text()
            log(event='surrounding', text=text.get_text(), cursor=cursor, anchor=anchor)
            self.delete_surrounding_text(-1, 1)
            self.commit_text(IBus.Text.new_from_string('Z'))
            return True
        if state & (IBus.ModifierType.CONTROL_MASK | IBus.ModifierType.MOD1_MASK):
            return False
        if IBus.KEY_a <= keyval <= IBus.KEY_z:
            self.preedit = self.preedit[:self.cursor] + chr(keyval) + self.preedit[self.cursor:]
            self.cursor += 1
        elif not self.preedit:
            return False
        elif keyval == IBus.KEY_Left:
            self.cursor = max(0, self.cursor - 1)
        elif keyval == IBus.KEY_Right:
            self.cursor = min(len(self.preedit), self.cursor + 1)
        elif keyval == IBus.KEY_Return:
            self.commit_text(IBus.Text.new_from_string(self.preedit))
            self.preedit, self.cursor = '', 0
        elif keyval == IBus.KEY_Escape:
            self.preedit, self.cursor = '', 0
        else:
            return True
        self.show()
        return True


def main():
    bus = IBus.Bus()
    if not bus.is_connected():
        sys.exit('no IBus daemon')
    factory = IBus.Factory.new(bus.get_connection())
    factory.add_engine('zgx-probe', GObject.type_from_name('ZgxProbeEngine'))
    component = IBus.Component(name='org.zgx.ProbeEngine', description='zgx probe engine', version='1',
                               license='MIT', author='zgx', homepage='', command_line='', textdomain='')
    component.add_engine(IBus.EngineDesc(name='zgx-probe', longname='zgx probe', description='zgx probe',
                                         language='en', license='MIT', author='zgx', icon='', layout='us'))
    bus.register_component(component)
    bus.connect('disconnected', lambda *_: loop.quit())
    print('READY', flush=True)
    loop = GLib.MainLoop()
    loop.run()


if __name__ == '__main__':
    main()
