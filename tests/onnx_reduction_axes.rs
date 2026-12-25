// Integration test onnx_reduction_axes: every way an ONNX file can say which axes a reduction runs over - Purpose: Keep a batch statistic from passing and an elementwise operation from blocking
// Import the field encoders - Purpose: Build small ONNX models in the real wire format
use artifact_boundary_map::fixture_encoder::{fixture_encoder_bytes_field, fixture_encoder_varint_field};
// Import the JSON value type - Purpose: Read the inspection report
use serde_json::Value;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;
// Function node takes a name, a type, inputs, an output, and attributes and returns an encoded node - Purpose: Keep the graphs short
fn node(name: &str, op_type: &str, inputs: &[&str], output: &str, attributes: &[Vec<u8>]) -> Vec<u8> {
    // Create an empty byte list - Purpose: Collect the fields
    let mut bytes: Vec<u8> = Vec::new();
    // Write each input as field one - Purpose: Record the data edges
    for input in inputs { bytes.extend(fixture_encoder_bytes_field(1, input.as_bytes())); }
    // Write the output, name, and type - Purpose: Describe the node
    for (number, text) in [(2, output), (3, name), (4, op_type)] { bytes.extend(fixture_encoder_bytes_field(number, text.as_bytes())); }
    // Write each attribute as field five - Purpose: Record the settings
    for attribute in attributes { bytes.extend(fixture_encoder_bytes_field(5, attribute)); }
    // Return the node - Purpose: Hand it to the caller
    bytes
}
// Function number_attribute takes a name and a number and returns an integer attribute - Purpose: Encode value_int and noop_with_empty_axes
fn number_attribute(name: &str, number: u64) -> Vec<u8> {
    // Join the name and the integer field - Purpose: Follow the attribute layout
    [fixture_encoder_bytes_field(1, name.as_bytes()), fixture_encoder_varint_field(3, number)].concat()
}
// Function list_attribute takes a name and numbers and returns an integer list attribute - Purpose: Encode axes and value_ints
fn list_attribute(name: &str, numbers: &[u8]) -> Vec<u8> {
    // Join the name and the packed list - Purpose: Small numbers are one byte each
    [fixture_encoder_bytes_field(1, name.as_bytes()), fixture_encoder_bytes_field(8, numbers)].concat()
}
// Function tensor takes a name and numbers and returns a 64 bit integer tensor - Purpose: Encode axes held as data
fn tensor(name: &str, numbers: &[i64]) -> Vec<u8> {
    // Turn the numbers into raw bytes - Purpose: Follow the raw data layout
    let raw: Vec<u8> = numbers.iter().flat_map(|number| number.to_le_bytes()).collect();
    // Join the length, the data type, the name, and the raw data - Purpose: Field one is the dimension and type seven is a 64 bit integer
    [fixture_encoder_varint_field(1, numbers.len() as u64), fixture_encoder_varint_field(2, 7), fixture_encoder_bytes_field(8, name.as_bytes()), fixture_encoder_bytes_field(9, &raw)].concat()
}
// Function constant takes attributes and returns a Constant node named axes - Purpose: Encode the usual exporter form
fn constant(attribute: Vec<u8>) -> Vec<u8> {
    // Build the node - Purpose: Its output is the tensor called axes
    node("axes_node", "Constant", &[], "axes", &[attribute])
}
// Function value_attribute takes numbers and returns the tensor attribute of a Constant node - Purpose: Field five of an attribute is a tensor
fn value_attribute(numbers: &[i64]) -> Vec<u8> {
    // Join the name and the tensor - Purpose: Follow the attribute layout
    [fixture_encoder_bytes_field(1, b"value"), fixture_encoder_bytes_field(5, &tensor("", numbers))].concat()
}
// Function inspect takes nodes and initializers and returns the inspected artifact record - Purpose: Run the real program on one model
fn inspect(nodes: Vec<Vec<u8>>, initializers: Vec<Vec<u8>>) -> Value {
    // Create an empty graph - Purpose: Collect the parts
    let mut graph: Vec<u8> = Vec::new();
    // Write each node - Purpose: Build the graph
    for one in nodes { graph.extend(fixture_encoder_bytes_field(1, &one)); }
    // Write each initializer - Purpose: Add the constants
    for one in initializers { graph.extend(fixture_encoder_bytes_field(5, &one)); }
    // Write the input x and the output y - Purpose: Name the signature
    for (number, name) in [(11, "x"), (12, "y")] { graph.extend(fixture_encoder_bytes_field(number, &fixture_encoder_bytes_field(1, name.as_bytes()))); }
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Write the model - Purpose: Field seven of a model is its graph
    fs::write(folder.path().join("model.onnx"), fixture_encoder_bytes_field(7, &graph)).unwrap();
    // Run the program - Purpose: Inspect the model
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(["inspect", "--onnx_model", "model.onnx"]).current_dir(folder.path()).output().unwrap();
    // Parse the report - Purpose: Read the artifact
    let report: Value = serde_json::from_slice(&output.stdout).expect("a report");
    // Find the exported artifact node - Purpose: It holds the statistics and the digest
    report["nodes"].as_array().unwrap().iter().find(|one| one["node_kind"] == "exported_artifact").unwrap().clone()
}
// Function source_of takes an artifact record and returns where the statistic named stat gets its numbers - Purpose: Read one finding
fn source_of(artifact: &Value) -> Option<String> {
    // Find the finding and take its source - Purpose: Absent means not a statistic
    artifact["detected_statistic_operations"].as_array().unwrap().iter().find(|one| one["operation_name"] == "stat").map(|one| one["statistic_source"].as_str().unwrap().to_string())
}
// Function reduction takes extra nodes, inputs, initializers, and attributes and returns the source found - Purpose: Shape one ReduceMean case
fn reduction(mut nodes: Vec<Vec<u8>>, inputs: &[&str], initializers: Vec<Vec<u8>>, attributes: &[Vec<u8>]) -> Option<String> {
    // Add the reduction - Purpose: It is the node under test
    nodes.push(node("stat", "ReduceMean", inputs, "y", attributes));
    // Inspect and read the source - Purpose: Hand the answer to the test
    source_of(&inspect(nodes, initializers))
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called axes_held_by_a_constant_node_are_read - Purpose: A false pass on the usual exporter form
fn axes_held_by_a_constant_node_are_read() {
    // Each way of writing the constant - Purpose: All three are ordinary ONNX
    for (batch, inner) in [(value_attribute(&[0]), value_attribute(&[1])), (list_attribute("value_ints", &[0]), list_attribute("value_ints", &[1])), (number_attribute("value_int", 0), number_attribute("value_int", 1))] {
        // Axis zero is a batch statistic - Purpose: It must block
        assert_eq!(reduction(vec![constant(batch)], &["x", "axes"], vec![], &[]).as_deref(), Some("batch_computed"));
        // An inner axis is not a statistic - Purpose: No false alarm
        assert_eq!(reduction(vec![constant(inner)], &["x", "axes"], vec![], &[]), None);
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_reduction_over_all_axes_includes_the_batch - Purpose: A false pass on the default form
fn a_reduction_over_all_axes_includes_the_batch() {
    // No axes at all - Purpose: ONNX then reduces every axis
    assert_eq!(reduction(vec![], &["x"], vec![], &[]).as_deref(), Some("batch_computed"));
    // An empty axes initializer - Purpose: This also means every axis
    assert_eq!(reduction(vec![], &["x", "axes"], vec![tensor("axes", &[])], &[]).as_deref(), Some("batch_computed"));
    // An empty list with the no operation flag - Purpose: Nothing is reduced
    assert_eq!(reduction(vec![], &["x"], vec![], &[number_attribute("noop_with_empty_axes", 1)]), None);
    // An explicit axis wins over the flag - Purpose: The flag only speaks about empty axes
    assert_eq!(reduction(vec![], &["x"], vec![], &[number_attribute("noop_with_empty_axes", 1), list_attribute("axes", &[0])]).as_deref(), Some("batch_computed"));
    // Axes computed while serving stay unknown - Purpose: Never guess
    assert_eq!(reduction(vec![node("shape", "Shape", &["x"], "axes", &[])], &["x", "axes"], vec![], &[]).as_deref(), Some("undetermined"));
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called elementwise_max_min_and_mean_are_not_statistics - Purpose: A false blocker on a clamp
fn elementwise_max_min_and_mean_are_not_statistics() {
    // For each elementwise operation - Purpose: ONNX reuses the names of TensorFlow reductions
    for op_type in ["Max", "Min", "Mean"] {
        // Clamp against an integer zero - Purpose: A zero is not an axis
        assert_eq!(source_of(&inspect(vec![node("stat", op_type, &["x", "zero"], "y", &[])], vec![tensor("zero", &[0])])), None, "{op_type}");
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called reading_constant_axes_leaves_the_graph_digest_unchanged - Purpose: Pinned digests from version 0.1.0 must still match
fn reading_constant_axes_leaves_the_graph_digest_unchanged() {
    // Build one model with a constant node - Purpose: This is the node that gained a reading
    let artifact = inspect(vec![constant(value_attribute(&[0])), node("stat", "ReduceMean", &["x", "axes"], "y", &[])], vec![]);
    // Compare with the digest the earlier program produced - Purpose: Catch any change
    assert_eq!(artifact["attached_artifacts"][0]["graph_digest"].as_str().unwrap(), "sha256:0228159a1e1de9accc753e8ffc9f0bee42e1865f0db8fb7f295ac69568f0cf4a");
}
