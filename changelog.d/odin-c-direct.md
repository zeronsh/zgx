---
section: performance
---
- **A C or Odin list's rows cost what a Rust list's do, within about 1%** (zgx-script `native`): a row's commonest styles are written straight into its styles, as Rust's builders write them, instead of through a literal made and matched. A list's scroll step costs 1.1% less (vscroll-variable, measured rows) and 0.4% less (vscroll-fixed). Against the same lists in Rust, a step now costs +0.9% and +1.1% instead of +2.1% and +1.5%.
