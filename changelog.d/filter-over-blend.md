---
section: fixed
---
- **A colour filter set over a blend groups it, whichever came first** (zgx): a view given `brightness`, `contrast` or `saturate` (filtered per part, with no layer) after a blend or backdrop blur inside it already drew left the blend mixing with what lay outside the view, where CSS's filter makes the group it mixes within; only the blend coming second grouped it. Effect writes look for one beneath only once a scene has had a blend or backdrop read.
