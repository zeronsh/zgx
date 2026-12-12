---
section: fixed
---
- **A password field is a secure field to screen readers**: AccessKit's `PasswordInput`, so AT-SPI's password text on Linux, macOS's secure text field and UIA's IsPassword on Windows. Orca spoke each key typed into one, as into any field; it now speaks a bullet. `EditorHandle::set_secure` on a field already shown masks it, and tells assistive technology, at once: it waited for the next edit.
