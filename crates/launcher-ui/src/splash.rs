use std::collections::HashMap;
use std::path::PathBuf;

use iced::widget::image;
use launcher_platform::paths::MossPaths;

/// Cache ringan untuk splash picture per versi (`assets/splashes/<ver>.jpg|jpeg|png|webp`).
/// Dimuat di `boot()` / `update()` sehingga `view(&self)` murni read-only & bebas mutasi.
#[derive(Default)]
pub struct SplashCache {
    handles: HashMap<String, Option<image::Handle>>,
    search_dirs: Vec<PathBuf>,
}

impl SplashCache {
    pub fn new(paths: &MossPaths) -> Self {
        let mut search_dirs = vec![paths.root().join("assets").join("splashes")];
        if let Ok(cwd) = std::env::current_dir() {
            search_dirs.push(cwd.join("assets").join("splashes"));
        }
        Self {
            handles: HashMap::new(),
            search_dirs,
        }
    }

    pub fn ensure_loaded(&mut self, mc_version: &str) {
        if self.handles.contains_key(mc_version) {
            return;
        }
        let loaded = self.find_splash_file(mc_version).map(image::Handle::from_path);
        self.handles.insert(mc_version.to_string(), loaded);
    }

    pub fn get(&self, mc_version: &str) -> Option<image::Handle> {
        self.handles.get(mc_version).and_then(Clone::clone)
    }

    fn find_splash_file(&self, mc_version: &str) -> Option<PathBuf> {
        for dir in &self.search_dirs {
            for ext in ["jpg", "jpeg", "png", "webp"] {
                let candidate = dir.join(format!("{mc_version}.{ext}"));
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }
}
