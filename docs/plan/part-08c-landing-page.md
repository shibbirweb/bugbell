# Part 8c: landing page

## Goal

A fast static landing page for Bugbell at `https://shibbirweb.github.io/bugbell/`, built with Next.js (static export), shadcn/ui, Magic UI and Motion (D28). It shows what Bugbell does, how it looks, how to install it, and keeps the interactive diagram from part 8b at `/diagram/`. GitHub Actions builds and deploys it; the laptop builds nothing.

## Read first

- `README.md` (Rules, Decisions D13, D22, D24, D25, D27, D28).
- The repository `README.md` and `site/diagram/index.html` from part 8b (merged into `main` before this part starts).
- `resources/icons/app-icon.svg` and `tray-template.svg`.

## Known facts

- GitHub Pages serves this project repo under the `/bugbell` path, so Next.js needs `basePath: "/bugbell"`, `output: "export"` and `images: { unoptimized: true }`. Unverified against the current Next.js docs; check in step 1.
- The user wants to watch the page locally while it is built (2026-12-18): after the user says yes in chat, run `bun install` once in `website/` and start the Next.js dev server with `bun dev` through the preview tools (a `.claude/launch.json` entry in the worktree), then share the local URL. No npm at all (Bun only, D29), no other local installs and no `next build` locally; the production build runs on CI.
- Parts 8 and 8b may still be running: until the advisor says part 8b is merged and you have rebased `part-8c` on `main`, touch only `website/` and its `.gitignore` lines. Steps 5 and 6 (diagram copy, `pages.yml`, removing `site/`) come after that rebase.
- Animation choice (user, 2026-12-18): Magic UI for ready-made landing pieces, Motion (formerly Framer Motion) for custom animation; keep animations light and respect `prefers-reduced-motion`.

## Steps

1. Read the current docs (official sites or GitHub READMEs) and record as facts F8c01 onward: the latest stable Next.js major and its static export and basePath settings, the shadcn/ui setup for Next.js with Tailwind (which files `npx shadcn init` creates, so you can write them by hand), Magic UI's install model (copy component source plus its dependencies), and Motion's React package name.
2. Create the site in `website/` (a Next.js App Router project, TypeScript, Tailwind, shadcn/ui), written by hand: `package.json` with exact versions from step 1, `next.config.ts` (static export, basePath `/bugbell`), Tailwind config, `components.json`, `src/app/layout.tsx`, `src/app/page.tsx`, `src/lib/utils.ts`, and only the shadcn and Magic UI components the page uses, copied as source into `src/components/`. No local install until the user says yes.
3. Page sections, generic names only, sentence case, no em-dash: hero with the app icon, name, tagline "Rings when a Sentry issue lands on you, then hands it to Claude Code." and download and GitHub buttons; a short animated "how it works" in four steps (assigned, notified, pick an action, Claude starts in the right repo); the menu bar icon on light and dark bars; the actions list; the MCP mode with a short code block for adding it to Claude Code; privacy (read-only token, keychain only); install; footer with MIT license, "Made with Slint" and the GitHub link, ending in a giant "Bugbell" wordmark (D31): one line set as wide as the page (fluid size with `clamp()` so it always spans the content width), heavy weight, tight letter spacing, its lower part cut off by the page edge, the text filled with a subtle gradient or outline in the logo colours, and the bell-bug logo taking the place of the dot or sitting in the counter of one letter. On scroll into view, the letters rise in one by one with Motion (stagger from the golden ratio duration scale); under `prefers-reduced-motion` it is simply shown. Its height and the gap above it follow the golden ratio tokens. Use the logo SVGs from `resources/icons/` (copied into `website/public/`).
3b. Golden ratio everywhere (D30), defined once as design tokens in the Tailwind config and CSS variables, and used by every section and component (including the Magic UI and shadcn pieces you copy in):
   - Layout splits at 61.8% / 38.2% (hero text and visual, feature text and image, any two-column row); the content width and its side gutters also in that proportion.
   - Spacing from the Fibonacci scale in px: 2, 3, 5, 8, 13, 21, 34, 55, 89, 144 (padding, gaps, section spacing). No other spacing values.
   - Type scale by phi from a 16 px body: about 10, 16, 26, 42 and 68 px for small, body, h3, h2 and h1; line height 1.618 for body text; measure (line length) about 34 em.
   - Cards, images and the hero visual use the 1.618:1 aspect ratio (or 1:1.618 when tall); border radius from the spacing scale.
   - Animation durations and delays from the same scale (for example 89, 144, 233, 377 ms).
   - Record the tokens as a short table in your Handoff block, so part 9 and any later page reuse them.
4. Keep it fast: static export only, no runtime data fetching, a few Magic UI pieces (for example an animated hero, a marquee or bento grid) plus small Motion effects, everything disabled under `prefers-reduced-motion`. Images as SVG. No analytics, no external fonts beyond what Next.js bundles.
5. Diagram: copy part 8b's `site/diagram/index.html` into `website/public/diagram/index.html` so it is served at `/bugbell/diagram/`, and link it from the page. Remove the old `site/` folder once the copy is in place.
6. Change `.github/workflows/pages.yml`: set up Bun with `oven-sh/setup-bun` (current major from its README), run `bun install --frozen-lockfile` and `bun run build` in `website/`, upload `website/out` with the official Pages actions, deploy on push to `main`. Add `website/node_modules/`, `website/.next/` and `website/out/` to `.gitignore`.
7. Commit the `bun.lock` from the local `bun install` so CI can install with `--frozen-lockfile`.
8. Commit as `feat:[#12] add Next.js landing page`, push the branch, and check the Pages build job on the branch (a `workflow_dispatch` or a build-only job on pull requests) until it is green. Deployment itself happens when the advisor merges into `main`.

## Done when

- `website/` builds to a static `out/` on GitHub Actions with no errors, and `out/diagram/index.html` exists.
- The page has all sections from step 3, works without JavaScript for its text, and respects `prefers-reduced-motion`.
- Every spacing, size, split, aspect ratio and duration comes from the golden ratio tokens in step 3b; a grep of `website/src` finds no other hard-coded px values.
- `pages.yml` deploys `website/out`, the old `site/` folder is gone, and the private-name grep (`private.local.md`) finds nothing.

## Review before ending

- Read the built page structure from the CI artifact or the source once as a visitor; check every link uses the `/bugbell` base path.
- Tick this part in README Status and add your `Part 8c:` block to Handoff.
