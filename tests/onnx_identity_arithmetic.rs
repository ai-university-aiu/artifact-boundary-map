// Integration test onnx_identity_arithmetic: a math step that leaves its value unchanged is not a stateless computation that excuses a bypass - Purpose: Keep a raw input that is only added to zero or multiplied by one from reaching the model unseen
// Import the field encoders - Purpose: Build small ONNX models in the real wire format
use artifact_boundary_map::fixture_encoder::{fixture_encoder_bytes_field, fixture_encoder_varint_field};
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;

// Function node takes a name, a type, and inputs and returns an encoded node whose output shares the node's name - Purpose: Keep the graphs short
fn node(name: &str, op_type: &str, inputs: &[&str]) -> Vec<u8> {
    // Write each input as field one - Purpose: Record the data edges
    let mut bytes: Vec<u8> = inputs.iter().flat_map(|input| fixture_encoder_bytes_field(1, input.as_bytes())).collect();
    // Write the output, name, and type - Purpose: Describe the node
    for (number, text) in [(2, name), (3, name), (4, op_type)] { bytes.extend(fixture_encoder_bytes_field(number, text.as_bytes())); }
    // Return the node - Purpose: Hand it to the caller
    bytes
}
// Function constant takes a name and a number and returns a float tensor - Purpose: Pin one arithmetic operand
fn constant(name: &str, value: f32) -> Vec<u8> {
    // Join the data type, the name, and the raw value - Purpose: Follow the tensor layout
    [fixture_encoder_varint_field(2, 1), fixture_encoder_bytes_field(8, name.as_bytes()), fixture_encoder_bytes_field(9, &value.to_le_bytes())].concat()
}
// Function constant_integer takes a name and a whole number and returns an int64 tensor - Purpose: Pin an arithmetic operand stored as a whole number instead of a float
fn constant_integer(name: &str, value: i64) -> Vec<u8> {
    // Join the data type, the name, and the raw value - Purpose: Follow the tensor layout, with data type seven for int64
    [fixture_encoder_varint_field(2, 7), fixture_encoder_bytes_field(8, name.as_bytes()), fixture_encoder_bytes_field(9, &value.to_le_bytes())].concat()
}
// Function constant_half takes a name and two raw bytes and returns a float16 tensor - Purpose: Pin an arithmetic operand stored at half precision, ONNX data type ten
fn constant_half(name: &str, bits: u16) -> Vec<u8> {
    // Join the data type, the name, and the raw two byte value - Purpose: Follow the tensor layout, with data type ten for float16
    [fixture_encoder_varint_field(2, 10), fixture_encoder_bytes_field(8, name.as_bytes()), fixture_encoder_bytes_field(9, &bits.to_le_bytes())].concat()
}
// Function model takes nodes and constants and returns the bytes of a model reading one raw column named age - Purpose: Assemble a file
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
// Function training takes nothing and returns a transform export with no operations - Purpose: Pin an artifact location the contract can point at
fn training() -> Vec<u8> { model(vec![], vec![], "age") }
// Function scoped_decoy returns the node that lets the raw column satisfy reaches_the_transform - Purpose: Isolate the path-around-the-transform rule from the simpler full bypass rule
fn scoped_decoy() -> Vec<u8> { node("transform_features_layer/scale_age", "Mul", &["age", "half"]) }
// Function judge takes a serving model and returns the report under allow_stateless_operations - Purpose: Run the real program on one case
fn judge(serving: Vec<u8>) -> Value {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Write the training transform - Purpose: The contract needs a frozen transform location
    fs::write(folder.path().join("transform.onnx"), training()).unwrap();
    // Write the serving model - Purpose: The export under test
    fs::write(folder.path().join("serving.onnx"), serving).unwrap();
    // Write the contract - Purpose: Promise raw bytes serving, permitting stateless computations
    fs::write(folder.path().join("contract.yaml"), "contract_identifier: identity_case\nexpected_input_stage: raw_bytes\nstate_policy: allow_stateless_operations\nrequired_artifact_location: transform.onnx\nraw_column_names: [age]\ntransformed_column_names: [age]\n").unwrap();
    // Write the manifest - Purpose: Attach the model
    fs::write(folder.path().join("manifest.yaml"), "runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: onnx_model\n    location: serving.onnx\n").unwrap();
    // Run the program - Purpose: Judge the boundary
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"]).current_dir(folder.path()).output().unwrap();
    // Return the parsed report - Purpose: Hand it to the test
    serde_json::from_slice(&output.stdout).expect("a report")
}
// Function raw_bypass_blockers takes a report and returns how many raw bypass blockers it holds - Purpose: Read the one count every case cares about
fn raw_bypass_blockers(report: &Value) -> usize {
    // Count matching violations - Purpose: Ignore the unrelated pinning warning every case also gets
    report["violations"].as_array().unwrap().iter().filter(|violation| violation["violation_type"] == "raw_bypass" && violation["severity"] == "blocker").count()
}

// Mark the test - Purpose: Let cargo run it
#[test]
// Define the additive identity test - Purpose: Adding zero does not change the raw value
fn a_raw_column_only_added_to_zero_before_the_model_is_a_bypass() {
    // Build the raw column added to a zero constant, then weighed - Purpose: The value the model receives is still exactly the raw one
    let serving = model(vec![scoped_decoy(), node("age_plus_zero", "Add", &["age", "zero"]), node("score", "MatMul", &["age_plus_zero", "weight"])], vec![constant("half", 0.5), constant("zero", 0.0), constant("weight", 3.0)], "score");
    // Require a raw bypass blocker - Purpose: The policy excuses only a computation that truly changes the value
    assert_eq!(raw_bypass_blockers(&judge(serving)), 1);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the multiplicative identity test - Purpose: Multiplying by one does not change the raw value
fn a_raw_column_only_multiplied_by_one_before_the_model_is_a_bypass() {
    // Build the raw column multiplied by a one constant, then weighed - Purpose: Same effect, the other usual trick
    let serving = model(vec![scoped_decoy(), node("age_times_one", "Mul", &["age", "one"]), node("score", "MatMul", &["age_times_one", "weight"])], vec![constant("half", 0.5), constant("one", 1.0), constant("weight", 3.0)], "score");
    // Require a raw bypass blocker - Purpose: Multiplying by one is not a stateless computation that changes the value
    assert_eq!(raw_bypass_blockers(&judge(serving)), 1);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the integer identity test - Purpose: Adding a whole-number zero does not change the raw value either
fn a_raw_column_only_added_to_an_integer_zero_before_the_model_is_a_bypass() {
    // Build the raw column added to an int64 zero constant, then weighed - Purpose: The identity check must not depend on the constant's numeric type
    let serving = model(vec![scoped_decoy(), node("age_plus_zero", "Add", &["age", "zero"]), node("score", "MatMul", &["age_plus_zero", "weight"])], vec![constant("half", 0.5), constant_integer("zero", 0), constant("weight", 3.0)], "score");
    // Require a raw bypass blocker - Purpose: A whole-number zero is still the additive identity, same as a float zero
    assert_eq!(raw_bypass_blockers(&judge(serving)), 1);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the order sensitive test - Purpose: Zero minus a value is not that value
fn subtracting_from_zero_is_a_genuine_computation_not_a_bypass() {
    // Build zero minus the raw column, then weighed - Purpose: This negates the value, which is a real stateless computation
    let serving = model(vec![scoped_decoy(), node("zero_minus_age", "Sub", &["zero", "age"]), node("score", "MatMul", &["zero_minus_age", "weight"])], vec![constant("half", 0.5), constant("zero", 0.0), constant("weight", 3.0)], "score");
    // Require no raw bypass blocker - Purpose: The sign change is a real computation, which the policy permits
    assert_eq!(raw_bypass_blockers(&judge(serving)), 0);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the genuine computation test - Purpose: A constant other than the identity value truly changes the raw value
fn adding_a_nonzero_constant_is_a_genuine_computation_not_a_bypass() {
    // Build the raw column added to five, then weighed - Purpose: An ordinary stateless computation that changes the value
    let serving = model(vec![scoped_decoy(), node("age_plus_five", "Add", &["age", "five"]), node("score", "MatMul", &["age_plus_five", "weight"])], vec![constant("half", 0.5), constant("five", 5.0), constant("weight", 3.0)], "score");
    // Require no raw bypass blocker - Purpose: The policy permits a computation that actually changes the value
    assert_eq!(raw_bypass_blockers(&judge(serving)), 0);
}
// Mark the test - Purpose: Let cargo run it
#[test]
// Define the half precision identity test - Purpose: A float16 constant equal to one is still the multiplicative identity
fn a_raw_column_only_multiplied_by_a_half_precision_one_before_the_model_is_a_bypass() {
    // Build the raw column multiplied by a float16 one constant, then weighed - Purpose: The identity check must not depend on the constant's numeric precision either
    let serving = model(vec![scoped_decoy(), node("age_times_one", "Mul", &["age", "one"]), node("score", "MatMul", &["age_times_one", "weight"])], vec![constant("half", 0.5), constant_half("one", 0x3C00), constant("weight", 3.0)], "score");
    // Require a raw bypass blocker - Purpose: A float16 one is still the multiplicative identity, same as a float32 or whole-number one
    assert_eq!(raw_bypass_blockers(&judge(serving)), 1);
}
