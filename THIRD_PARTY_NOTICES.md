# Third-party notices

Bugbell itself is MIT licensed (see `LICENSE.md`). It is built with the libraries below, each under its own
license.

## GPUI and GPUI Kit

The user interface is made with [GPUI](https://www.gpui.rs), created by Zed Industries, through
[GPUI Kit](https://gpui-kit.com). Both are under the Apache License 2.0; the full text ships with each crate
(`LICENSE-APACHE`) and is published at https://www.apache.org/licenses/LICENSE-2.0.

## Lucide icons

GPUI Kit bundles icons from [Lucide](https://lucide.dev), some of them derived from
[Feather](https://feathericons.com), and Bugbell shows some of them. They are under the ISC License and the MIT License.

ISC License

Copyright (c) 2026 Lucide Icons and Contributors

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby
granted, provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL
IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT,
INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.

The MIT License (MIT), for the icons derived from Feather, such as external-link, info, minus and plus

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated
documentation files (the "Software"), to deal in the Software without restriction, including without limitation the
rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit
persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the
Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE
WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR
COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

Bugbell bundles no fonts: it uses the system's own.

## Direct dependencies

Licenses as declared in each crate's `Cargo.toml`. Each crate's own license files, and those of the crates it
depends on, come with its source on crates.io.

| Crate | Version | License |
|---|---|---|
| `gpui-kit` | 1.1.0 | Apache-2.0 |
| `async-channel` | 2.5.0 | Apache-2.0 OR MIT |
| `tray-icon` | 0.28.0 | MIT OR Apache-2.0 |
| `notify-rust` | 4.19.0 | MIT OR Apache-2.0 |
| `objc2` | 0.6.5 | MIT |
| `objc2-foundation` | 0.3.2 | MIT |
| `keyring` | 4.2.0 | MIT OR Apache-2.0 |
| `serde` | 1.0.230 | MIT OR Apache-2.0 |
| `serde_json` | 1.0.157 | MIT OR Apache-2.0 |
| `directories` | 6.0.0 | MIT OR Apache-2.0 |
| `ureq` | 3.6.0 | MIT OR Apache-2.0 |
| `image` | 0.25.10 | MIT OR Apache-2.0 |
| `rmcp` | 3.16.0 | Apache-2.0 |
| `tokio` | 1.54.2 | MIT |
| `schemars` | 1.2.3 | MIT |
| `auto-launch` | 0.6.1 | MIT |
| `zbus` (Linux) | 5.19.0 | MIT |
| `wgpu` (Linux) | 31.0.1 | MIT OR Apache-2.0 |
| `log` (Linux) | 0.4.35 | MIT OR Apache-2.0 |
| `env_logger` (Linux) | 0.11.13 | MIT OR Apache-2.0 |
| `windows-registry` (Windows) | 0.6.1 | MIT OR Apache-2.0 |
| `embed-resource` (Windows, build only) | 3.0.12 | MIT |
