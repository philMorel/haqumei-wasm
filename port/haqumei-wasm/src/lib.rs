use haqumei::open_jtalk::Dictionary;
use haqumei::{AlignedDictionaryBytes, CandidateOptions, Haqumei as CoreHaqumei, HaqumeiOptions, IuPronunciation, LatticeNode, MecabMorph, NjdFeature, NumberReading, ProsodyFormat, UnicodeNormalization, update_global_dictionary};
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;
use js_sys::{Function, Reflect};
use std::{cell::RefCell, rc::Rc};

fn js_err<E: core::fmt::Display>(e: E) -> JsValue { JsValue::from_str(&e.to_string()) }
fn js<T: Serialize>(value: &T) -> Result<JsValue, JsValue> { serde_wasm_bindgen::to_value(value).map_err(js_err) }
fn texts(value: JsValue) -> Result<Vec<String>, JsValue> { serde_wasm_bindgen::from_value(value).map_err(js_err) }

#[derive(Default, Deserialize)]
#[serde(default)]
struct OptionsInput {
    ignore_kaomoji: Option<bool>, resolve_roman_numerals: Option<bool>, resolve_number_identifiers: Option<bool>,
    room_number_reading: Option<String>, skip_room_number_leading_zeros: Option<bool>, route_number_reading: Option<String>, model_number_reading: Option<String>,
    protect_user_dict_accents: Option<bool>, resolve_kanji_variants: Option<bool>,
    normalize_unicode: Option<String>, use_read_as_pron: Option<bool>, revert_long_vowels: Option<bool>, revert_yotsugana: Option<bool>, normalize_iu: Option<String>,
    modify_filler_accent: Option<bool>, predict_nani: Option<bool>, predict_kana_english: Option<bool>, modify_context_reading: Option<bool>, modify_old_province_yomi: Option<bool>,
    restore_loanword_kana: Option<bool>, protect_user_dict_readings: Option<bool>, read_unknown_kanji: Option<bool>, modify_numeral_reading: Option<bool>, split_prefix_accent_phrase: Option<bool>,
    retreat_acc_nuc: Option<bool>, modify_acc_after_chaining: Option<bool>, process_odoriji: Option<bool>, use_allophones: Option<bool>, split_n_allophones: Option<bool>,
    split_n_before_palatal_affricate: Option<bool>, split_n_before_r: Option<bool>, split_q_allophones: Option<bool>, enable_final_glottal_stop: Option<bool>,
}

fn number_reading(value: &str) -> Result<NumberReading, JsValue> {
    match value.to_ascii_lowercase().replace(['_', '-'], "").as_str() {
        "cardinal" => Ok(NumberReading::Cardinal),
        "digits" => Ok(NumberReading::Digits),
        "digitswithmaru" => Ok(NumberReading::DigitsWithMaru),
        _ => Err(JsValue::from_str("NumberReading must be cardinal, digits, or digits_with_maru")),
    }
}
fn parse_options(value: Option<JsValue>) -> Result<(HaqumeiOptions, Option<Function>), JsValue> {
    let (input, pause) = match value {
        Some(v) if !v.is_null() && !v.is_undefined() => {
            if !v.is_object() { return Err(JsValue::from_str("options must be an object")); }
            let key = JsValue::from_str("is_non_pause_symbol");
            let callback = Reflect::get(&v, &key)?;
            let pause = if callback.is_null() || callback.is_undefined() {
                None
            } else {
                Some(callback.dyn_into::<Function>().map_err(|_| JsValue::from_str("is_non_pause_symbol must be a function"))?)
            };
            // Do not mutate caller options. Copy scalar properties, omitting the
            // host function that serde cannot represent.
            let clean = js_sys::Object::new();
            for k in js_sys::Object::keys(&js_sys::Object::from(v.clone())).iter() {
                if k == key { continue; }
                Reflect::set(&clean, &k, &Reflect::get(&v, &k)?)?;
            }
            (serde_wasm_bindgen::from_value(clean.into()).map_err(js_err)?, pause)
        },
        _ => (OptionsInput::default(), None),
    };
    let mut out = HaqumeiOptions::default();
    if let Some(v)=input.normalize_unicode { out.normalize_unicode = match v.to_ascii_lowercase().as_str() { "none"|"none_" => UnicodeNormalization::None, "nfc" => UnicodeNormalization::Nfc, "nfkc" => UnicodeNormalization::Nfkc, _ => return Err(JsValue::from_str("normalize_unicode must be none, nfc, or nfkc")) }; }
    if let Some(v)=input.normalize_iu { out.normalize_iu = match v.to_ascii_lowercase().as_str() { "none"|"none_" => None, "iu" => Some(IuPronunciation::Iu), "yuu" => Some(IuPronunciation::Yuu), "kanji_iu"|"kanjiiu" => Some(IuPronunciation::KanjiIu), "kanji_yuu"|"kanjiyuu" => Some(IuPronunciation::KanjiYuu), "yuu_base"|"yuubase" => Some(IuPronunciation::YuuBase), "kanji_yuu_base"|"kanjiyuubase" => Some(IuPronunciation::KanjiYuuBase), _ => return Err(JsValue::from_str("invalid normalize_iu")) }; }
    if let Some(v) = input.room_number_reading { out.room_number_reading = number_reading(&v)?; }
    if let Some(v) = input.route_number_reading { out.route_number_reading = number_reading(&v)?; }
    if let Some(v) = input.model_number_reading { out.model_number_reading = number_reading(&v)?; }
    if pause.is_some() { out.is_non_pause_symbol = pause_symbol_bridge; }
    macro_rules! set { ($($f:ident),* $(,)?) => { $(if let Some(v)=input.$f { out.$f=v; })* }; }
    set!(ignore_kaomoji,resolve_roman_numerals,resolve_number_identifiers,skip_room_number_leading_zeros,protect_user_dict_accents,resolve_kanji_variants,use_read_as_pron,revert_long_vowels,revert_yotsugana,modify_filler_accent,predict_nani,predict_kana_english,modify_context_reading,modify_old_province_yomi,restore_loanword_kana,protect_user_dict_readings,read_unknown_kanji,modify_numeral_reading,split_prefix_accent_phrase,retreat_acc_nuc,modify_acc_after_chaining,process_odoriji,use_allophones,split_n_allophones,split_n_before_palatal_affricate,split_n_before_r,split_q_allophones,enable_final_glottal_stop);
    Ok((out, pause))
}

#[derive(Serialize)]
struct NjdOut<'a> { string:&'a str, pos:&'a str, pos_group1:&'a str, pos_group2:&'a str, pos_group3:&'a str, ctype:&'a str, cform:&'a str, orig:&'a str, read:&'a str, pron:&'a str, acc:i32, mora_size:i32, chain_rule:&'a str, chain_flag:i32 }
fn njd(v:&NjdFeature)->NjdOut<'_>{ NjdOut{string:&v.string,pos:&v.pos,pos_group1:&v.pos_group1,pos_group2:&v.pos_group2,pos_group3:&v.pos_group3,ctype:&v.ctype,cform:&v.cform,orig:&v.orig,read:&v.read,pron:&v.pron,acc:v.acc,mora_size:v.mora_size,chain_rule:&v.chain_rule,chain_flag:v.chain_flag} }
fn njds(v:&[NjdFeature])->Vec<NjdOut<'_>>{v.iter().map(njd).collect()}

#[derive(Default, Deserialize)] #[serde(default)]
struct CandidateInput { max_delta:Option<i64>, max_alternatives_per_branch:Option<usize>, max_candidates:Option<usize>, branch_on_unknown_words:Option<bool> }
fn candidate_options(value:Option<JsValue>)->Result<CandidateOptions,JsValue>{ let i=match value{Some(v) if !v.is_null()&&!v.is_undefined()=>serde_wasm_bindgen::from_value(v).map_err(js_err)?, _=>CandidateInput::default()}; let mut o=CandidateOptions::default(); if let Some(v)=i.max_delta{o.max_delta=v} if let Some(v)=i.max_alternatives_per_branch{o.max_alternatives_per_branch=v} if let Some(v)=i.max_candidates{o.max_candidates=v} if let Some(v)=i.branch_on_unknown_words{o.branch_on_unknown_words=v} Ok(o) }
fn prosody_format(v:Option<String>)->Result<ProsodyFormat,JsValue>{Ok(match v.as_deref().unwrap_or("default").to_ascii_lowercase().as_str(){"default"=>ProsodyFormat::Default,"prefix"=>ProsodyFormat::Prefix,"numeric"=>ProsodyFormat::Numeric,_=>return Err(JsValue::from_str("format must be default, prefix, or numeric"))})}

#[wasm_bindgen(js_name = Dictionary)]
pub struct JsDictionary { inner: Dictionary }

#[wasm_bindgen(js_class = Dictionary)]
impl JsDictionary {
    #[wasm_bindgen(js_name = from_bytes)]
    pub fn from_bytes(system:&[u8], chars:&[u8], matrix:&[u8], users:Option<JsValue>)->Result<JsDictionary,JsValue>{
        match users {
            Some(value) if !value.is_null() && !value.is_undefined() => Self::from_bytes_with_user_dictionaries(system,chars,matrix,value),
            _ => Ok(Self{inner:Dictionary::from_binary_blobs(system,chars,matrix).map_err(js_err)?})
        }
    }

    pub fn system_feature_count(&self)->Result<usize,JsValue>{
        self.inner.system_feature_count().map_err(js_err)
    }

    pub fn system_features(&self,start:usize,count:usize)->Result<JsValue,JsValue>{
        const MAX_BATCH:usize=512;
        if count>MAX_BATCH{return Err(JsValue::from_str("system feature batch exceeds 512 records"));}
        let total=self.inner.system_feature_count().map_err(js_err)?;
        let end=start.saturating_add(count).min(total);
        let mut out=Vec::with_capacity(end.saturating_sub(start));
        for index in start..end {
            if let Some(feature)=self.inner.system_feature_at(index).map_err(js_err)? { out.push(feature); }
        }
        js(&out)
    }

    pub fn system_surface_features(&self,surface:&str)->Result<JsValue,JsValue>{
        js(&self.inner.system_surface_features(surface).map_err(js_err)?)
    }

    pub fn system_feature_bytes(&self,start:usize,count:usize)->Result<Vec<u8>,JsValue>{
        const MAX_BATCH:usize=8192;
        if count>MAX_BATCH{return Err(JsValue::from_str("system feature byte batch exceeds 8192 records"));}
        let total=self.inner.system_feature_count().map_err(js_err)?;
        let end=start.saturating_add(count).min(total);
        let mut out=Vec::new();
        out.extend_from_slice(&(u32::try_from(end.saturating_sub(start)).map_err(js_err)?).to_le_bytes());
        for index in start..end {
            if let Some(feature)=self.inner.system_feature_at(index).map_err(js_err)? {
                let bytes=feature.as_bytes();
                out.extend_from_slice(&(u32::try_from(bytes.len()).map_err(js_err)?).to_le_bytes());
                out.extend_from_slice(bytes);
            }
        }
        Ok(out)
    }

    pub fn system_surface_feature_bytes(&self,surface:&str)->Result<Vec<u8>,JsValue>{
        let features=self.inner.system_surface_features(surface).map_err(js_err)?;
        let mut out=Vec::new();
        out.extend_from_slice(&(u32::try_from(features.len()).map_err(js_err)?).to_le_bytes());
        for feature in features {
            let bytes=feature.as_bytes();
            out.extend_from_slice(&(u32::try_from(bytes.len()).map_err(js_err)?).to_le_bytes());
            out.extend_from_slice(bytes);
        }
        Ok(out)
    }

    pub fn system_feature_bytes_matching(&self,start:usize,count:usize,pos:&str,pos1:&str)->Result<Vec<u8>,JsValue>{
        const MAX_SCAN:usize=65536;
        if count>MAX_SCAN{return Err(JsValue::from_str("system feature filtered scan exceeds 65536 records"));}
        let total=self.inner.system_feature_count().map_err(js_err)?;
        let end=start.saturating_add(count).min(total);
        let mut payload=Vec::new();
        let mut matched=0u32;
        for index in start..end {
            let Some(feature)=self.inner.system_feature_at(index).map_err(js_err)? else { continue; };
            let mut fields=feature.split(',');
            let mut field3=None;
            let mut field4=None;
            for field_index in 0..=4 {
                let Some(field)=fields.next() else { break; };
                if field_index==3 { field3=Some(field); }
                if field_index==4 { field4=Some(field); }
            }
            if !pos.is_empty() && field3!=Some(pos) { continue; }
            if !pos1.is_empty() && field4!=Some(pos1) { continue; }
            let bytes=feature.as_bytes();
            payload.extend_from_slice(&(u32::try_from(bytes.len()).map_err(js_err)?).to_le_bytes());
            payload.extend_from_slice(bytes);
            matched=matched.checked_add(1).ok_or_else(||JsValue::from_str("system feature match count overflow"))?;
        }
        let mut out=Vec::with_capacity(4+payload.len());
        out.extend_from_slice(&matched.to_le_bytes());
        out.extend_from_slice(&payload);
        Ok(out)
    }

    pub fn system_surface_reading_bytes_matching(&self,start:usize,count:usize,pos:&str,pos1:&str)->Result<Vec<u8>,JsValue>{
        const MAX_SCAN:usize=65536;
        if count>MAX_SCAN{return Err(JsValue::from_str("system surface-reading filtered scan exceeds 65536 records"));}
        let total=self.inner.system_feature_count().map_err(js_err)?;
        let end=start.saturating_add(count).min(total);
        let mut payload=Vec::new();
        let mut matched=0u32;
        for index in start..end {
            let Some(feature)=self.inner.system_feature_at(index).map_err(js_err)? else { continue; };
            let mut fields=feature.split(',');
            let mut field3=None;
            let mut field4=None;
            let mut surface=None;
            let mut reading=None;
            for field_index in 0..=10 {
                let Some(field)=fields.next() else { break; };
                match field_index {
                    3 => field3=Some(field),
                    4 => field4=Some(field),
                    9 => surface=Some(field),
                    10 => reading=Some(field),
                    _ => {}
                }
            }
            if !pos.is_empty() && field3!=Some(pos) { continue; }
            if !pos1.is_empty() && field4!=Some(pos1) { continue; }
            let (Some(surface),Some(reading))=(surface,reading) else { continue; };
            let surface_bytes=surface.as_bytes();
            let reading_bytes=reading.as_bytes();
            payload.extend_from_slice(&(u32::try_from(surface_bytes.len()).map_err(js_err)?).to_le_bytes());
            payload.extend_from_slice(surface_bytes);
            payload.extend_from_slice(&(u32::try_from(reading_bytes.len()).map_err(js_err)?).to_le_bytes());
            payload.extend_from_slice(reading_bytes);
            matched=matched.checked_add(1).ok_or_else(||JsValue::from_str("system surface-reading match count overflow"))?;
        }
        let mut out=Vec::with_capacity(4+payload.len());
        out.extend_from_slice(&matched.to_le_bytes());
        out.extend_from_slice(&payload);
        Ok(out)
    }

    pub fn system_has_surface(&self,surface:&str)->Result<bool,JsValue>{
        Ok(!self.inner.system_surface_features(surface).map_err(js_err)?.is_empty())
    }

    pub fn system_surface_id(&self,surface:&str)->Result<Option<u32>,JsValue>{
        self.inner.system_surface_id(surface).map_err(js_err)
    }
}

#[wasm_bindgen(js_name = DictionaryBlobLoader)]
pub struct DictionaryBlobLoader {
    system_len:usize, char_len:usize, matrix_len:usize, received:usize,
    system:AlignedDictionaryBytes, chars:Vec<u8>, matrix:Vec<u8>
}

#[wasm_bindgen(js_class = DictionaryBlobLoader)]
impl DictionaryBlobLoader {
    #[wasm_bindgen(constructor)]
    pub fn new(system_len:usize,char_len:usize,matrix_len:usize)->Self{
        Self{system_len,char_len,matrix_len,received:0,system:AlignedDictionaryBytes::with_capacity(system_len),chars:Vec::with_capacity(char_len),matrix:Vec::with_capacity(matrix_len)}
    }
    pub fn append(&mut self, chunk:&[u8])->Result<(),JsValue>{
        if self.received+chunk.len()>self.expected_bytes(){return Err(JsValue::from_str("dictionary blob is larger than declared sizes"));}
        let mut at=0usize;
        while at<chunk.len(){
            let global=self.received;
            if global<self.system_len {
                let n=(self.system_len-global).min(chunk.len()-at);
                self.system.extend_from_slice(&chunk[at..at+n]); at+=n; self.received+=n;
            } else if global<self.system_len+self.char_len {
                let local=global-self.system_len;
                let n=(self.char_len-local).min(chunk.len()-at);
                self.chars.extend_from_slice(&chunk[at..at+n]); at+=n; self.received+=n;
            } else {
                let local=global-self.system_len-self.char_len;
                let n=(self.matrix_len-local).min(chunk.len()-at);
                self.matrix.extend_from_slice(&chunk[at..at+n]); at+=n; self.received+=n;
            }
        }
        Ok(())
    }
    pub fn received_bytes(&self)->usize{self.received}
    pub fn expected_bytes(&self)->usize{self.system_len+self.char_len+self.matrix_len}
    /// The aligned system dictionary is moved, never copied. The small user
    /// dictionary participates in the tokenizer before frontend/NJD/G2P.
    pub fn finish_with_user_dictionary(&mut self, user: &[u8])->Result<JsDictionary,JsValue>{
        if self.received!=self.expected_bytes(){return Err(JsValue::from_str("dictionary blob is incomplete"));}
        let system=core::mem::replace(&mut self.system, AlignedDictionaryBytes::with_capacity(0));
        let chars=core::mem::take(&mut self.chars);
        let matrix=core::mem::take(&mut self.matrix);
        Ok(JsDictionary{inner:Dictionary::from_aligned_binary_blobs_with_user_dictionaries(system,&chars,&matrix,&[user]).map_err(js_err)?})
    }
    pub fn finish(&mut self)->Result<JsDictionary,JsValue>{
        if self.received!=self.expected_bytes(){return Err(JsValue::from_str("dictionary blob is incomplete"));}
        let system=core::mem::replace(&mut self.system, AlignedDictionaryBytes::with_capacity(0));
        let chars=core::mem::take(&mut self.chars);
        let matrix=core::mem::take(&mut self.matrix);
        Ok(JsDictionary{inner:Dictionary::from_aligned_binary_blobs(system,&chars,&matrix).map_err(js_err)?})
    }
}

#[wasm_bindgen(js_name = update_global_dictionary)]
pub fn js_update_global_dictionary(dict:&JsDictionary){ update_global_dictionary(dict.inner.clone()); }

// The native API accepts a synchronous Fn + Send + Sync morph filter and a
// fn pointer for punctuation. Browser WASM executes the native algorithm
// synchronously on the invoking JS thread. Register only plain Rust function
// pointers with the core, and keep JS handles in the scoped host context.
#[derive(Clone)]
struct HostCallbacks {
    morph: Option<Function>,
    pause: Option<Function>,
    error: Rc<RefCell<Option<JsValue>>>,
}
thread_local! {
    static CALLBACK_STACK: RefCell<Vec<HostCallbacks>> = const { RefCell::new(Vec::new()) };
}
struct CallbackScope;
impl Drop for CallbackScope {
    fn drop(&mut self) {
        CALLBACK_STACK.with(|stack| { stack.borrow_mut().pop(); });
    }
}
fn active_callbacks() -> Option<HostCallbacks> {
    CALLBACK_STACK.with(|stack| stack.borrow().last().cloned())
}
fn save_callback_error(context: &HostCallbacks, error: JsValue) {
    let mut slot = context.error.borrow_mut();
    if slot.is_none() { *slot = Some(error); }
}
/// Native default punctuation predicate, for composing custom JS predicates.
#[wasm_bindgen]
pub fn default_is_non_pause_symbol(surface: &str) -> bool {
    haqumei::utils::default_is_non_pause_symbol(surface)
}
fn pause_symbol_bridge(surface: &str) -> bool {
    let default = || haqumei::utils::default_is_non_pause_symbol(surface);
    let Some(context) = active_callbacks() else { return default(); };
    if context.error.borrow().is_some() { return default(); }
    let Some(callback) = &context.pause else { return default(); };
    match callback.call1(&JsValue::UNDEFINED, &JsValue::from_str(surface)) {
        Ok(value) => match value.as_bool() {
            Some(value) => value,
            None => { save_callback_error(&context, JsValue::from_str("is_non_pause_symbol must return a boolean")); default() }
        },
        Err(error) => { save_callback_error(&context, error); default() }
    }
}
fn morph_filter_bridge(text: &str, lattice: &[LatticeNode], morphs: &mut [MecabMorph]) {
    let Some(context) = active_callbacks() else { return; };
    if context.error.borrow().is_some() { return; }
    let Some(callback) = &context.morph else { return; };
    let result = (|| -> Result<(), JsValue> {
        let lattice = js(&lattice)?;
        let mutable = js(&morphs)?;
        let returned = callback.call3(&JsValue::UNDEFINED, &JsValue::from_str(text), &lattice, &mutable)?;
        // JS filters may mutate the supplied array in place and return
        // undefined (native Fn returns ()), or return their replacement array.
        let changed = if returned.is_undefined() { mutable } else { returned };
        let changed: Vec<MecabMorph> = serde_wasm_bindgen::from_value(changed).map_err(js_err)?;
        if changed.len() != morphs.len() {
            return Err(JsValue::from_str("morph_filter must keep the native morph slice length"));
        }
        morphs.clone_from_slice(&changed);
        Ok(())
    })();
    if let Err(error) = result { save_callback_error(&context, error); }
}

#[wasm_bindgen(js_name = Haqumei)]
pub struct JsHaqumei {
    inner: CoreHaqumei,
    morph_callback: Option<Function>,
    pause_callback: Option<Function>,
}

impl JsHaqumei {
    fn with_callbacks<T>(&mut self, operation: impl FnOnce(&mut CoreHaqumei) -> Result<T, JsValue>) -> Result<T, JsValue> {
        if self.morph_callback.is_none() && self.pause_callback.is_none() {
            return operation(&mut self.inner);
        }
        let context = HostCallbacks { morph: self.morph_callback.clone(), pause: self.pause_callback.clone(), error: Rc::new(RefCell::new(None)) };
        CALLBACK_STACK.with(|stack| stack.borrow_mut().push(context.clone()));
        let _scope = CallbackScope;
        let result = operation(&mut self.inner);
        let callback_error = context.error.borrow_mut().take();
        match callback_error { Some(error) => Err(error), None => result }
    }
}

#[wasm_bindgen(js_class = Haqumei)]
impl JsHaqumei {
    #[wasm_bindgen(constructor)]
    pub fn new(options:Option<JsValue>)->Result<JsHaqumei,JsValue>{
        let (options, pause_callback) = parse_options(options)?;
        Ok(Self{inner:CoreHaqumei::with_options(options).map_err(js_err)?, morph_callback: None, pause_callback})
    }
    #[wasm_bindgen(js_name = from_dictionary)]
    pub fn from_dictionary(dict:&JsDictionary,options:Option<JsValue>)->Result<JsHaqumei,JsValue>{
        let (options, pause_callback) = parse_options(options)?;
        Ok(Self{inner:CoreHaqumei::from_dictionary(dict.inner.clone(),options).map_err(js_err)?, morph_callback: None, pause_callback})
    }
    pub fn run_frontend(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let v=inner.run_frontend(text).map_err(js_err)?; js(&njds(&v)) })
    }
    pub fn run_frontend_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; let v=inner.run_frontend_batch(&t).map_err(js_err)?;
        let out:Vec<_>=v.iter().map(|x|njds(x)).collect(); js(&out) })
    }
    pub fn run_frontend_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let(v,m)=inner.run_frontend_detailed(text).map_err(js_err)?; js(&(njds(&v),m)) })
    }
    pub fn run_frontend_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; let v=inner.run_frontend_detailed_batch(&t).map_err(js_err)?;
        let out:Vec<_>=v.iter().map(|(n,m)|(njds(n),m)).collect(); js(&out) })
    }
    pub fn extract_fullcontext(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.extract_fullcontext(text).map_err(js_err)?) })
    }
    pub fn extract_fullcontext_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.extract_fullcontext_batch(&t).map_err(js_err)?) })
    }
    pub fn extract_fullcontext_string(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.extract_fullcontext_string(text).map_err(js_err)?) })
    }
    pub fn extract_fullcontext_string_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.extract_fullcontext_string_batch(&t).map_err(js_err)?) })
    }
    pub fn g2p(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let v=inner.g2p(text).map_err(js_err)?;
        js(&v.iter().map(|p|p.as_str()).collect::<Vec<_>>()) })
    }
    pub fn g2p_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; let v=inner.g2p_batch(&t).map_err(js_err)?;
        let o:Vec<Vec<&str>>=v.iter().map(|x|x.iter().map(|p|p.as_str()).collect()).collect(); js(&o) })
    }
    pub fn g2p_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let v=inner.g2p_detailed(text).map_err(js_err)?;
        js(&v.iter().map(|p|p.as_str()).collect::<Vec<_>>()) })
    }
    pub fn g2p_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; let v=inner.g2p_detailed_batch(&t).map_err(js_err)?;
        let o:Vec<Vec<&str>>=v.iter().map(|x|x.iter().map(|p|p.as_str()).collect()).collect(); js(&o) })
    }
    pub fn g2k(&mut self,text:&str)->Result<String,JsValue>{
        self.with_callbacks(|inner| { inner.g2k(text).map_err(js_err) })
    }
    pub fn g2k_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.g2k_batch(&t).map_err(js_err)?) })
    }
    pub fn g2k_per_word(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2k_per_word(text).map_err(js_err)?) })
    }
    pub fn g2k_per_word_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.g2k_per_word_batch(&t).map_err(js_err)?) })
    }
    pub fn g2p_prosody(&mut self,text:&str,format:Option<String>)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_prosody_with_options(text,prosody_format(format)?).map_err(js_err)?) })
    }
    pub fn g2p_prosody_batch(&mut self,input:JsValue,format:Option<String>)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?;
        js(&inner.g2p_prosody_with_options_batch(&t,prosody_format(format)?).map_err(js_err)?) })
    }
    pub fn g2p_per_word(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let v=inner.g2p_per_word(text).map_err(js_err)?;
        let o:Vec<Vec<&str>>=v.iter().map(|x|x.iter().map(|p|p.as_str()).collect()).collect(); js(&o) })
    }
    pub fn g2p_per_word_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; let v=inner.g2p_per_word_batch(&t).map_err(js_err)?;
        let o:Vec<Vec<Vec<&str>>>=v.iter().map(|a|a.iter().map(|b|b.iter().map(|p|p.as_str()).collect()).collect()).collect(); js(&o) })
    }
    pub fn g2p_mapping(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_mapping(text).map_err(js_err)?) })
    }
    pub fn g2p_mapping_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.g2p_mapping_batch(&t).map_err(js_err)?) })
    }
    pub fn g2p_mapping_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_mapping_detailed(text).map_err(js_err)?) })
    }
    pub fn g2p_mapping_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.g2p_mapping_detailed_batch(&t).map_err(js_err)?) })
    }
    pub fn g2p_mapping_prosody(&mut self,text:&str)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_mapping_prosody(text).map_err(js_err)?) })
    }
    pub fn g2p_mapping_prosody_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?; js(&inner.g2p_mapping_prosody_batch(&t).map_err(js_err)?) })
    }
    pub fn g2p_candidates(&mut self,text:&str,options:Option<JsValue>)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_candidates_with_options(text,candidate_options(options)?).map_err(js_err)?) })
    }
    pub fn g2p_candidates_detailed(&mut self,text:&str,options:Option<JsValue>)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_candidates_detailed_with_options(text,candidate_options(options)?).map_err(js_err)?) })
    }
    pub fn g2p_candidates_prosody(&mut self,text:&str,options:Option<JsValue>)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { js(&inner.g2p_candidates_prosody_with_options(text,candidate_options(options)?).map_err(js_err)?) })
    }
    pub fn g2p_candidates_batch(&mut self,input:JsValue,options:Option<JsValue>)->Result<JsValue,JsValue>{
        self.with_callbacks(|inner| { let t=texts(input)?;
        js(&inner.g2p_candidates_with_options_batch(&t,candidate_options(options)?).map_err(js_err)?) })
    }
    /// Replace the complete native options object; an invalid option leaves
    /// the current configuration and host callback untouched.
    pub fn set_options(&mut self, options: Option<JsValue>) -> Result<(), JsValue> {
        let (options, pause_callback) = parse_options(options)?;
        self.inner.set_options(options).map_err(js_err)?;
        self.pause_callback = pause_callback;
        Ok(())
    }
    pub fn get_options(&self) -> Result<JsValue, JsValue> {
        let result = js(&self.inner.options)?;
        if let Some(callback) = &self.pause_callback {
            Reflect::set(&result, &JsValue::from_str("is_non_pause_symbol"), callback)?;
        }
        Ok(result)
    }
    pub fn set_morph_filter(&mut self, callback: Function) {
        self.inner.set_morph_filter(morph_filter_bridge);
        self.morph_callback = Some(callback);
    }
    pub fn clear_morph_filter(&mut self) {
        self.inner.clear_morph_filter();
        self.morph_callback = None;
    }
    pub fn g2p_prosody_with_options(&mut self, text: &str, format: Option<String>) -> Result<JsValue, JsValue> {
        self.g2p_prosody(text, format)
    }
    pub fn g2p_prosody_with_options_batch(&mut self, input: JsValue, format: Option<String>) -> Result<JsValue, JsValue> {
        self.g2p_prosody_batch(input, format)
    }
    pub fn g2ipa(&mut self, text: &str) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| js(&inner.g2ipa(text).map_err(js_err)?))
    }
    pub fn g2ipa_batch(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| js(&inner.g2ipa_batch(&texts(input)?).map_err(js_err)?))
    }
    pub fn g2ipa_prosody(&mut self, text: &str) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| js(&inner.g2ipa_prosody(text).map_err(js_err)?))
    }
    pub fn g2ipa_prosody_batch(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| js(&inner.g2ipa_prosody_batch(&texts(input)?).map_err(js_err)?))
    }
    pub fn run_mecab_detailed(&mut self, text: &str) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| js(&inner.run_mecab_detailed(text).map_err(js_err)?))
    }
    pub fn run_mecab_detailed_batch(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| {
            let result: Result<Vec<_>,_> = texts(input)?.iter().map(|text| inner.run_mecab_detailed(text)).collect();
            js(&result.map_err(js_err)?)
        })
    }
    pub fn analyze_lattice(&mut self, text: &str) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| js(&inner.analyze_lattice(text).map_err(js_err)?))
    }
    pub fn analyze_lattice_batch(&mut self, input: JsValue) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| {
            let result: Result<Vec<_>,_> = texts(input)?.iter().map(|text| inner.analyze_lattice(text)).collect();
            js(&result.map_err(js_err)?)
        })
    }
    pub fn g2p_candidates_with_options(&mut self, text: &str, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.g2p_candidates(text, options)
    }
    pub fn g2p_candidates_with_options_batch(&mut self, input: JsValue, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.g2p_candidates_batch(input, options)
    }
    pub fn g2p_candidates_detailed_with_options(&mut self, text: &str, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.g2p_candidates_detailed(text, options)
    }
    pub fn g2p_candidates_prosody_with_options(&mut self, text: &str, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.g2p_candidates_prosody(text, options)
    }
    pub fn g2p_candidates_detailed_batch(&mut self, input: JsValue, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| {
            let t = texts(input)?;
            js(&inner.g2p_candidates_detailed_with_options_batch(&t,candidate_options(options)?).map_err(js_err)?)
        })
    }
    pub fn g2p_candidates_prosody_batch(&mut self, input: JsValue, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.with_callbacks(|inner| {
            let t = texts(input)?;
            js(&inner.g2p_candidates_prosody_with_options_batch(&t,candidate_options(options)?).map_err(js_err)?)
        })
    }
    pub fn g2p_candidates_detailed_with_options_batch(&mut self, input: JsValue, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.g2p_candidates_detailed_batch(input, options)
    }
    pub fn g2p_candidates_prosody_with_options_batch(&mut self, input: JsValue, options: Option<JsValue>) -> Result<JsValue, JsValue> {
        self.g2p_candidates_prosody_batch(input, options)
    }

}

#[derive(Serialize)]
struct CapabilityInfo {
    version: &'static str,
    predict_nani: bool,
    predict_kana_english: bool,
    kanalizer_initialized: bool,
    dictionary_in_memory: bool,
}

#[wasm_bindgen]
pub fn capabilities()->Result<JsValue,JsValue>{
    js(&CapabilityInfo {
        version: env!("CARGO_PKG_VERSION").rsplit_once("-wasm.").map(|(upstream, _)| upstream).unwrap_or(env!("CARGO_PKG_VERSION")),
        predict_nani: true,
        predict_kana_english: true,
        kanalizer_initialized: haqumei::kanalizer_wasm::is_initialized(),
        dictionary_in_memory: true,
    })
}

// Standalone OpenJTalk exposes the upstream uncorrected frontend, not a Haqumei alias.
#[wasm_bindgen(js_name = OpenJTalk)]
pub struct JsOpenJTalk { inner: haqumei::OpenJTalk }

#[wasm_bindgen(js_class = OpenJTalk)]
impl JsOpenJTalk {
    #[wasm_bindgen(constructor)]
    pub fn new()->Result<JsOpenJTalk,JsValue>{
        Ok(Self{inner:haqumei::OpenJTalk::new().map_err(js_err)?})
    }
    #[wasm_bindgen(js_name = from_dictionary)]
    pub fn from_dictionary(dict:&JsDictionary)->Result<JsOpenJTalk,JsValue>{
        Ok(Self{inner:haqumei::OpenJTalk::from_dictionary(dict.inner.clone()).map_err(js_err)?})
    }
    pub fn run_frontend(&mut self,text:&str)->Result<JsValue,JsValue>{
        let v=self.inner.run_frontend(text).map_err(js_err)?; js(&njds(&v))
    }
    pub fn run_frontend_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let v=self.inner.run_frontend_batch(&t).map_err(js_err)?;
        let out:Vec<_>=v.iter().map(|x|njds(x)).collect(); js(&out)
    }
    pub fn run_frontend_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        let(v,m)=self.inner.run_frontend_detailed(text).map_err(js_err)?; js(&(njds(&v),m))
    }
    pub fn run_frontend_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let v=self.inner.run_frontend_detailed_batch(&t).map_err(js_err)?;
        let out:Vec<_>=v.iter().map(|(n,m)|(njds(n),m)).collect(); js(&out)
    }
    pub fn extract_fullcontext(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.extract_fullcontext(text).map_err(js_err)?)
    }
    pub fn extract_fullcontext_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.extract_fullcontext_batch(&t).map_err(js_err)?)
    }
    pub fn extract_fullcontext_string(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.extract_fullcontext_string(text).map_err(js_err)?)
    }
    pub fn extract_fullcontext_string_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.extract_fullcontext_string_batch(&t).map_err(js_err)?)
    }
    pub fn g2p(&mut self,text:&str)->Result<JsValue,JsValue>{
        let v=self.inner.g2p(text).map_err(js_err)?;
        js(&v.iter().map(|p|p.as_str()).collect::<Vec<_>>())
    }
    pub fn g2p_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let v=self.inner.g2p_batch(&t).map_err(js_err)?;
        let o:Vec<Vec<&str>>=v.iter().map(|x|x.iter().map(|p|p.as_str()).collect()).collect(); js(&o)
    }
    pub fn g2p_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        let v=self.inner.g2p_detailed(text).map_err(js_err)?;
        js(&v.iter().map(|p|p.as_str()).collect::<Vec<_>>())
    }
    pub fn g2p_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let v=self.inner.g2p_detailed_batch(&t).map_err(js_err)?;
        let o:Vec<Vec<&str>>=v.iter().map(|x|x.iter().map(|p|p.as_str()).collect()).collect(); js(&o)
    }
    pub fn g2k(&mut self,text:&str)->Result<String,JsValue>{self.inner.g2k(text).map_err(js_err)}
    pub fn g2k_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.g2k_batch(&t).map_err(js_err)?)
    }
    pub fn g2k_per_word(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.g2k_per_word(text).map_err(js_err)?)
    }
    pub fn g2k_per_word_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.g2k_per_word_batch(&t).map_err(js_err)?)
    }
    pub fn g2p_prosody(&mut self,text:&str,format:Option<String>)->Result<JsValue,JsValue>{
        js(&self.inner.g2p_prosody_with_options(text,prosody_format(format)?).map_err(js_err)?)
    }
    pub fn g2p_prosody_batch(&mut self,input:JsValue,format:Option<String>)->Result<JsValue,JsValue>{
        let t=texts(input)?;
        js(&self.inner.g2p_prosody_with_options_batch(&t,prosody_format(format)?).map_err(js_err)?)
    }
    pub fn g2p_per_word(&mut self,text:&str)->Result<JsValue,JsValue>{
        let v=self.inner.g2p_per_word(text).map_err(js_err)?;
        let o:Vec<Vec<&str>>=v.iter().map(|x|x.iter().map(|p|p.as_str()).collect()).collect(); js(&o)
    }
    pub fn g2p_per_word_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let v=self.inner.g2p_per_word_batch(&t).map_err(js_err)?;
        let o:Vec<Vec<Vec<&str>>>=v.iter().map(|a|a.iter().map(|b|b.iter().map(|p|p.as_str()).collect()).collect()).collect(); js(&o)
    }
    pub fn g2p_mapping(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.g2p_mapping(text).map_err(js_err)?)
    }
    pub fn g2p_mapping_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.g2p_mapping_batch(&t).map_err(js_err)?)
    }
    pub fn g2p_mapping_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.g2p_mapping_detailed(text).map_err(js_err)?)
    }
    pub fn g2p_mapping_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.g2p_mapping_detailed_batch(&t).map_err(js_err)?)
    }
    pub fn g2p_mapping_prosody(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.g2p_mapping_prosody(text).map_err(js_err)?)
    }
    pub fn g2p_mapping_prosody_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; js(&self.inner.g2p_mapping_prosody_batch(&t).map_err(js_err)?)
    }

    pub fn g2p_prosody_with_options(&mut self,text:&str,format:Option<String>)->Result<JsValue,JsValue>{
        self.g2p_prosody(text,format)
    }
    pub fn g2p_prosody_with_options_batch(&mut self,input:JsValue,format:Option<String>)->Result<JsValue,JsValue>{
        self.g2p_prosody_batch(input,format)
    }
    pub fn text2mecab_string(&self,text:&str)->Result<String,JsValue>{
        self.inner.text2mecab_string(text).map_err(js_err)
    }
    pub fn run_mecab(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.run_mecab(text).map_err(js_err)?)
    }
    pub fn run_mecab_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let out=t.iter().map(|v|self.inner.run_mecab(v)).collect::<Result<Vec<_>,_>>().map_err(js_err)?; js(&out)
    }
    pub fn run_mecab_detailed(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.run_mecab_detailed(text).map_err(js_err)?)
    }
    pub fn run_mecab_detailed_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let out=t.iter().map(|v|self.inner.run_mecab_detailed(v)).collect::<Result<Vec<_>,_>>().map_err(js_err)?; js(&out)
    }
    pub fn analyze_lattice(&mut self,text:&str)->Result<JsValue,JsValue>{
        js(&self.inner.analyze_lattice(text).map_err(js_err)?)
    }
    pub fn analyze_lattice_batch(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let out=t.iter().map(|v|self.inner.analyze_lattice(v)).collect::<Result<Vec<_>,_>>().map_err(js_err)?; js(&out)
    }
    pub fn run_njd_from_mecab(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let t=texts(input)?; let v=self.inner.run_njd_from_mecab(&t).map_err(js_err)?; js(&njds(&v))
    }
    pub fn make_label(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        js(&self.inner.make_label(&njd_inputs(input)?).map_err(js_err)?)
    }
    pub fn extract_phonemes(&mut self,input:JsValue)->Result<JsValue,JsValue>{
        let v=self.inner.extract_phonemes(&njd_inputs(input)?).map_err(js_err)?;
        js(&v.iter().map(|p|p.as_str()).collect::<Vec<_>>())
    }
}

// Owned NJD input matches the existing frontend output structure.
#[derive(Deserialize)]
struct NjdIn {
    string:String,pos:String,pos_group1:String,pos_group2:String,pos_group3:String,
    ctype:String,cform:String,orig:String,read:String,pron:String,
    acc:i32,mora_size:i32,chain_rule:String,chain_flag:i32
}
fn njd_inputs(value:JsValue)->Result<Vec<NjdFeature>,JsValue>{
    let values:Vec<NjdIn>=serde_wasm_bindgen::from_value(value).map_err(js_err)?;
    Ok(values.into_iter().map(|v|NjdFeature{
        string:v.string,pos:v.pos,pos_group1:v.pos_group1,pos_group2:v.pos_group2,pos_group3:v.pos_group3,
        ctype:v.ctype,cform:v.cform,orig:v.orig,read:v.read,pron:v.pron,
        acc:v.acc,mora_size:v.mora_size,chain_rule:v.chain_rule,chain_flag:v.chain_flag
    }).collect())
}

#[derive(Serialize)]
struct DictionaryMetadata { system_feature_count:usize,user_dictionary_count:usize,left_size:usize,right_size:usize }
#[wasm_bindgen(js_class = Dictionary)]
impl JsDictionary {
    pub fn without_user_dictionaries(&self)->Result<JsDictionary,JsValue>{
        Ok(Self{inner:self.inner.without_user_dictionaries().map_err(js_err)?})
    }
    pub fn metadata(&self)->Result<JsValue,JsValue>{
        let (user_dictionary_count,left_size,right_size)=self.inner.dictionary_dimensions().map_err(js_err)?;
        js(&DictionaryMetadata{system_feature_count:self.inner.system_feature_count().map_err(js_err)?,user_dictionary_count,left_size,right_size})
    }
}
#[wasm_bindgen]
pub fn unset_user_dictionary()->Result<(),JsValue>{
    haqumei::open_jtalk::unset_user_dictionary().map_err(js_err)
}
#[wasm_bindgen]
pub fn get_global_dictionary()->Result<JsDictionary,JsValue>{
    let inner=haqumei::open_jtalk::GLOBAL_MECAB_DICTIONARY.load_full();
    inner.dictionary_dimensions().map_err(js_err)?;
    Ok(JsDictionary{inner:inner.as_ref().clone()})
}

/// Compile user dictionary bytes using the upstream compiler, including
/// omitted IDs/costs if the original supporting definition/model bytes exist.
#[wasm_bindgen]
pub fn compile_user_dictionary(files:JsValue,csv_files:JsValue,model:Option<String>,dictionary_charset:Option<String>,charset:Option<String>)->Result<Vec<u8>,JsValue>{
    use std::{collections::HashMap,path::{Path,PathBuf}};
    let files:HashMap<String,Vec<u8>>=serde_wasm_bindgen::from_value(files).map_err(js_err)?;
    let files:HashMap<PathBuf,Vec<u8>>=files.into_iter().map(|(k,v)|(PathBuf::from(k),v)).collect();
    let paths:Vec<PathBuf>=texts(csv_files)?.into_iter().map(PathBuf::from).collect();
    haqumei_jpreprocess_dictionary::mecab_compile::build_user_from_bytes(
      &files,&paths,model.as_deref().map(Path::new),
      dictionary_charset.as_deref().unwrap_or("utf-8"),charset.as_deref().unwrap_or("utf-8")
    ).map_err(js_err)
}
#[wasm_bindgen(js_class=Dictionary)]
impl JsDictionary {
    pub fn from_bytes_with_user_dictionaries(system:&[u8],chars:&[u8],matrix:&[u8],users:JsValue)->Result<JsDictionary,JsValue>{
        let users:Vec<Vec<u8>>=serde_wasm_bindgen::from_value(users).map_err(js_err)?;
        let refs:Vec<&[u8]>=users.iter().map(Vec::as_slice).collect();
        Ok(Self{inner:Dictionary::from_bytes(system,chars,matrix,&refs).map_err(js_err)?})
    }
}
#[wasm_bindgen(js_class=DictionaryBlobLoader)]
impl DictionaryBlobLoader {
    pub fn finish_with_user_dictionaries(&mut self,users:JsValue)->Result<JsDictionary,JsValue>{
        let users:Vec<Vec<u8>>=serde_wasm_bindgen::from_value(users).map_err(js_err)?;
        let refs:Vec<&[u8]>=users.iter().map(Vec::as_slice).collect();
        if self.received!=self.expected_bytes(){return Err(JsValue::from_str("dictionary blob is incomplete"));}
        let system=core::mem::replace(&mut self.system, AlignedDictionaryBytes::with_capacity(0));
        let chars=core::mem::take(&mut self.chars);
        let matrix=core::mem::take(&mut self.matrix);
        Ok(JsDictionary{inner:Dictionary::from_aligned_binary_blobs_with_user_dictionaries(system,&chars,&matrix,&refs).map_err(js_err)?})
    }
}

#[wasm_bindgen]
pub fn initialize_kanalizer(bytes: &[u8]) -> Result<(), JsValue> {
    haqumei::kanalizer_wasm::initialize(bytes).map_err(js_err)
}
#[wasm_bindgen]
pub fn kanalizer_initialized() -> bool { haqumei::kanalizer_wasm::is_initialized() }

#[wasm_bindgen]
pub fn kanalize_ascii(input: &str) -> Result<String, JsValue> {
    haqumei::kanalizer_wasm::convert_ascii(input).map_err(js_err)
}

#[wasm_bindgen]
pub struct KanalizerBlobLoader {
    inner: haqumei::kanalizer_wasm::KanalizerBlobLoader,
}
#[wasm_bindgen]
impl KanalizerBlobLoader {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self { Self { inner: haqumei::kanalizer_wasm::KanalizerBlobLoader::new() } }
    pub fn expected_bytes(&self) -> usize { self.inner.expected_bytes() }
    pub fn received_bytes(&self) -> usize { self.inner.received_bytes() }
    pub fn append(&mut self, bytes: &[u8]) -> Result<(), JsValue> { self.inner.append(bytes).map_err(js_err) }
    pub fn finish(&mut self) -> Result<(), JsValue> { self.inner.finish().map_err(js_err) }
}

#[derive(Default,Deserialize)]
#[serde(default)]
struct DictionaryBuildOptions {
    unknown:bool,charcategory:bool,sysdic:bool,matrix:bool,model:bool
}
/// Same system compiler as native. Input/previous output maps contain byte
/// arrays; returned object holds Uint8Arrays rather than numeric JS arrays.
#[wasm_bindgen]
pub fn compile_system_dictionary(files:JsValue,existing:Option<JsValue>,options:Option<JsValue>,dictionary_charset:Option<String>,charset:Option<String>)->Result<JsValue,JsValue>{
    use std::{collections::HashMap,path::PathBuf};
    use haqumei_jpreprocess_dictionary::mecab_compile::{self,BuildOptions};
    let files:HashMap<String,Vec<u8>>=serde_wasm_bindgen::from_value(files).map_err(js_err)?;
    let files:HashMap<PathBuf,Vec<u8>>=files.into_iter().map(|(k,v)|(PathBuf::from(k),v)).collect();
    let existing:HashMap<String,Vec<u8>>=match existing {
        Some(v) if !v.is_null()&&!v.is_undefined()=>serde_wasm_bindgen::from_value(v).map_err(js_err)?,
        _=>HashMap::new()
    };
    let opt:DictionaryBuildOptions=match options {
        Some(v) if !v.is_null()&&!v.is_undefined()=>serde_wasm_bindgen::from_value(v).map_err(js_err)?,
        _=>DictionaryBuildOptions::default()
    };
    let opt=BuildOptions{unknown:opt.unknown,charcategory:opt.charcategory,sysdic:opt.sysdic,matrix:opt.matrix,model:opt.model};
    let result=mecab_compile::build_system_from_bytes(&files,existing,&opt,dictionary_charset.as_deref().unwrap_or("utf-8"),charset.as_deref().unwrap_or("utf-8")).map_err(js_err)?;
    let object=js_sys::Object::new();
    for (k,v) in result {
        js_sys::Reflect::set(&object,&JsValue::from_str(&k),&js_sys::Uint8Array::from(v.as_slice()))?;
    }
    Ok(object.into())
}
#[wasm_bindgen]
pub fn compile_dictionary_model(bytes:&[u8],charset:Option<String>)->Result<Vec<u8>,JsValue>{
    haqumei_jpreprocess_dictionary::mecab_compile::build_model_from_bytes(bytes,charset.as_deref().unwrap_or("utf-8")).map_err(js_err)
}
/// Compile existing UTF-8 MeCab dictionary files into Haqumei's system.bin.
#[wasm_bindgen]
pub fn convert_mecab_dictionary(system:&[u8],unknown:&[u8],chars:&[u8],matrix:&[u8])->Result<Vec<u8>,JsValue>{
    haqumei_jpreprocess_dictionary::mecab::system_dictionary_from_bytes(system.to_vec(),unknown.to_vec(),chars,matrix).map_err(js_err)
}

// Upstream public kana conversion utilities.
#[wasm_bindgen]
pub fn kata2hira(text: &str) -> String { haqumei::utils::kata2hira(text) }
#[wasm_bindgen]
pub fn hira2kata(text: &str) -> String { haqumei::utils::hira2kata(text) }


// Native constructors sharing existing dictionary handles or consuming OpenJTalk.
#[wasm_bindgen(js_class = Haqumei)]
impl JsHaqumei {
    pub fn with_options(options: Option<JsValue>) -> Result<JsHaqumei, JsValue> { Self::new(options) }
    pub fn from_shared_dictionary(dict: &JsDictionary, options: Option<JsValue>) -> Result<JsHaqumei, JsValue> {
        let (options, pause_callback) = parse_options(options)?;
        Ok(Self { inner: CoreHaqumei::from_shared_dictionary(std::sync::Arc::new(dict.inner.clone()), options).map_err(js_err)?, morph_callback: None, pause_callback })
    }
    /// Consumes the standalone OpenJTalk instance as the upstream Rust API does.
    pub fn from_open_jtalk(open_jtalk: JsOpenJTalk, options: Option<JsValue>) -> Result<JsHaqumei, JsValue> {
        let (options, pause_callback) = parse_options(options)?;
        Ok(Self { inner: CoreHaqumei::from_open_jtalk(open_jtalk.inner, options).map_err(js_err)?, morph_callback: None, pause_callback })
    }
}
#[wasm_bindgen(js_class = OpenJTalk)]
impl JsOpenJTalk {
    pub fn from_shared_dictionary(dict: &JsDictionary) -> Result<JsOpenJTalk, JsValue> {
        Ok(Self { inner: haqumei::OpenJTalk::from_shared_dictionary(std::sync::Arc::new(dict.inner.clone())).map_err(js_err)? })
    }
}

// Compose native NJD/MeCab stages with exact original source positions.
#[wasm_bindgen]
pub fn njd_char_spans(features: JsValue, morphs: JsValue) -> Result<JsValue, JsValue> {
    let features = njd_inputs(features)?;
    let morphs: Vec<MecabMorph> = serde_wasm_bindgen::from_value(morphs).map_err(js_err)?;
    js(&haqumei::njd_char_spans(&features, &morphs))
}

// Expose the original Nani decision model directly as well as via G2P.
#[wasm_bindgen]
pub fn predict_is_nan(feature: Option<JsValue>) -> Result<bool, JsValue> {
    let Some(value) = feature.filter(|v| !v.is_null() && !v.is_undefined()) else { return Ok(false); };
    let inputs = js_sys::Array::new();
    inputs.push(&value);
    let features = njd_inputs(inputs.into())?;
    let mut predictor = haqumei::nani_predict::NaniPredictor::new().unwrap();
    Ok(predictor.predict_is_nan(features.first()))
}
