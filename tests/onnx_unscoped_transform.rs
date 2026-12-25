// Integration test onnx_unscoped_transform: exporters such as skl2onnx give no scope to the steps of a pipeline - Purpose: A correct export must pass and a wrong one must still fail
// Import the field encoders - Purpose: Build small ONNX models in the real wire format
use artifact_boundary_map::fixture_encoder::{fixture_encoder_bytes_field, fixture_encoder_varint_field};
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;

// Function node takes a name, a type, inputs, and an output and returns an encoded node - Purpose: Keep the graphs short
fn node(name: &str, op_type: &str, inputs: &[&str], output: &str) -> Vec<u8> {
    // Write each input as field one - Purpose: Record the data edges
    let mut bytes: Vec<u8> = inputs.iter().flat_map(|input| fixture_encoder_bytes_field(1, input.as_bytes())).collect();
    // Write the output, name, and type - Purpose: Describe the node
    for (number, text) in [(2, output), (3, name), (4, op_type)] { bytes.extend(fixture_encoder_bytes_field(number, text.as_bytes())); }
    // Return the node - Purpose: Hand it to the caller
    bytes
}

// Function constant takes a name and a number and returns a float tensor - Purpose: Pin one statistic
fn constant(name: &str, value: f32) -> Vec<u8> {
    // Join the data type, the name, and the raw value - Purpose: Follow the tensor layout
    [fixture_encoder_varint_field(2, 1), fixture_encoder_bytes_field(8, name.as_bytes()), fixture_encoder_bytes_field(9, &value.to_le_bytes())].concat()
}

// Function model takes nodes, constants, and an output and returns the bytes of a model reading one raw column - Purpose: Assemble a file
fn model(nodes: Vec<Vec<u8>>, constants: Vec<Vec<u8>>, output: &str) -> Vec<u8> {
    // Write each node as field one - Purpose: Build the graph
    let mut graph: Vec<u8> = nodes.iter().flat_map(|one| fixture_encoder_bytes_field(1, one)).collect();
    // Write each constant as field five - Purpose: Add the numbers
    for one in constants { graph.extend(fixture_encoder_bytes_field(5, &one)); }
    // Write the input and the output - Purpose: Name the signature
    for (number, name) in [(11, "age"), (12, output)] { graph.extend(fixture_encoder_bytes_field(number, &fixture_encoder_bytes_field(1, name.as_bytes()))); }
    // Return the graph as field seven of the model - Purpose: Follow the model layout
    fixture_encoder_bytes_field(7, &graph)
}

// Function scaling takes nothing and returns the two steps that scale the column - Purpose: Training and serving share them, with no scope in their names
fn scaling() -> Vec<Vec<u8>> {
    // Subtract the mean and divide by the spread - Purpose: A usual frozen transform
    vec![node("Sub", "Sub", &["age", "mean"], "centered"), node("Div", "Div", &["centered", "spread"], "scaled")]
}

// Function judge takes a serving model and a policy and returns the report - Purpose: Run the real program
fn judge(serving: Vec<u8>, policy: &str) -> Value {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Write the training transform - Purpose: The preprocessor exported alone
    fs::write(folder.path().join("transform.onnx"), model(scaling(), vec![constant("mean", 41.5), constant("spread", 12.0)], "scaled")).unwrap();
    // Write the serving model - Purpose: The export under test
    fs::write(folder.path().join("serving.onnx"), serving).unwrap();
    // Write the contract - Purpose: Promise raw bytes serving
    fs::write(folder.path().join("contract.yaml"), format!("contract_identifier: unscoped\nexpected_input_stage: raw_bytes\nstate_policy: {policy}\nrequired_artifact_location: transform.onnx\nraw_column_names: [age]\ntransformed_column_names: [age_scaled]\n")).unwrap();
    // Write the manifest - Purpose: Attach the model
    fs::write(folder.path().join("manifest.yaml"), "runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: onnx_model\n    location: serving.onnx\n").unwrap();
    // Run the program - Purpose: Judge the boundary
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"]).current_dir(folder.path()).output().unwrap();
    // Return the parsed report - Purpose: Hand it to the test
    serde_json::from_slice(&output.stdout).expect("a report")
}

// Function serving takes extra nodes, the values the weighted layer reads, and a mean and returns a serving model - Purpose: Shape each case
fn serving(extra: Vec<Vec<u8>>, features: &[&str], mean: f32) -> Vec<u8> {
    // Start with the shared steps and add the extra ones - Purpose: The export holds the preprocessor
    let mut nodes = scaling();
    // Add the extra nodes - Purpose: Shape the case
    nodes.extend(extra);
    // Join the features and weigh them - Purpose: A learned layer
    nodes.push(node("Concat", "Concat", features, "features"));
    // Add the learned layer - Purpose: Produce the score
    nodes.push(node("Score", "MatMul", &["features", "weights"], "score"));
    // Return the file - Purpose: Hand it to the caller
    model(nodes, vec![constant("mean", mean), constant("spread", 12.0), constant("weights", 0.5)], "score")
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the correct export test - Purpose: No false alarm on a preprocessor without a scope
fn an_embedded_unscoped_transform_passes_under_both_policies() {
    // Judge under each policy - Purpose: Neither may block
    for policy in ["frozen_only", "allow_stateless_operations"] {
        // Judge the correct export - Purpose: The embedded steps equal the training steps
        let report = judge(serving(vec![], &["scaled"], 41.5), policy);
        // Require a pass with no findings - Purpose: Nothing is wrong
        assert_eq!((report["verdict"].as_str(), report["violations"].as_array().map(Vec::len)), (Some("pass"), Some(0)), "{policy}: {report}");
    }
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the side path test - Purpose: A raw value going around the transform is still caught
fn a_raw_value_around_an_unscoped_transform_is_still_blocked() {
    // Feed the raw column to the model as well - Purpose: The partial bypass
    let report = judge(serving(vec![node("Cast", "Cast", &["age"], "raw")], &["scaled", "raw"], 41.5), "frozen_only");
    // Require the path finding - Purpose: It must fail
    assert!(report["violations"].to_string().contains("goes around it"), "{report}");
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the changed statistic test - Purpose: A serving transform with other numbers is not the training transform
fn a_changed_statistic_is_not_taken_for_the_training_transform() {
    // Serve with another mean - Purpose: Training and serving disagree
    let report = judge(serving(vec![], &["scaled"], 7.0), "frozen_only");
    // Require a failure - Purpose: It must not pass
    assert_eq!(report["verdict"], "fail", "{report}");
}
