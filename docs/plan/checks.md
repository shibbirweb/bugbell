# End-to-end checks

Format: see README "Shared result files". Written by part 9.

| ID | Check | Expected | Result |
|---|---|---|---|
| C01 | CI on `main` at `ac9b61d` (run 51312890319) | all jobs green | partly: fmt, clippy, tests and changelog passed; the arm64 build never got a runner ("not acquired by Runner"), so it is not proven there |
| C02 | CI on `part-9`: `cargo fmt --check`, clippy, tests | green | pass: run 51317226144 at `b7b56e4` |
| C03 | CI on `part-9`: arm64 and x86_64 release builds and bundles | green | pass: run 51317226144 at `b7b56e4`, x86_64 on attempt 1 and arm64 on attempt 3 (F905, F906) |
| C04 | Grep the repository for the private patterns and for `Bearer` followed by a value | no match but the D9 identifier | pass: no private pattern; `Bearer` matches only the fake `test-token` in `tests/sentry.rs` |
| C05 | Diagram on GitHub Pages matches `architecture.svg` and the app | live, same paths and texts | pass (F904) |
| C06 | Third-party table against `Cargo.lock` | same crates and versions | pass: all 14 direct dependencies |
| C07 | Release version, changelog and README steps on scratch copies | 0.1.0 everywhere | pass (F902); the workflow itself was never run |
| C08 | Website build with the part 9 changes (`bun run build` at `b7b56e4`, local, Node 22.9 with `--experimental-require-module`) | static export with the new text | pass: `out/index.html` has the new install, MCP and menu text and no Control-click. The Pages workflow itself has not run on the branch |
| C09 | Universal bundle joined once from the two CI builds with `lipo` and `scripts/bundle-macos.sh` | both processors, valid signature | pass: `x86_64 arm64`, `codesign --verify` passes, `.app` 32M, zip 15.2 MB (F906). Joined on the maintainer's Mac, not on `macos-26-intel` |
| C10 | Size of the final arm64 app | about F7h05 | pass: binary 15,954,224 bytes, `.app` 15M, zip 7,339,516 bytes |
| C11 | Full test step 1: start, menu bar icon and tray menu, light and dark | only the bell, count, menu as designed | not run: started and paused before the user answered; it starts again on the new build. Measured on this build: 15.9M footprint 12 s after start (peak 17.8M), `UIElement`, nothing on stderr |
