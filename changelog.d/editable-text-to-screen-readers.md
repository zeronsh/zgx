---
section: added
---
- **Text fields are AT-SPI's `EditableText` on Linux**: screen readers and dictation tools insert, delete, copy, cut, paste and set the text of an editable zgx field, as they do in GTK's. Each edit goes through the field as typing and the clipboard keys do, so a read-only field refuses them and the app's `View::on_copy` and `View::on_paste` hear them.
