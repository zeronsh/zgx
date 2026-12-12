---
section: performance
---
- **A plain text's words are shaped and kept once** (zgx-text): each new word goes into zgx's word cache alone, no longer looked up in and copied into cosmic-text's shape run cache too. Mounting new text rows and a page of text takes 7.4% fewer instructions and 12% less peak memory (1.6 MB less held after mounting 1,000 rows, 0.9 MB less after a 40 KB page); scrolling a library 1.7% fewer, startup 0.5% fewer. Past its budget the word cache now drops only the words no text holds, where it dropped them all.
