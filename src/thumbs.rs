//! Asynchronous image thumbnails (mod logos, screenshots, mod icons inside zips).
//!
//! Images are downloaded/decoded/downscaled on worker threads, cached on disk as small
//! PNGs, and uploaded as GPU textures on the UI thread. Textures that haven't been drawn
//! for a while are evicted so browsing thousands of mods keeps memory flat.

use crate::{instance, net, paths, util};
use crossbeam_channel::{Receiver, Sender};
use egui::{ColorImage, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::PathBuf;

const MAX_TEXTURES: usize = 200;

enum Slot {
    Loading,
    Ready(TextureHandle, f64),
    Failed,
}

struct Job {
    key: String,
    max_side: u32,
}

struct Done {
    key: String,
    image: Option<ColorImage>,
}

pub struct Thumbs {
    slots: HashMap<String, Slot>,
    tx: Sender<Job>,
    rx: Receiver<Done>,
}

impl Thumbs {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, job_rx) = crossbeam_channel::unbounded::<Job>();
        let (done_tx, rx) = crossbeam_channel::unbounded::<Done>();
        for _ in 0..6 {
            let job_rx = job_rx.clone();
            let done_tx = done_tx.clone();
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name("thumbs".into())
                .spawn(move || {
                    while let Ok(job) = job_rx.recv() {
                        let image = load(&job.key, job.max_side);
                        let _ = done_tx.send(Done { key: job.key, image });
                        ctx.request_repaint();
                    }
                })
                .expect("spawn thumbnail worker");
        }
        Thumbs { slots: HashMap::new(), tx, rx }
    }

    /// Call once per frame: uploads finished images and evicts stale textures.
    pub fn pump(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        while let Ok(done) = self.rx.try_recv() {
            let slot = match done.image {
                Some(img) => Slot::Ready(ctx.load_texture(&done.key, img, TextureOptions::LINEAR), now),
                None => Slot::Failed,
            };
            self.slots.insert(done.key, slot);
        }
        let ready = self.slots.values().filter(|s| matches!(s, Slot::Ready(..))).count();
        if ready > MAX_TEXTURES {
            let mut ages: Vec<(String, f64)> = self
                .slots
                .iter()
                .filter_map(|(k, s)| match s {
                    Slot::Ready(_, t) => Some((k.clone(), *t)),
                    _ => None,
                })
                .collect();
            ages.sort_by(|a, b| a.1.total_cmp(&b.1));
            for (k, _) in ages.into_iter().take(ready - MAX_TEXTURES * 3 / 4) {
                self.slots.remove(&k);
            }
        }
    }

    /// Returns the texture for `key` if loaded; starts loading it otherwise.
    /// `key` is an http(s) URL, `file://path` or `zip://path!entry`.
    pub fn get(&mut self, ctx: &egui::Context, key: &str, max_side: u32) -> Option<TextureHandle> {
        if key.is_empty() {
            return None;
        }
        let full_key = format!("{key}#{max_side}");
        match self.slots.get_mut(&full_key) {
            Some(Slot::Ready(tex, t)) => {
                *t = ctx.input(|i| i.time);
                Some(tex.clone())
            }
            Some(Slot::Loading) | Some(Slot::Failed) => None,
            None => {
                self.slots.insert(full_key.clone(), Slot::Loading);
                let _ = self.tx.send(Job { key: full_key, max_side });
                None
            }
        }
    }
}

fn cache_path(key: &str) -> PathBuf {
    paths::thumbs_dir().join(format!("{:016x}.png", util::stable_hash(key)))
}

fn load(full_key: &str, max_side: u32) -> Option<ColorImage> {
    let (src, _) = full_key.rsplit_once('#')?;
    let is_remote = src.starts_with("http://") || src.starts_with("https://");
    let cache = cache_path(full_key);
    if is_remote {
        if let Ok(bytes) = std::fs::read(&cache) {
            if let Some((img, _)) = decode(&bytes, max_side) {
                return Some(img);
            }
        }
    }
    let bytes = if is_remote {
        net::get_bytes(src, 32 * 1024 * 1024).ok()?
    } else if let Some(rest) = src.strip_prefix("zip://") {
        let (zip_path, entry) = rest.rsplit_once('!')?;
        instance::read_zip_entry(std::path::Path::new(zip_path), entry)?
    } else if let Some(p) = src.strip_prefix("file://") {
        std::fs::read(p).ok()?
    } else {
        return None;
    };
    let (img, rgba) = decode(&bytes, max_side)?;
    if is_remote {
        // Cache the small version so the next start doesn't re-download big logos.
        let _ = rgba.save_with_format(&cache, image::ImageFormat::Png);
    }
    Some(img)
}

fn decode(bytes: &[u8], max_side: u32) -> Option<(ColorImage, image::RgbaImage)> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > max_side || img.height() > max_side {
        img.resize(max_side, max_side, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some((ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()), rgba))
}
