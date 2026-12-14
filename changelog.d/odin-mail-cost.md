---
section: performance
---
- **Odin's records filter and key a list at Rust's cost** (`bindings/odin`): records keep themselves in their list's order, so a filter's pass reads each with no copy of the ids and no lookup an id; a virtual list keyed by `ui.record_key` reads its keys in one copy rather than one call a row, as the list changes and as it scrolls. An element with only focus and blur handlers no longer keeps its node as it mounts (zgx-script). In the mail example a search keystroke over 4,000 mails costs 918 thousand instructions, +1.6% over the same app in Rust (was +56%), and a row scrolled in 375 thousand, +8.1% (was +16%); opening and marking read stay 16% under Rust.
