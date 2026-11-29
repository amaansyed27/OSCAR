//! Turns text into vectors for semantic recall. The model behind it is swappable;
//! retrieval works without one and falls back to word search.
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::sync::Arc;

/// Something that embeds text. Vectors are unit length, so cosine distance is meaningful.
pub trait Embedder: Send + Sync {
    /// Stable name of the model and its settings. A different id means re-embedding everything.
    fn id(&self) -> String;
    fn dims(&self) -> usize;
    /// One vector per text, in order.
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>>;
}

pub type Shared = Arc<dyn Embedder>;

/// A deterministic stand-in with no model: hashed words and character trigrams.
/// It finds texts that share words or word pieces, not meaning. For tests and fixtures only.
pub struct HashEmbedder {
    pub dims: usize,
}

impl Default for HashEmbedder {
    fn default() -> Self {
        Self { dims: 256 }
    }
}

impl Embedder for HashEmbedder {
    fn id(&self) -> String {
        format!("hash-{}", self.dims)
    }
    fn dims(&self) -> usize {
        self.dims
    }
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| self.one(t)).collect())
    }
}

impl HashEmbedder {
    fn one(&self, text: &str) -> Vec<f32> {
        let mut v = vec![0f32; self.dims];
        let lower = text.to_lowercase();
        let mut add = |piece: &str, weight: f32| {
            let h = Sha256::digest(piece.as_bytes());
            let i = u32::from_le_bytes([h[0], h[1], h[2], h[3]]) as usize % self.dims;
            let sign = if h[4] & 1 == 0 { 1. } else { -1. };
            v[i] += sign * weight;
        };
        for word in lower
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() > 1)
        {
            add(word, 1.);
            let chars: Vec<char> = format!(" {word} ").chars().collect();
            for gram in chars.windows(3) {
                add(&gram.iter().collect::<String>(), 0.3);
            }
        }
        normalize(&mut v);
        v
    }
}

/// A local Model2Vec static model (potion-base-8M by default) read from a folder.
/// Pure Rust: a token lookup and a mean, so it is cheap enough to run on every save.
pub struct Model2Vec {
    model: model2vec_rs::model::StaticModel,
    id: String,
}

impl Model2Vec {
    /// Loads `tokenizer.json`, `model.safetensors` and `config.json` from `dir`.
    /// The id names the folder and its pinned revision, so a new model rebuilds the index.
    pub fn load(dir: &std::path::Path) -> Result<Self> {
        let model = model2vec_rs::model::StaticModel::from_pretrained(dir, None, Some(true), None)?;
        let name = dir
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let revision = std::fs::read_to_string(dir.join("REVISION")).unwrap_or_default();
        let revision: String = revision.trim().chars().take(7).collect();
        let id = if revision.is_empty() {
            name
        } else {
            format!("{name}@{revision}")
        };
        Ok(Self { model, id })
    }
}

impl Embedder for Model2Vec {
    fn id(&self) -> String {
        self.id.clone()
    }
    fn dims(&self) -> usize {
        self.model.dim()
    }
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        Ok(self.model.encode(texts))
    }
}

pub fn normalize(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0. {
        v.iter_mut().for_each(|x| *x /= norm);
    }
}

/// Little-endian f32 bytes, the form sqlite-vec reads.
pub fn blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// Reciprocal rank fusion: items high in either list rise; items in both rise most.
/// Returns ids best first. `k` damps the advantage of the very top ranks.
/// How much a meaning match counts against an exact word match.
pub const VECTOR_WEIGHT: f64 = 0.5;

pub fn fuse(lists: &[&[i64]], k: f64) -> Vec<i64> {
    let mut scores: Vec<(i64, f64)> = vec![];
    for (n, list) in lists.iter().enumerate() {
        let weight = if n == 0 { 1. } else { VECTOR_WEIGHT };
        for (rank, id) in list.iter().enumerate() {
            let s = weight / (k + rank as f64 + 1.);
            match scores.iter_mut().find(|(i, _)| i == id) {
                Some((_, total)) => *total += s,
                None => scores.push((*id, s)),
            }
        }
    }
    // Stable: ties keep the order of first appearance, which favours the word match.
    scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scores.into_iter().map(|(id, _)| id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hashing_is_deterministic_and_unit_length() {
        let e = HashEmbedder::default();
        let a = e.embed(&["The boiler reference".into()]).unwrap();
        let b = e.embed(&["The boiler reference".into()]).unwrap();
        assert_eq!(a, b);
        let norm: f32 = a[0].iter().map(|x| x * x).sum();
        assert!((norm - 1.).abs() < 1e-4);
    }
    #[test]
    fn fusion_rewards_agreement() {
        let fused = fuse(&[&[1, 2, 3], &[3, 4, 1]], 60.);
        assert_eq!(fused[0], 1);
        assert_eq!(fused[1], 3);
        assert_eq!(fused.len(), 4);
    }
}
