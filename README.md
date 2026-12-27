# haqumei-wasm

Browser/mobile WebAssembly port of [o24s/haqumei](https://github.com/o24s/haqumei) with external runtime dictionary support.

This repository contains the browser WASM port, reproducible build overlays, and distributable runtime artifacts for Haqumei.

## Pinned upstream

- Haqumei: `0.12.5`
- Upstream commit: `8ace4614dbe0a4497f23456029d80fabad6f9eaa`
- Port version: `0.12.5-wasm.1`
- Target: `wasm32-unknown-unknown`
- Rust: `1.101.0`; wasm-bindgen: `0.2.127`
- Dictionary: upstream release `dictionary-20261224` (SHA-256 in manifest)
- wasm-bindgen target: `web`

## Runtime assets

`runtime/v0.12.5-wasm.1/` contains the immutable browser runtime:

- `haqumei_wasm_bg.wasm`
- `haqumei_wasm.js`
- `haqumei_wasm.d.ts`
- `haqumei_dictionary_v0.12.5.bin.gz`

The dictionary gzip concatenates the pinned Haqumei `system.bin`, `char.bin`, and `matrix.bin` blobs in that order. See `runtime/manifest.json` for sizes and SHA-256 values.

## Rebuild

`./scripts/prepare-upstream.sh` creates a clean checkout of the pinned upstream commit and applies the port patches and overlays. `./scripts/build-web.sh` then builds the WASM target and verifies that generated wasm-bindgen output is byte-identical to the committed runtime package.

The browser port uses the upstream in-memory dictionary API and feature-gated native inference, adding aligned streaming dictionary ownership, browser-serial batch analysis and bounded dictionary queries. The original tiny `何` classifier is represented by equivalent generated Rust decision-tree data. `predict_kana_english` remains unavailable in this browser build.

## Dictionary inspection

The browser `Dictionary` wrapper exposes read-only inspection of the loaded system lexicon for consumers that need dictionary-derived indexes without copying the full dictionary into JavaScript. Feature records are available through bounded read-only APIs. Consumers can request raw feature batches, POS/POS1-filtered feature batches over bounded word-id ranges, exact-surface feature records, or an exact-surface existence check. These APIs avoid requiring consumers to materialize the full system lexicon in JavaScript.

## Distribution

Runtime files are committed under a versioned `runtime/` directory so consumers can pin an immutable Git commit URL. Pushes and pull requests rebuild the pinned port in GitHub Actions, compare the exact runtime artifacts, verify dictionary hashes, exercise the streaming loader and reading API, and upload the fresh build as a CI artifact. Tag pushes also publish the same verified files as GitHub Release assets.

## License

Haqumei is Apache-2.0; see `LICENSE`. Dictionary and pyopenjtalk-related notices are in `COPYING-dictionary.txt` and `LICENSE-pyopenjtalk.txt`.

## Automatic upstream candidate builds

`Upstream Haqumei watch` checks the official upstream's stable version tags every six hours (and can be manually dispatched). A new upstream tag triggers a **candidate** build: clean tag checkout, three-way port overlay application, matching tokenizer/wasm-bindgen dependencies, upstream dictionary SHA-256 verification, streamed G2P smoke tests, and a versioned GitHub Actions artifact with runtime, lockfile and manifest. On a port source conflict, incompatible tokenizer or changed embedded 何 model, the build fails visibly rather than silently delivering a stale or incorrect runtime. A candidate is not a promoted stable release or an automatic update of a consuming plugin. Previously verified candidates are skipped on scheduled checks; manual dispatch can force rebuilding the pinned/latest tag.
