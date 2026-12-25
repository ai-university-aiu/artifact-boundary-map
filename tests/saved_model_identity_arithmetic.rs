// Integration test saved_model_identity_arithmetic: the same identity arithmetic check, for a TensorFlow SavedModel graph - Purpose: Keep a raw input that is only added to zero or multiplied by one from reaching the model unseen
// Import the fixture helpers for SavedModels - Purpose: Build small graphs in the real wire format
use artifact_boundary_map::fixture_builder::{fixture_builder_node, fixture_builder_saved_model_bytes, fixture_builder_write_export, FixtureNode};
// Import the field encoders - Purpose: Build the one attribute shape this file needs on its own
use artifact_boundary_map::fixture_encoder::{fixture_encoder_bytes_field, fixture_encoder_varint_field};
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the process launcher - Purpose: Run the compiled program

use std::process::Command;
// Function float_constant takes a name and a number and returns a Const node holding one raw single precision number - Purpose: Match how TensorFlow stores a constant operand
fn float_constant(name: &str, value: f32) -> FixtureNode {
    // Write the data type as field one of the tensor - Purpose: One means DT_FLOAT
    let mut tensor = fixture_encoder_varint_field(1, 1);
    // Append the raw little-endian content as field four - Purpose: Match the raw tensor_content layout
    tensor.extend(fixture_encoder_bytes_field(4, &value.to_le_bytes()));
    // Wrap the tensor as field eight of the attribute value, and return the node - Purpose: Match the AttrValue layout
    fixture_builder_node(name, "Const", &[], vec![("value", fixture_encoder_bytes_field(8, &tensor))])
}
// Function judge takes the nodes of a serving graph and returns the report under allow_stateless_operations - Purpose: Run the real program on one case
fn judge(nodes: Vec<FixtureNode>) -> Value {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Encode the model - Purpose: Provide the serving export
    let bytes = fixture_builder_saved_model_bytes(&nodes, &[("age", "age_in".to_string())], &[("score", "model/dense".to_string())]);
    // Write the export - Purpose: Provide the input
    fixture_builder_write_export(&folder.path().join("export"), &bytes, true);
    // Name the training transform - Purpose: The contract needs a frozen transform location that exists
    let training = format!("{}/tests/conformance/training/training_clean", env!("CARGO_MANIFEST_DIR"));
    // Write the contract - Purpose: Promise raw bytes serving, permitting stateless computations
    fs::write(folder.path().join("contract.yaml"), format!("contract_identifier: identity_case\nexpected_input_stage: raw_bytes\nstate_policy: allow_stateless_operations\nrequired_artifact_location: {training}\nraw_column_names: [age]\ntransformed_column_names: [age_scaled]\n")).unwrap();
    // Write the manifest - Purpose: Attach the model
    fs::write(folder.path().join("manifest.yaml"), "runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: saved_model\n    location: \"export\"\n").unwrap();
    // Run the program - Purpose: Judge the boundary
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"]).current_dir(folder.path()).output().unwrap();
    // Return the parsed report - Purpose: Hand it to the test
    serde_json::from_slice(&output.stdout).expect("a report")
}
// Function raw_bypass_blockers takes a report and returns how many raw bypass blockers it holds - Purpose: Read the one count every case cares about
fn raw_bypass_blockers(report: &Value) -> usize {
    // Count matching violations - Purpose: Ignore any unrelated warning the case also gets
    report["violations"].as_array().unwrap().iter().filter(|violation| violation["violation_type"] == "raw_bypass" && violation["severity"] == "blocker").count()
}
// Function scoped_decoy returns the node that lets the raw column satisfy reaches_the_transform - Purpose: Isolate the path-around-the-transform rule from the simpler full bypass rule
fn scoped_decoy() -> FixtureNode { fixture_builder_node("transform_features_layer/scale", "Mul", &["age_in"], vec![]) }
// Function weighed takes a feature name and returns the nodes that weigh it into a score - Purpose: Shared tail of every case
fn weighed(feature: &str) -> Vec<FixtureNode> { vec![fixture_builder_node("model/weights", "Const", &[], vec![]), fixture_builder_node("model/dense", "MatMul", &[feature, "model/weights"], vec![])] }

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the additive identity test - Purpose: Adding zero does not change the raw value
fn a_raw_column_only_added_to_zero_before_the_model_is_a_bypass() {
    // Build the raw column added to a zero constant, then weighed - Purpose: The value the model receives is still exactly the raw one
    let mut nodes = vec![fixture_builder_node("age_in", "Placeholder", &[], vec![]), scoped_decoy(), float_constant("zero", 0.0), fixture_builder_node("age_plus_zero", "Add", &["age_in", "zero"], vec![])];
    // Add the shared weighing tail - Purpose: Score whatever value survives the identity step
    nodes.extend(weighed("age_plus_zero"));
    // Require a raw bypass blocker - Purpose: The policy excuses only a computation that truly changes the value
    assert_eq!(raw_bypass_blockers(&judge(nodes)), 1);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the multiplicative identity test - Purpose: Multiplying by one does not change the raw value
fn a_raw_column_only_multiplied_by_one_before_the_model_is_a_bypass() {
    // Build the raw column multiplied by a one constant, then weighed - Purpose: Same effect, the other usual trick
    let mut nodes = vec![fixture_builder_node("age_in", "Placeholder", &[], vec![]), scoped_decoy(), float_constant("one", 1.0), fixture_builder_node("age_times_one", "Mul", &["age_in", "one"], vec![])];
    // Add the shared weighing tail - Purpose: Score whatever value survives the identity step
    nodes.extend(weighed("age_times_one"));
    // Require a raw bypass blocker - Purpose: Multiplying by one is not a stateless computation that changes the value
    assert_eq!(raw_bypass_blockers(&judge(nodes)), 1);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the genuine computation test - Purpose: A constant other than the identity value truly changes the raw value
fn adding_a_nonzero_constant_is_a_genuine_computation_not_a_bypass() {
    // Build the raw column added to five, then weighed - Purpose: An ordinary stateless computation that changes the value
    let mut nodes = vec![fixture_builder_node("age_in", "Placeholder", &[], vec![]), scoped_decoy(), float_constant("five", 5.0), fixture_builder_node("age_plus_five", "Add", &["age_in", "five"], vec![])];
    // Add the shared weighing tail - Purpose: Score the value after a genuine change
    nodes.extend(weighed("age_plus_five"));
    // Require no raw bypass blocker - Purpose: The policy permits a computation that actually changes the value
    assert_eq!(raw_bypass_blockers(&judge(nodes)), 0);
}
