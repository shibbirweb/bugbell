# Part 7: packaging

## Goal

A double-clickable macOS app with no Dock icon, start at login, and measured size and memory, all without Xcode. Notes for building on Windows and Linux (not tested here).

## Read first

- `README.md` (Rules, Decisions D2, D9).
- `facts.md`.
- `Cargo.toml`, `src/main.rs`.

## Known facts

- Notification behavior from an unbundled binary: `facts.md` (part 1).
- Unverified: that `auto-launch` 0.6.1 on macOS can register an app bundle path as a login item without extra permissions; check in step 4.
- No local Rust builds (D33, D35): run `scripts/bundle-macos.sh` in the CI `build` job after the release build, upload the zipped `Bugbell.app` as an artifact, and download it with `gh run download` into `/tmp/bugbell-part-7` for every check here. Where a step says `cargo build --release` or `open dist/Bugbell.app`, use the CI build and the downloaded app. Wait for CI on `main` to be green before starting.

## Steps

1. `cargo build --release` in the Terminal panel. Set `[profile.release]` with `lto = true`, `codegen-units = 1`, `strip = true`, `opt-level = "s"` if the binary is large; record before and after sizes as facts.
2. `scripts/bundle-macos.sh`: build `dist/Bugbell.app` (outside `target/`, so `cargo clean` keeps it; add `dist/` and `target/` to `.gitignore`) with `Contents/MacOS/<binary>`, `Contents/Info.plist` from the template `resources/macos/Info.plist` (`CFBundleIdentifier` from D9, `CFBundleName`, `CFBundleExecutable`, `CFBundleShortVersionString` from Cargo.toml, `LSUIElement` true so there is no Dock icon, `NSHighResolutionCapable` true, `NSAppleEventsUsageDescription` explaining that Bugbell opens Terminal to start Claude Code, per F402), and an icon (`Contents/Resources/AppIcon.icns` built with `iconutil` from PNGs of `resources/icons/app-icon.svg` at 16 to 1024 px, rendered once and committed, D25). Validate the plist with `plutil -lint`. Sign ad hoc with `codesign --force --deep -s - <app>`.
3. Open the bundle (`open "dist/Bugbell.app"`), and with the user confirm: no Dock icon, tray icon present, notification appears and is attributed to the app. Record as facts.
3b. Manual checks carried over from parts 5 and 6 (D34), on the bundled app (or the CI artifact `bugbell-macos-arm64` if no bundle yet; never a local Rust build unless the advisor allows it):
   - Part 5: first launch opens Settings; the user types the token there (never in chat), sets the org slug and mappings from `private.local.md`, and Test connection succeeds; one full path works: notification, Review issues, pick an action, edit the prompt, Start in terminal opens Claude Code in the mapped repo. Read the part 5 Handoff block for anything it left open.
   - Part 6: add the bundled binary as an MCP server in a scratch Claude Code session (`claude mcp add bugbell -- <path to binary> mcp`, scope chosen by the user), run `list_issues` and `get_prompt`, and confirm the tray app sees a `set_status` change after its next reload. Read the part 6 Handoff block first.
   - Record each result as a fact (F701 onward).
4. Wire the Settings "Start at login" checkbox to `auto-launch` with the bundle path (on macOS) or the binary path (other systems). Confirm with the user that it appears in System Settings, General, Login Items, then turn it off again unless the user wants it on.
5. Measure with the app idle in the tray after opening and closing both windows: `ps -o rss=,vsz= -p <pid>` and the `.app` size with `du -sh`. Record as facts.
6. Add a "Building" section to the app `README.md` (no separate docs files, D18): macOS bundle steps, and untested notes for Windows (`cargo build --release`, MSVC build tools) and Linux (packages for the tray and secret service, as `facts.md` and the crate READMEs say).

## Done when

- The `.app` opens with no Dock icon and works end to end as in part 5.
- Start at login was turned on and off successfully.
- The part 5 and part 6 manual checks from step 3b passed, or their failures are recorded.
- `facts.md` has release binary size, `.app` size and idle memory.

## Review before ending

- Run `scripts/bundle-macos.sh` once more after `cargo clean` to confirm it is repeatable.
- Tick this part in README Status and rewrite README Handoff.
