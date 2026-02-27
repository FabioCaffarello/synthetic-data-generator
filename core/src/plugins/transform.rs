//! Transform pipeline — ordered chain of transform plugins.

use crate::domain::DataRow;
use crate::plugins::traits::{TransformContext, TransformPlugin};
use crate::Result;
use std::sync::Arc;

/// An ordered pipeline of transform plugins applied between generation and export.
///
/// Short-circuits: if all rows are filtered out by an early transform,
/// remaining transforms are skipped.
pub struct TransformPipeline {
    transforms: Vec<Arc<dyn TransformPlugin>>,
}

impl TransformPipeline {
    /// Create an empty pipeline (no-op).
    pub fn new() -> Self {
        Self {
            transforms: Vec::new(),
        }
    }

    /// Add a transform to the end of the pipeline.
    pub fn add(&mut self, transform: Arc<dyn TransformPlugin>) {
        self.transforms.push(transform);
    }

    /// Number of transforms in the pipeline.
    pub fn len(&self) -> usize {
        self.transforms.len()
    }

    /// Whether the pipeline is empty.
    pub fn is_empty(&self) -> bool {
        self.transforms.is_empty()
    }

    /// Apply all transforms to a batch of rows.
    ///
    /// Short-circuits if all rows are filtered out by an early transform.
    pub fn apply_batch(
        &self,
        mut rows: Vec<DataRow>,
        ctx: &TransformContext,
    ) -> Result<Vec<DataRow>> {
        for transform in &self.transforms {
            if rows.is_empty() {
                break;
            }
            rows = transform.transform_batch(rows, ctx)?;
        }
        Ok(rows)
    }
}

impl Default for TransformPipeline {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for TransformPipeline {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransformPipeline")
            .field(
                "transforms",
                &self
                    .transforms
                    .iter()
                    .map(|t| t.metadata().name.clone())
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}
