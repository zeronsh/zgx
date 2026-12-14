---
section: fixed
---
- **Pinyin's candidates follow the typing** (macOS): a field answers an input method from its text as NSTextView does: its selection, the composition's range and any range of the text (`selectedRange`, `markedRange`, `attributedSubstringForProposedRange:`), in offsets of the whole text, and puts text an input method sends in place of committed text there (Pinyin's punctuation after a digit, reconversion). Before, a field answered no selection and no text, and Pinyin asked where its characters were only at a composition's first key, its candidates staying there.
