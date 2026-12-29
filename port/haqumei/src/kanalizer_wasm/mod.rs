pub mod constants;
pub mod options;
mod utils;
mod layout;
use self::layout::*;
pub use options::*;
use std::fmt;
use wasm_bindgen::prelude::*;

#[derive(Debug)]
pub enum KanalizerError { ModelFormat, EmptyInput, InvalidCharacter(char), IncompleteConversion }
impl fmt::Display for KanalizerError {fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result {match self{
 Self::ModelFormat=>write!(f,"Invalid Kanalizer model format"),Self::EmptyInput=>write!(f,"Empty input"),
 Self::InvalidCharacter(c)=>write!(f,"Invalid character: {c}"),Self::IncompleteConversion=>write!(f,"Incomplete conversion")
}}}
impl std::error::Error for KanalizerError {}
type Result<T> = std::result::Result<T,KanalizerError>;

const D:usize=256;
const V:usize=85;
const H:usize=4;
const HD:usize=64;

#[inline]
fn dot(a:&[f32],b:&[f32])->f32{
 debug_assert_eq!(a.len(),b.len());
 #[cfg(all(target_arch="wasm32",target_feature="simd128"))]
 {
  use core::arch::wasm32::*;
  let n=a.len()/4;let mut s=f32x4_splat(0.);
  for i in 0..n {unsafe {let x=v128_load(a.as_ptr().add(i*4) as *const v128);let y=v128_load(b.as_ptr().add(i*4) as *const v128);s=f32x4_add(s,f32x4_mul(x,y));}}
  let mut r=f32x4_extract_lane::<0>(s)+f32x4_extract_lane::<1>(s)+f32x4_extract_lane::<2>(s)+f32x4_extract_lane::<3>(s);
  for i in n*4..a.len(){r+=a[i]*b[i];} r
 }
 #[cfg(not(all(target_arch="wasm32",target_feature="simd128")))]
 {
  // Four independent accumulators enable auto-vectorization without fastmath.
  let (mut s0,mut s1,mut s2,mut s3)=(0.,0.,0.,0.);
  let n=a.len()/4*4;for i in (0..n).step_by(4){s0+=a[i]*b[i];s1+=a[i+1]*b[i+1];s2+=a[i+2]*b[i+2];s3+=a[i+3]*b[i+3];}
  let mut s=s0+s1+s2+s3;for i in n..a.len(){s+=a[i]*b[i];}s
 }
}
fn dense(x:&[f32],w:&[f32],b:&[f32],out:&mut[f32]){
 for (i,row) in w.chunks_exact(x.len()).enumerate(){out[i]=dot(row,x)+b[i];}
}
#[inline] fn sigmoid(x:f32)->f32 {1./(1.+(-x).exp())}
fn gru(x:&[f32],h:&mut[f32],w:&[f32],r:&[f32],b:&[f32]){
 let mut next=[0.;D];let m=x.len();
 for i in 0..D{
  let gate=|j:usize|dot(&w[j*m..(j+1)*m],x)+b[j]+dot(&r[j*D..(j+1)*D],h)+b[3*D+j];
  let z=sigmoid(gate(i));let reset=sigmoid(gate(D+i));let j=2*D+i;
  let cand=(dot(&w[j*m..(j+1)*m],x)+b[j]+reset*(dot(&r[j*D..(j+1)*D],h)+b[3*D+j])).tanh();
  next[i]=(1.-z)*cand+z*h[i];
 }
 h.copy_from_slice(&next);
}
fn layernorm(x:&mut[f32],w:&[f32],b:&[f32]){
 let mean=x.iter().sum::<f32>()/x.len() as f32;
 let var=x.iter().map(|x|(x-mean)*(x-mean)).sum::<f32>()/x.len() as f32;
 let den=(var+1e-5).sqrt();
 for i in 0..x.len(){x[i]=(x[i]-mean)/den*w[i]+b[i];}
}
pub struct Kanalizer {weights:Vec<f32>}
impl Kanalizer {
 pub fn from_bytes(bytes:&[u8])->Result<Self>{
  if bytes.len()!=TOTAL*4+8||&bytes[..8]!=b"HKAN\x01\x00\x00\x00"{return Err(KanalizerError::ModelFormat)}
  let weights=bytes[8..].chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap())).collect();
  Ok(Self{weights})
 }
 #[inline] fn w(&self,s:(usize,usize))->&[f32]{&self.weights[s.0..s.0+s.1]}
 pub fn encode(&self,source:&[usize])->Vec<f32>{
  let n=source.len();let mut bi=vec![0.;n*D*2];
  for dir in 0..2{
   let w=&self.w(E_W)[dir*3*D*D..(dir+1)*3*D*D];let r=&self.w(E_R)[dir*3*D*D..(dir+1)*3*D*D];let b=&self.w(E_B)[dir*6*D..(dir+1)*6*D];
   let mut h=[0.;D];
   for i in 0..n{let j=if dir==0{i}else{n-1-i};let tok=source[j];let x=&self.w(E_EMB)[tok*D..(tok+1)*D];gru(x,&mut h,w,r,b);bi[j*2*D+dir*D..j*2*D+(dir+1)*D].copy_from_slice(&h);}
  }
  let mut enc=vec![0.;n*D];
  for (i,row) in bi.chunks_exact_mut(D*2).enumerate(){layernorm(row,self.w(E_NW),self.w(E_NB));let out=&mut enc[i*D..(i+1)*D];dense(row,self.w(E_FCW),self.w(E_FCB),out);for v in out{*v=v.tanh();}}
  enc
 }
 fn keys_values(&self,enc:&[f32])->(Vec<f32>,Vec<f32>){
  let mut keys=vec![0.;enc.len()];let mut vals=vec![0.;enc.len()];
  for (i,row) in enc.chunks_exact(D).enumerate(){dense(row,self.w(K_W),self.w(K_B),&mut keys[i*D..(i+1)*D]);dense(row,self.w(V_W),self.w(V_B),&mut vals[i*D..(i+1)*D]);}
  (keys,vals)
 }
 fn decode_prepared(&self,tok:usize,keys:&[f32],vals:&[f32],h1:&mut[f32],h2:&mut[f32])->[f32;V]{
  gru(&self.w(D_EMB)[tok*D..(tok+1)*D],h1,self.w(D1_W),self.w(D1_R),self.w(D1_B));
  let mut pre=[0.;D];pre.copy_from_slice(h1);layernorm(&mut pre,self.w(D1_NW),self.w(D1_NB));
  let mut q=[0.;D];dense(&pre,self.w(Q_W),self.w(Q_B),&mut q);
  let n=keys.len()/D;let mut s=vec![0.;n];let mut context=[0.;D];
  for head in 0..H{
   let o=head*HD;let qq=&q[o..o+HD];
   for i in 0..n{s[i]=dot(qq,&keys[i*D+o..i*D+o+HD])/8.;}
   let max=s.iter().copied().fold(f32::NEG_INFINITY,f32::max);
   let mut sum=0.;for v in &mut s{*v=(*v-max).exp();sum+=*v;}
   for i in 0..n{let p=s[i]/sum;for j in 0..HD{context[o+j]+=p*vals[i*D+o+j];}}
  }
  let mut attn=[0.;D];dense(&context,self.w(O_W),self.w(O_B),&mut attn);layernorm(&mut attn,self.w(A_NW),self.w(A_NB));
  let mut combined=[0.;D*2];combined[..D].copy_from_slice(&pre);combined[D..].copy_from_slice(&attn);
  gru(&combined,h2,self.w(D2_W),self.w(D2_R),self.w(D2_B));
  let mut post=[0.;D];post.copy_from_slice(h2);layernorm(&mut post,self.w(D2_NW),self.w(D2_NB));
  let mut logits=[0.;V];dense(&post,self.w(OUT_W),self.w(OUT_B),&mut logits);logits
 }
 pub fn decode_step(&self,tok:usize,enc:&[f32],h1:&mut[f32],h2:&mut[f32])->[f32;V]{let(k,v)=self.keys_values(enc);self.decode_prepared(tok,&k,&v,h1,h2)}
 pub fn convert(&mut self,input:&str)->Result<String>{self.convert_with_options(input,&ConvertOptions::default())}
 pub fn convert_with_options(&mut self,input:&str,opts:&ConvertOptions)->Result<String>{
  if input.is_empty(){return Err(KanalizerError::EmptyInput)}
  let mut source=Vec::with_capacity(input.len()+2);source.push(constants::SOS_IDX);
  for c in input.chars(){if let Some(i)=utils::get_ascii_index(c){source.push(i as usize)}else if opts.error_on_invalid_input{return Err(KanalizerError::InvalidCharacter(c))}}
  source.push(constants::EOS_IDX);
  let enc=self.encode(&source);let(keys,vals)=self.keys_values(&enc);
  let maxlen=match opts.max_length{MaxLength::Auto=>source.len()+2,MaxLength::Fixed(n)=>n.get()};
  let(mut h1,mut h2)=([0.;D],[0.;D]);let mut token=constants::SOS_IDX;let mut output=String::new();
  for i in 0..maxlen{
   let logits=self.decode_prepared(token,&keys,&vals,&mut h1,&mut h2);
   token=decode(&logits,&opts.strategy,i==0);
   if token==constants::EOS_IDX{return Ok(output)}
   if let Some(t)=constants::KANAS.get(token){output.push_str(t);}
  }
  if opts.error_on_incomplete{Err(KanalizerError::IncompleteConversion)}else{Ok(output)}
 }
}
#[cfg(target_arch="wasm32")]
#[wasm_bindgen]
extern "C" { #[wasm_bindgen(js_namespace=Math,js_name=random)] fn js_random()->f64; }
fn random01()->f32{
 #[cfg(target_arch="wasm32")] {js_random() as f32}
 #[cfg(not(target_arch="wasm32"))] {
  use std::sync::atomic::{AtomicU64,Ordering};static S:AtomicU64=AtomicU64::new(0);
  let v=S.fetch_add(0x9E3779B97F4A7C15,Ordering::Relaxed).wrapping_add(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos() as u64);
  let mut z=v;z=(z^(z>>30)).wrapping_mul(0xbf58476d1ce4e5b9);z=(z^(z>>27)).wrapping_mul(0x94d049bb133111eb);z^=z>>31;
  (z>>40) as f32/(1u32<<24) as f32
 }
}
fn decode(logits:&[f32],strategy:&Strategy,first:bool)->usize{
 let mut ids:Vec<usize>=(0..logits.len()).filter(|&i|!first||i!=constants::EOS_IDX).collect();
 match strategy{
  Strategy::Greedy=>{let mut best=0;let mut max=f32::NEG_INFINITY;for i in ids{if logits[i]>max{best=i;max=logits[i]}}best},
  Strategy::TopK(k)=>{ids.sort_unstable_by(|&a,&b|logits[b].partial_cmp(&logits[a]).unwrap());ids.truncate(k.k.max(1));let m=logits[ids[0]];let weights:Vec<_>=ids.iter().map(|&i|(logits[i]-m).exp()).collect();sample(&ids,&weights)},
  Strategy::TopP(p)=>{let m=logits.iter().copied().fold(f32::NEG_INFINITY,f32::max);ids.sort_unstable_by(|&a,&b|logits[b].partial_cmp(&logits[a]).unwrap());let mut weights:Vec<_>=ids.iter().map(|&i|((logits[i]-m)/p.temperature).exp()).collect();let total=weights.iter().sum::<f32>();let mut cutoff=0;let mut accum=0.;while cutoff<ids.len()&&accum<p.top_p{accum+=weights[cutoff]/total;cutoff+=1;}cutoff=cutoff.max(1);ids.truncate(cutoff);weights.truncate(cutoff);sample(&ids,&weights)}
 }
}
fn sample(ids:&[usize],w:&[f32])->usize{let mut x=random01()*w.iter().sum::<f32>();for(&i,&p)in ids.iter().zip(w){x-=p;if x<=0.{return i}}*ids.last().unwrap()}


// Runtime model is deliberately not embedded in the WASM binary.
use sha2::{Digest,Sha256};
use std::sync::{OnceLock,Mutex,LazyLock};
use std::collections::{HashMap,VecDeque};
pub const MODEL_BYTES:usize=TOTAL*4+8;
pub const MODEL_SHA256:&str="d0edd3e0c06d25a5a317647b58a47d974daa579c89d6dcff51487e95e5f86807";
pub(crate) static KANALIZER:OnceLock<Mutex<Kanalizer>>=OnceLock::new();
pub fn is_initialized()->bool{KANALIZER.get().is_some()}
pub fn initialize(bytes:&[u8])->Result<()>{
 let mut loader=KanalizerBlobLoader::new();loader.append(bytes)?;loader.finish()
}
pub struct KanalizerBlobLoader{
 received:usize,weights:Vec<f32>,part:[u8;4],part_len:usize,digest:Sha256,
}
impl Default for KanalizerBlobLoader{fn default()->Self{Self::new()}}
impl KanalizerBlobLoader{
 pub fn new()->Self{Self{received:0,weights:Vec::with_capacity(TOTAL),part:[0;4],part_len:0,digest:Sha256::new()}}
 pub fn received_bytes(&self)->usize{self.received}
 pub fn expected_bytes(&self)->usize{MODEL_BYTES}
 pub fn append(&mut self,mut bytes:&[u8])->Result<()>{
  if self.received.checked_add(bytes.len()).filter(|&n|n<=MODEL_BYTES).is_none(){return Err(KanalizerError::ModelFormat)}
  // Validate every header byte even if it straddles chunks.
  let old=self.received;self.digest.update(bytes);self.received+=bytes.len();
  if old<8{let n=(8-old).min(bytes.len());if bytes[..n]!=b"HKAN\x01\x00\x00\x00"[old..old+n]{return Err(KanalizerError::ModelFormat)}bytes=&bytes[n..]}
  if self.part_len>0{
   let n=(4-self.part_len).min(bytes.len());self.part[self.part_len..self.part_len+n].copy_from_slice(&bytes[..n]);self.part_len+=n;bytes=&bytes[n..];
   if self.part_len==4{self.weights.push(f32::from_le_bytes(self.part));self.part_len=0;}else{return Ok(())}
  }
  let mut c=bytes.chunks_exact(4);self.weights.extend(c.by_ref().map(|b|f32::from_le_bytes(b.try_into().unwrap())));
  let tail=c.remainder();self.part[..tail.len()].copy_from_slice(tail);self.part_len=tail.len();Ok(())
 }
 pub fn finish(&mut self)->Result<()>{
  if self.received!=MODEL_BYTES||self.weights.len()!=TOTAL||self.part_len!=0||hex::encode(self.digest.clone().finalize())!=MODEL_SHA256{return Err(KanalizerError::ModelFormat)}
  let model=Kanalizer{weights:std::mem::take(&mut self.weights)};
  // Asset identity is fixed and verified, so repeated initializations are idempotent.
  let _=KANALIZER.set(Mutex::new(model));
  Ok(())
 }
}
pub fn convert_ascii(input:&str)->std::result::Result<String,String>{
 let m=KANALIZER.get().ok_or("Kanalizer model not initialized")?;
 m.lock().map_err(|_|"Kanalizer lock poisoned")?.convert(input).map_err(|e|e.to_string())
}
pub(crate) struct BoundedCache(Mutex<(HashMap<String,String>,VecDeque<String>)>);
impl BoundedCache{
 fn new()->Self{Self(Mutex::new((HashMap::new(),VecDeque::new())))}
 pub(crate) fn get(&self,k:&String)->Option<String>{self.0.lock().unwrap().0.get(k).cloned()}
 pub(crate) fn insert(&self,k:String,v:String){
  let mut g=self.0.lock().unwrap();if g.0.contains_key(&k){g.0.insert(k,v);return}
  if g.0.len()>=1000{if let Some(key)=g.1.pop_front(){g.0.remove(&key);}}
  g.1.push_back(k.clone());g.0.insert(k,v);
 }
}
pub(crate) static KANALIZER_CACHE:LazyLock<BoundedCache>=LazyLock::new(BoundedCache::new);
