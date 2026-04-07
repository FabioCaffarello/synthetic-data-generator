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
}

impl InitCommand {
    /// Execute the init command
    pub fn execute(&self) -> anyhow::Result<()> {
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

generation:
  seed: 42
  row_count: 1000
  batch_size: 1000
  parallelism:
    enabled: true

schemas:
  - name: "users"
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
  row_count: 10000
  batch_size: 5000
  parallelism:
    enabled: true

schemas:
  - name: "users"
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
        type: "date_time"
        range:
          start: "2020-01-01T00:00:00Z"
          end: "2024-12-31T23:59:59Z"

  - name: "products"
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
  format: "json"
  output:
    path: "output/{schema_name}.json"
  json_schema:
    enabled: true
    output_path: "output/{schema_name}.schema.json"
"#
    .to_string()
}

/// IoT template
fn get_iot_template() -> String {
    r#"version: "1.0"
metadata:
  name: "iot-dataset"
  description: "IoT sensor data with correlations"
  tags: ["iot", "sensors", "correlations"]

generation:
  seed: 42
  row_count: 100000
  batch_size: 10000
  parallelism:
    enabled: true

schemas:
  - name: "sensor_readings"
    fields:
      - name: "sensor_id"
        type: "uuid"
        required: true
      - name: "timestamp"
        type: "date_time"
        required: true
        range:
          start: "2024-01-01T00:00:00Z"
          end: "2024-12-31T23:59:59Z"
      - name: "temperature"
        type: "float"
        distribution:
          type: "normal"
          mean: 22.0
          std_dev: 8.0
      - name: "humidity"
        type: "float"
        distribution:
          type: "normal"
          mean: 50.0
          std_dev: 10.0
      - name: "voltage"
        type: "float"
        precision: 4

    correlations:
      - source: "temperature"
        target: "voltage"
        correlation_type: "linear"
        params:
          coefficient: 0.02
          noise: 0.005

export:
  format: "parquet"
  output:
    path: "./output/iot/"
    compression: "snappy"
  json_schema:
    enabled: true
    output_path: "./output/iot/schema.json"
"#
    .to_string()
}

/// Financial template
fn get_financial_template() -> String {
    r#"version: "1.0"
metadata:
  name: "financial-dataset"
  description: "Financial transactions with distributions and correlations"
  tags: ["financial", "transactions", "correlations"]

generation:
  seed: 42
  row_count: 50000
  batch_size: 10000
  parallelism:
    enabled: true

schemas:
  - name: "transactions"
    fields:
      - name: "transaction_id"
        type: "uuid"
        required: true
        constraints: ["unique"]
      - name: "amount"
        type: "float"
        min: 0.01
        max: 100000.0
        precision: 2
        distribution:
          type: "lognormal"
          mean: 4.5
          std_dev: 1.5
      - name: "timestamp"
        type: "date_time"
        range:
          start: "2024-01-01T00:00:00Z"
          end: "2024-12-31T23:59:59Z"
      - name: "status"
        type: "string"
        pattern:
          values: ["pending", "completed", "failed"]
      - name: "fee"
        type: "float"
        precision: 2

    correlations:
      - source: "amount"
        target: "fee"
        correlation_type: "derived"
        params:
          expression: "source * 0.029"

export:
  format: "parquet"
  output:
    path: "./output/financial/"
    compression: "snappy"
  json_schema:
    enabled: true
    output_path: "./output/financial/schema.json"
"#
    .to_string()
}
