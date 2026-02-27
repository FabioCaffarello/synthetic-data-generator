//! Plugin adapter wrapper for the built-in data generator.

use async_trait::async_trait;
use futures::Stream;
use std::pin::Pin;
use std::sync::Arc;
use synthetic_data_core::domain::*;
use synthetic_data_core::plugins::{GeneratorPlugin, PluginKind, PluginMetadata, PluginVersion};
use synthetic_data_core::ports::DataGeneratorPort;
use synthetic_data_core::Result;

use super::DefaultDataGenerator;

/// Wraps `DefaultDataGenerator` as a `GeneratorPlugin`.
pub struct DefaultGeneratorPlugin {
    inner: Arc<DefaultDataGenerator>,
    metadata: PluginMetadata,
}

impl DefaultGeneratorPlugin {
    pub fn new(seed: Option<u64>) -> Self {
        Self {
            inner: Arc::new(DefaultDataGenerator::with_seed(seed)),
            metadata: PluginMetadata::new(
                "default",
                PluginVersion::new(0, 1, 0),
                PluginKind::Generator,
                "Default multi-type data generator",
            ),
        }
    }

    /// Access the inner generator.
    pub fn inner(&self) -> &Arc<DefaultDataGenerator> {
        &self.inner
    }
}

#[async_trait]
impl DataGeneratorPort for DefaultGeneratorPlugin {
    async fn generate_value(&self, field: &FieldDefinition) -> Result<DataValue> {
        self.inner.generate_value(field).await
    }

    async fn generate_values(
        &self,
        field: &FieldDefinition,
        count: usize,
    ) -> Result<Vec<DataValue>> {
        self.inner.generate_values(field, count).await
    }

    async fn generate_row(&self, schema: &DataSchema) -> Result<DataRow> {
        self.inner.generate_row(schema).await
    }

    async fn generate_rows(&self, schema: &DataSchema, count: usize) -> Result<Vec<DataRow>> {
        self.inner.generate_rows(schema, count).await
    }

    async fn generate_rows_stream(
        &self,
        schema: &DataSchema,
        count: usize,
        batch_size: usize,
    ) -> Result<Pin<Box<dyn Stream<Item = Result<Vec<DataRow>>> + Send>>> {
        self.inner
            .generate_rows_stream(schema, count, batch_size)
            .await
    }
}

#[async_trait]
impl GeneratorPlugin for DefaultGeneratorPlugin {
    fn metadata(&self) -> &PluginMetadata {
        &self.metadata
    }
}
