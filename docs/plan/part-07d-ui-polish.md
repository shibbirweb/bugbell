# Part 7d: UI polish

## Goal

Dropped on 2026-12-23, not merged (D47): the windows are rebuilt in GPUI in parts 7f to 7h. Kept for reference.

Make the Settings, Issue and Templates windows look like a polished, professional macOS app (D41), without changing what they do. Runs after parts 7, 7c and 7e are merged, because they all change these windows.

## Read first

- `README.md` (Rules, Decisions D25, D37, D39, D41).
- The `Part 5:`, `Part 7:`, `Part 7b:`, `Part 7c:` and `Part 7e:` Handoff blocks.
- `resources/ui/*.slint` and the glue in `src/ui/handlers/`.
- The user's screenshots described in D41 (Settings with an unlabeled mapping box, an Issue window with an empty action area).

## Known facts

- The UI is Slint 1.19 with the std widgets and the software renderer (F02); the app follows the system light or dark appearance.
- Brand colours from the logo (D25): bell red `#E5484D`, gold `#F5B83D`, dark navy `#1F2430`.
- The user found the first windows plain and wants them to look professional (2026-12-19).

## Steps

1. Review each window against macOS conventions and write a short list of changes in your Handoff block before editing. Use the `ui-ux-pro-max` skill or Slint's own style guidance for checks; no new UI library.
2. Shared look in one Slint file (`resources/ui/theme.slint`): spacing scale, font sizes, corner radii, the brand accent for the one primary button per window, and light and dark colours that follow the system.
3. Settings: group fields into titled sections (Sentry: URL, organization, token and Test connection; Checking: interval, snooze, issues per load; Claude: open in, command, templates button; Projects: the mapping editor with a clear label, a placeholder example line and inline validation; General: start at login). Right-aligned labels in one column, fields aligned, Cancel and Save at the bottom right with Save as the primary button, connection status shown with an icon and colour.
4. Issue window: a sidebar list with rows showing short id, title (two lines at most), project and a status badge; the New / All assigned switch as a segmented control; a "Show more" button under the list that fits the sidebar style (7e); a details header with title, project, level, events, users and an Open in Sentry link; the action picker, prompt and note grouped; the primary start button by the user's setting, the other start button secondary, Later and Ignore as quiet buttons; the empty state with the logo and a short message.
5. Templates window: the same sidebar pattern, an editor with a monospace body, placeholders as clickable chips that insert themselves, and the preview in a framed panel.
6. Tray menu: an app-like order and labels (status line, Review issues, Check now, Pause, Prompt templates, Settings, Quit), with the issue count shown.
7. Consistent window sizes and minimum sizes, keyboard focus order, Return for the primary action and Escape to close.
8. Commit as `feat:[#15] <summary>`, push, and get CI green (no local builds, D33). Yourself (D44), review every window in light and dark mode on the CI-built app, take screenshots for the README (part 9 uses them), and record results as facts F7d01 onward.

## Done when

- CI is green, and the user approved the look of all three windows from your screenshots and the tray menu in light and dark mode.
- Behaviour is unchanged: existing tests pass without edits to their expectations.
- Screenshots for the README are saved in `resources/readme/`.

## Review before ending

- Compare each window against your list from step 1.
- Tick this part in README Status and add your `Part 7d:` block to Handoff.
