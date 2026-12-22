pub mod fabric;
pub mod merge;
pub mod mojang;

pub use fabric::{FabricLoaderEntry, FabricMetaClient, FabricProfileJson};
pub use merge::{MergedLibrary, MergedVersionProfile, merge_fabric_over_mojang};
pub use mojang::{
    ArgEntry, AssetIndexJson, AssetIndexRef, AssetObject, DownloadArtifact, Library,
    LibraryDownloads, MojangManifestClient, Rule, RuleOs, StringOrVec, VersionManifestV2,
    VersionMetadata, VersionSummary, evaluate_rules, is_version_in_supported_range,
};
