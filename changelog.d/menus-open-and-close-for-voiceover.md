---
section: fixed
---
- **VoiceOver hears menus open and close**: a drop-down's menu announces itself as it opens and closes, VoiceOver's Escape (`AXCancel`) closes it, and a combo box or drop-down tells whether it is expanded and can be opened and closed by VoiceOver, as AppKit's pop-up buttons and combo boxes can. UIA's expand and collapse pattern now opens and closes them too, where the request was ignored.
