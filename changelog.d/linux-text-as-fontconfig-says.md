---
section: changed
---
- **Linux text is drawn as fontconfig says for each face, as Chrome draws it**: zgx reads fontconfig's rules per family and size, with the desktop's antialiasing and subpixel order (XSETTINGS, else the settings portal) filling only what fontconfig leaves unset. Antialiasing off draws black and white text on whole pixels; hinting none draws unhinted glyphs; medium or full hinting at 1x puts each glyph on a whole pixel. Slight hinting (Ubuntu's and Fedora's default) draws as before. A change to the settings redraws every window's text.
