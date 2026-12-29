
/** YomiLay: free every wasm-bindgen Rust wrapper before disposal. */
export function disposeWasm() {
    cachedDataViewMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm = undefined;
    wasmModule = undefined;
    wasmInstance = undefined;
}
