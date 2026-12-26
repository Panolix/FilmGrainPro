# Simulation upstream v1.4.0 integration — FGG v2.5.0

Base FGG v2.4.0 (813e0f16132e250feb159235ccd054ec1ea6f2e6).
Upstream FilmGrainPro v1.4.0 (62beb601699e87f05a0049eb94509ca908fab972).
Retain the historical upstream-120 directory and IPC names to avoid disturbing
window and settings compatibility. The implementation/data are now v1.4.0.

- Upgrade only the isolated Simulation renderer, its tools and data (57 stocks);
  the legacy Classic render code, catalog, geometry and export are untouched.
- Use upstream's low-rank CPU convolution and optional wgpu compute. GPU is
  used only for eligible oversampled non-profile Layered renders, 4–40 MP.
  The GPU is warmed when the Simulation window opens, not on Classic startup.
  FGP_GPU=0 disables GPU; leave unset for automatic Windows selection.
  The proof and 50% gray statuses report GPU + CPU only when fields were actually returned.
- Keep the existing Simulation controls and shell, 4K canvas, MOV/PNG/TIFF
  workflows, same-seed preview, gain, transparency, and shared directories.
  MOV file names mark U140. New upstream comparison/strength UI is not imported.
- Cargo.lock resolved against the existing FGG lock with pinned GPU dependencies;
  Windows CI remains locked.
- Acceptance: Windows build and existing real FFmpeg export tests; native
  1080p/4K UHD/DCI grain preview and 1s 24 fps MOV on RTX 4080 and T600.
  Compare FGP_GPU=0 vs unset in separate fresh processes, same stock/seed,
  Layered at both 4000 and 2000 dpi (do not change dpi between CPU/GPU runs), checking actual backend in photo proof and 50% gray preview, time, grain strength
  and texture, 16-bit neutral PNG, ProRes 422 HQ/4444/alpha and legacy Classic.
  No GPU performance claim until hardware measurements.

## Windows dependency compatibility

The initial Windows build selected windows 0.61.3 for gpu-allocator 0.28.0
and windows 0.62.2 for wgpu-hal 31.0.1, causing incompatible D3D12 COM types.
Both GPU dependencies now resolve windows 0.62.2, matching upstream. The older
Windows bindings used by Tauri remain isolated; no Tauri upgrade or GPU
backend removal. The locked dependency graph is regression-checked in CI.
Both engines now list Full HD, UHD, DCI, Current Canvas in that order while
preserving their original defaults.

## Hardware acceptance and final controls

Owner-reported RTX 4080, 4K DCI, Portra 400, 2000 dpi, matching recipe:
CPU preview 550 ms versus GPU + CPU 684 ms. MOV output file-timestamp
estimate: CPU 113.90 s versus GPU + CPU 100.52 s (11.75% less time).
These are indicative end-to-end measurements, not instrumented GPU kernels.

Simulation now has a persisted GPU Acceleration On (automatic)/Off (CPU)
selector; startup warmup respects the stored setting and FGP_GPU=0 remains
an override. Switching does not change the seed, and each MOV job snapshots
the selected backend. Both engines display elapsed wall time and average
frames per second using a monotonic clock from start of IPC export through
final file completion. The finished total includes encoder/container drain.

Final test commit 3a1c5d0301c95b175a91318a8415bbeaba14a1d0 passed
[Windows CI](https://github.com/rampageX/FilmGrain-Generator/actions/runs/51908029577).
The maintainer accepted the GPU switch and export timer on RTX 4080.
No T600 hardware result is claimed for this release.
