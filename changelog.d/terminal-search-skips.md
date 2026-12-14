---
section: performance
---
- **Terminal search reads a fraction of the cells** (zgx-terminal): an ASCII needle skips with Horspool's algorithm, and each row is read only to its last written cell. The gate's terminal-search counts 59% fewer instructions and terminal-search-open 5%.
