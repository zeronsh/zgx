---
section: fixed
---
- **Linux draws sans-serif text in fontconfig's family at every weight** (zgx-text): zgx's sans-serif (CSS's `system-ui`) is now the first installed family that fontconfig's aliases prefer for sans-serif, as `fc-match sans-serif` and Chrome resolve it. Before, it was cosmic-text's Open Sans, which is seldom installed, so each text took any face nearest its weight. With DejaVu installed, text at 400 and 700 happened to land in DejaVu Sans; at other weights it landed in DejaVu Serif or DejaVu Sans Mono Bold, with digits from yet another face. A desktop's own interface face (GNOME's, KDE's) still stands over it. The system font cache moves to format 5 (`system-fonts-v5`), so a cache holding Open Sans is read again.
