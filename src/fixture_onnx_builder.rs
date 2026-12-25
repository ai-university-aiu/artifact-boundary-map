// Module fixture_onnx_builder: builds small ONNX model fixtures in the real wire format - Purpose: Provide the clean and bypass ONNX cases for the tests and the conformance suite
// Import the encoder helpers - Purpose: Write the bytes
use crate::fixture_encoder::{fixture_encoder_bytes_field, fixture_encoder_varint_field};
// Function fixture_onnx_builder_node takes a name, an operation, inputs, and an output and returns a NodeProto - Purpose: Keep graph descriptions short
// Define a function called fixture_onnx_builder_node - Purpose: Encode one node
fn fixture_onnx_builder_node(name: &str, op_type: &str, inputs: &[&str], output: &str) -> Vec<u8> {
    // Create an empty byte list - Purpose: Collect the fields
    let mut bytes: Vec<u8> = Vec::new();
    // Loop block: write each input as field one - Purpose: Record the data edges
    // For each input - Purpose: Write it
    for input in inputs {
        // Write the input name - Purpose: Record the edge
        bytes.extend(fixture_encoder_bytes_field(1, input.as_bytes()));
    }
    // Write the output name as field two - Purpose: Name the product
    bytes.extend(fixture_encoder_bytes_field(2, output.as_bytes()));
    // Write the node name as field three - Purpose: Identify the node
    bytes.extend(fixture_encoder_bytes_field(3, name.as_bytes()));
    // Write the operation type as field four - Purpose: Classify the node
    bytes.extend(fixture_encoder_bytes_field(4, op_type.as_bytes()));
    // Return the bytes - Purpose: Hand them to the caller
    bytes
}
// Function fixture_onnx_builder_initializer takes a name and a number and returns a TensorProto holding one float - Purpose: Write fixed averages and spreads
// Define a function called fixture_onnx_builder_initializer - Purpose: Encode one constant
fn fixture_onnx_builder_initializer(name: &str, value: f32) -> Vec<u8> {
    // Write the data type float as field two - Purpose: Say what the number is
    let mut bytes = fixture_encoder_varint_field(2, 1);
    // Write the name as field eight - Purpose: Identify the constant
    bytes.extend(fixture_encoder_bytes_field(8, name.as_bytes()));
    // Write the raw data as field nine - Purpose: Carry the value
    bytes.extend(fixture_encoder_bytes_field(9, &value.to_le_bytes()));
    // Return the bytes - Purpose: Hand them to the caller
    bytes
}
// Function fixture_onnx_builder_model takes inputs, initializers, nodes, and an output name and returns a ModelProto - Purpose: Assemble the file
// Define a function called fixture_onnx_builder_model - Purpose: Encode a whole model
fn fixture_onnx_builder_model(inputs: &[&str], initializers: Vec<Vec<u8>>, nodes: Vec<Vec<u8>>, output: &str) -> Vec<u8> {
    // Create an empty graph message - Purpose: Collect the parts
    let mut graph: Vec<u8> = Vec::new();
    // Write each node as field one - Purpose: Build the graph
    for node in nodes { graph.extend(fixture_encoder_bytes_field(1, &node)); }
    // Write each initializer as field five - Purpose: Add the constants
    for initializer in initializers { graph.extend(fixture_encoder_bytes_field(5, &initializer)); }
    // Write each input as field eleven - Purpose: Name the graph inputs
    for input in inputs { graph.extend(fixture_encoder_bytes_field(11, &fixture_encoder_bytes_field(1, input.as_bytes()))); }
    // Write the output as field twelve - Purpose: Name the graph output
    graph.extend(fixture_encoder_bytes_field(12, &fixture_encoder_bytes_field(1, output.as_bytes())));
    // Return the graph as field seven of the model - Purpose: Follow the ModelProto layout
    fixture_encoder_bytes_field(7, &graph)
}
// Function fixture_onnx_builder_transform takes a prefix and returns initializers, nodes, and the two output tensor names - Purpose: Build the same transform for training and for serving
// Define a function called fixture_onnx_builder_transform - Purpose: Describe the frozen transform
fn fixture_onnx_builder_transform(prefix: &str) -> (Vec<Vec<u8>>, Vec<Vec<u8>>, [String; 2]) {
    // Define a helper that adds the prefix - Purpose: Name things inside the scope
    let name = |short: &str| format!("{}{}", prefix, short);
    // Create four constants - Purpose: Pin the statistics
    let initializers = vec![fixture_onnx_builder_initializer(&name("age_mean"), 41.5), fixture_onnx_builder_initializer(&name("age_spread"), 12.25), fixture_onnx_builder_initializer(&name("spend_mean"), 83.0), fixture_onnx_builder_initializer(&name("spend_spread"), 30.5)];
    // Create four nodes - Purpose: Scale both columns
    let nodes = vec![fixture_onnx_builder_node(&name("age_centered"), "Sub", &["customer_age", &name("age_mean")], &name("age_centered_out")), fixture_onnx_builder_node(&name("age_scaled"), "Div", &[&name("age_centered_out"), &name("age_spread")], &name("age_scaled_out")), fixture_onnx_builder_node(&name("spend_centered"), "Sub", &["monthly_spend", &name("spend_mean")], &name("spend_centered_out")), fixture_onnx_builder_node(&name("spend_scaled"), "Div", &[&name("spend_centered_out"), &name("spend_spread")], &name("spend_scaled_out"))];
    // Return the parts - Purpose: Let the model use them
    (initializers, nodes, [name("age_scaled_out"), name("spend_scaled_out")])
}
// Function fixture_onnx_builder_serving_bytes takes a variant and returns the bytes of an ONNX serving model - Purpose: Build the clean model or the bypass model
// Define a function called fixture_onnx_builder_serving_bytes - Purpose: Build one ONNX export
pub fn fixture_onnx_builder_serving_bytes(variant: &str) -> Vec<u8> {
    // Conditional block: the bypass variant casts the raw inputs directly - Purpose: Seed the raw bypass fault
    // Check the variant - Purpose: Choose the bypass shape
    if variant == "bypass" {
        // Create the bypass nodes - Purpose: Feed raw columns to the model
        let nodes = vec![fixture_onnx_builder_node("model/age_cast", "Cast", &["customer_age"], "age_cast_out"), fixture_onnx_builder_node("model/spend_cast", "Cast", &["monthly_spend"], "spend_cast_out"), fixture_onnx_builder_node("model/features", "Concat", &["age_cast_out", "spend_cast_out"], "features_out"), fixture_onnx_builder_node("model/score", "Sigmoid", &["features_out"], "churn_score")];
        // Return the model - Purpose: Hand the bytes to the caller
        return fixture_onnx_builder_model(&["customer_age", "monthly_spend"], vec![], nodes, "churn_score");
    }
    // Build the embedded transform - Purpose: Put the frozen steps inside the model
    let (initializers, mut nodes, outputs) = fixture_onnx_builder_transform("transform_features_layer/");
    // Start the features with the two transformed columns - Purpose: The clean model reads only these
    let mut features: Vec<&str> = vec![&outputs[0], &outputs[1]];
    // Conditional block: the partial bypass variant also feeds a cast of one raw input to the model - Purpose: Seed a path around the transform
    // Check the variant - Purpose: Add the extra path
    if variant == "partial_bypass" {
        // Add a Cast reading the raw age - Purpose: Keep the raw value outside the transform
        nodes.push(fixture_onnx_builder_node("model/age_cast", "Cast", &["customer_age"], "age_cast_out"));
        // Add it to the features - Purpose: Make the model use it
        features.push("age_cast_out");
    }
    // Add the concatenation - Purpose: Join the features
    nodes.push(fixture_onnx_builder_node("model/features", "Concat", &features, "features_out"));
    // Choose the score step, a weighted layer in the partial bypass variant - Purpose: Give the raw value a learned model operation to reach
    let score: (&str, &[&str]) = if variant == "partial_bypass" { ("MatMul", &["features_out", "model/weights"]) } else { ("Sigmoid", &["features_out"]) };
    // Copy the constants so that weights can be added - Purpose: Keep the other variants unchanged
    let mut constants = initializers;
    // Conditional block: the weighted layer needs its weights - Purpose: Complete the graph
    // Check the variant - Purpose: Add the weights
    if variant == "partial_bypass" { constants.push(fixture_onnx_builder_initializer("model/weights", 0.5)); }
    // Add the score step - Purpose: Produce the score
    nodes.push(fixture_onnx_builder_node("model/score", score.0, score.1, "churn_score"));
    // Return the model - Purpose: Hand the bytes to the caller
    fixture_onnx_builder_model(&["customer_age", "monthly_spend"], constants, nodes, "churn_score")
}
// Function fixture_onnx_builder_training_bytes returns the bytes of the ONNX training transform - Purpose: Build the frozen transform that training saved
// Define a function called fixture_onnx_builder_training_bytes - Purpose: Build the training transform
pub fn fixture_onnx_builder_training_bytes() -> Vec<u8> {
    // Build the transform with no prefix - Purpose: Use the same steps as serving
    let (initializers, nodes, outputs) = fixture_onnx_builder_transform("");
    // Return the model whose output is the last scaled column - Purpose: Hand the bytes to the caller
    fixture_onnx_builder_model(&["customer_age", "monthly_spend"], initializers, nodes, &outputs[1])
}
