# Changelog

All notable changes to this project will be documented in this file.

## [0.1.0] - 2026-07-14

Initial release. Extracted from
[`naporin0624/gemelli`](https://github.com/naporin0624/gemelli) `@013c10a`
as a plain copy (no git history) of its Syphon and Spout sender bridges.

### Extraction provenance

- Source: `naporin0624/gemelli@013c10a`, `crates/syphon` and `crates/spout`
  (plus their shared frame/error/sender types), copied without git history.
- Two hardware-verified fixes carried over from gemelli, both found through
  manual testing against a real Syphon/Spout receiver rather than CI:
  - **Syphon teardown command-buffer wait** — `syphon_bridge_destroy` now
    blocks on the last publish's in-flight GPU work before releasing the
    server. Without this wait, tearing down a `SyphonSender` while a publish
    was still in flight reproducibly crashed with `EXC_BREAKPOINT`.
  - **Spout SSE alignment guard** — the `SendMode::StagingSse` copy path
    (SpoutCopy's SSE2 pitch-aware line copier) only runs when a frame's row
    pitch is a multiple of 16 bytes; the bridge falls back to a scalar
    row-by-row `memcpy` otherwise, since SpoutCopy's SSE2 path assumes
    16-byte-aligned rows and silently corrupts unaligned frames (e.g. odd
    crop widths) without the guard.

### Added

- `TextureSender` trait — the platform-neutral send interface
  (`send_frame(&mut self, frame: &BgraFrame<'_>) -> Result<(), SendError>`)
  both backends implement.
- `BgraFrame` — a validated, non-owning BGRA8 view over caller memory, via
  `BgraFrame::tight` (stride == width * 4) or `BgraFrame::with_stride`
  (padded rows).
- `SyphonSender` (macOS) and `SpoutSender` (Windows), each with an inherent
  `send_mode` method for A/B-selecting a copy strategy, plus a
  `TextureSender::send_frame` impl that pins the production default:
  - Syphon defaults to `SendMode::PersistentCopy` (reuses a cached IOSurface
    + MTLTexture across sends, reallocated only on a geometry change) over
    `PerFrameCopy` (allocates fresh native objects every call) — avoiding
    per-frame allocation overhead is the rationale; see
    `examples/bench_syphon_cpu.rs` (CI-posted via the label-gated
    `benchmark` workflow) for measured numbers on the current runner.
  - Spout defaults to `SendMode::SendImage` (`SpoutDX::SendImage`, uploading
    the CPU buffer straight into the shared texture via
    `UpdateSubresource`, no staging texture) over the `StagingRowCopy`
    baseline — on the `windows-latest` CI runner this measured ~3x faster
    across all three benchmarked cases (1080p 2.99x, 4K 3.66x,
    cropped/unaligned-pitch 3.58x), and was E2E-verified against a real
    Spout receiver in gemelli-spout's original hardware-tested prototype.
    `SendMode::StagingSse` (SpoutCopy's SSE2 copier) is kept selectable for
    A/B runs even though it did not outperform `SendImage` here (0.93x-1.24x
    vs. `StagingRowCopy`), since the reference implementation reported it as
    fastest at 4K under different conditions.
- `SendError` / `SendStage` — a structured error model. `SendError` has two
  variants, `SenderCreate` (construction failed) and `SendFrame` (a send
  failed). `SendFrame` carries a typed `SendStage` — `BadArguments`,
  `Uninitialized`, `StagingAlloc`, `MapFailed`, `SendFailed`, or
  `Unknown(i32)` — so callers can branch on which stage of the native bridge
  failed without string-matching. `Unknown` carries the raw bridge return
  code rather than folding into `SendFailed`: a code outside the documented
  set means the Rust binding and the compiled bridge disagree about the
  protocol (version skew), a different failure class from a documented send
  failure.
- `metrics` module — pure, unit-testable calculations (`frame_bytes`,
  `per_frame_micros`, `throughput_mb_s`, `cpu_load_percent`,
  `speedup_ratio`, `markdown_row`) backing the two CPU benchmarks.
- Spout2 SDK subset (`SpoutDX` + `SpoutGL`) committed at `vendor/Spout2`,
  pinned to release `2.007.017` — no fetch step in the normal Windows build,
  unlike Syphon (built from the `vendor/syphon-src` submodule or supplied
  via `LINGUINE_SYPHON_FRAMEWORK_DIR`).
- Label-gated CI: `ci.yml` runs fmt/clippy/test on every push/PR (Linux
  only — the platform-specific bridges are `cfg`'d out there); `macos.yml`
  / `windows.yml` run the real bridges, gated behind `workflow_dispatch` or
  the `ci-macos` / `ci-windows` PR labels; `bench.yml` runs both CPU
  benchmarks with `BENCH_FORMAT=markdown` and posts results as a PR comment,
  gated behind `workflow_dispatch` or the `benchmark` label.
