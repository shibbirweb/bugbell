# Third-party notices

Bugbell itself is MIT licensed (see `LICENSE.md`). It is built with the libraries below, each under its own
license.

## Slint

The user interface is made with [Slint](https://slint.dev), copyright SixtyFPS GmbH. Slint is offered under
`GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0`. Bugbell uses it under the
**Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0**, which allows Slint inside a desktop app
on condition of attribution. Bugbell meets that condition with the "Made with Slint" badge on its public pages:
the README, which is also where the release downloads are linked, and the diagram page.

[![Made with Slint](https://raw.githubusercontent.com/slint-ui/slint/master/logo/MadeWithSlint-logo-whitebg.png)](https://slint.dev)

Bugbell does not expose Slint's APIs and is not for embedded systems. The full license text ships with the
`slint` crate (`LICENSES/LicenseRef-Slint-Royalty-free-2.0.md`) and is published at
https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md.

## Direct dependencies

Licenses as declared in each crate's `Cargo.toml`. Each crate's own license files, and those of the crates it
depends on, come with its source on crates.io.

| Crate | Version | License |
|---|---|---|
| `slint` | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 (used under Royalty-free 2.0) |
| `slint-build` (build only) | 1.19.1 | GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0 OR LicenseRef-Slint-Software-3.0 (used under Royalty-free 2.0) |
| `tray-icon` | 0.28.0 | MIT OR Apache-2.0 |
| `notify-rust` | 4.19.0 | MIT OR Apache-2.0 |
| `keyring` | 4.2.0 | MIT OR Apache-2.0 |
| `serde` | 1.0.230 | MIT OR Apache-2.0 |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 |
| `directories` | 6.0.0 | MIT OR Apache-2.0 |
| `ureq` | 3.6.0 | MIT OR Apache-2.0 |
| `arboard` | 3.7.0 | MIT OR Apache-2.0 |
| `image` | 0.25.10 | MIT OR Apache-2.0 |

<!-- part 9: re-check this table against the final Cargo.lock -->
