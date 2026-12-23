---
section: fixed
---
- **Large subtrees removed every frame no longer pile up waiting to be freed** (zgx, zgx-script): a frame that removed a subtree of more than 256 nodes freed one 64-node chunk of the reclaim backlog, so a list rebuilding rows of hundreds of nodes every frame left the rest waiting, up to 262,144 nodes. Waiting nodes keep their listeners and stopped effects, which for a script's nodes pin a Lua reference each, and Luau has about a million: a long-running app could panic with "cannot create a Lua reference, out of auxiliary stack space". Each reclaim now frees at least an eighth of the backlog, and the backlog is freed at once past 65,536 nodes.
