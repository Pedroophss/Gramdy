//! Runs the grammar model inside the app with llama.cpp (Vulkan GPU, CPU fallback).
use crate::models::ModelInfo;
use anyhow::{anyhow, bail, Context, Result};
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use llama_cpp_2::sampling::LlamaSampler;
use llama_cpp_2::{list_llama_ggml_backend_devices, LlamaBackendDeviceType};
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::Mutex;

struct Loaded {
    file: String,
    gpu: bool,
    model: LlamaModel,
}
struct Engine {
    backend: LlamaBackend,
    loaded: Option<Loaded>,
}
static ENGINE: Mutex<Option<Engine>> = Mutex::new(None);

/// The dedicated GPU if there is one (a laptop also lists its integrated GPU, which is slower).
fn best_gpu() -> Option<usize> {
    let devs = list_llama_ggml_backend_devices();
    devs.iter()
        .filter(|d| d.device_type == LlamaBackendDeviceType::Gpu)
        .max_by_key(|d| d.memory_total)
        .or_else(|| devs.iter().find(|d| d.device_type == LlamaBackendDeviceType::IntegratedGpu))
        .map(|d| d.index)
}

fn load(backend: &LlamaBackend, path: &Path, gpu: bool) -> Result<LlamaModel> {
    if gpu {
        if let Some(i) = best_gpu() {
            let params = LlamaModelParams::default().with_n_gpu_layers(999).with_devices(&[i]).map_err(|e| anyhow!("{e}"))?;
            match LlamaModel::load_from_file(backend, path, &params) {
                Ok(m) => return Ok(m),
                Err(e) => log::warn!("GPU load failed ({e}); using the CPU"),
            }
        }
    }
    let params = LlamaModelParams::default().with_n_gpu_layers(0);
    LlamaModel::load_from_file(backend, path, &params).map_err(|e| anyhow!("could not load the model: {e}"))
}

fn chatml(messages: &[(String, String)], info: &ModelInfo) -> String {
    let mut p = String::new();
    for (role, content) in messages {
        p.push_str(&format!("<|im_start|>{role}\n{content}<|im_end|>\n"));
    }
    p.push_str("<|im_start|>assistant\n");
    if info.thinking_model {
        p.push_str("<think>\n\n</think>\n\n");
    }
    p
}

/// Blocking: loads the model if needed, then greedy-decodes the reply to `messages`.
pub fn generate(path: &Path, info: &ModelInfo, gpu: bool, messages: &[(String, String)], max_new: usize) -> Result<String> {
    let mut guard = ENGINE.lock().map_err(|_| anyhow!("engine lock poisoned"))?;
    if guard.is_none() {
        let mut backend = LlamaBackend::init().map_err(|e| anyhow!("{e}"))?;
        backend.void_logs();
        *guard = Some(Engine { backend, loaded: None });
    }
    let eng = guard.as_mut().unwrap();
    let want = path.to_string_lossy().to_string();
    if eng.loaded.as_ref().map(|l| l.file != want || l.gpu != gpu).unwrap_or(true) {
        eng.loaded = None; // free the old model first
        let model = load(&eng.backend, path, gpu)?;
        eng.loaded = Some(Loaded { file: want, gpu, model });
    }
    let model = &eng.loaded.as_ref().unwrap().model;

    let prompt = chatml(messages, info);
    let vocab = model.vocab();
    let tokens = vocab.tokenize(prompt.as_bytes(), false, true);
    if tokens.is_empty() {
        bail!("empty prompt");
    }
    let n_ctx = (tokens.len() + max_new + 16).clamp(256, 8192) as u32;
    let ctx_params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(n_ctx))
        .with_n_batch(n_ctx);
    let mut ctx = model.new_context(&eng.backend, ctx_params).context("could not create the model context")?;

    let mut batch = LlamaBatch::new(n_ctx as usize, 1);
    let last = tokens.len() - 1;
    for (i, t) in tokens.iter().enumerate() {
        batch.add(*t, i as i32, &[0], i == last).map_err(|e| anyhow!("{e}"))?;
    }
    ctx.decode(&mut batch).map_err(|e| anyhow!("decode failed: {e}"))?;

    let mut sampler = LlamaSampler::greedy();
    let mut out: Vec<u8> = Vec::new();
    let mut pos = tokens.len() as i32;
    for _ in 0..max_new {
        let tok = sampler.sample(&ctx, -1);
        if vocab.is_eog(tok) {
            break;
        }
        out.extend(vocab.token_to_piece(tok, false, None));
        batch.clear();
        batch.add(tok, pos, &[0], true).map_err(|e| anyhow!("{e}"))?;
        pos += 1;
        ctx.decode(&mut batch).map_err(|e| anyhow!("decode failed: {e}"))?;
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}
