// Module fixture_builder: builds small TensorFlow SavedModel fixtures in the real wire format - Purpose: Provide seeded-fault exports for the tests and the conformance suite, since TensorFlow itself cannot be run here
// Import the encoder helpers - Purpose: Write the bytes
use crate::fixture_encoder::{fixture_encoder_bytes_field, fixture_encoder_map_entry, fixture_encoder_varint_field};
// Import the file system module - Purpose: Write the export folders
use std::fs;
// Import the Path type - Purpose: Name folders
use std::path::Path;
// Define the transform scope name constant - Purpose: Match the default scope the tool looks for
pub const FIXTURE_SCOPE_NAME: &str = "transform_features_layer";
// Define a structure called FixtureNode - Purpose: Describe one graph node before encoding
pub struct FixtureNode { pub name: String, pub op: String, pub inputs: Vec<String>, pub attributes: Vec<(String, Vec<u8>)> }
// Function fixture_builder_node takes a name, an operation, inputs, and attributes and returns a node - Purpose: Keep graph descriptions short
// Define a function called fixture_builder_node - Purpose: Build one node description
pub fn fixture_builder_node(name: &str, op: &str, inputs: &[&str], attributes: Vec<(&str, Vec<u8>)>) -> FixtureNode {
    // Return the node - Purpose: Hand it to the caller
    FixtureNode { name: name.to_string(), op: op.to_string(), inputs: inputs.iter().map(|input| input.to_string()).collect(), attributes: attributes.into_iter().map(|(key, value)| (key.to_string(), value)).collect() }
}
// Function fixture_builder_tensor_attribute takes a data type and a tensor body and returns an AttrValue holding a tensor - Purpose: Write constants
// Define a function called fixture_builder_tensor_attribute - Purpose: Wrap a tensor in an attribute value
fn fixture_builder_tensor_attribute(data_type: u64, extra: Vec<u8>) -> Vec<u8> {
    // Write the data type as field one - Purpose: Say what the numbers are
    let mut tensor = fixture_encoder_varint_field(1, data_type);
    // Append the tensor content - Purpose: Carry the values
    tensor.extend(extra);
    // Return the tensor as field eight of the attribute value - Purpose: Match the AttrValue layout
    fixture_encoder_bytes_field(8, &tensor)
}
// Function fixture_builder_float_constant takes a name and a number and returns a constant node holding a float - Purpose: Write fixed averages and spreads
// Define a function called fixture_builder_float_constant - Purpose: Build a float constant
fn fixture_builder_float_constant(name: &str, value: f32) -> FixtureNode {
    // Return a Const node with raw float content - Purpose: Match how TensorFlow stores constants
    fixture_builder_node(name, "Const", &[], vec![("value", fixture_builder_tensor_attribute(1, fixture_encoder_bytes_field(4, &value.to_le_bytes())))])
}
// Function fixture_builder_integer_constant takes a name and integers and returns a constant node holding 32-bit integers - Purpose: Write reduction axes
// Define a function called fixture_builder_integer_constant - Purpose: Build an integer constant
fn fixture_builder_integer_constant(name: &str, values: &[i32]) -> FixtureNode {
    // Encode the integers as little-endian bytes - Purpose: Match raw tensor content
    let content: Vec<u8> = values.iter().flat_map(|value| value.to_le_bytes()).collect();
    // Return a Const node - Purpose: Match how TensorFlow stores constants
    fixture_builder_node(name, "Const", &[], vec![("value", fixture_builder_tensor_attribute(3, fixture_encoder_bytes_field(4, &content)))])
}
// Function fixture_builder_string_constant takes a name and text and returns a constant node holding a string - Purpose: Write vocabulary file names
// Define a function called fixture_builder_string_constant - Purpose: Build a string constant
fn fixture_builder_string_constant(name: &str, text: &str) -> FixtureNode {
    // Return a Const node with a string value - Purpose: Match how TensorFlow stores strings
    fixture_builder_node(name, "Const", &[], vec![("value", fixture_builder_tensor_attribute(7, fixture_encoder_bytes_field(8, text.as_bytes())))])
}
// Function fixture_builder_transform_nodes takes a prefix, three input names, and a variant and returns the transform nodes and the names of their three outputs - Purpose: Build the same transform for training and for serving so their digests can match
// Define a function called fixture_builder_transform_nodes - Purpose: Describe the frozen transform
fn fixture_builder_transform_nodes(prefix: &str, inputs: [&str; 3], variant: &str) -> (Vec<FixtureNode>, [String; 3]) {
    // Define a helper that adds the prefix - Purpose: Name nodes inside the scope
    let name = |short: &str| format!("{}{}", prefix, short);
    // Choose the age average, older in the wrong version variant - Purpose: Make the wrong version differ in one constant
    let age_mean = if variant == "wrong_version" { 40.0 } else { 41.5 };
    // Create the age steps - Purpose: Scale age with a pinned average and spread
    let mut nodes = vec![fixture_builder_float_constant(&name("age_mean"), age_mean), fixture_builder_node(&name("age_centered"), "Sub", &[inputs[0], &name("age_mean")], vec![]), fixture_builder_float_constant(&name("age_spread"), 12.25), fixture_builder_node(&name("age_scaled"), "RealDiv", &[&name("age_centered"), &name("age_spread")], vec![])];
    // Conditional block: the batch mean and unparseable variants compute the spend average at serving time - Purpose: Seed the faults under test
    // Check the variant - Purpose: Choose the faulty spend steps
    if variant == "batch_mean" || variant == "unparseable" {
        // Choose a constant batch axis or an axis that cannot be classified - Purpose: Seed the two fault kinds
        let axis = if variant == "batch_mean" { fixture_builder_integer_constant(&name("spend_axis"), &[0]) } else { fixture_builder_node(&name("spend_axis"), "Range", &[&name("spend_start"), &name("spend_limit"), &name("spend_delta")], vec![]) };
        // Conditional block: the unparseable variant needs three constants for its Range operation - Purpose: Give Range inputs
        // Check the variant - Purpose: Add the Range inputs
        if variant == "unparseable" {
            // Add three integer constants - Purpose: Complete the Range operation
            nodes.extend(vec![fixture_builder_integer_constant(&name("spend_start"), &[0]), fixture_builder_integer_constant(&name("spend_limit"), &[1]), fixture_builder_integer_constant(&name("spend_delta"), &[1])]);
        }
        // Add the axis node - Purpose: Include it in the graph
        nodes.push(axis);
        // Add a Mean over the input - Purpose: Compute a statistic from the requests
        nodes.push(fixture_builder_node(&name("spend_mean"), "Mean", &[inputs[1], &name("spend_axis")], vec![]));
    // Otherwise the average is a pinned constant - Purpose: Build the clean spend step
    } else {
        // Add a constant average - Purpose: Pin the statistic
        nodes.push(fixture_builder_float_constant(&name("spend_mean"), 83.0));
    }
    // Subtract the average - Purpose: Center the spend
    nodes.push(fixture_builder_node(&name("spend_centered"), "Sub", &[inputs[1], &name("spend_mean")], vec![]));
    // Add a constant spread - Purpose: Pin the statistic
    nodes.push(fixture_builder_float_constant(&name("spend_spread"), 30.5));
    // Divide by the spread - Purpose: Scale the spend
    nodes.push(fixture_builder_node(&name("spend_scaled"), "RealDiv", &[&name("spend_centered"), &name("spend_spread")], vec![]));
    // Add the vocabulary table - Purpose: Hold the plan names
    nodes.push(fixture_builder_node(&name("plan_table"), "HashTableV2", &[], vec![("shared_name", fixture_encoder_bytes_field(2, b"plan_table_one"))]));
    // Add the vocabulary file name - Purpose: Name the asset the table loads
    nodes.push(fixture_builder_string_constant(&name("plan_filename"), "plan_vocabulary.txt"));
    // Add the table initializer - Purpose: Tie the table to its file
    nodes.push(fixture_builder_node(&name("plan_table_init"), "InitializeTableFromTextFileV2", &[&name("plan_table"), &name("plan_filename")], vec![]));
    // Add the default index - Purpose: Give unknown plans a fixed index
    nodes.push(fixture_builder_integer_constant(&name("plan_default"), &[-1]));
    // Add the lookup - Purpose: Turn the plan name into a number
    nodes.push(fixture_builder_node(&name("plan_index"), "LookupTableFindV2", &[&name("plan_table"), inputs[2], &name("plan_default")], vec![]));
    // Return the nodes and the three outputs - Purpose: Let the model use them
    (nodes, [name("age_scaled"), name("spend_scaled"), name("plan_index")])
}
// Function fixture_builder_encode_node takes a node and returns its NodeDef bytes - Purpose: Write the wire format of a node
// Define a function called fixture_builder_encode_node - Purpose: Encode one node
fn fixture_builder_encode_node(node: &FixtureNode) -> Vec<u8> {
    // Write the name as field one - Purpose: Identify the node
    let mut bytes = fixture_encoder_bytes_field(1, node.name.as_bytes());
    // Write the operation as field two - Purpose: Classify the node
    bytes.extend(fixture_encoder_bytes_field(2, node.op.as_bytes()));
    // Loop block: write each input as field three - Purpose: Record the data edges
    // For each input - Purpose: Write it
    for input in &node.inputs {
        // Write the input - Purpose: Record the edge
        bytes.extend(fixture_encoder_bytes_field(3, input.as_bytes()));
    }
    // Loop block: write each attribute as a map entry in field five - Purpose: Record the settings
    // For each attribute - Purpose: Write it
    for (key, value) in &node.attributes {
        // Write the attribute entry - Purpose: Record the setting
        bytes.extend(fixture_encoder_bytes_field(5, &fixture_encoder_map_entry(key, value)));
    }
    // Return the bytes - Purpose: Hand them to the caller
    bytes
}
// Function fixture_builder_signature_entry takes a signature name, inputs, and outputs and returns a map entry - Purpose: Write one signature
// Define a function called fixture_builder_signature_entry - Purpose: Encode one signature
fn fixture_builder_signature_entry(name: &str, inputs: &[(&str, String)], outputs: &[(&str, String)]) -> Vec<u8> {
    // Create an empty body - Purpose: Collect the fields
    let mut body: Vec<u8> = Vec::new();
    // Loop block: write inputs as field one and outputs as field two - Purpose: Fill both lists
    // For each list - Purpose: Write both
    for (field, items) in [(1u32, inputs), (2u32, outputs)] {
        // For each pair - Purpose: Write it
        for (logical, tensor) in items {
            // Write the tensor name with port zero - Purpose: Match the TensorInfo layout
            let info = fixture_encoder_bytes_field(1, format!("{}:0", tensor).as_bytes());
            // Write the map entry - Purpose: Record the pair
            body.extend(fixture_encoder_bytes_field(field, &fixture_encoder_map_entry(logical, &info)));
        }
    }
    // Return the signature map entry - Purpose: Match the MetaGraphDef layout
    fixture_encoder_map_entry(name, &body)
}
// Define a type alias called SignatureSpecification - Purpose: Name one signature as its name, its input pairs and its output pairs so the signature list type stays readable
pub type SignatureSpecification<'a> = (&'a str, Vec<(&'a str, String)>, Vec<(&'a str, String)>);
// Function fixture_builder_saved_model_with_signatures takes nodes and signatures and returns the bytes of saved_model.pb - Purpose: Write a SavedModel with any number of signatures, including none
// Define a function called fixture_builder_saved_model_with_signatures - Purpose: Encode a whole SavedModel
pub fn fixture_builder_saved_model_with_signatures(nodes: &[FixtureNode], signatures: &[SignatureSpecification]) -> Vec<u8> {
    // Create an empty graph message - Purpose: Collect the nodes
    let mut graph: Vec<u8> = Vec::new();
    // Loop block: write each node as field one of the graph - Purpose: Build the graph
    // For each node - Purpose: Write it
    for node in nodes {
        // Write the node - Purpose: Add it to the graph
        graph.extend(fixture_encoder_bytes_field(1, &fixture_builder_encode_node(node)));
    }
    // Write the graph as field two of the meta graph - Purpose: Follow the MetaGraphDef layout
    let mut meta_graph = fixture_encoder_bytes_field(2, &graph);
    // Loop block: write each signature as field four - Purpose: Follow the MetaGraphDef layout
    // For each signature - Purpose: Write it
    for (name, inputs, outputs) in signatures {
        // Write the signature - Purpose: Record it
        meta_graph.extend(fixture_encoder_bytes_field(4, &fixture_builder_signature_entry(name, inputs, outputs)));
    }
    // Write the schema version as field one - Purpose: Follow the SavedModel layout
    let mut saved_model = fixture_encoder_varint_field(1, 1);
    // Write the meta graph as field two - Purpose: Follow the SavedModel layout
    saved_model.extend(fixture_encoder_bytes_field(2, &meta_graph));
    // Return the bytes - Purpose: Hand them to the caller
    saved_model
}
// Function fixture_builder_saved_model_bytes takes nodes, inputs, and outputs and returns the bytes of saved_model.pb with one signature - Purpose: Write the common single signature case
// Define a function called fixture_builder_saved_model_bytes - Purpose: Encode a one signature model
pub fn fixture_builder_saved_model_bytes(nodes: &[FixtureNode], inputs: &[(&str, String)], outputs: &[(&str, String)]) -> Vec<u8> {
    // Return the bytes with the signature named serving_default - Purpose: Reuse the general writer
    fixture_builder_saved_model_with_signatures(nodes, &[("serving_default", inputs.to_vec(), outputs.to_vec())])
}
// Function fixture_builder_serving_bytes takes a variant and returns the bytes of the serving model - Purpose: Build the clean model or one with a seeded fault
// Define a function called fixture_builder_serving_bytes - Purpose: Build one serving export
pub fn fixture_builder_serving_bytes(variant: &str) -> Vec<u8> {
    // List the placeholder names - Purpose: Name the three raw inputs
    let names = ["serving_default_customer_age", "serving_default_monthly_spend", "serving_default_plan_name"];
    // Create the placeholders - Purpose: Receive the raw columns
    let mut nodes: Vec<FixtureNode> = names.iter().map(|name| fixture_builder_node(name, "Placeholder", &[], vec![])).collect();
    // Build the scope prefix - Purpose: Name transform nodes inside the scope
    let prefix = format!("{}/", FIXTURE_SCOPE_NAME);
    // Create an empty list of feature names - Purpose: Collect what the model concatenates
    let mut features: Vec<String> = Vec::new();
    // Conditional block: the bypass variant feeds raw inputs straight to the model - Purpose: Seed the raw bypass fault
    // Check the variant - Purpose: Choose the bypass shape
    if variant == "bypass" {
        // Loop block: cast each raw input directly - Purpose: Show raw columns reaching the model
        // For each input - Purpose: Cast it
        for (index, name) in names.iter().enumerate() {
            // Name the cast node - Purpose: Identify it
            let cast = format!("model/raw_cast_{}", index);
            // Add the cast node reading the raw input - Purpose: Bypass the transform
            nodes.push(fixture_builder_node(&cast, "Cast", &[name], vec![]));
            // Remember the cast as a feature - Purpose: Feed the model
            features.push(cast);
        }
    // Otherwise the transform is embedded - Purpose: Build the embedded shape
    } else {
        // Build the embedded transform - Purpose: Put the frozen steps inside the model
        let (transform, outputs) = fixture_builder_transform_nodes(&prefix, names, variant);
        // Add the transform nodes - Purpose: Include them in the graph
        nodes.extend(transform);
        // Cast the plan index - Purpose: Match the other features
        nodes.push(fixture_builder_node("model/plan_cast", "Cast", &[&outputs[2]], vec![]));
        // Use the transform outputs as features - Purpose: Feed the model
        features = vec![outputs[0].clone(), outputs[1].clone(), "model/plan_cast".to_string()];
    }
    // Conditional block: the state policy variant also squares a raw input outside the transform - Purpose: Seed a stateless operation on a raw input
    // Check the variant - Purpose: Add the extra operation
    if variant == "state_policy" {
        // Add a Square reading the raw age - Purpose: Compute on a raw input outside the transform
        nodes.push(fixture_builder_node("model/raw_square", "Square", &[names[0]], vec![]));
        // Add it to the features - Purpose: Make the model use it
        features.push("model/raw_square".to_string());
    }
    // Conditional block: the partial bypass variant also feeds a cast of one raw input to the model - Purpose: Seed a path around the transform
    // Check the variant - Purpose: Add the extra path
    if variant == "partial_bypass" {
        // Add a Cast reading the raw age - Purpose: Keep the raw value outside the transform
        nodes.push(fixture_builder_node("model/raw_cast_0", "Cast", &[names[0]], vec![]));
        // Add it to the features - Purpose: Make the model use it
        features.push("model/raw_cast_0".to_string());
    }
    // Borrow the feature names - Purpose: Pass them as inputs
    let feature_refs: Vec<&str> = features.iter().map(|feature| feature.as_str()).collect();
    // Add the concatenation - Purpose: Join the features
    nodes.push(fixture_builder_node("model/features", "ConcatV2", &feature_refs, vec![]));
    // Add the weights constant - Purpose: Stand in for learned weights
    nodes.push(fixture_builder_float_constant("model/dense_weights", 0.5));
    // Add the dense layer - Purpose: Compute the score
    nodes.push(fixture_builder_node("model/dense", "MatMul", &["model/features", "model/dense_weights"], vec![]));
    // Add the sigmoid - Purpose: Squash the score
    nodes.push(fixture_builder_node("model/score", "Sigmoid", &["model/dense"], vec![]));
    // Add the output node - Purpose: Name the output
    nodes.push(fixture_builder_node("StatefulPartitionedCall", "Identity", &["model/score"], vec![]));
    // List the signature inputs - Purpose: Name the raw columns
    let inputs: Vec<(&str, String)> = vec![("customer_age", names[0].to_string()), ("monthly_spend", names[1].to_string()), ("plan_name", names[2].to_string())];
    // Return the encoded model - Purpose: Hand the bytes to the caller
    fixture_builder_saved_model_bytes(&nodes, &inputs, &[("churn_score", "StatefulPartitionedCall".to_string())])
}
// Function fixture_builder_training_bytes takes a variant and returns the bytes of the training transform export - Purpose: Build the frozen transform that training saved
// Define a function called fixture_builder_training_bytes - Purpose: Build one transform function export
pub fn fixture_builder_training_bytes(variant: &str) -> Vec<u8> {
    // List the raw column names - Purpose: Name the three raw inputs
    let names = ["customer_age", "monthly_spend", "plan_name"];
    // Create the placeholders - Purpose: Receive the raw columns
    let mut nodes: Vec<FixtureNode> = names.iter().map(|name| fixture_builder_node(name, "Placeholder", &[], vec![])).collect();
    // Build the transform with no prefix - Purpose: Use the same steps as serving
    let (transform, outputs) = fixture_builder_transform_nodes("", names, variant);
    // Add the transform nodes - Purpose: Include them in the graph
    nodes.extend(transform);
    // List the signature inputs - Purpose: Name the raw columns
    let inputs: Vec<(&str, String)> = names.iter().map(|name| (*name, name.to_string())).collect();
    // List the transformed outputs - Purpose: Name the transformed columns
    let results: Vec<(&str, String)> = vec![("age_scaled", outputs[0].clone()), ("spend_scaled", outputs[1].clone()), ("plan_index", outputs[2].clone())];
    // Return the encoded export - Purpose: Hand the bytes to the caller
    fixture_builder_saved_model_bytes(&nodes, &inputs, &results)
}
// Function fixture_builder_write_export takes a folder, a bytes value, and whether to ship the vocabulary and writes a SavedModel folder - Purpose: Put a fixture on disk the way an export looks
// Define a function called fixture_builder_write_export - Purpose: Write one export folder
pub fn fixture_builder_write_export(folder: &Path, graph_bytes: &[u8], ship_vocabulary: bool) {
    // Create the folder and its variables subfolder - Purpose: Match the SavedModel layout
    fs::create_dir_all(folder.join("variables")).unwrap();
    // Write the graph file - Purpose: Provide the model
    fs::write(folder.join("saved_model.pb"), graph_bytes).unwrap();
    // Write a small variables file - Purpose: Exercise streaming of weight files
    fs::write(folder.join("variables/variables.index"), b"fixture variables index").unwrap();
    // Conditional block: write the vocabulary asset only when it ships - Purpose: Seed the missing vocabulary fault
    // Check the flag - Purpose: Decide whether to write the asset
    if ship_vocabulary {
        // Create the assets folder - Purpose: Match the SavedModel layout
        fs::create_dir_all(folder.join("assets")).unwrap();
        // Write the vocabulary file - Purpose: Provide the word list
        fs::write(folder.join("assets/plan_vocabulary.txt"), "basic\nplus\npremium\n").unwrap();
    }
}
