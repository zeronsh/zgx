---
section: fixed
---
- On Linux with a Vulkan loader before 1.4.345 (Ubuntu 26.04's 1.4.341), GPU contexts made on several threads at once are made one at a time: such a loader crashed when a device was made while another thread listed adapters (Vulkan-Loader#1863). `zgx_gpu::device_making` and `zgx_gpu::device_instance_flags` give a device made beside the renderer's the same guard.
