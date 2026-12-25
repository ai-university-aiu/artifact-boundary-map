// Integration test partial_raw_bypass: a raw input that feeds the transform and also goes around it - Purpose: Keep a partial bypass from passing the boundary
// Import the fixture helpers for SavedModels - Purpose: Build small graphs in the real wire format
use artifact_boundary_map::fixture_builder::{fixture_builder_node, fixture_builder_saved_model_bytes, fixture_builder_write_export, FixtureNode};
// Import the field encoders - Purpose: Build small ONNX models in the real wire format
use artifact_boundary_map::fixture_encoder::fixture_encoder_bytes_field;
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;
// Define a constant holding both state policies - Purpose: Judge every case under each policy
const POLICIES: [&str; 2] = ["frozen_only", "allow_stateless_operations"];
// Function raw_bypass_count takes a folder, a kind, a location, and a policy and returns the raw bypass blockers of one run - Purpose: Run the real program on one model
fn raw_bypass_count(folder: &std::path::Path, kind: &str, location: &str, policy: &str) -> usize {
    // Name the training transform - Purpose: The contract needs a frozen transform
    let training = format!("{}/tests/conformance/training/training_clean", env!("CARGO_MANIFEST_DIR"));
    // Build the contract - Purpose: Promise raw bytes serving under the chosen policy
    let contract = format!("contract_identifier: partial_case\nexpected_input_stage: raw_bytes\nstate_policy: {policy}\nrequired_artifact_location: {training}\nraw_column_names: [customer_age]\ntransformed_column_names: [age_scaled]\n");
    // Write the contract - Purpose: Provide the input
    fs::write(folder.join("contract.yaml"), contract).unwrap();
    // Write the manifest - Purpose: Attach the model
    fs::write(folder.join("manifest.yaml"), format!("runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: {kind}\n    location: \"{location}\"\n")).unwrap();
    // Run the program - Purpose: Judge the boundary
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"]).current_dir(folder).output().unwrap();
    // Parse the report - Purpose: Read the violations
    let report: Value = serde_json::from_slice(&output.stdout).expect("a report");
    // Count the raw bypass blockers - Purpose: Hand the answer to the test
    report["violations"].as_array().unwrap().iter().filter(|violation| violation["violation_type"] == "raw_bypass" && violation["severity"] == "blocker").count()
}
// Function saved_model_count takes side nodes, their feature name, an output name, and a policy and returns the blockers - Purpose: Judge one SavedModel shape
fn saved_model_count(side: Vec<FixtureNode>, feature: &str, policy: &str) -> usize {
    // Start with the input and the embedded transform - Purpose: The raw input always feeds the transform
    let mut nodes = vec![fixture_builder_node("age_in", "Placeholder", &[], vec![]), fixture_builder_node("transform_features_layer/scale", "Mul", &["age_in"], vec![])];
    // Add the side nodes - Purpose: Shape the case
    nodes.extend(side);
    // Join the transformed value with the side value - Purpose: Feed the model
    nodes.push(fixture_builder_node("model/features", "ConcatV2", &["transform_features_layer/scale", feature], vec![]));
    // Add the weights - Purpose: Stand in for learned weights
    nodes.push(fixture_builder_node("model/weights", "Const", &[], vec![]));
    // Add the dense layer - Purpose: Make the model output
    nodes.push(fixture_builder_node("model/dense", "MatMul", &["model/features", "model/weights"], vec![]));
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Encode the model - Purpose: Provide the input
    let bytes = fixture_builder_saved_model_bytes(&nodes, &[("customer_age", "age_in".to_string())], &[("score", "model/dense".to_string())]);
    // Write the export - Purpose: Provide the input
    fixture_builder_write_export(&folder.path().join("export"), &bytes, true);
    // Return the count - Purpose: Hand the answer to the test
    raw_bypass_count(folder.path(), "saved_model", "export", policy)
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_direct_side_path_is_a_blocker_under_each_state_policy - Purpose: Reproduce the partial bypass
fn a_direct_side_path_is_a_blocker_under_each_state_policy() {
    // For each policy - Purpose: No policy may let the raw value reach the model unchanged
    for policy in POLICIES {
        // The dense layer also reads the raw input itself - Purpose: The plainest partial bypass
        assert!(saved_model_count(vec![], "age_in", policy) > 0, "direct under {policy}");
        // The raw input goes around through a pass through operation - Purpose: A pass through changes nothing
        assert!(saved_model_count(vec![fixture_builder_node("model/copy", "Identity", &["age_in"], vec![])], "model/copy", policy) > 0, "identity under {policy}");
        // The raw input goes around through a type change - Purpose: A cast keeps the raw value
        assert!(saved_model_count(vec![fixture_builder_node("model/cast", "Cast", &["age_in"], vec![])], "model/cast", policy) > 0, "cast under {policy}");
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_stateless_computation_follows_the_state_policy - Purpose: Keep the policy meaning of the Specification
fn a_stateless_computation_follows_the_state_policy() {
    // Build the side path with a square - Purpose: A stateless computation
    let side = || vec![fixture_builder_node("model/square", "Square", &["age_in"], vec![])];
    // Assert frozen_only reports it - Purpose: Computation outside the transform is forbidden
    assert!(saved_model_count(side(), "model/square", "frozen_only") > 0);
    // Assert the other policy permits it - Purpose: No false alarm
    assert_eq!(saved_model_count(side(), "model/square", "allow_stateless_operations"), 0);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called shape_only_and_control_edges_raise_no_alarm - Purpose: Only values count
fn shape_only_and_control_edges_raise_no_alarm() {
    // For each policy - Purpose: Neither may raise an alarm
    for policy in POLICIES {
        // The model reads only the shape of the raw input - Purpose: A shape carries no raw value
        assert_eq!(saved_model_count(vec![fixture_builder_node("model/shape", "Shape", &["age_in"], vec![])], "model/shape", policy), 0, "shape under {policy}");
        // A model constant waits on the raw input by a control edge - Purpose: A control edge carries no value
        assert_eq!(saved_model_count(vec![fixture_builder_node("model/after", "Const", &["^age_in"], vec![])], "model/after", policy), 0, "control under {policy}");
    }
}
// Function onnx_node takes a name, a type, inputs, and an output and returns an encoded node - Purpose: Keep the ONNX graph short
fn onnx_node(name: &str, op_type: &str, inputs: &[&str], output: &str) -> Vec<u8> {
    // Write the inputs as field one - Purpose: Record the edges
    let mut bytes: Vec<u8> = inputs.iter().flat_map(|input| fixture_encoder_bytes_field(1, input.as_bytes())).collect();
    // Write the output, name, and type - Purpose: Follow the NodeProto layout
    for (field, text) in [(2u32, output), (3, name), (4, op_type)] { bytes.extend(fixture_encoder_bytes_field(field, text.as_bytes())); }
    // Return the node as field one of the graph - Purpose: Hand it to the caller
    fixture_encoder_bytes_field(1, &bytes)
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called an_onnx_partial_bypass_is_a_blocker_and_its_shape_path_is_not - Purpose: The ONNX reader path
fn an_onnx_partial_bypass_is_a_blocker_and_its_shape_path_is_not() {
    // For each side operation and the expected finding - Purpose: One bypass and one shape reading
    for (side, bypass) in [("Cast", true), ("Shape", false)] {
        // Build the graph nodes - Purpose: The input feeds the transform and the side path
        let mut graph = [onnx_node("transform_features_layer/scale", "Mul", &["customer_age"], "scaled"), onnx_node("model/side", side, &["customer_age"], "side_out"), onnx_node("model/features", "Concat", &["scaled", "side_out"], "score")].concat();
        // Add the graph input and output - Purpose: Name the signature
        for (field, name) in [(11u32, "customer_age"), (12, "score")] { graph.extend(fixture_encoder_bytes_field(field, &fixture_encoder_bytes_field(1, name.as_bytes()))); }
        // For each policy - Purpose: Judge both
        for policy in POLICIES {
            // Create a temporary folder - Purpose: Provide a working folder
            let folder = tempfile::tempdir().unwrap();
            // Write the model - Purpose: Provide the input
            fs::write(folder.path().join("model.onnx"), fixture_encoder_bytes_field(7, &graph)).unwrap();
            // Assert the finding - Purpose: Check the gate
            assert_eq!(raw_bypass_count(folder.path(), "onnx_model", "model.onnx", policy) > 0, bypass, "{side} under {policy}");
        }
    }
}
