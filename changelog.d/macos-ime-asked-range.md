---
section: fixed
---
- **An input method's candidates stay by the clause they convert** (macOS): asked where a range of the composition is (`firstRectForCharacterRange:`), a field answers with the box of those characters, as NSTextView does. Before, every range got the caret's place, so Japanese's predictions moved a character to the right with each key typed after a conversion, where AppKit's stay at the clause.
