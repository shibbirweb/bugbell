# Part 7h: GPUI Issue and Templates windows, Slint removed

## Goal

Rebuild the Issue and Templates windows in GPUI with the polished look the user asked for (D41), then remove Slint completely. After this part the branch `gpui` is complete and the advisor merges it.

## Read first

- `README.md` (Rules, Decisions D4, D5, D15, D37, D39, D41 to D43, D46 to D49).
- The `Part 7b:`, `Part 7c:`, `Part 7e:` and `Part 7g:` Handoff blocks; facts F7c02, F7c03, F7e01 and F7g01 onward.
- `src/ui/`, `resources/ui/issues.slint`, `resources/ui/templates.slint`, `tests/issue_window.rs`, `tests/templates_window.rs`.
- For layout ideas and the code named in step 1: branch `origin/part-7d` (read with `git show`, never merge it).

## Known facts

- Window logic already has pure helpers: `src/actions/page_issue_list.rs` (paging), `template_form.rs`, `build_prompt.rs` (variables list, preview).
- F7c03: the old Templates window once saved the wrong template, because it used the selected row number. Act on the id of the template or issue that is shown, never on a row number.
- Not visual, and tested on `part-7d`: `src/actions/describe_issue.rs`; `level`, `event_count` and `user_count` on `IssueRecord`, filled in `reconcile_assignments.rs`; `WatchStatus::review_label`; the tray menu order. The user chose on 2026-12-19 to have level, events and users in the Issue header.
- Slint is also named in `README.md`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, `AGENTS.md`, `website/src/lib/site.ts` and `website/src/components/sections/site-footer.tsx`.

## Steps

1. Bring over the non-visual code named above from `origin/part-7d`, with its tests, by copying those pieces. An old `state.json` without the new fields must still load.
2. Issue window in `src/ui/windows/issues.rs`: sidebar with the New / All assigned switch and rows (short id, title in two lines at most, project, status badge), Show more with the count left (D42), a header with title, project, level, events, users and Open in Sentry, then the action picker, prompt editor and note, the start button from the user's setting as the primary one, the other as secondary, Copy prompt, and Later and Ignore as quiet buttons. Empty state with the logo.
3. Templates window in `src/ui/windows/templates.rs`: the same sidebar with Built in or Custom marks, a monospace editor, the variables list (placeholder, meaning, sample value, click to copy; D43), the safety switch, the preview, and Save, Reset to default, New and Delete.
4. Both windows: Return for the primary action from a one-line field, Escape to close, a sensible Tab order, and minimum sizes.
5. Port every case in `tests/issue_window.rs` and `tests/templates_window.rs` to headless GPUI tests. Add Escape and the F7c03 case.
6. Remove Slint: `slint`, `slint-build` and `i-slint-backend-testing` from `Cargo.toml`, `build.rs` if nothing else needs it, and `resources/ui/`. Update `README.md`, `AGENTS.md`, `CHANGELOG.md` and the website footer. In `THIRD_PARTY_NOTICES.md`, drop the Slint section and add GPUI, GPUI Kit and any bundled icons or fonts with their licences. Check `Cargo.lock` for new licences that do not fit an MIT app.
7. Commit as `feat:[#19] <summary>`, push, and get CI green. Measure size and memory as in F710.
8. Only when the whole app is finished and CI is green, guide the user through one full test (their wish on 2026-12-23: "complete the full app. then we will test"): all three windows and the tray menu on the CI-built app, one step at a time (D45), in light and dark mode, and check the saved files yourself. Before starting, back up `settings.json`, `state.json` and `templates.json`. Include every check the `Part 7g:` block lists as open, among them the + and - rows in Settings saving the right numbers, Pause and Resume, a notification seen on screen, typing and pasting, Tab order, Quit, and the two checks part 7d left open: the tray menu's look, and Escape closing Settings. Save README screenshots with made-up issues in `resources/readme/`. Record facts F7h01 onward.

## Done when

- CI is green, and the user approved the look of all three windows and the tray menu in light and dark mode.
- Every case of the old window tests has a GPUI test that passes.
- `git grep -i slint` finds nothing outside `docs/plan/` and past `CHANGELOG.md` releases.
- Size and memory are recorded next to F702, F710 and the trial's numbers.
- README screenshots show no real issue, project or organization names.

## Review before ending

- Walk through `resources/ui/*.slint` at `69b3f2e` control by control and confirm that each one exists in the new windows.
- Tick this part in README Status and add your `Part 7h:` block to Handoff.
