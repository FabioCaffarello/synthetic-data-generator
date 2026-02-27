//! Plugin registry — central registry for all plugin types.
//!
//! Uses generic registration methods that store both the plugin `Arc` and the
//! corresponding port `Arc` from the same allocation. This handles trait upcasting
//! on stable Rust (MSRV 1.75) without requiring `trait_upcasting`.

use crate::plugins::metadata::{PluginKind, PluginMetadata};
use crate::plugins::traits::{ExporterPlugin, GeneratorPlugin, SinkPlugin, TransformPlugin};
use crate::ports::{DataExporterPort, DataGeneratorPort, StreamingSinkPort};
use crate::{CoreError, Result};
use std::collections::HashMap;
use std::sync::Arc;

/// Entry for a registered exporter plugin.
struct ExporterEntry {
    plugin: Arc<dyn ExporterPlugin>,
    port: Arc<dyn DataExporterPort>,
}

/// Entry for a registered generator plugin.
struct GeneratorEntry {
    plugin: Arc<dyn GeneratorPlugin>,
    port: Arc<dyn DataGeneratorPort>,
}

/// Entry for a registered sink plugin.
struct SinkEntry {
    plugin: Arc<dyn SinkPlugin>,
    port: Arc<dyn StreamingSinkPort>,
}

/// Central registry for all plugin types.
///
/// Plugins are registered by name. Duplicate names within the same kind are rejected.
pub struct PluginRegistry {
    exporters: HashMap<String, ExporterEntry>,
    generators: HashMap<String, GeneratorEntry>,
    sinks: HashMap<String, SinkEntry>,
    transforms: HashMap<String, Arc<dyn TransformPlugin>>,
}

impl PluginRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            exporters: HashMap::new(),
            generators: HashMap::new(),
            sinks: HashMap::new(),
            transforms: HashMap::new(),
        }
    }

    /// Register an exporter plugin.
    ///
    /// The `Arc<T>` is stored as both `Arc<dyn ExporterPlugin>` and `Arc<dyn DataExporterPort>`
    /// from the same allocation, solving trait upcasting on stable Rust.
    pub fn register_exporter<T: ExporterPlugin + 'static>(&mut self, plugin: Arc<T>) -> Result<()> {
        let name = plugin.metadata().name.clone();
        if self.exporters.contains_key(&name) {
            return Err(CoreError::Plugin {
                message: format!("Exporter plugin '{}' is already registered", name),
            });
        }
        let port: Arc<dyn DataExporterPort> = plugin.clone();
        let plugin: Arc<dyn ExporterPlugin> = plugin;
        self.exporters.insert(name, ExporterEntry { plugin, port });
        Ok(())
    }

    /// Register a generator plugin.
    pub fn register_generator<T: GeneratorPlugin + 'static>(
        &mut self,
        plugin: Arc<T>,
    ) -> Result<()> {
        let name = plugin.metadata().name.clone();
        if self.generators.contains_key(&name) {
            return Err(CoreError::Plugin {
                message: format!("Generator plugin '{}' is already registered", name),
            });
        }
        let port: Arc<dyn DataGeneratorPort> = plugin.clone();
        let plugin: Arc<dyn GeneratorPlugin> = plugin;
        self.generators
            .insert(name, GeneratorEntry { plugin, port });
        Ok(())
    }

    /// Register a sink plugin.
    pub fn register_sink<T: SinkPlugin + 'static>(&mut self, plugin: Arc<T>) -> Result<()> {
        let name = plugin.metadata().name.clone();
        if self.sinks.contains_key(&name) {
            return Err(CoreError::Plugin {
                message: format!("Sink plugin '{}' is already registered", name),
            });
        }
        let port: Arc<dyn StreamingSinkPort> = plugin.clone();
        let plugin: Arc<dyn SinkPlugin> = plugin;
        self.sinks.insert(name, SinkEntry { plugin, port });
        Ok(())
    }

    /// Register a transform plugin.
    pub fn register_transform(&mut self, plugin: Arc<dyn TransformPlugin>) -> Result<()> {
        let name = plugin.metadata().name.clone();
        if self.transforms.contains_key(&name) {
            return Err(CoreError::Plugin {
                message: format!("Transform plugin '{}' is already registered", name),
            });
        }
        self.transforms.insert(name, plugin);
        Ok(())
    }

    /// Look up an exporter by format name, returning the port trait object.
    pub fn get_exporter(&self, name: &str) -> Option<&Arc<dyn DataExporterPort>> {
        self.exporters.get(name).map(|e| &e.port)
    }

    /// Look up an exporter plugin by format name.
    pub fn get_exporter_plugin(&self, name: &str) -> Option<&Arc<dyn ExporterPlugin>> {
        self.exporters.get(name).map(|e| &e.plugin)
    }

    /// Look up a generator by name, returning the port trait object.
    pub fn get_generator(&self, name: &str) -> Option<&Arc<dyn DataGeneratorPort>> {
        self.generators.get(name).map(|e| &e.port)
    }

    /// Look up a generator plugin by name.
    pub fn get_generator_plugin(&self, name: &str) -> Option<&Arc<dyn GeneratorPlugin>> {
        self.generators.get(name).map(|e| &e.plugin)
    }

    /// Look up a sink by name, returning the port trait object.
    pub fn get_sink(&self, name: &str) -> Option<&Arc<dyn StreamingSinkPort>> {
        self.sinks.get(name).map(|e| &e.port)
    }

    /// Look up a sink plugin by name.
    pub fn get_sink_plugin(&self, name: &str) -> Option<&Arc<dyn SinkPlugin>> {
        self.sinks.get(name).map(|e| &e.plugin)
    }

    /// Look up a transform by name.
    pub fn get_transform(&self, name: &str) -> Option<&Arc<dyn TransformPlugin>> {
        self.transforms.get(name)
    }

    /// List all registered plugin names and their metadata.
    pub fn list_all(&self) -> Vec<PluginMetadata> {
        let mut all = Vec::new();
        for entry in self.exporters.values() {
            all.push(entry.plugin.metadata().clone());
        }
        for entry in self.generators.values() {
            all.push(entry.plugin.metadata().clone());
        }
        for entry in self.sinks.values() {
            all.push(entry.plugin.metadata().clone());
        }
        for t in self.transforms.values() {
            all.push(t.metadata().clone());
        }
        all
    }

    /// List registered exporter format names.
    pub fn list_exporter_names(&self) -> Vec<&str> {
        self.exporters.keys().map(|s| s.as_str()).collect()
    }

    /// List registered generator names.
    pub fn list_generator_names(&self) -> Vec<&str> {
        self.generators.keys().map(|s| s.as_str()).collect()
    }

    /// List registered sink names.
    pub fn list_sink_names(&self) -> Vec<&str> {
        self.sinks.keys().map(|s| s.as_str()).collect()
    }

    /// List registered transform names.
    pub fn list_transform_names(&self) -> Vec<&str> {
        self.transforms.keys().map(|s| s.as_str()).collect()
    }

    /// Check whether an exporter is registered for the given format.
    pub fn has_exporter(&self, name: &str) -> bool {
        self.exporters.contains_key(name)
    }

    /// Check whether a generator is registered.
    pub fn has_generator(&self, name: &str) -> bool {
        self.generators.contains_key(name)
    }

    /// Total number of registered plugins across all kinds.
    pub fn plugin_count(&self) -> usize {
        self.exporters.len() + self.generators.len() + self.sinks.len() + self.transforms.len()
    }

    /// Count plugins by kind.
    pub fn count_by_kind(&self, kind: PluginKind) -> usize {
        match kind {
            PluginKind::Exporter => self.exporters.len(),
            PluginKind::Generator => self.generators.len(),
            PluginKind::Sink => self.sinks.len(),
            PluginKind::Transform => self.transforms.len(),
        }
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for PluginRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginRegistry")
            .field("exporters", &self.exporters.keys().collect::<Vec<_>>())
            .field("generators", &self.generators.keys().collect::<Vec<_>>())
            .field("sinks", &self.sinks.keys().collect::<Vec<_>>())
            .field("transforms", &self.transforms.keys().collect::<Vec<_>>())
            .finish()
    }
}
