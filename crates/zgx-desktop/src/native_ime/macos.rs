//! AppKit counts UTF-16 units in the visible document, including marked text.
use std::{borrow::Cow, ops::Range};
use winit::platform::macos::ImeTextRanges;
use zgx::text_edit::TextEditor;

struct Marked {
    committed: Range<usize>,
    visible: Range<usize>,
}

impl Marked {
    fn of(editor: &mut TextEditor) -> Option<Self> {
        let len = editor.preedit()?.text.encode_utf16().count();
        let range = editor.preedit_range();
        let committed = editor.byte_to_utf16(range.start)..editor.byte_to_utf16(range.end);
        let visible = committed.start..committed.start + len;
        Some(Self { committed, visible })
    }

    /// Project an endpoint onto the committed document. An edit touching
    /// marked text replaces the underlying composition as a unit.
    fn committed_point(&self, at: usize, end: bool) -> usize {
        if at <= self.visible.start {
            at
        } else if at >= self.visible.end {
            self.committed.end + (at - self.visible.end)
        } else if end {
            self.committed.end
        } else {
            self.committed.start
        }
    }
}

pub(crate) fn ranges(editor: &mut TextEditor) -> ImeTextRanges {
    if let Some(marked) = Marked::of(editor) {
        let preedit = editor.preedit().unwrap();
        let (start, end) = preedit
            .cursor
            .unwrap_or((preedit.text.len(), preedit.text.len()));
        let unit = |byte| marked.visible.start + preedit.text[..byte].encode_utf16().count();
        ImeTextRanges {
            selected: unit(start)..unit(end),
            marked: Some(marked.visible),
        }
    } else {
        let selected = editor.selection().range();
        ImeTextRanges {
            selected: editor.byte_to_utf16(selected.start)..editor.byte_to_utf16(selected.end),
            marked: None,
        }
    }
}

/// A UTF-16 offset in marked text, rounded down to a scalar boundary.
fn marked_byte(text: &str, at: usize) -> (usize, usize) {
    let mut units = 0;
    for (byte, ch) in text.char_indices() {
        let next = units + ch.len_utf16();
        if next > at {
            return (byte, units);
        }
        units = next;
    }
    (text.len(), units)
}

fn boundary(editor: &mut TextEditor, marked: Option<&Marked>, at: usize) -> usize {
    let point = if let Some(marked) = marked {
        if marked.visible.contains(&at) {
            let text = &editor.preedit().unwrap().text;
            return marked.visible.start + marked_byte(text, at - marked.visible.start).1;
        }
        marked.committed_point(at, false)
    } else {
        at
    };
    let byte = editor.utf16_to_byte(point);
    at - (point - editor.byte_to_utf16(byte))
}

fn visible_len(editor: &mut TextEditor, marked: Option<&Marked>) -> usize {
    let committed = editor.utf16_len();
    marked.map_or(committed, |marked| {
        committed - marked.committed.len() + marked.visible.len()
    })
}

fn committed_slice(editor: &mut TextEditor, range: Range<usize>) -> Cow<'_, str> {
    let bytes = editor.utf16_to_byte(range.start)..editor.utf16_to_byte(range.end);
    editor.slice(bytes)
}

pub(crate) fn substring(
    editor: &mut TextEditor,
    proposed: Range<usize>,
) -> Option<(String, Range<usize>)> {
    let marked = Marked::of(editor);
    let len = visible_len(editor, marked.as_ref());
    if proposed.start > len {
        return None;
    }
    let range = boundary(editor, marked.as_ref(), proposed.start)
        ..boundary(editor, marked.as_ref(), proposed.end.min(len));
    let mut text = String::new();
    if let Some(marked) = marked {
        let before_end = range.end.min(marked.visible.start);
        if range.start < before_end {
            text.push_str(&committed_slice(editor, range.start..before_end));
        }
        let start = range.start.max(marked.visible.start);
        let end = range.end.min(marked.visible.end);
        if start < end {
            let preedit = &editor.preedit().unwrap().text;
            let start = marked_byte(preedit, start - marked.visible.start).0;
            let end = marked_byte(preedit, end - marked.visible.start).0;
            text.push_str(&preedit[start..end]);
        }
        let after_start = range.start.max(marked.visible.end);
        if after_start < range.end {
            let start = marked.committed_point(after_start, false);
            let end = marked.committed_point(range.end, true);
            text.push_str(&committed_slice(editor, start..end));
        }
    } else {
        text = committed_slice(editor, range.clone()).into_owned();
    }
    Some((text, range))
}

pub(super) fn replacement(
    editor: &mut TextEditor,
    mut range: Range<usize>,
    relative_to_marked: bool,
) -> Option<Range<usize>> {
    let marked = Marked::of(editor);
    if relative_to_marked && let Some(marked) = &marked {
        range = range.start.checked_add(marked.visible.start)?
            ..range.end.checked_add(marked.visible.start)?;
    }
    // An invalid mutation must never target adjacent committed characters.
    if range.end > visible_len(editor, marked.as_ref())
        || boundary(editor, marked.as_ref(), range.start) != range.start
        || boundary(editor, marked.as_ref(), range.end) != range.end
    {
        return None;
    }
    if let Some(marked) = marked {
        range = marked.committed_point(range.start, false)..marked.committed_point(range.end, true);
    }
    Some(editor.utf16_to_byte(range.start)..editor.utf16_to_byte(range.end))
}
