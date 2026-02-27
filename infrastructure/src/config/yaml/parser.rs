//! YAML configuration parser
//!
//! Parses YAML configuration files and converts them to GenerationConfig structures.

use synthetic_data_core::{config::GenerationConfig, CoreError, Result};
use serde_yaml;
use std::fs;
use std::path::Path;
use regex::Regex;

/// Parse YAML configuration from a file path
pub fn parse_from_file<P: AsRef<Path>>(path: P) -> Result<GenerationConfig> {
    let content = fs::read_to_string(path.as_ref())
        .map_err(|e| CoreError::Configuration {
            source: anyhow::anyhow!("Failed to read configuration file: {}", e),
        })?;
    
    parse_from_str(&content)
}

/// Parse YAML configuration from a string
pub fn parse_from_str(content: &str) -> Result<GenerationConfig> {
    // First, substitute environment variables
    let substituted = super::env_substitution::substitute_env_vars(content)?;
    
    // Parse YAML
    let config: GenerationConfig = serde_yaml::from_str(&substituted)
        .map_err(|e| CoreError::Configuration {
            source: anyhow::anyhow!("Failed to parse YAML: {}", e),
        })?;
    
    Ok(config)
}

/// Parse YAML configuration with includes support
///
/// Supports `!include` directive to include other YAML files
pub fn parse_with_includes<P: AsRef<Path>>(path: P) -> Result<GenerationConfig> {
    let content = fs::read_to_string(path.as_ref())
        .map_err(|e| CoreError::Configuration {
            source: anyhow::anyhow!("Failed to read configuration file: {}", e),
        })?;
    
    let base_dir = path.as_ref().parent()
        .ok_or_else(|| CoreError::Configuration {
            source: anyhow::anyhow!("Cannot determine base directory for includes"),
        })?;
    
    let processed = process_includes(&content, base_dir)?;
    parse_from_str(&processed)
}

/// Process !include directives in YAML content
fn process_includes(content: &str, base_dir: &Path) -> Result<String> {
    let include_regex = Regex::new(r"!include\s+(.+?)(?:\s|$)").unwrap();
    let mut result = content.to_string();
    
    // Find all includes
    for cap in include_regex.captures_iter(content) {
        if let Some(include_path) = cap.get(1) {
            let include_path_str = include_path.as_str().trim_matches('"').trim_matches('\'');
            let full_path = if include_path_str.starts_with('/') {
                Path::new(include_path_str).to_path_buf()
            } else {
                base_dir.join(include_path_str)
            };
            
            let included_content = fs::read_to_string(&full_path)
                .map_err(|e| CoreError::Configuration {
                    source: anyhow::anyhow!(
                        "Failed to read included file '{}': {}",
                        full_path.display(),
                        e
                    ),
                })?;
            
            // Recursively process includes in the included file
            let processed_included = process_includes(&included_content, full_path.parent().unwrap_or(base_dir))?;
            
            // Replace the include directive with the content
            result = result.replace(&cap[0], &processed_included);
        }
    }
    
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::NamedTempFile;
    use std::io::Write;
    
    #[test]
    fn test_parse_simple_config() {
        let yaml = r#"
version: "1.0"
generation:
  row_count: 1000
  seed: 42
schemas:
  - name: "users"
    fields:
      - name: "id"
        type: "uuid"
        required: true
"#;
        
        let config = parse_from_str(yaml).unwrap();
        assert_eq!(config.version, "1.0");
        assert_eq!(config.generation.row_count, 1000);
        assert_eq!(config.generation.seed, Some(42));
        assert_eq!(config.schemas.len(), 1);
        assert_eq!(config.schemas[0].name, "users");
    }
    
    #[test]
    fn test_parse_from_file() {
        let mut file = NamedTempFile::new().unwrap();
        let yaml = r#"
version: "1.0"
generation:
  row_count: 100
schemas:
  - name: "test"
    fields:
      - name: "id"
        type: "uuid"
"#;
        file.write_all(yaml.as_bytes()).unwrap();
        
        let config = parse_from_file(file.path()).unwrap();
        assert_eq!(config.generation.row_count, 100);
    }
}
