---
section: fixed
---
- **An orbiting 3D view keeps the camera the app sets** (zgx-script): a camera set on the scene (`ui.scene_set_camera`) while the view orbits used to be overwritten on the next orbit step by the one the view was built with. Now its lens is kept and the orbit carries on around it from where it was put.
