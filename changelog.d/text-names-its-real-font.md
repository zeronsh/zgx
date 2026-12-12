---
section: fixed
---
- **Screen readers hear the font text is drawn in**: a text's font family is the one zgx draws it in, as the platform's own text names it: macOS's system font (`.AppleSystemUIFont`, with its face's name, "System Font Regular" or "System Font Bold", as AppKit's text gives), Segoe UI Variable on Windows 11, the desktop's interface face on Linux. Before, every platform heard fontconfig's "Sans".
