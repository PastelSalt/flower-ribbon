# Flower Ribbon - project notes

**Status: maintenance mode.** The app is feature-complete (v1.2.0) and not in active development.
- Do only what is asked: security fixes, bug fixes, dependency and compatibility updates, documentation.
- Do not add features, redesigns or new settings unless the user asks for them explicitly.
- `FORMAT_VERSION = 1` never changes; every older photo must still open (`tests/golden_v1_0_0.rs`).
- Keep `LOG.md`, `CHANGELOG.md` and `CODEMAP.md` current. Run `scripts\check.ps1` before a release.
- The app is `apps/ribbon-app` (Tauri 2). Build the portable zip with `scripts\package-portable.ps1`.
- Websites: https://flower-ribbon.vercel.app/ (app) and https://moekoworks.vercel.app/ (Moeko Works).
