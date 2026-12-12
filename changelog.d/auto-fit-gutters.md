---
section: fixed
---
- **`repeat(auto-fit, …)` drops the gaps of the tracks it collapses at the end**, as in Chrome: three cells of `minmax(60, 1fr)` in 280 with gaps of 4 are 90.67 wide, where a fourth gap made them 89.33, and fixed tracks centred no longer sit half a gap off.
