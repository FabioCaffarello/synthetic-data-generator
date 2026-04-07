//! Data generators - implementations of DataGeneratorPort
//!
//! Generators create synthetic data based on field definitions and schemas.

pub mod boolean;
pub mod correlation;
pub mod data_generator;
pub mod datetime;
pub mod distribution;
pub mod float;
pub mod integer;
pub mod plugin_adapters;
pub mod range;
pub mod reference;
pub mod string;
pub mod temporal;
pub mod uuid;

pub use boolean::BooleanGenerator;
pub use correlation::CorrelationEngine;
pub use data_generator::DefaultDataGenerator;
pub use datetime::DateTimeGenerator;
pub use distribution::DistributionSampler;
pub use float::FloatGenerator;
pub use integer::IntegerGenerator;
pub use reference::ReferenceResolver;
pub use string::StringGenerator;
pub use temporal::TemporalPatternGenerator;
pub use uuid::UuidGenerator;
