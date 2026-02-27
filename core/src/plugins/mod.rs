//! Plugin system for extensible generators, exporters, sinks, and transforms.
//!
//! Provides trait-based plugins with explicit registration. No `inventory` crate
//! (portability), no `libloading` (not needed yet). Plugin traits extend existing
//! port traits with metadata. A `PluginRegistry` replaces hardcoded factories.

pub mod metadata;
pub mod registry;
pub mod traits;
pub mod transform;

pub use metadata::{PluginKind, PluginMetadata, PluginVersion};
pub use registry::PluginRegistry;
pub use traits::{ExporterPlugin, GeneratorPlugin, SinkPlugin, TransformContext, TransformPlugin};
pub use transform::TransformPipeline;
