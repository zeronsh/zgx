---
section: performance
---
- **JSON is checked for UTF-8 once, not string by string** (zgx-script): `ui.json.decode`, `ui.json.data` and `ui.json.load` check a text whole and then read its strings as they are, where each string was checked as it was read: 3.4 M instructions fewer (1.9%) for a start that decodes a feed of 10,000 messages. Text that isn't UTF-8 fails with the same error.
