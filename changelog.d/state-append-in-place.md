---
section: performance
---
- **A streamed reply no longer copies itself for each token** (zgx-script): a string state of 4 KB or more grows where it is, with up to an eighth to spare, when the state alone holds it. The gate's md-stream counts 10.3% fewer instructions and md-stream-text 3.0%. Native modules read strings as before.
