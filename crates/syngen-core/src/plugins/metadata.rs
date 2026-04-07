//! Plugin metadata types for the plugin system.

use serde::{Deserialize, Serialize};

/// The kind of plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginKind {
    Generator,
    Exporter,
    Sink,
    Transform,
}

impl std::fmt::Display for PluginKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginKind::Generator => write!(f, "generator"),
            PluginKind::Exporter => write!(f, "exporter"),
            PluginKind::Sink => write!(f, "sink"),
            PluginKind::Transform => write!(f, "transform"),
        }
    }
}

/// Semantic version for a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PluginVersion {
    pub major: u32,
    pub minor: u32,
    pub patch: u32,
}

impl PluginVersion {
    pub fn new(major: u32, minor: u32, patch: u32) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }
}

impl std::fmt::Display for PluginVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

/// Metadata describing a plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginMetadata {
    /// Unique plugin name (e.g. "json", "csv", "mask").
    pub name: String,
    /// Plugin version.
    pub version: PluginVersion,
    /// What kind of plugin this is.
    pub kind: PluginKind,
    /// Human-readable description.
    pub description: String,
}

impl PluginMetadata {
    pub fn new(
        name: impl Into<String>,
        version: PluginVersion,
        kind: PluginKind,
        description: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            version,
            kind,
            description: description.into(),
        }
    }
}

impl std::fmt::Display for PluginMetadata {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} v{} ({}): {}",
            self.name, self.version, self.kind, self.description
        )
    }
}
