use std::collections::{BTreeMap, HashMap, VecDeque};

use launcher_core::client_manifest::ManifestFile;
use serde::Deserialize;

const MODRINTH_API_BASE: &str = "https://api.modrinth.com/v2";

/// Core optimization stack default untuk AMD Ryzen 3 5300U / Vega 6.
/// Catatan: menggunakan `modernfix-mvus` karena `modernfix` resmi belum menyediakan build 1.21.11–26.3.
pub const CORE_MOD_SLUGS: &[(&str, &str)] = &[
    ("sodium", "core-perf"),
    ("immediatelyfast", "core-perf"),
    ("lithium", "core-perf"),
    ("ferrite-core", "core-memory"),
    ("modernfix-mvus", "core-memory"),
    ("entityculling", "core-culling"),
    ("moreculling", "core-culling"),
    ("dynamic-fps", "core-power"),
    ("sodium-extra", "core-perf"),
];

/// Mod opsional yang tidak aktif default di Ryzen 3 5300U / Vega 6.
pub const OPT_IN_MOD_SLUGS: &[(&str, &str)] = &[
    ("iris", "opt-in-shader"),
    ("c2me-fabric", "opt-in-chunkgen"),
];

#[derive(Debug, Clone, Deserialize)]
struct ModrinthProject {
    id: String,
    slug: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthVersion {
    version_number: String,
    version_type: String,
    files: Vec<ModrinthFile>,
    #[serde(default)]
    dependencies: Vec<ModrinthDependency>,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthFile {
    hashes: ModrinthHashes,
    url: String,
    filename: String,
    primary: bool,
    size: u64,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthHashes {
    sha512: String,
}

#[derive(Debug, Clone, Deserialize)]
struct ModrinthDependency {
    project_id: Option<String>,
    dependency_type: String,
}

struct PendingMod {
    id_or_slug: String,
    category: String,
    required: bool,
    allow_alpha: bool,
}

#[derive(Clone)]
pub struct ModrinthResolver {
    http: reqwest::Client,
    project_cache: std::sync::Arc<tokio::sync::Mutex<HashMap<String, ModrinthProject>>>,
}

impl ModrinthResolver {
    pub fn new(http: reqwest::Client) -> Self {
        Self {
            http,
            project_cache: std::sync::Arc::new(tokio::sync::Mutex::new(HashMap::new())),
        }
    }

    /// Menyelesaikan seluruh core stack + transitive required dependencies (mis. `fabric-api`, `cloth-config`)
    /// + opt-in mods untuk satu versi Minecraft Fabric.
    pub async fn resolve_stack_for_version(&self, mc_version: &str) -> Result<Vec<ManifestFile>, String> {
        let mut queue: VecDeque<PendingMod> = VecDeque::new();
        for &(slug, cat) in CORE_MOD_SLUGS {
            queue.push_back(PendingMod {
                id_or_slug: slug.to_string(),
                category: cat.to_string(),
                required: true,
                allow_alpha: false,
            });
        }
        for &(slug, cat) in OPT_IN_MOD_SLUGS {
            queue.push_back(PendingMod {
                id_or_slug: slug.to_string(),
                category: cat.to_string(),
                required: false,
                // Semua build C2ME di 1.21.11–26.3 saat ini masih berlabel alpha
                allow_alpha: slug == "c2me-fabric",
            });
        }

        let mut resolved: BTreeMap<String, ManifestFile> = BTreeMap::new();
        let mut seen_project_ids: HashMap<String, bool> = HashMap::new();

        while let Some(item) = queue.pop_front() {
            let project = self.fetch_project(&item.id_or_slug).await?;
            if let Some(prev_required) = seen_project_ids.get_mut(&project.id) {
                // Jika awalnya opt-in lalu dibutuhkan mod core, promosikan menjadi required
                if item.required && !*prev_required {
                    *prev_required = true;
                    if let Some(existing) = resolved.get_mut(&project.slug) {
                        existing.required = true;
                    }
                }
                continue;
            }
            seen_project_ids.insert(project.id.clone(), item.required);

            let Some(ver) = self
                .fetch_best_version(&project.id, mc_version, item.allow_alpha)
                .await?
            else {
                if item.required {
                    return Err(format!(
                        "mod wajib '{}' tidak memiliki build Fabric untuk Minecraft {mc_version}",
                        project.slug
                    ));
                }
                tracing::warn!(
                    slug = %project.slug,
                    mc_version,
                    "mod opt-in tidak tersedia pada versi ini, dilewati"
                );
                continue;
            };

            let primary = ver
                .files
                .iter()
                .find(|f| f.primary)
                .or_else(|| ver.files.first())
                .ok_or_else(|| format!("versi {} milik {} tidak memiliki file", ver.version_number, project.slug))?;

            resolved.insert(
                project.slug.clone(),
                ManifestFile {
                    id: project.slug.clone(),
                    path: format!("mods/{}", primary.filename),
                    url: primary.url.clone(),
                    sha512: primary.hashes.sha512.clone(),
                    size: primary.size,
                    category: item.category.clone(),
                    required: item.required,
                    version: Some(ver.version_number.clone()),
                },
            );

            // Hanya ikuti transitive required deps dari mod required agar opt-in tidak memaksa dep ke core
            if item.required {
                for dep in ver.dependencies {
                    if dep.dependency_type == "required"
                        && let Some(dep_pid) = dep.project_id
                        && !seen_project_ids.contains_key(&dep_pid)
                    {
                        queue.push_back(PendingMod {
                            id_or_slug: dep_pid,
                            category: "core-dep".to_string(),
                            required: true,
                            allow_alpha: false,
                        });
                    }
                }
            }
        }

        Ok(resolved.into_values().collect())
    }

    async fn fetch_project(&self, id_or_slug: &str) -> Result<ModrinthProject, String> {
        if let Some(cached) = self.project_cache.lock().await.get(id_or_slug) {
            return Ok(cached.clone());
        }

        let url = format!("{MODRINTH_API_BASE}/project/{id_or_slug}");
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Modrinth GET {url} gagal: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Modrinth project '{id_or_slug}' HTTP {status}: {body}"));
        }
        let project: ModrinthProject = resp
            .json()
            .await
            .map_err(|e| format!("parse project '{id_or_slug}': {e}"))?;

        let mut cache = self.project_cache.lock().await;
        cache.insert(project.id.clone(), project.clone());
        cache.insert(project.slug.clone(), project.clone());
        Ok(project)
    }

    async fn fetch_best_version(
        &self,
        project_id: &str,
        mc_version: &str,
        allow_alpha: bool,
    ) -> Result<Option<ModrinthVersion>, String> {
        let game_versions = format!("[\"{mc_version}\"]");
        let loaders = "[\"fabric\"]";
        let resp = self
            .http
            .get(format!("{MODRINTH_API_BASE}/project/{project_id}/version"))
            .query(&[("game_versions", game_versions.as_str()), ("loaders", loaders)])
            .send()
            .await
            .map_err(|e| format!("Modrinth versions {project_id} gagal: {e}"))?;
        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(format!("Modrinth versions '{project_id}' HTTP {status}: {body}"));
        }

        let versions: Vec<ModrinthVersion> = resp
            .json()
            .await
            .map_err(|e| format!("parse versions '{project_id}': {e}"))?;

        Ok(pick_preferred_version(&versions, allow_alpha).cloned())
    }
}

fn pick_preferred_version(versions: &[ModrinthVersion], allow_alpha: bool) -> Option<&ModrinthVersion> {
    versions
        .iter()
        .find(|v| v.version_type == "release")
        .or_else(|| versions.iter().find(|v| v.version_type == "beta"))
        .or_else(|| if allow_alpha { versions.first() } else { None })
        .or_else(|| versions.first())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_release_over_beta_and_alpha() {
        let sample = vec![
            ModrinthVersion {
                version_number: "2.0-alpha".to_string(),
                version_type: "alpha".to_string(),
                files: vec![],
                dependencies: vec![],
            },
            ModrinthVersion {
                version_number: "1.5-beta".to_string(),
                version_type: "beta".to_string(),
                files: vec![],
                dependencies: vec![],
            },
            ModrinthVersion {
                version_number: "1.4".to_string(),
                version_type: "release".to_string(),
                files: vec![],
                dependencies: vec![],
            },
        ];

        assert_eq!(pick_preferred_version(&sample, false).unwrap().version_number, "1.4");
    }
}
