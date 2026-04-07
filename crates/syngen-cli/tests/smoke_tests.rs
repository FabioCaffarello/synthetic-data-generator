//! Smoke tests for the `syngen` binary.
//!
//! These tests exercise the real compiled binary as a subprocess,
//! proving the executable surface works end-to-end without relying
//! on library-level function calls.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use tempfile::TempDir;

/// Helper: build a Command pointing at the `syngen` binary.
fn syngen() -> Command {
    Command::cargo_bin("syngen").expect("binary syngen must exist")
}

/// Path to the minimal fixture config.
fn fixture(name: &str) -> String {
    format!("{}/tests/fixtures/{}", env!("CARGO_MANIFEST_DIR"), name)
}

// ─── Smoke Case 1: --help exits 0 and shows usage ───

#[test]
fn help_flag_exits_successfully() {
    syngen()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Synthetic Data Generator"))
        .stdout(predicate::str::contains("generate"))
        .stdout(predicate::str::contains("validate"));
}

// ─── Smoke Case 2: no arguments exits with error ───

#[test]
fn no_args_shows_usage_error() {
    syngen()
        .assert()
        .failure()
        .stderr(predicate::str::contains("Usage"));
}

// ─── Smoke Case 3: generate happy path produces output ───

#[test]
fn generate_happy_path_produces_output() {
    let tmp = TempDir::new().expect("create temp dir");
    let out_path = tmp.path().join("{schema_name}.json");

    syngen()
        .args([
            "generate",
            "--config",
            &fixture("minimal.yaml"),
            "--output",
            out_path.to_str().unwrap(),
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Generation completed successfully",
        ));

    // Verify the output file was created with content
    let data_file = tmp.path().join("items.json");
    assert!(data_file.exists(), "expected items.json to be created");
    let content = fs::read_to_string(&data_file).expect("read output");
    assert!(!content.is_empty(), "output file must not be empty");
}

// ─── Smoke Case 4: generate with nonexistent config fails ───

#[test]
fn generate_missing_config_fails() {
    syngen()
        .args([
            "generate",
            "--config",
            "/tmp/nonexistent_syngen_config.yaml",
        ])
        .assert()
        .failure();
}

// ─── Smoke Case 5: validate happy path ───

#[test]
fn validate_happy_path() {
    syngen()
        .args([
            "validate",
            "--config",
            &fixture("minimal.yaml"),
            "--verbose",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Configuration is valid"));
}

// ─── Smoke Case 6: validate with invalid YAML fails ───

#[test]
fn validate_invalid_yaml_fails() {
    let tmp = TempDir::new().expect("create temp dir");
    let bad_config = tmp.path().join("bad.yaml");
    fs::write(&bad_config, "not: valid: yaml: [[[").expect("write bad yaml");

    syngen()
        .args(["validate", "--config", bad_config.to_str().unwrap()])
        .assert()
        .failure();
}

// ─── Smoke Case 7: generate with --row-count override ───

#[test]
fn generate_with_row_count_override() {
    let tmp = TempDir::new().expect("create temp dir");
    let out_path = tmp.path().join("{schema_name}.json");

    syngen()
        .args([
            "generate",
            "--config",
            &fixture("minimal.yaml"),
            "--output",
            out_path.to_str().unwrap(),
            "--row-count",
            "5",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "Generation completed successfully",
        ));
}
