---
section: added
---
- **Odin notifications hear their clicks** (Odin bindings, C interface): `ui.notify` takes `on_click`, run with the notification's tag when the person clicks it (one is made for a notification without), as Luau's `ui.notify`'s `on_click` is: open the conversation the tag names. In C, `zgx_notification_clicks` hears each clicked notification's tag; a headless interface's `zgx_headless_click_notification` (Odin's `ui.click_notification`) clicks one in a test.
