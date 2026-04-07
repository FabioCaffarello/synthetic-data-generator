//! Domain layer - Business logic and entities
//!
//! Contains the core business logic, entities, value objects,
//! and domain services for the synthetic data generation domain.

pub mod distributions;
pub mod entities;
pub mod schema_dag;
pub mod services;
pub mod value_objects;

// Re-export main domain types
pub use distributions::*;
pub use entities::*;
pub use schema_dag::SchemaDAG;
pub use services::*;
pub use value_objects::*;

// Re-export builders
pub use entities::builders::{DataSchemaBuilder, FieldDefinitionBuilder};
