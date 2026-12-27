use crate::NjdFeature;
include!("nani_model_data.rs");
pub struct NaniPredictor;
impl NaniPredictor {
    pub fn new() -> Result<Self, std::convert::Infallible> { Ok(Self) }
    pub fn predict_is_nan(&mut self, next_node: Option<&NjdFeature>) -> bool {
        let Some(njd) = next_node else { return false; };
        let fields = [njd.pos.as_str(), njd.pos_group1.as_str(), njd.pos_group2.as_str(), njd.pron.as_str(), njd.ctype.as_str(), njd.cform.as_str()];
        let mut hot = [usize::MAX; 6];
        for field in 0..6 {
            if let Some(i) = CATEGORIES[field].iter().position(|&v| v == fields[field]) { hot[field] = OFFSETS[field] + i; }
        }
        let mut s0=0.0f32; let mut s1=0.0f32;
        for &root in &NANI_ROOTS {
            let mut i=root as usize;
            loop {
                let n=NANI_NODES[i];
                if n.leaf { s0 += n.score0; s1 += n.score1; break; }
                let x = if hot.contains(&(n.feature as usize)) {1.0f32} else {0.0f32};
                i = if x <= n.threshold { n.yes as usize } else { n.no as usize };
            }
        }
        s1 > s0
    }
}
