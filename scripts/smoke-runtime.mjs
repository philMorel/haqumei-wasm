import assert from "node:assert/strict";
import { createReadStream, readFileSync } from "node:fs";
import { createGunzip } from "node:zlib";
import path from "node:path";
import { pathToFileURL } from "node:url";
const [wasmDir, dictionaryDir] = process.argv.slice(2);
const manifest = JSON.parse(readFileSync(process.argv[4] ?? new URL("../runtime/manifest.json", import.meta.url),"utf8"));
const runtime = await import(pathToFileURL(path.resolve(wasmDir,"haqumei_wasm.js")).href);
const bytes = readFileSync(path.resolve(wasmDir,manifest.wasm.filename));
assert(WebAssembly.validate(bytes));
runtime.initSync({module:bytes});
const sizes = manifest.dictionary.parts.map(p=>p.sizeBytes);
const invalid = new runtime.DictionaryBlobLoader(...sizes);
assert.throws(()=>invalid.finish(),/incomplete/);
invalid.free();
const loader = new runtime.DictionaryBlobLoader(...sizes);
for await (const chunk of createReadStream(path.resolve(dictionaryDir,manifest.dictionary.filename)).pipe(createGunzip())) loader.append(chunk);
assert.equal(loader.received_bytes(),manifest.dictionary.rawSizeBytes);
const dictionary = loader.finish();
loader.free();
assert(dictionary.system_feature_count()>10000);
assert(dictionary.system_surface_features("学生").length>0);
runtime.update_global_dictionary(dictionary);
dictionary.free();
const model = new runtime.Haqumei({predict_nani:true,predict_kana_english:false,revert_long_vowels:true,modify_context_reading:true});
const norm=s=>s.normalize("NFKC").replace(/[^ァ-ヺー]/gu,"");
const examples=[
 ["私の名前は何ですか。","ワタシノナマエワナンデスカ"],
 ["一組の手袋","ヒトクミノテブクロ"],
 ["第1組","ダイイチクミ"],
 ["2年1組","ニネンイチクミ"],
 ["寒くて手に「はーっ」と息を吹きかける。","サムクテテニハーットイキヲフキカケル"],
 ["彼は学校へ行く。","カレワガッコウエイク"],
];
for(const [source,expected] of examples){
 const words=model.g2p_mapping_detailed(source);
 assert.equal(norm(words.map(w=>w.pron).join("")),expected,source);
 assert(words.every(w=>Number.isInteger(w.char_span.start)&&w.char_span.end>w.char_span.start));
}
const candidates=model.g2p_candidates_detailed("何でも好きです。");
assert(Array.isArray(candidates.branches)&&candidates.candidates.length>0);
assert.equal(model.g2p_mapping_detailed_batch(examples.map(x=>x[0])).length,examples.length);
model.free();
console.log("Verified streaming dictionary, bounded lookup, 6 contextual reading cases, candidate and batch APIs.");
