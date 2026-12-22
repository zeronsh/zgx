# zgx patch to accesskit_macos 0.26.3

Vendored from crates.io `accesskit_macos` 0.26.3 (MIT OR Apache-2.0; the
published crate ships no license files) and applied through
`[patch.crates-io]` in the workspace `Cargo.toml`. Changes are marked
"zgx patch" in the source. The crate's tests are left out.

## Why

Headings: AccessKit 0.26 exposes `Role::Heading` with the role string `"Heading"`
rather than AppKit's `AXHeading`, so VoiceOver does not take zgx's
headings for headings: the rotor's Headings list is empty and VO-Command-H
moves past them. WebKit exposes headings as `AXHeading`, with the level as
their `AXValue`, which VoiceOver reads ("heading level 2").

## What

1. `Role::Heading` maps to `AXHeading` (`src/node.rs`, the role table).
2. A heading's `accessibilityValue` is its level when it has one, ahead of
   its text value (`src/node.rs`, `value`).
3. A grid's (or table's, tree grid's) `accessibilityRows` and
   `accessibilitySelectedRows` are its `Role::Row` descendants, through any
   containers between them (`src/node.rs`, `rows`, `selected_rows`,
   `table_rows`). AccessKit takes rows from `items`, which counts only
   item-like children, and a row is not one: a grid gave VoiceOver no rows,
   so its table navigation found nothing. Checked by
   `scripts/macos_accessibility_probe.py`.

4. A form field's error (`aria-invalid`, `aria-errormessage`): `AXInvalid`
   is `"true"` while the field is invalid, `"false"` otherwise, as WebKit
   gives it, and the error message's text follows the field's
   description in `accessibilityHelp` (`AXHelp`), as Safari reads
   `aria-errormessage` (`src/node.rs`, `description` and
   `accessibility_attribute_value`). It uses the vendored
   accesskit_consumer's `is_invalid` and `error_message`
   (vendor/accesskit_consumer/ZGX_PATCH.md).

5. `Context::remove_platform_node` (`src/context.rs`): a table of platform
   nodes far larger than its nodes gives back its room, as the consumer's does
   (vendor/accesskit_consumer/ZGX_PATCH.md).

6. `SubclassingAdapter` (`src/subclass.rs`, `src/patch.rs`, AccessKit #823):
   AppKit attaches key-value observers (`_NSTouchBarFinderObservation`) to the
   window's first responder, wrapping our dynamic subclass in
   `NSKVONotifying_...`. On drop, detaching the associated object and restoring
   the previous class only when the view's runtime `isa` (`AnyObject::class`,
   bypassing KVO's `-class` override) is still our subclass prevents AppKit
   from throwing an uncaught `NSRangeException` in
   `removeObserver:forKeyPath:context:` during `NSDisplayCycleFlush`. When the
   associated object is gone, the subclass's methods forward to `prev_class`.
   If a view is already KVO-observed (`NSKVONotifying_...` masking `-class`)
   before attachment, the associated-object key is reserved at construction
   (and released on drop) and forwarding accessibility selectors are installed
   on the underlying stable `NSView` subclass (via `class_addMethod`) without
   mutating the view's KVO `isa`, so accessibility queries reach the adapter
   immediately both during KVO and on an idle window after observer removal
   without waiting for a redraw or focus event (falling back to deferred
   `try_attach()` only if the base class already defines its own selectors).
   Non-KVO views that override `-class` attach immediately to their actual
   runtime class. Objective-C callbacks retain the associated object for the
   duration of the call so synchronous teardown inside an `ActivationHandler`
   cannot free the borrowed adapter state.

7. Expanding and collapsing (`src/node.rs`): a node that supports
   `Action::Expand` or `Action::Collapse` has a settable `AXExpanded`
   (`isAccessibilityExpanded`, `setAccessibilityExpanded:`) and `AXShowMenu`
   expands it; a `Role::Menu` that supports `Action::Collapse` has `AXCancel`,
   which collapses it, as an NSPopUpButton's open menu cancels.

8. Menus open and close (`src/event.rs`): a `Role::Menu` that shows posts
   `AXMenuOpened` on itself and one that goes posts `AXMenuClosed`, as AppKit
   does for an NSMenu. The closing one is posted on the window: AppKit drops a
   notification on an element already removed. objc2-app-kit 0.2 has no
   constants for them, so they are named with `ns_string!`.

9. A style run's `AXFont` (`src/node.rs`, `ns_font`) has `AXFontName` and
   `AXVisibleName` beside its family, as an NSTextView's runs have: AppKit's
   font of the run's family, size, weight and slant (`systemFontOfSize:weight:`
   for `.AppleSystemUIFont`, `NSFontManager` for other families) gives its
   `fontName` and `displayName` (".AppleSystemUIFontBold", "System Font
   Bold").

10. A `Role::PasswordInput` (`src/node.rs`) tells of its text what an
    NSSecureTextField does and no more: its value is AppKit's mask, a U+F79A
    a character; it has its selection (not settable), `AXBoundsForRange` and
    `AXReplaceRangeWithText`, and no character count, selected text, lines,
    style runs or strings (`is_secure_hidden`). AppKit lists an element's
    attributes, parameterized attributes and settable ones from the methods
    it responds to, so `respondsToSelector:` answers no for those, besides
    `isAccessibilitySelectorAllowed:`. `NSAccessibilityElement` has no
    `accessibilityIsAttributeSettable:` to call on: overriding it aborts.

11. A text field's text interface is an NSTextField's and NSTextView's
    (`src/node.rs`): `setAccessibilitySelectedText:` types over the
    selection (`Action::ReplaceSelectedText`); a `MultilineTextInput` has
    `AXSelectedTextRanges` (its one selection), settable;
    `AXVisibleCharacterRange` is the characters from its top left to its
    bottom right; `AXRTFForRange` is the range in each run's font
    (`ns_font`) and colour. `AXShowMenu` asks for `Action::ShowContextMenu`
    where a node has it, before `Action::Expand`; a one-line field's
    `Action::Click` is `AXConfirm` (Return in it, as an NSTextField sends
    its action), not `AXPress` (`confirms`). `AXRangeForLine` past the last
    line still gives [0, 0]: AppKit's own field gives an error there, which
    the protocol method cannot.

12. An element tells what AppKit's own controls do and no more (`src/node.rs`,
    `allows`, which `isAccessibilitySelectorAllowed:` asks): a subrole,
    orientation, minimum and maximum, requirement, selected children, linked
    elements and value only where it has them (no selected children on a
    radio group, pop-up or combo box, which tell their choice by value); a
    placeholder on a one-line text field (as an NSTextField has, empty or
    not; not a stepper); text attributes on text alone; a radio button's
    state by its value, not `AXSelected`. AppKit lists parameterized
    attributes and settable ones from the methods an element responds to,
    never asking `isAccessibilitySelectorAllowed:`, so `respondsToSelector:`
    asks `allows` for those (`gated`: selectors taking an argument alone),
    reading the tree with `try_borrow`: an element asked during an update
    answers as its class does. A plain attribute's getter must not be gated
    there: AppKit asks `respondsToSelector:` of it once for the class, of
    the first element it meets (the window), so a text getter gated there
    left every text field without it. Every element had
    told an unknown subrole and orientation, empty bounds and the rest, and
    a button or check box a settable value.

13. Values are AppKit's types (`src/node.rs`, `Value::State`): a toggle's and
    a tab's state an integer, 0 off, 1 on, 2 mixed, as NSButton's
    `NSControlStateValue` (they were booleans); a spin button's value its
    number ahead of its field's text, as an NSStepper's is.
14. A typed key is told as AppKit's field editor tells it
    (`src/event.rs`, `node_updated`): a field whose own value changed with
    its runs raises one `AXValueChanged`, not one for its runs and another
    for itself (zgx gives a field its value as well as its runs; upstream's
    fields have runs alone); a secure field raises no
    `AXSelectedTextChanged`, as an NSSecureTextField raises none. AppKit's
    field editor raises no userInfo with either (the survey's `echo`).
15. What is left of AppKit's text and naming (`src/node.rs`): a
    stepper has no text interface, as an NSStepper (`has_text`), and raises
    no selection change; a text field, slider, stepper, pop-up or combo box
    and progress indicator are named by `AXDescription`
    (`accessibilityLabel`; AppKit asks the gate of it as
    `_accessibilityLabel`) and have no `AXTitle`, as AppKit's, while a
    button, check box and radio button keep `AXTitle`
    (`named_by_description`); setting `AXVisibleCharacterRange` scrolls the
    range into view, as NSTextView's `scrollRangeToVisible:`, sent as
    `ScrollIntoView` with the range as its `SetTextSelection` data.
16. A panic working out an answer for AppKit doesn't abort the app
    (`src/node.rs`, `answer`): AppKit calls the element's methods through
    Objective-C, which a panic cannot unwind through (upstream aborts,
    `panic_cannot_unwind`). `resolve_with_context` and `try_resolve` catch
    it and answer none, as an element that is gone does; the panic hook
    still reports it.

16. A tree's row expanding or collapsing (`src/event.rs`, `node_updated`)
    posts `AXRowExpanded` or `AXRowCollapsed` on itself and
    `AXRowCountChanged` on its outline, as an NSOutlineView's do; before,
    only its expanded state changed, unannounced. The row (`src/node.rs`,
    `is_disclosed`) has an outline row's `AXDisclosing`, settable, which
    opens and closes it, and `AXDisclosureLevel` from 0, where it had
    `AXExpanded`, which an NSOutlineView's row hasn't.

Drop the patch when an upstream release does the same.
