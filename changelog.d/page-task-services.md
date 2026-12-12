---
section: fixed
---
- **A page's task can ask for the page's services** (zgx-dom): the page's task runner is made once, so a task asking for it (a mount, the page's GPU for an offscreen render) no longer borrows the executor running that task, which panicked ("already mutably borrowed").
