//! Init command - Create YAML configuration template

use clap::Parser;
use std::fs;
use std::path::PathBuf;

/// Initialize a new YAML configuration file
#[derive(Parser, Debug)]
pub struct InitCommand {
    /// Output path for configuration file
    #[arg(short, long, default_value = "config.yaml")]
    pub output: PathBuf,

    /// Template to use (e-commerce, iot, financial, etc.)
    #[arg(short, long)]
    pub template: Option<String>,

    /// Interactive mode - create config step by step
    #[arg(short, long)]
    pub interactive: bool,
}

impl InitCommand {
    /// Execute the init command
    pub fn execute(&self) -> anyhow::Result<()> {
        if self.interactive {
            println!("📋 Interactive mode not yet implemented");
            println!("   Creating basic template instead...");
        }

        let template_content = if let Some(template) = &self.template {
            get_template(template)?
        } else {
            get_basic_template()
        };

        // Check if file already exists
        if self.output.exists() {
            return Err(anyhow::anyhow!(
                "File already exists: {}",
                self.output.display()
            ));
        }

        // Write template to file
        fs::write(&self.output, template_content)?;

        println!(
            "✅ Created configuration template: {}",
            self.output.display()
        );
        println!("   Edit this file to customize your data generation settings");

        Ok(())
    }
}

/// Get template content by name
fn get_template(name: &str) -> anyhow::Result<String> {
    match name {
        "e-commerce" => Ok(get_ecommerce_template()),
        "iot" => Ok(get_iot_template()),
        "financial" => Ok(get_financial_template()),
        _ => Err(anyhow::anyhow!(
            "Unknown template: {}. Available: e-commerce, iot, financial",
            name
        )),
    }
}

/// Basic template
fn get_basic_template() -> String {
    r#"version: "1.0"
metadata:
  name: "my-dataset"
  description: "Synthetic dataset configuration"
  author: "Data Engineer"

generation:
  seed: 42
  row_count: 1000
  batch_size: 1000
  parallelism:
    enabled: true
    threads: 4
  memory:
    max_bytes: 1073741824  # 1GB
    strategy: "in-memory"

schemas:
  - name: "users"
    version: "1.0"
    fields:
      - name: "id"
        type: "uuid"
        required: true
        constraints:
          - "unique"
      - name: "name"
        type: "string"
        required: true
      - name: "email"
        type: "string"
        pattern: "email"
        required: true

export:
  format: "parquet"
  output:
    path: "./output/{schema_name}/"
    compression: "snappy"
  json_schema:
    enabled: true
    output_path: "./schemas/{schema_name}.json"
    version: "draft-07"

validation:
  enabled: true
  quality_thresholds:
    min_score: 0.95
    max_null_percentage: 0.05
"#
    .to_string()
}

/// E-commerce template
fn get_ecommerce_template() -> String {
    r#"version: "1.0"
metadata:
  name: "e-commerce-dataset"
  description: "E-commerce synthetic data (users, products, orders)"
  tags: ["e-commerce", "transactions"]

generation:
  seed: 42
  row_count: 100000
  batch_size: 10000

schemas:
  - name: "users"
    version: "1.0"
    fields:
      - name: "user_id"
        type: "uuid"
        required: true
        constraints: ["unique"]
      - name: "email"
        type: "string"
        pattern: "email"
        required: true
        constraints: ["unique"]
      - name: "created_at"
        type: "datetime"
        range:
          start: "2020-01-01T00:00:00Z"
          end: "2024-12-31T23:59:59Z"
  
  - name: "products"
    version: "1.0"
    fields:
      - name: "product_id"
        type: "uuid"
        required: true
        constraints: ["unique"]
      - name: "name"
        type: "string"
        required: true
      - name: "price"
        type: "float"
        distribution:
          type: "lognormal"
          mean: 50.0
          std_dev: 25.0
  
  - name: "orders"
    version: "1.0"
    dependencies:
      - schema: "users"
        relationship: "foreign_key"
        field: "user_id"
    fields:
      - name: "order_id"
        type: "uuid"
        required: true
      - name: "user_id"
        type: "reference"
        reference:
          schema: "users"
          field: "user_id"
      - name: "total_amount"
        type: "float"
        distribution:
          type: "lognormal"
          mean: 100.0
          std_dev: 50.0

export:
  format: "parquet"
  output:
    path: "s3://motiflow-data/e-commerce/{schema_name}/"
    partition_by: ["created_at"]
    compression: "snappy"
  json_schema:
    enabled: true
    output_path: "s3://motiflow-data/schemas/{schema_name}.json"

validation:
  enabled: true
  quality_thresholds:
    min_score: 0.95
"#
    .to_string()
}

/// IoT template
fn get_iot_template() -> String {
    r#"version: "1.0"
metadata:
  name: "iot-dataset"
  description: "IoT sensor data"
  tags: ["iot", "sensors"]

generation:
  seed: 42
  row_count: 1000000
  streaming: true
  rate: 1000

schemas:
  - name: "sensor_readings"
    version: "1.0"
    fields:
      - name: "sensor_id"
        type: "string"
        required: true
      - name: "timestamp"
        type: "datetime"
        required: true
      - name: "temperature"
        type: "float"
        distribution:
          type: "normal"
          mean: 20.0
          std_dev: 5.0
      - name: "humidity"
        type: "float"
        distribution:
          type: "normal"
          mean: 50.0
          std_dev: 10.0

export:
  format: "parquet"
  output:
    path: "./output/iot/"
    partition_by: ["timestamp"]
  json_schema:
    enabled: true
"#
    .to_string()
}

/// Financial template
fn get_financial_template() -> String {
    r#"version: "1.0"
metadata:
  name: "financial-dataset"
  description: "Financial transactions data"
  tags: ["financial", "transactions"]

generation:
  seed: 42
  row_count: 500000

schemas:
  - name: "transactions"
    version: "1.0"
    fields:
      - name: "transaction_id"
        type: "uuid"
        required: true
        constraints: ["unique"]
      - name: "amount"
        type: "float"
        distribution:
          type: "lognormal"
          mean: 100.0
          std_dev: 50.0
      - name: "timestamp"
        type: "datetime"
        range:
          start: "2024-01-01T00:00:00Z"
          end: "2024-12-31T23:59:59Z"
      - name: "status"
        type: "string"
        constraints:
          - enum:
              values: ["pending", "completed", "failed"]

export:
  format: "parquet"
  output:
    path: "./output/financial/"
  json_schema:
    enabled: true
"#
    .to_string()
}
