//! Environment variable substitution in YAML
//!
//! Supports ${VAR_NAME} and ${VAR_NAME:-default} syntax for environment variable substitution.

use regex::Regex;
use std::env;
use synthetic_data_core::{CoreError, Result};

/// Substitute environment variables in YAML content
///
/// Supports:
/// - ${VAR_NAME} - Simple substitution
/// - ${VAR_NAME:-default} - With default value
pub fn substitute_env_vars(content: &str) -> Result<String> {
    // Regex to match ${VAR_NAME} or ${VAR_NAME:-default}
    // SAFETY: Static regex pattern, validated at development time; infallible.
    let var_regex = Regex::new(r"\$\{([^}:]+)(?::-([^}]*))?\}").unwrap();

    let mut result = content.to_string();

    for cap in var_regex.captures_iter(content) {
        // SAFETY: Group 1 is always present when the regex matches.
        let var_name = cap.get(1).unwrap().as_str();
        let default = cap.get(2).map(|m| m.as_str());

        let value = env::var(var_name)
            .or_else(|_| {
                if let Some(default_val) = default {
                    Ok(default_val.to_string())
                } else {
                    Err(std::env::VarError::NotPresent)
                }
            })
            .map_err(|_| CoreError::Configuration {
                message: format!(
                    "Environment variable '{}' is not set and no default value provided",
                    var_name
                ),
            })?;

        result = result.replace(&cap[0], &value);
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simple_substitution() {
        env::set_var("TEST_VAR", "test_value");

        let content = "path: ${TEST_VAR}/data";
        let result = substitute_env_vars(content).unwrap();
        assert_eq!(result, "path: test_value/data");

        env::remove_var("TEST_VAR");
    }

    #[test]
    fn test_substitution_with_default() {
        let content = "path: ${NONEXISTENT_VAR:-default_value}/data";
        let result = substitute_env_vars(content).unwrap();
        assert_eq!(result, "path: default_value/data");
    }

    #[test]
    fn test_substitution_missing_var() {
        let content = "path: ${MISSING_VAR}/data";
        let result = substitute_env_vars(content);
        assert!(result.is_err());
    }
}
