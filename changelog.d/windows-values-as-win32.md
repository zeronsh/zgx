---
section: fixed
---
- **UI Automation reads headings and password fields as Windows' own**: a heading has no Value pattern, as a Win32 static or WPF `TextBlock` has none, and a password field's value is refused (`UIA_E_INVALIDOPERATION`) and its changes are not raised, as a Win32 password edit's and WPF's `PasswordBox`'s are. A tree row's UIA `Level` is its level (1 at the top) and a heading's level is its `HeadingLevel` alone. Before, a heading read its text as a read-only value, a password field gave its bullets as its value and raised them on every key, and every level read one too deep.
