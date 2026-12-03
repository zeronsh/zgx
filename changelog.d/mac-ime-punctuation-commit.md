---
section: fixed
---
- **An input method's punctuation reaches the editor as the input method wrote it** (zgx-desktop): macOS's Chinese input methods send their punctuation (，。、) straight through `insertText:`, with no composition to show. The commit was dropped and the key event after it put the US layout's `,` in its place, so a Chinese comma arrived as an English one.
