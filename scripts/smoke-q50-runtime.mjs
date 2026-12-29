import assert from "node:assert/strict";
import {createReadStream,readFileSync} from "node:fs";
import {createGunzip} from "node:zlib";
import path from "node:path";
import {pathToFileURL} from "node:url";
const out=path.resolve(process.argv[2]),m=JSON.parse(readFileSync(path.join(out,"manifest.json"),"utf8"));
const w=await import(pathToFileURL(path.join(out,m.glue.filename)).href),b=readFileSync(path.join(out,m.wasm.filename));
assert(WebAssembly.validate(b));w.initSync({module:b});
const l=new w.DictionaryBlobLoader(...m.dictionary.parts.map(x=>x.sizeBytes));
for await(const chunk of createReadStream(path.join(out,m.dictionary.filename)).pipe(createGunzip()))l.append(chunk);
assert.equal(l.received_bytes(),m.dictionary.rawSizeBytes);const base=l.finish();l.free();
assert(base.system_has_surface("学生"));assert.equal(base.metadata().user_dictionary_count,0);
const options={predict_nani:true,predict_kana_english:false,revert_long_vowels:true,modify_context_reading:true,protect_user_dict_readings:true};
const engine=w.Haqumei.from_dictionary(base,options),norm=x=>x.normalize("NFKC").replace(/[^ァ-ヺー]/gu,"");
for(const [text,want] of [["私の名前は何ですか。","ワタシノナマエワナンデスカ"],["彼は学校へ行く。","カレワガッコウエイク"]]){
 assert.equal(norm(engine.g2p_mapping_detailed(text).map(x=>x.pron).join("")),want);
 const d=engine.g2p_candidates_detailed(text);assert(d.candidates.length>0);
}
engine.free();
const term="試験カナ",reading="シケンカナ",meta=base.metadata(),e=new TextEncoder();
assert(!base.system_has_surface(term));
const csv=[term,1345,1345,8596,"名詞","一般","*","*","*","*",term,reading,reading,"0/5","C1"].join(",")+"\n";
const user=w.compile_user_dictionary(new Map([["matrix.def",e.encode(meta.left_size+" "+meta.right_size+"\n")],["pos-id.def",e.encode("名詞,一般,*,* 38\n")],["q50.csv",e.encode(csv)]]),["q50.csv"]);
const attached=base.with_user_dictionary(user);assert.equal(attached.metadata().user_dictionary_count,1);
const derived=w.Haqumei.from_dictionary(attached,options);assert.equal(norm(derived.g2p_mapping_detailed(term).map(x=>x.read).join("")),reading);
derived.free();attached.free();base.free();w.disposeWasm();
console.log("q50 WASM dictionary, contextual readings, candidate and dynamic supplement smoke passed.");
