---
section: added
---
- **A tab can say which panel it controls** (`View::controls`, as ARIA's `aria-controls`): assistive technology on every platform can go from the tab to its panel and back (AT-SPI's controller-for and controlled-by, macOS's linked elements, UIA's ControllerFor, `aria-controls` in the browser). Hidden from the docs until the API settles.
