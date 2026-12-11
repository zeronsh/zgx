---
section: fixed
---
- **Buffer clears on Direct3D 12 write zeros** (zgx-gpu, vendored wgpu-hal): a device's buffer of zeros, which `clear_buffer` copies from, is now written with zeros when the device opens. On WARP, whose devices in a process share one Direct3D 12 device, it could hold a freed buffer's contents, and a clear wrote those instead (another test's pixels, now and then, in the windows-d3d11 job).
