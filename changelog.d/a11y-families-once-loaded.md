---
section: fixed
---
- **A text's face is told to assistive technology again once the process's fonts load**: before the first fonts load, sans-serif, serif and monospace text is named by the platform's fallback ("Sans" on Linux). An accessibility update made before then kept that name after the real face ("DejaVu Sans") became known, because only what had changed in the scene was looked at again. Now every node is told again when the faces become known, as when the scene's language changes. Two scroll tests failed in a full Linux run whenever another test loaded fonts between their updates. The accessibility tests now read the faces from their own thread, set only by the test that checks this.
