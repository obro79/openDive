# Third-party notices for openDive

openDive began with [Opensky](https://github.com/saadkamal/opensky). Copyright (c) 2026 Saad Kamal and Opensky contributors. The [MIT license](LICENSE) retains the original notice and terms.

## Interface assets

[Artwork](src/view.rs) loads local SVGs from [assets](assets/) and delegates other icon requests to [GPUI Component Assets 0.5.1](https://github.com/longbridge/gpui-component/tree/0f0ab35233212f8f3277028995caf0c41e13ee6c/crates/assets). The crate embeds its SVG collection in release builds. [GPUI 0.2.2](https://crates.io/crates/gpui/0.2.2), [GPUI Component 0.5.1](https://crates.io/crates/gpui-component/0.5.1) and the assets crate declare [Apache-2.0](https://www.apache.org/licenses/LICENSE-2.0).

The collection includes [Lucide](https://lucide.dev/) icons, some derived from [Feather](https://feathericons.com/). Keep the following notices with copies and adaptations of those icons, including any incorporated into local SVGs.

### Lucide

ISC License

Copyright (c) for portions of Lucide are held by Cole Bemis 2013-2022 as part of Feather (MIT). All other copyright (c) for Lucide are held by Lucide Contributors 2022.

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.


### Feather-derived icons

MIT License

Copyright (c) 2013-present Cole Bemis

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

## GPUI Component artwork

Copyright 2024 - 2025 Longbridge <https://longbridge.com> and GPUI Component contributors. The bundled GPUI Component Assets collection includes resizing and window controls and an unused GitHub logo. The [GitHub mark](https://brand.github.com/foundations/logo) belongs to GitHub, Inc. openDive is independent of GitHub and has no GitHub endorsement.

## Mac distribution

Include this file, LICENSE and ThirdPartyNotices.txt in the app resources before signing. Generate the latter with the same native Rust toolchain and default features as the build. This packaging step uses Python 3 and Cargo. The installed app requires neither.

```sh
bash scripts/mac-notices.sh dist/notices/ThirdPartyNotices.txt
```

The generator combines the locked target's normal and build dependencies with the Rust standard library notices. It collects published crate texts and supplements missing terms using manifest licenses and upstream notices. The supplemental files are from [Taffy](https://github.com/DioxusLabs/taffy/blob/599b1b7d7410d97e13bafc4c01fbe6d7a9cf060a/LICENSE.md) and [objc2](https://github.com/madsmtm/objc2/blob/d7d2fa23ceaa5e6096c923b081040e5d81b3b9df/LICENSE.md). Review fallbacks, artwork and any changed license terms on dependency updates.
