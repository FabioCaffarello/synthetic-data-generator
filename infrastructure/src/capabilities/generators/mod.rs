//! Data generators - implementations of DataGeneratorPort
//!
//! Generators create synthetic data based on field definitions and schemas.

pub mod data_generator;
pub mod string;
pub mod integer;
pub mod float;
pub mod boolean;
pub mod datetime;
pub mod uuid;
pub mod distribution;
pub mod correlation;
pub mod temporal;
pub mod reference;

pub use data_generator::DefaultDataGenerator;
pub use string::StringGenerator;
pub use integer::IntegerGenerator;
pub use float::FloatGenerator;
pub use boolean::BooleanGenerator;
pub use datetime::DateTimeGenerator;
pub use uuid::UuidGenerator;
pub use distribution::DistributionSampler;
pub use correlation::CorrelationEngine;
pub use temporal::TemporalPatternGenerator;
pub use reference::ReferenceResolver;
