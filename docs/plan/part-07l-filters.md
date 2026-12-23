# Part 7l: filters for every issue field

## Goal

The Issue window can filter by every issue field where Sentry allows it, search by text and sort (D62). It builds on the project and assignee filters of part 7i.

## Read first

- `README.md` (Rules, Decisions D42, D54, D58, D60 to D62, the `Part 7i:`, `Part 7j:` and `Part 7k:` Handoff blocks).
- `src/actions/list_sentry_issues.rs` and `src/services/sentry.rs` (requests and paging), `src/models/issue.rs`, `src/ui/windows/issues.rs`, `sidebar.rs`.
- `tests/issue_window.rs`, `tests/sentry.rs`, `tests/window_images.rs`.

## Known facts

Read on 2026-12-23 in https://docs.sentry.io/concepts/search/ and https://docs.sentry.io/concepts/search/searchable-properties/issues/.

- The issue list takes a `query` of `key:value` tokens that must all match. Several values for one key: `release:[12.0, 13.0]`, but not for `is`, and not with wildcards. `!` excludes. A value with spaces goes in quotes. One free text at the end searches the message.
- Documented keys for issues include `is`, `assigned` (email, `me`, `none`, `#team`), `level`, `firstSeen`, `lastSeen` and `age` (`-24h` is within, `+30d` is older), `firstRelease`, `release`, `error.type`, `error.handled`, `issue.category`, `issue.type`, `message`, `http.method`, `http.url`, `http.status_code`, `has`, and any custom tag as `tags[name]:value`. Read the rest of the page for priority, event count and user count before step 3.
- `environment` and `project` are parameters of the request, not part of the query. The sort orders are `date`, `new`, `trends`, `freq`, `user` and `recommended`.
- New and Mine come from `state.json`, which holds only some of these fields.

## Steps

1. One filter model in `src/actions/`, pure and tested: which filters are set, whether an issue record matches, and the Sentry query and parameters for it. Move the project and assignee filters of part 7i into it.
2. Safe values: every value is quoted and escaped, so that a name or a tag value with quotes, colons, brackets, `*`, `!` or spaces can only be a value and never another search term.
3. Filters: project, assignee, priority, level, Bugbell's badge (New, Snoozed, Ignored, Opened, Seen; only in New and Mine), first seen and last seen (last hour, 24 hours, 7, 14, 30 days, or older than), events at least, users at least, environment, release, first release, error type, handled or unhandled, browser, system, issue category, URL, HTTP status, and any other tag by name and value. Several values for one filter where Sentry allows it. A field that Sentry does not document as searchable is left out and listed in Handoff.
4. A search box above the list for the title, the message and the short id. It waits until the user stops typing.
5. Values to pick from: fixed lists where the values are fixed; for the others the values of the loaded issues, plus typing one's own. Use Sentry's tag value lists only if the present token may read them.
6. Everyone and Resolved send the filters to Sentry, so that paging stays right. New and Mine filter the saved records when these have the field. For other fields (environment, release, tags, ...) they ask Sentry with `assigned:me` and show the saved issues it returns, with a loading state. The background check, the count in the menu bar and the notifications never use a filter.
7. Look: one Filter button beside the search box that opens a panel, with the common filters first (project, assignee, priority, level, last seen, environment) and the rest under More. Active filters show as small chips under the search box, each with a cross, plus Clear all. The sidebar must stay calm with none active and usable with many, also at the smallest window size. Full keyboard use.
8. Sort: last seen, first seen, most events, most users, priority; for New today's order stays the default. Everyone and Resolved sort in the request where Sentry offers that order; an order it does not offer is not shown there.
9. The filters and the sort of each view are remembered in `settings.json` when the window closes, without other people's names or emails: the assignee filter remembers only Anyone, Me and Unassigned. An old file must load. When the window opens with a filter active, the chips make that plain.
10. Errors: a query that Sentry refuses shows a clear message and keeps the filter for correction; an empty result says which filters are on and offers Clear all. The rate limit answer (429) says when to try again.
11. Tests: every filter alone, combinations, several values, escaping (step 2) with hostile values, dates with a fixed `now`, paging with filters, a late answer after the filter changed, saved filters, and that counts and notifications do not change. Window images of the panel and the chips in light and dark mode. Update `README.md`, `CHANGELOG.md` and the website.
12. Commit as `feat:[#23] <summary>` on branch `part-9`, push, and get CI green with both Mac builds. No hands-on check here (D52): add the new checks to the 14-step list in the `Part 9:` Handoff block, with one combination compared with the same search on the Sentry site. Record facts F7l01 onward.

## Done when

- CI is green at the head commit, with both Mac builds, and the images look right in light and dark mode.
- Every filter of step 3 has a test, or stands in Handoff with the reason why Sentry cannot do it.
- Hostile values cannot change the search, and this is tested.
- Notifications and the menu bar count are unchanged.

## Review before ending

- Read five generated queries as text and compare them with Sentry's documented syntax.
- Check that `settings.json` holds no other person's name or email.
- Tick this part in README Status and add your `Part 7l:` block to Handoff.
