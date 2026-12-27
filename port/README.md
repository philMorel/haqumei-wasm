# Port overlay

Base source: `o24s/haqumei` commit `8ace4614dbe0a4497f23456029d80fabad6f9eaa` (Haqumei 0.12.5).

The latest upstream supports feature-gated inference and an in-memory dictionary already. `upstream.patch` retains only the browser-side adaptations and bounded dictionary inspection. `haqumei-wasm/` is the wasm-bindgen wrapper. The `nani_predict_wasm.rs` and `nani_model_data.rs` files reuse the original port's decision-tree evaluator and its generated model data; both upstream ONNX model files have byte-identical SHA-256 hashes to 0.12.0. `vibrato-rkyv-0.7.20.patch` adds aligned in-memory dictionary ownership and bounded system feature inspection to the current tokenizer.

Run `../scripts/prepare-upstream.sh` then `../scripts/build-web.sh` using Rust 1.101.0 and wasm-bindgen-cli 0.2.127. Build comparison uses remapped paths and actual WASM reading/loader smoke tests.
