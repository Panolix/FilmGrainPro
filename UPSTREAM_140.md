# Simulation upstream v1.4.0 integration — test branch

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
