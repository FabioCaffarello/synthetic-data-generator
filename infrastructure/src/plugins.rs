//! Built-in plugin registration.
//!
//! Registers all built-in exporters, generators, and transforms as plugins.

use std::sync::Arc;
use synthetic_data_core::plugins::PluginRegistry;
use synthetic_data_core::Result;

use crate::capabilities::exporters::plugin_adapters::{
    AvroExporterPlugin, CsvExporterPlugin, JsonExporterPlugin, ParquetExporterPlugin,
};
use crate::capabilities::generators::plugin_adapters::DefaultGeneratorPlugin;
use crate::capabilities::transforms::{FilterTransform, MaskTransform};

/// Register all built-in plugins into the given registry.
pub fn register_builtin_plugins(registry: &mut PluginRegistry, seed: Option<u64>) -> Result<()> {
    // Exporters
    registry.register_exporter(Arc::new(JsonExporterPlugin::new(true)))?;
    registry.register_exporter(Arc::new(CsvExporterPlugin::new(None, Some(true))))?;
    registry.register_exporter(Arc::new(ParquetExporterPlugin::new()))?;
    registry.register_exporter(Arc::new(AvroExporterPlugin::new()))?;

    // Generators
    registry.register_generator(Arc::new(DefaultGeneratorPlugin::new(seed)))?;

    // Transforms
    registry.register_transform(Arc::new(MaskTransform::new(None)))?;
    registry.register_transform(Arc::new(FilterTransform::new("true=true".to_string())?))?;

    Ok(())
}
