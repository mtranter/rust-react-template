//! Text embeddings computed in-process: quantized `bge-small-en-v1.5` run by
//! `fastembed` on ONNX Runtime, CPU only (ADR 0058).
//!
//! The model is read from a local directory, never downloaded: `fastembed` is
//! built without its Hugging Face client. `scripts/fetch-embedder-model.sh`
//! fills the directory (`make setup` for dev, the Dockerfile for the image).

use fastembed::{
    InitOptionsUserDefined, Pooling, TextEmbedding, TokenizerFiles, UserDefinedEmbeddingModel,
};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

pub const DIMENSIONS: usize = 384;

/// Recorded on every embedded row: a different model means re-indexing.
pub const MODEL: &str = "bge-small-en-v1.5-q";

/// Overrides where the model's files are read from.
pub const MODEL_DIR_ENV: &str = "APP_EMBEDDER_MODEL_DIR";

/// Relative to the repo root, where `scripts/fetch-embedder-model.sh` puts it.
const DEV_MODEL_DIR: &str = ".cache/models/bge-small-en-v1.5-q";

const FILES: [&str; 5] = [
    "model_optimized.onnx",
    "tokenizer.json",
    "config.json",
    "special_tokens_map.json",
    "tokenizer_config.json",
];

#[derive(Debug, thiserror::Error)]
pub enum EmbedError {
    #[error(
        "embedding model file {path} unreadable (run scripts/fetch-embedder-model.sh): {source}"
    )]
    ModelMissing {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("embedding model failed: {0}")]
    Model(String),
}

/// Synchronous and CPU-bound: call it from `spawn_blocking`.
pub trait Embedder: Send + Sync {
    fn model(&self) -> &str;
    /// One unit-length vector of `DIMENSIONS` per text, in order.
    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedError>;
}

/// Hex SHA-256 of the text, to skip re-embedding text that hasn't changed.
pub fn text_hash(text: &str) -> String {
    let digest = Sha256::digest(text.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn model_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os(MODEL_DIR_ENV) {
        return PathBuf::from(dir);
    }
    // Tests run from their crate's directory; walk up to find the repo's cache.
    let mut here = std::env::current_dir().unwrap_or_default();
    loop {
        let candidate = here.join(DEV_MODEL_DIR);
        if candidate.is_dir() || !here.pop() {
            return candidate;
        }
    }
}

pub struct Local {
    // `fastembed` needs `&mut` to embed.
    inner: Mutex<TextEmbedding>,
}

impl Local {
    pub fn load(dir: &Path) -> Result<Self, EmbedError> {
        let read = |name: &str| {
            let path = dir.join(name);
            std::fs::read(&path).map_err(|source| EmbedError::ModelMissing { path, source })
        };
        let [onnx, tokenizer, config, special, tokenizer_config] = FILES.map(read);
        let model = UserDefinedEmbeddingModel::new(
            onnx?,
            TokenizerFiles {
                tokenizer_file: tokenizer?,
                config_file: config?,
                special_tokens_map_file: special?,
                tokenizer_config_file: tokenizer_config?,
            },
        )
        // As fastembed's own BGESmallENV15Q.
        .with_pooling(Pooling::Cls);
        let inner = TextEmbedding::try_new_from_user_defined(model, InitOptionsUserDefined::new())
            .map_err(|e| EmbedError::Model(e.to_string()))?;
        Ok(Self {
            inner: Mutex::new(inner),
        })
    }
}

impl Embedder for Local {
    fn model(&self) -> &str {
        MODEL
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedError> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let mut vectors = inner
            .embed(texts, None)
            .map_err(|e| EmbedError::Model(e.to_string()))?;
        vectors.iter_mut().for_each(|v| normalize(v));
        Ok(vectors)
    }
}

/// Loads the model from `model_dir()`.
pub fn local() -> Result<Arc<dyn Embedder>, EmbedError> {
    Ok(Arc::new(Local::load(&model_dir())?))
}

/// One model per process, loaded on first use. A failed load is retried on
/// the next call.
pub fn shared() -> Result<Arc<dyn Embedder>, EmbedError> {
    static SHARED: OnceLock<Arc<dyn Embedder>> = OnceLock::new();
    static LOADING: Mutex<()> = Mutex::new(());
    if let Some(e) = SHARED.get() {
        return Ok(e.clone());
    }
    let _guard = LOADING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = SHARED.get() {
        return Ok(e.clone());
    }
    let e = local()?;
    Ok(SHARED.get_or_init(|| e).clone())
}

/// Deterministic vectors derived from each text's hash: equal texts embed
/// equally, different ones almost surely don't. For tests that need no model.
#[derive(Default, Clone, Copy)]
pub struct Fake;

impl Embedder for Fake {
    fn model(&self) -> &str {
        "fake"
    }

    fn embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>, EmbedError> {
        Ok(texts
            .iter()
            .map(|t| {
                let mut v: Vec<f32> = (0..DIMENSIONS)
                    .map(|i| {
                        let d = Sha256::digest(format!("{i}:{t}").as_bytes());
                        f32::from(d[0]) - 127.5
                    })
                    .collect();
                normalize(&mut v);
                v
            })
            .collect())
    }
}

fn normalize(v: &mut [f32]) {
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        v.iter_mut().for_each(|x| *x /= norm);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_hash_is_hex_sha256() {
        assert_eq!(
            text_hash("abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn fake_is_deterministic_and_unit_length() {
        let v = Fake.embed(&["a", "a", "b"]).unwrap();
        assert_eq!(v[0], v[1]);
        assert_ne!(v[0], v[2]);
        assert_eq!(v[0].len(), DIMENSIONS);
        let norm: f32 = v[0].iter().map(|x| x * x).sum();
        assert!((norm - 1.0).abs() < 1e-4);
    }

    #[test]
    fn a_missing_model_is_an_error_not_a_download() {
        let err = Local::load(Path::new("/nonexistent")).err().unwrap();
        assert!(matches!(err, EmbedError::ModelMissing { .. }));
    }
}
