# Legacy WebAssembly table-index compatibility Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Ship a WebAssembly bundle that accepts the reserved, single-byte table index form expected by clients without reference-types, without changing gameplay.

**Architecture:** Use the standard WebAssembly linker to canonicalize relocation operands using `--compress-relocations`. Gate the real, unpacked release bundle with pinned upstream WABT's `wasm-validate --disable-reference-types`; avoid manually patching Wasm bytes. Compare runtime behavior separately on the modern browser.

**Tech Stack:** Rust/Cargo, wasm-ld (LLVM), Python 3, WABT 1.0.39, Node/Playwright Chromium.

**Spec:** Root task: fix the screenshot's `call_indirect` reserved-index compile error after PR #30 merged. Keep gameplay and release determinism unchanged. `aff5e56` reproduces the exact `#398 @+453634` failure; current merged main still has 71 overlong table immediates. Do not promise all legacy engines/features.

## Global Constraints
- No game/data edits; source only build configuration and regression test.
- Actual feature-disabled validator, no unsafe binary rewrite.
- Verify positive and negative minimal controls and full packed engine.
- Preserve existing pinned CI Rust toolchain; local Rust differs, CI artifact may be required for exact bundle verification.

## Review Focus
- Incorrect validator flags must fail a negative control.
- Gate must check the shipped gzip payload, not a stale cargo binary.
- Legacy rule failure should identify the rejected compiler diagnostic.
- Modern engine ABI/representative full-game routes remain working.
- Same toolchain/config independently rebuilding must produce identical output.

### Task 1: Pin failing compatibility test

**Files:** `tests/wasm-compat.py`, `.github/workflows/ci.yml`

- [x] Add WABT invocation with minimal canonical/padded fixtures, then validate unpacked `engine.js`.
- [x] Run test against merged main's actual packed bundle. Expect nonzero exit and `call_indirect reserved value must be 0`.
- [x] Add pinned WABT validation after CI artifact rebuild, before the existing exact-byte check.

### Task 2: Correct release link and verify

**Files:** `.cargo/config.toml`, `engine.js`, `docs/continuous-audit-log.md`

- [x] Add target-specific `-C link-arg=--compress-relocations` (not native builds). Rebuild using an isolated target directory; if linking or feature validation fails, document and investigate before extending the fix.
- [x] Run compatibility gate, ABI comparison, two independent builds with unchanged source, and standard node/browser suites against actual new bundle.
- [x] Document test counts, compatibility scope, root cause, and local/CI version boundary. Commit only within independent worktree; parent handles PR/CI.
