# linguine

Shared-texture sender bridges for webcam-style BGRA pipelines: Syphon on
macOS and Spout on Windows, behind one small `TextureSender` API.

## Status

Early extraction in progress. macOS/Syphon backend lands first; Spout follows.

## Provenance

Extracted from [`naporin0624/gemelli`](https://github.com/naporin0624/gemelli)
`@013c10a` as a plain copy (no git history); the bridges carry
hardware-verified fixes:

- Syphon teardown command-buffer wait — `syphon_bridge_destroy` blocks on the
  last publish's in-flight GPU work before releasing the server, fixing a
  reproducible `EXC_BREAKPOINT` teardown crash.
- Spout SSE alignment guard — frame copies respect the SSE-required buffer
  alignment Spout2 assumes internally.

## Setup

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

3. Run the gates:
   ```bash
   cargo fmt --all -- --check
   cargo clippy --all-targets -- -D warnings
   cargo test
   ```

## License

MIT — see [LICENSE](LICENSE).
