# Haqumei dynamic q50 browser runtime

This release branch packages the reviewed dynamic dictionary attachment and
explicit WASM disposal port of official Haqumei 0.12.5, pinned upstream
commit 8ace4614dbe0a4497f23456029d80fabad6f9eaa. The original upstream
Apache-2.0 and dictionary/OpenJTalk/Kanalizer notices remain with the code
and release. No application source or private manuscript data is included.

Rust 1.101.0 and wasm-bindgen 0.2.127 build the browser JS/WASM. The original
dictionary bytes are taken from the existing verified v0.12.5-wasm.1
dictionary; the release manifest describes the exact three decompressed
sections. The q50 user dictionary is supplied/compiled by the consumer,
not distributed as an extra derived data file.

Run scripts/package-q50-release.sh FRESH_WORK FRESH_OUTPUT. CI verifies
the exact reviewed JS and WASM hashes, original dictionary and actual
runtime smoke tests. A matching version tag publishes the same verified
CI artifact; old or incompatible ordinary runtime assets are never
substituted. The default-branch upstream watch uses this same dynamic port.

The default-branch upstream watch compares official stable version tags,
rebases this same dynamic q50 port, verifies the actual official model and
dictionary metadata, and exercises the runtime. A scheduled successful
new-version candidate is published only when its generated JS remains
byte-compatible with the consumer; an incompatible patch, model/provenance
change or smoke failure creates no release. Manual candidate tests never
publish. The first reviewed 0.12.5-wasm.2 release remains an immutable artifact.

Automatic publishing compares the candidate's upstream semantic version against the actual newest public release; equal or older upstream versions are never promoted. The candidate smoke and JS compatibility checks are not a claim that an untested future model has identical full-corpus accuracy.

The manifest's Kanalizer weights/source fields describe the FP32 weights compiled into the runtime; they are not a separate consumer download.
