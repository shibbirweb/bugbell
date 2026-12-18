# Part 3: Sentry client

## Goal

A real `IssueSource` that lists unresolved issues assigned to the token's user, through the Sentry REST API with `ureq`, plus tests against a local mock HTTP server. UI wiring comes in part 5.

## Read first

- `README.md` (Rules, Decisions D1, D8).
- `facts.md`.
- `AGENTS.md`, `src/services/sentry.rs` (the `IssueSource` trait) and `src/models/issue.rs` (from part 2).

## Known facts

- The maintainer's org region URL is in `private.local.md`; `https://sentry.io` also serves the API (README Base, 2026-12-18). Settings hold the base URL, so both work.
- Unverified, to check in this part from Sentry's API docs: the organization issues endpoint `GET /api/0/organizations/{org}/issues/` with `query=is:unresolved assigned:me`, its default and maximum `statsPeriod`, the `Link` header cursor pagination format, and the JSON fields `id`, `shortId`, `title`, `culprit`, `permalink`, `level`, `count`, `userCount`, `firstSeen`, `lastSeen`, `project.slug`.

## Steps

1. Read the Sentry API docs for the endpoint above (Sentry MCP `search_docs` / `get_doc`, or the public docs page) and record the verified facts (endpoint, query, statsPeriod limits, pagination, auth header `Authorization: Bearer <token>`) in `facts.md` with the doc URL.
2. `src/services/sentry.rs`: `SentryClient`, implementing `IssueSource`, with a `ureq` 3 agent (timeouts about 20 s; record the API used as a fact). Build the URL from settings (`sentry_base_url` trimmed of a trailing slash, `org_slug` URL-encoded), query `is:unresolved assigned:me`, the widest allowed `statsPeriod`, `limit=100`, and follow `Link: ...; rel="next"; results="true"` up to 5 pages.
3. JSON model with `#[serde(default)]` on every field and `Option` where the API may omit it; map to `models::Issue`. Never fail the whole fetch because one issue has an odd field.
4. Errors: distinguish 401/403 (bad token or scopes), 404 (wrong org slug), other HTTP status, network, and JSON errors, each with a short user-facing message for the tray and Settings window. The token never appears in an error message or `Debug` output.
5. Tests in `tests/sentry.rs` with a local mock server on `127.0.0.1:0` built on `std::net::TcpListener` in a thread (no extra crate needed): it asserts the request path, query and `Authorization` header and returns canned JSON. Cover: one page, two pages via `Link`, missing optional fields, 401, 404, invalid JSON. Fixtures use placeholder names (`acme`, `web-backend`).
6. `cargo test` and clippy in the Terminal panel; fix until clean.

## Done when

- All step 5 cases pass.
- `facts.md` has the verified endpoint, query, statsPeriod, pagination and auth facts with sources.
- No real org, project or token anywhere in code or fixtures.

## Review before ending

- Compare the fixture JSON field names with the API docs once more.
- Tick this part in README Status and rewrite README Handoff.
