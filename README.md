# linguine

Shared-texture sender bridges for webcam-style BGRA pipelines: Syphon on
macOS and Spout on Windows, behind one small `TextureSender` API.

## Status

Both backends are in: Syphon (macOS) and Spout (Windows), behind the shared
`TextureSender` API. Sending is implemented; receiving is planned (see
"Phase 2: receiving" below).

## Provenance

Extracted from [`naporin0624/gemelli`](https://github.com/naporin0624/gemelli)
`@013c10a` as a plain copy (no git history); the bridges carry
hardware-verified fixes:

- Syphon teardown command-buffer wait — `syphon_bridge_destroy` blocks on the
  last publish's in-flight GPU work before releasing the server, fixing a
  reproducible `EXC_BREAKPOINT` teardown crash.
- Spout SSE alignment guard — frame copies respect the SSE-required buffer
  alignment Spout2 assumes internally.

## Quick start

Pin a `rev` — this crate has no releases on crates.io, so consumers depend on
it as a git dependency:

```toml
[dependencies]
linguine = { git = "https://github.com/naporin0624/linguine", rev = "<sha>" }
```

The minimal send loop, backend-selected at compile time via `cfg`:

```rust
use linguine::{BgraFrame, SendError, TextureSender};

#[cfg(target_os = "macos")]
use linguine::syphon::SyphonSender as PlatformSender;
#[cfg(target_os = "windows")]
use linguine::spout::SpoutSender as PlatformSender;

#[cfg(any(target_os = "macos", target_os = "windows"))]
fn run() -> Result<(), SendError> {
    let mut sender = PlatformSender::new("my-app")?;

    loop {
        // BGRA8, row-major; `tight` assumes stride == width * 4. Use
        // `BgraFrame::with_stride` if your capture buffer has row padding.
        let pixels: Vec<u8> = capture_next_frame();
        let frame = BgraFrame::tight(1920, 1080, &pixels)
            .expect("capture always yields 1920x1080 BGRA8");

        sender.send_frame(&frame)?;
    }
}

# fn capture_next_frame() -> Vec<u8> { vec![0; 1920 * 1080 * 4] }
```

`TextureSender::send_frame` always uses each backend's production-default
copy strategy — `SendMode::PersistentCopy` on Syphon, `SendMode::SendImage`
on Spout (see "Error handling" below for why these were chosen). To A/B a
different strategy (e.g. for your own benchmarking), bypass the trait and
call the inherent `send_mode` method instead:

```rust
# #[cfg(target_os = "macos")]
# fn ab_example(sender: &mut linguine::syphon::SyphonSender, frame: &linguine::BgraFrame<'_>) -> Result<(), linguine::SendError> {
use linguine::syphon::SendMode;

sender.send_mode(frame, SendMode::PerFrameCopy)?; // vs. the PersistentCopy default
# Ok(())
# }
```

`SyphonSender`/`SpoutSender` are `Send` (see the `unsafe impl Send` safety
comments in `src/syphon/mod.rs`/`src/spout/mod.rs`) but not `Sync` and not
`Clone` — hand one to a dedicated capture/send thread rather than sharing it.

## macOS specifics

### Framework resolution

`build.rs` locates (or builds) `Syphon.framework` in three tiers, checked in
order:

1. **`LINGUINE_SYPHON_FRAMEWORK_DIR`** env var, if set — must point at a
   directory containing `Syphon.framework` (not the framework bundle
   itself). This is the tier consumers should use in normal development: set
   it once via a `.cargo/config.toml` in your own project so every `cargo
   build`/`test`/`run` picks it up automatically, without exporting a shell
   variable per session. `relative = true` resolves the path relative to the
   *parent* of the `.cargo/` directory (i.e. your project root, not the
   `.cargo/` directory itself, and not your current working directory):

   ```toml
   # .cargo/config.toml
   [env]
   LINGUINE_SYPHON_FRAMEWORK_DIR = { value = "vendor", relative = true }
   ```

   with `Syphon.framework` present at `<your-project>/vendor/Syphon.framework`
   (build it once with linguine's own `scripts/build-syphon.sh`, or copy a
   framework built elsewhere).

2. **Vendored framework** — `$CARGO_MANIFEST_DIR/vendor/Syphon.framework`.
   This resolves inside *linguine's own* checkout (its Cargo manifest
   directory), so it only fires when building linguine directly (e.g.
   working on linguine itself), not for a downstream consumer's build —
   Cargo git dependencies don't let a consumer place files inside the
   dependency's checkout.

3. **`OUT_DIR` xcodebuild fallback** — if neither of the above resolves,
   `build.rs` builds `Syphon.framework` from the `vendor/syphon-src`
   submodule via `xcodebuild` into `$OUT_DIR`. This requires a full Xcode
   install (not just the Command Line Tools) and is the slowest path —
   prefer tier 1 for anything beyond a one-off build.

### Dev-run rpath

`Syphon.framework` is a dylib framework, so binaries need an rpath entry
pointing at the directory that holds it, resolved at process launch — unlike
Spout2, which links statically into the binary and needs nothing at runtime.

`linguine`'s `build.rs` sets that rpath for *linguine's own* build outputs
(via `-Wl,-rpath,<framework_dir>`), but Cargo's `cargo:rustc-link-arg`
instruction only applies to the emitting package's own targets — it does not
propagate to a downstream binary that merely depends on `linguine`. Because
`links = "linguine"` is set in `Cargo.toml`, linguine also publishes the
resolved framework directory on its build-script metadata channel, which
Cargo exposes to *directly*-dependent crates' build scripts as two env vars:

- `DEP_LINGUINE_RPATH` — the same absolute path passed to `-rpath`.
- `DEP_LINGUINE_FRAMEWORK_DIR` — the directory containing `Syphon.framework`
  (identical value today; kept as a separate name since the two could
  diverge if a future release needs to distinguish "where to link" from
  "where to find the framework at runtime").

Consumers building their own binary need to re-emit that rpath themselves.
Copy this into your `build.rs`:

```rust
// build.rs
fn main() {
    let Ok(rpath) = std::env::var("DEP_LINGUINE_RPATH") else {
        // Not set on non-macOS targets (linguine's macOS-only build.rs
        // branch never runs there) — nothing to do.
        return;
    };

    // `-bins` (not the bare `cargo:rustc-link-arg`) because a package with
    // more than one target (e.g. a lib + a bin, or multiple examples) needs
    // the target-scoped instruction; add `-tests`/`-examples` too if you
    // link linguine into those.
    println!("cargo:rustc-link-arg-bins=-Wl,-rpath,{rpath}");
}
```

### Distribution

The rpath above only covers `cargo run`/`cargo test` — running the binary
straight out of `target/debug` or `target/release` next to a
`Syphon.framework` still on disk at the path `DEP_LINGUINE_RPATH` pointed at
build time. A binary you actually ship must instead:

1. Bundle a copy of `Syphon.framework` alongside the binary (e.g.
   `MyApp.app/Contents/Frameworks/Syphon.framework` for a `.app`, or next to
   the binary for a CLI tarball).
2. Add your own `@executable_path`-relative rpath to the *shipped* binary
   with `install_name_tool -add_rpath`, pointing at wherever you put the
   framework — `DEP_LINGUINE_RPATH`/the dev-run rpath above point at your
   *build machine's* framework location, which will not exist on the machine
   your app actually runs on.

gemelli's own release pipeline
(`naporin0624/gemelli`'s `crates/xtask/src/bundle` — read-only reference, not
part of this repo) is the worked example: `bundle()` in
`crates/xtask/src/bundle/mod.rs` copies `vendor/Syphon.framework` into
`MyApp.app/Contents/Frameworks`, then runs `install_name_tool -add_rpath
@executable_path/../Frameworks` on the bundled executable; its CLI tarball
variant places the framework next to the binary and adds a plain
`@executable_path` rpath instead. Both variants also copy a third-party
notices file into the distributable (see "License obligations" below).

## Windows specifics

### Spout2 SDK: committed, not fetched

Unlike macOS's Syphon (built from a submodule or an operator-supplied
framework), the `SpoutDX`/`SpoutGL` subset linguine compiles against is
committed directly at `vendor/Spout2`, pinned to Spout2 tag `2.007.017`.
There is no fetch step in the normal build — `cargo build` on Windows just
compiles the sources already in the repo. `scripts/fetch-spout.sh` exists
only to bump that pin (re-run it and commit the result when moving to a
newer Spout2 release); it is not part of `cargo build`.

### The ComCtl32 v6 manifest requirement

The vendored `SpoutUtils.cpp` imports `COMCTL32.dll` ordinal 345. That
ordinal exists only in the v6 common-controls assembly. Windows' side-by-side
assembly loader binds the legacy v5 `comctl32.dll` from `System32` **unless**
the executable carries an application manifest that declares a dependency on
v6 — and v5 does not export ordinal 345. Without the manifest, any binary
linking linguine's Spout backend fails at process startup with
`STATUS_ENTRYPOINT_NOT_FOUND` ("ordinal 345 not found"), before `main` ever
runs — this is a loader-level failure, not something a `Result` in your code
can catch.

Fix: embed the manifest at build time.

1. Copy [`docs/consumer/app.manifest`](docs/consumer/app.manifest) from this
   repo into your own project (it's a verbatim copy of the manifest
   `naporin0624/gemelli`'s CLI ships — the comment inside still says
   "gemelli.exe", which is cosmetic; the `<assembly>` content it embeds is
   generic and applies to any executable).
2. Embed it from your `build.rs`, genericized from gemelli's
   `crates/cli/build.rs`:

   ```rust
   // build.rs
   fn embed_windows_manifest() -> Result<(), String> {
       let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
       let target_env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
       if target_os != "windows" || target_env != "msvc" {
           return Ok(()); // no-op on every other target
       }

       let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
           .map_err(|err| format!("CARGO_MANIFEST_DIR is not set: {err}"))?;
       let manifest = std::path::Path::new(&manifest_dir).join("app.manifest");
       let manifest_str = manifest
           .to_str()
           .ok_or_else(|| format!("manifest path {} is not valid UTF-8", manifest.display()))?;

       println!("cargo:rerun-if-changed=app.manifest");
       println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
       println!("cargo:rustc-link-arg=/MANIFESTINPUT:{manifest_str}");

       Ok(())
   }
   ```

   (place `app.manifest` at your crate root, next to `build.rs`, so
   `CARGO_MANIFEST_DIR`-relative resolution finds it).

This only applies to the `-msvc` toolchain (`/MANIFEST:EMBED` is an
MSVC-linker flag); the `-gnu` toolchain has no equivalent step here.

## Error handling

Every native call failure surfaces through `SendError`:

- `SendError::SenderCreate { name, reason }` — sender construction failed
  (e.g. `server_name` contained an interior NUL, or the native constructor
  returned null).
- `SendError::SendFrame { stage, detail }` — a send failed; `stage` is a
  typed `SendStage`, so callers can branch on *where* it failed without
  string-matching `detail`:
  - `BadArguments`, `Uninitialized`, `StagingAlloc`, `MapFailed`,
    `SendFailed` — the documented staged failure codes both bridges can
    report (see `cpp/spout_bridge.h`; the Syphon bridge only ever reports
    `SendFailed`, since it signals failure as a bare boolean).
  - `Unknown(i32)` — a bridge return code outside the documented set. This
    means the Rust binding and the compiled native bridge disagree about the
    protocol (version skew between the two), not an ordinary send failure;
    the raw code is preserved on the variant for diagnosis.

## License obligations

`linguine` itself is MIT. Its macOS backend links Apple's Syphon Framework
(BSD-3-Clause) and its Windows backend links the Spout2 SDK (BSD-2-Clause) —
both are attribution licenses, so **a binary that ships either backend must
also ship the corresponding notice text**. See
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for both full license texts,
ready to copy into your own distributable (gemelli's release pipeline copies
its equivalent file into both the `.app` bundle's `Resources` and the CLI
tarball — see "Distribution" above).

## CI

- **`ci.yml`** runs on every push/PR, automatically: `cargo fmt --check`,
  `cargo clippy --all-targets -- -D warnings`, `cargo test`, on
  `ubuntu-latest`. Cheap and fast — the platform-specific `syphon`/`spout`
  modules are `cfg`'d out on Linux, so this only exercises the shared,
  platform-neutral code (`frame.rs`, `error.rs`, `sender.rs`, `metrics.rs`).
- **`macos.yml`** / **`windows.yml`** run the same gates on the real
  platform-specific bridges. They do **not** run automatically on every
  PR — macOS/Windows runners bill at 10x/2x Linux minutes — and instead fire
  only via `workflow_dispatch` or when a PR is labeled `ci-macos` /
  `ci-windows`.
- **`bench.yml`** runs `examples/bench_syphon_cpu.rs` /
  `examples/bench_spout_cpu.rs` with `BENCH_FORMAT=markdown`, posting results
  as a PR comment. Also label-gated, on the `benchmark` label (or
  `workflow_dispatch`). GitHub-hosted runner GPUs are virtualized, so treat
  the numbers as relative comparisons between `SendMode`s, not real-hardware
  absolutes.

## Phase 2: receiving

Only sending (`SyphonSender`/`SpoutSender`) is implemented today.
Receiving (`SyphonReceiver`/`SpoutReceiver`) is planned but not yet built.
The crate's module layout already reserves the API surface for it:
`src/sender.rs` holds the `TextureSender` trait now, and a future
`src/receiver.rs` will sit beside it with a mirroring `TextureReceiver`
trait, without disturbing the sender API.

The consumer migrating to this crate for receiving is
[`naporin0624/bucatini`](https://github.com/naporin0624/bucatini); that
migration is tracked at
[naporin0624/bucatini#22](https://github.com/naporin0624/bucatini/issues/22).

## Building linguine itself

The above sections cover *consuming* linguine as a git dependency. To work on
linguine's own source (not required just to depend on it):

1. Install the toolchain via [mise](https://mise.jdx.dev/):
   ```bash
   mise install
   ```

2. Build the Syphon bridge (macOS only). `Syphon.framework` is not vendored —
   it is built locally from the `vendor/syphon-src` git submodule:
   ```bash
   git submodule update --init --recursive
   ./scripts/build-syphon.sh
   ```

   The Spout bridge (Windows only) needs no separate build step: the SDK
   subset it compiles against is committed at `vendor/Spout2` (pinned tag
   2.007.017). `scripts/fetch-spout.sh` is a maintenance tool for bumping
   that pin, not part of the normal build.

3. Run the gates:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

## License

MIT — see [LICENSE](LICENSE). See
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) for the BSD-3-Clause
(Syphon) and BSD-2-Clause (Spout2) notices a consumer shipping either backend
must carry.
