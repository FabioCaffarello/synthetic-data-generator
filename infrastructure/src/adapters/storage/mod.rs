//! Object storage adapters
//!
//! Provides concrete implementations of `ObjectStoragePort` for:
//! - Local filesystem (`file://` or relative paths)
//! - S3/MinIO (`s3://bucket/key`)
//!
//! The `StorageRouter` dispatches to the correct backend based on URI scheme.
//! The `StorageBackedExporter` decorates any `DataExporterPort` to support
//! remote destinations without changing exporter internals.

pub mod exporter;
pub mod local;
pub mod router;
pub mod s3;

pub use exporter::StorageBackedExporter;
pub use local::LocalFileStorage;
pub use router::StorageRouter;
pub use s3::S3ObjectStorage;
