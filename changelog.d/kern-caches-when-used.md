---
section: performance
---
- **A face's `kern` table is read for kerning only when a run is kerned by it** (zgx-text): harfrust made sets of every pair's glyphs for each face's `kern` table as the face was loaded, though a face whose GPOS kerns (most faces with a `kern` table: DejaVu, FreeSans, Liberation) never applies it. Each face loaded on Linux cost up to a few million instructions: a chat app's start of 1,000 messages in several scripts spent an eighth of it there.
