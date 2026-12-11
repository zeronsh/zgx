---
section: fixed
---
- **A scroll view starts where its offset says** (zgx): one mounted with its offset's state already set (`scroll(cx.state(60.))`, or one mounted again over a state it scrolled) shows that offset once laid out, and an offset past its end shows the end, as a page's `scrollTop` set before it shows does. It was clamped before its first layout, when the view and what it holds measured nothing, and written back as 0.
