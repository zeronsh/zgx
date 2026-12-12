---
section: fixed
---
- A box a CSS transform maps (or a depth places) counts as transformed (`Scene::any_transformed`) while it is, so its layer's edges are covered as Skia covers a quad's, as a local transform's are; removing one no longer takes one off a count it was never added to.
