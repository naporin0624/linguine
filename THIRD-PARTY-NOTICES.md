# Third-Party Software Notices and Information

This package incorporates native SDKs from the projects listed below.
`linguine` itself is MIT-licensed (see [LICENSE](LICENSE)); consumers that
distribute a binary linking `linguine`'s macOS or Windows backend must also
ship the corresponding notice below, as required by each SDK's license.

This file only lists the vendored native SDKs compiled by `build.rs`
(`vendor/syphon-src` / `vendor/Syphon.framework` and `vendor/Spout2`). It
does not enumerate linguine's own Rust crate dependencies (`thiserror`,
`cc`, `libc`); consumers who need a full dependency-license report should
generate one for their own dependency graph (e.g. via `cargo-about` or
`cargo-license`), the way `licenses/appendix.json` and `THIRD-PARTY-NOTICES`
are generated in [`naporin0624/gemelli`](https://github.com/naporin0624/gemelli).

--------------------------------------------------------------------------------

## Syphon Framework

BSD-3-Clause
https://github.com/Syphon/Syphon-Framework

Vendored as the `vendor/syphon-src` git submodule and compiled by `build.rs`
into `vendor/Syphon.framework` (or resolved from a pre-built framework — see
README.md "macOS"). Required whenever a binary links `linguine`'s Syphon
backend (`cfg(target_os = "macos")`).

```
Copyright 2010 bangnoise (Tom Butterworth) & vade (Anton Marini).
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

* Redistributions of source code must retain the above copyright
notice, this list of conditions and the following disclaimer.

* Redistributions in binary form must reproduce the above copyright
notice, this list of conditions and the following disclaimer in the
documentation and/or other materials provided with the distribution.

* Neither the name of the Syphon Project nor the names of its contributors
may be used to endorse or promote products derived from this software
without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDERS BE LIABLE FOR ANY
DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND
ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```

--------------------------------------------------------------------------------

## Spout2 SDK

BSD-2-Clause
https://github.com/leadedge/Spout2 (release 2.007.017)

The `SpoutDX`/`SpoutGL` subset is committed at `vendor/Spout2` (pinned to
tag 2.007.017; see `scripts/fetch-spout.sh` for how that pin is bumped) and
compiled by `build.rs` on Windows. Required whenever a binary links
`linguine`'s Spout backend (`cfg(target_os = "windows")`). The full license
text is also kept next to the vendored source at `vendor/Spout2/LICENSE`.

```
Copyright (c) 2020-2024, Lynn Jarvis
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this
   list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice,
   this list of conditions and the following disclaimer in the documentation
   and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND
ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR
ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES
(INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES;
LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON
ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS
SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
