---
section: fixed
---
- **No crash on macOS when an app reads selectable rich text by accessibility** (zgx-desktop): a selectable rich text's runs, split where its looks change, kept its closing break in their character lengths but cut it from their text, one byte short. Asked how many characters it held (`AXNumberOfCharacters`, which VoiceOver, grammar checkers and text expanders ask), AccessKit sliced past its end and the app aborted. A run's text is now cut by its characters' lengths, so the break stays, and a panic answering AppKit (vendor/accesskit_macos) leaves that element unanswered rather than aborting the app.
