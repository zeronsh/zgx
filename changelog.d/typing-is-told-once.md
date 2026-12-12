---
section: fixed
---
- **VoiceOver hears each typed key once on macOS**: a text field raised two value changes for every key (one for its text, one for itself) where AppKit's raises one, and a password field told where its caret moved, which an NSSecureTextField never tells.
