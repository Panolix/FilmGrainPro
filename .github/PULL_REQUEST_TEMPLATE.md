## What does this change?

<!-- Brief description, and the issue it closes if any. -->

## Checklist

- [ ] I have read [NOTICE](https://github.com/Panolix/FilmGrainPro/blob/main/NOTICE).
- [ ] I agree that my contribution is licensed to the public under
      [CC BY-NC-SA 4.0](https://github.com/Panolix/FilmGrainPro/blob/main/LICENSE).
- [ ] I agree to the
      [Contributor License Agreement](https://github.com/Panolix/FilmGrainPro/blob/main/CLA.md),
      including the right for the maintainer to relicense my contribution.
      **Required — a PR cannot be merged without this.**
- [ ] This is my own work, and I have permission from my employer if it owns my
      work output.
- [ ] I have not added code under a license that conflicts with CC BY-NC-SA 4.0.
- [ ] `cd film-grain-generator && npm ci && npm run lint && npm test && npm run build` passes.
- [ ] `cd film-grain-generator/src-tauri && cargo test --locked && cargo clippy --all-targets --workspace --locked -- -D warnings` passes.
- [ ] `python3 film-grain-generator/tools/validate_data.py` passes when data or tooling changes.

## Notes for the reviewer

<!-- Screenshots, trade-offs, follow-ups. -->
