//! Resumable, verified model download with progress events for the UI.
use crate::models::{self, ModelInfo};
use anyhow::{anyhow, bail, Context, Result};
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

#[derive(Serialize, Clone)]
pub struct Progress {
    pub id: String,
    /// "downloading" | "verifying" | "done" | "error" | "cancelled"
    pub state: &'static str,
    pub downloaded: u64,
    pub total: u64,
    pub bytes_per_sec: u64,
    pub message: Option<String>,
}

struct Active {
    id: String,
    cancel: Arc<AtomicBool>,
}
static ACTIVE: Mutex<Option<Active>> = Mutex::new(None);

pub fn active_id() -> Option<String> {
    ACTIVE.lock().ok()?.as_ref().map(|a| a.id.clone())
}

pub fn cancel() {
    if let Some(a) = ACTIVE.lock().unwrap().as_ref() {
        a.cancel.store(true, Ordering::SeqCst);
    }
}

fn emit(app: &AppHandle, m: &ModelInfo, state: &'static str, downloaded: u64, bps: u64, message: Option<String>) {
    let _ = app.emit("model-progress", Progress { id: m.id.into(), state, downloaded, total: m.size, bytes_per_sec: bps, message });
}

/// Starts the download in the background; returns at once. Only one download runs at a time.
pub fn start(app: AppHandle, m: &'static ModelInfo) -> Result<()> {
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut a = ACTIVE.lock().unwrap();
        if a.is_some() {
            bail!("another download is already running");
        }
        *a = Some(Active { id: m.id.into(), cancel: cancel.clone() });
    }
    tauri::async_runtime::spawn(async move {
        let mut last_err = None;
        for attempt in 0..4u32 {
            match run(&app, m, &cancel).await {
                Ok(()) => { last_err = None; break; }
                Err(e) if cancel.load(Ordering::SeqCst) => { last_err = Some(e); break; }
                Err(e) if e.to_string().contains("checksum") => { last_err = Some(e); break; }
                Err(e) => {
                    log::warn!("model download attempt {attempt} failed: {e:#}");
                    last_err = Some(e);
                    tokio::time::sleep(Duration::from_secs(2 << attempt)).await;
                }
            }
        }
        match last_err {
            None => {
                emit(&app, m, "done", m.size, 0, None);
                // Load it now so the first real fix is not a 20 second cold start.
                use tauri::Manager;
                let settings = app.state::<Mutex<crate::settings::Settings>>().lock().ok().map(|s| s.clone());
                if let Some(settings) = settings {
                    let _ = crate::llm::fix(&settings, "Hello.", None).await;
                }
            }
            Some(_) if cancel.load(Ordering::SeqCst) => emit(&app, m, "cancelled", 0, 0, None),
            Some(e) => emit(&app, m, "error", 0, 0, Some(format!("{e:#}"))),
        }
        *ACTIVE.lock().unwrap() = None;
    });
    Ok(())
}

async fn run(app: &AppHandle, m: &ModelInfo, cancel: &AtomicBool) -> Result<()> {
    let dir = models::models_dir();
    tokio::fs::create_dir_all(&dir).await?;
    let final_path = models::path(m);
    if models::is_ready(m) {
        return Ok(());
    }
    let part = dir.join(format!("{}.part", m.file));
    let have = tokio::fs::metadata(&part).await.map(|x| x.len()).unwrap_or(0);
    let have = if have > m.size { 0 } else { have };

    let client = reqwest::Client::builder().connect_timeout(Duration::from_secs(20)).user_agent("gramdy").build()?;
    let mut req = client.get(m.url);
    if have > 0 {
        req = req.header("Range", format!("bytes={have}-"));
    }
    let resp = req.send().await.context("could not reach Hugging Face")?;
    let status = resp.status();
    let (mut file, mut done) = if status.as_u16() == 206 {
        (tokio::fs::OpenOptions::new().append(true).open(&part).await?, have)
    } else if status.is_success() {
        (tokio::fs::File::create(&part).await?, 0) // server ignored the range: start over
    } else {
        bail!("download failed: HTTP {status}");
    };

    let mut stream = resp.bytes_stream();
    let (mut window_start, mut window_bytes, mut bps) = (Instant::now(), 0u64, 0u64);
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(anyhow!("cancelled"));
        }
        let chunk = match tokio::time::timeout(Duration::from_secs(60), stream.next()).await {
            Err(_) => bail!("download stalled"),
            Ok(None) => break,
            Ok(Some(c)) => c.context("connection lost")?,
        };
        file.write_all(&chunk).await?;
        done += chunk.len() as u64;
        window_bytes += chunk.len() as u64;
        if window_start.elapsed() >= Duration::from_secs(3) {
            bps = window_bytes / window_start.elapsed().as_secs().max(1);
            window_start = Instant::now();
            window_bytes = 0;
        }
        if last_emit.elapsed() >= Duration::from_millis(250) {
            emit(app, m, "downloading", done, bps, None);
            last_emit = Instant::now();
        }
    }
    file.flush().await?;
    drop(file);
    if done != m.size {
        bail!("download ended early ({done} of {} bytes)", m.size);
    }

    emit(app, m, "verifying", done, 0, None);
    let part2 = part.clone();
    let hash = tauri::async_runtime::spawn_blocking(move || -> Result<String> {
        use std::io::Read;
        let mut f = std::fs::File::open(&part2)?;
        let mut h = Sha256::new();
        let mut buf = vec![0u8; 1 << 20];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 { break; }
            h.update(&buf[..n]);
        }
        Ok(format!("{:x}", h.finalize()))
    })
    .await??;
    if !hash.eq_ignore_ascii_case(m.sha256) {
        let _ = tokio::fs::remove_file(&part).await;
        bail!("checksum mismatch: the file is corrupt, please download it again");
    }
    tokio::fs::rename(&part, &final_path).await?;
    Ok(())
}

pub fn delete(m: &ModelInfo) {
    let _ = std::fs::remove_file(models::path(m));
    let _ = std::fs::remove_file(models::models_dir().join(format!("{}.part", m.file)));
}
