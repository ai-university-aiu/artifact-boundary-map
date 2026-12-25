// Module saved_model_reader: reads a TensorFlow SavedModel folder - Purpose: Learn the graph, signatures, and assets from files alone, without TensorFlow and without running anything
// Import the result type - Purpose: Return failures in the shared form
use crate::error_model::Outcome;
// Import the hex digest function - Purpose: Summarize tensor attributes by content
use crate::content_digest::content_digest_hex_of_bytes;
// Import the assembler - Purpose: Finish the summary
use crate::model_assembler::{model_assembler_assemble, ParsedModel};
// Import the model types - Purpose: Build operations and signatures
use crate::model_summary::{GraphOperation, ModelSummary, SignatureSummary};
// Import the decoder helpers - Purpose: Walk the protocol buffer messages
use crate::protocol_buffer_reader::{protocol_buffer_reader_map_entry, protocol_buffer_reader_parse_fields, protocol_buffer_reader_text, WireValue};
// Import the limits type - Purpose: Bound sizes
use crate::resource_limits::ResourceLimits;
// Import the storage helpers - Purpose: Read the graph file
use crate::storage_adapter::{storage_adapter_read_bytes, StorageAdapter};
// Import the constant decoder - Purpose: Read axes and file names
use crate::tensor_decoder::tensor_decoder_decode_constant;
// Import the ordered map - Purpose: Hold attributes in sorted order
use std::collections::BTreeMap;
// Function saved_model_reader_attribute_text takes the bytes of an AttrValue and returns its text form and any constant it holds - Purpose: Turn each attribute into stable text
// Define a function called saved_model_reader_attribute_text - Purpose: Normalize one attribute
fn saved_model_reader_attribute_text(bytes: &[u8], attributes: &mut BTreeMap<String, String>, key: &str, location: &str) -> Outcome<String> {
    // Create default text from the digest of the bytes - Purpose: Cover lists, shapes, and functions by content
    let mut text = format!("other:{}", content_digest_hex_of_bytes(bytes));
    // Loop block: for each field of the value, replace the default with a readable form - Purpose: Keep common attributes readable
    // For each field - Purpose: Find the value kind
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number - Purpose: Handle each kind of attribute value
        // Select by number and value - Purpose: Pick the right form
        match (field.number, field.value) {
            // Field two is a string - Purpose: Keep strings readable
            (2, WireValue::Bytes(raw)) => text = format!("s:{}", String::from_utf8_lossy(raw)),
            // Field three is an integer - Purpose: Keep integers readable
            (3, WireValue::Varint(number)) => text = format!("i:{}", number as i64),
            // Field four is a float, kept as bits - Purpose: Compare floats exactly
            (4, WireValue::Fixed(bits)) => text = format!("f:{:08x}", bits),
            // Field five is a boolean - Purpose: Keep booleans readable
            (5, WireValue::Varint(flag)) => text = format!("b:{}", flag != 0),
            // Field six is a data type - Purpose: Keep types readable
            (6, WireValue::Varint(kind)) => text = format!("type:{}", kind),
            // Field eight is a tensor - Purpose: Digest it and read small constants
            (8, WireValue::Bytes(raw)) => {
                // Summarize the tensor by content - Purpose: Detect changed constants
                text = format!("tensor:{}", content_digest_hex_of_bytes(raw));
                // Decode the integers and strings - Purpose: Learn axes and file names
                let decoded = tensor_decoder_decode_constant(raw, location)?;
                // Store the integers as text - Purpose: Let the catalog read axes
                attributes.insert("value_integers".to_string(), decoded.integers.iter().map(|number| number.to_string()).collect::<Vec<String>>().join(","));
                // Store the strings as text - Purpose: Let the catalog read file names
                attributes.insert("value_strings".to_string(), decoded.strings.join("|"));
                // Store the numbers as text - Purpose: Let a reader tell an identity constant from any other
                attributes.insert("value_floats".to_string(), decoded.floats.iter().map(|number| number.to_string()).collect::<Vec<String>>().join(","));
            }
            // Ignore other fields - Purpose: Keep the default text
            _ => {}
        }
    }
    // Mark the key as intentionally unused - Purpose: Keep the signature stable for future attribute rules
    let _ = key;
    // Return the text - Purpose: Hand it to the caller
    Ok(text)
}
// Function saved_model_reader_parse_node takes the bytes of a NodeDef and returns an operation - Purpose: Decode one graph node
// Define a function called saved_model_reader_parse_node - Purpose: Read one operation
fn saved_model_reader_parse_node(bytes: &[u8], location: &str) -> Outcome<GraphOperation> {
    // Create an empty operation - Purpose: Fill it from the fields
    let mut operation = GraphOperation { name: String::new(), op_type: String::new(), inputs: Vec::new(), attributes: BTreeMap::new() };
    // Loop block: for each field of the node, store it - Purpose: Read name, type, inputs, and attributes
    // For each field - Purpose: Visit the whole node
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number - Purpose: Handle each part of the node
        // Select by number and value - Purpose: Pick the right part
        match (field.number, field.value) {
            // Field one is the name - Purpose: Identify the operation
            (1, value) => operation.name = protocol_buffer_reader_text(&value).unwrap_or_default(),
            // Field two is the type - Purpose: Classify the operation
            (2, value) => operation.op_type = protocol_buffer_reader_text(&value).unwrap_or_default(),
            // Field three is an input name - Purpose: Record data inputs and skip control inputs
            (3, value) => {
                // Take the text - Purpose: Clean it
                let input = protocol_buffer_reader_text(&value).unwrap_or_default();
                // Conditional block: control dependencies begin with a caret and carry no data - Purpose: Keep only data edges
                // Check for the caret - Purpose: Skip control edges
                if !input.starts_with('^') {
                    // Add the input without its output port - Purpose: Name the producing operation
                    operation.inputs.push(input.split(':').next().unwrap_or("").to_string());
                }
            }
            // Field five is an attribute entry - Purpose: Record the attribute
            (5, WireValue::Bytes(entry)) => {
                // Split the key and value - Purpose: Read the pair
                let (key, value_bytes) = protocol_buffer_reader_map_entry(entry, location)?;
                // Normalize the value - Purpose: Store stable text
                let text = saved_model_reader_attribute_text(value_bytes, &mut operation.attributes, &key, location)?;
                // Store the attribute - Purpose: Keep it for hashing and the catalog
                operation.attributes.insert(key, text);
            }
            // Ignore other fields - Purpose: Tolerate devices and extras
            _ => {}
        }
    }
    // Return the operation - Purpose: Hand it to the caller
    Ok(operation)
}
// Function saved_model_reader_parse_tensor_map takes the bytes of a SignatureDef map field and returns name pairs - Purpose: Read the inputs or outputs of a signature
// Define a function called saved_model_reader_parse_tensor_map - Purpose: Read one input or output
fn saved_model_reader_parse_tensor_map(entry: &[u8], location: &str) -> Outcome<(String, String)> {
    // Split the entry - Purpose: Get the logical name and the tensor information
    let (logical_name, info_bytes) = protocol_buffer_reader_map_entry(entry, location)?;
    // Create an empty operation name - Purpose: Fill it from field one
    let mut operation_name = String::new();
    // Loop block: find field one of the tensor information, the tensor name - Purpose: Learn which operation receives or produces the tensor
    // For each field - Purpose: Find the name
    for field in protocol_buffer_reader_parse_fields(info_bytes, location)? {
        // Conditional block: field one holds the tensor name such as input_name:0 - Purpose: Strip the output port
        // Check the field number - Purpose: Select the name
        if field.number == 1 {
            // Store the name without its port - Purpose: Name the operation
            operation_name = protocol_buffer_reader_text(&field.value).unwrap_or_default().split(':').next().unwrap_or("").to_string();
        }
    }
    // Return the pair - Purpose: Hand it to the caller
    Ok((logical_name, operation_name))
}
// Function saved_model_reader_parse_signature takes the bytes of a signature map entry and returns a signature - Purpose: Decode one SignatureDef
// Define a function called saved_model_reader_parse_signature - Purpose: Read one signature
fn saved_model_reader_parse_signature(entry: &[u8], location: &str) -> Outcome<SignatureSummary> {
    // Split the entry - Purpose: Get the signature name and its body
    let (name, body) = protocol_buffer_reader_map_entry(entry, location)?;
    // Create an empty signature - Purpose: Fill it from the fields
    let mut signature = SignatureSummary { name, inputs: Vec::new(), outputs: Vec::new() };
    // Loop block: for each field of the body, collect inputs and outputs - Purpose: Read both lists
    // For each field - Purpose: Visit the whole body
    for field in protocol_buffer_reader_parse_fields(body, location)? {
        // Match block: field one holds inputs and field two holds outputs - Purpose: Sort entries into the right list
        // Select by number and value - Purpose: Pick the right list
        match (field.number, field.value) {
            // Field one is an input - Purpose: Record it
            (1, WireValue::Bytes(item)) => signature.inputs.push(saved_model_reader_parse_tensor_map(item, location)?),
            // Field two is an output - Purpose: Record it
            (2, WireValue::Bytes(item)) => signature.outputs.push(saved_model_reader_parse_tensor_map(item, location)?),
            // Ignore other fields - Purpose: Tolerate method names
            _ => {}
        }
    }
    // Sort the inputs - Purpose: Keep output deterministic
    signature.inputs.sort();
    // Sort the outputs - Purpose: Keep output deterministic
    signature.outputs.sort();
    // Return the signature - Purpose: Hand it to the caller
    Ok(signature)
}
// Function saved_model_reader_parse_meta_graph takes the bytes of a MetaGraphDef and returns operations and signatures - Purpose: Decode the graph and the signatures
// Define a function called saved_model_reader_parse_meta_graph - Purpose: Read one meta graph
fn saved_model_reader_parse_meta_graph(bytes: &[u8], location: &str) -> Outcome<(Vec<GraphOperation>, Vec<SignatureSummary>)> {
    // Create an empty list of operations - Purpose: Collect the graph
    let mut operations: Vec<GraphOperation> = Vec::new();
    // Create an empty list of signatures - Purpose: Collect the signatures
    let mut signatures: Vec<SignatureSummary> = Vec::new();
    // Loop block: for each field of the meta graph, read graph nodes and signatures - Purpose: Decode both parts
    // For each field - Purpose: Visit the whole message
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: field two is the graph and field four holds signatures - Purpose: Route each field
        // Select by number and value - Purpose: Pick the right decoder
        match (field.number, field.value) {
            // Field two is the GraphDef - Purpose: Read its nodes
            (2, WireValue::Bytes(graph)) => {
                // Loop block: field one of the graph holds the nodes - Purpose: Decode each node
                // For each graph field - Purpose: Find nodes
                for node_field in protocol_buffer_reader_parse_fields(graph, location)? {
                    // Conditional block: only field one holds nodes - Purpose: Skip libraries and versions
                    // Check for a node field - Purpose: Select nodes
                    if let (1, WireValue::Bytes(node)) = (node_field.number, node_field.value) {
                        // Decode and add the node - Purpose: Build the operation list
                        operations.push(saved_model_reader_parse_node(node, location)?);
                    }
                }
            }
            // Field four is a signature entry - Purpose: Record the signature
            (4, WireValue::Bytes(entry)) => signatures.push(saved_model_reader_parse_signature(entry, location)?),
            // Ignore other fields - Purpose: Tolerate metadata and savers
            _ => {}
        }
    }
    // Sort signatures by name - Purpose: Keep output deterministic
    signatures.sort_by(|left, right| left.name.cmp(&right.name));
    // Return both lists - Purpose: Hand them to the caller
    Ok((operations, signatures))
}
// Function saved_model_reader_read_saved_model takes an adapter, a location, a scope, and limits and returns a model summary - Purpose: The public entry for reading a SavedModel folder
// Define a function called saved_model_reader_read_saved_model - Purpose: Read a SavedModel
pub fn saved_model_reader_read_saved_model(adapter: &dyn StorageAdapter, location: &str, scope: Option<&str>, limits: &ResourceLimits) -> Outcome<ModelSummary> {
    // Find the graph file - Purpose: Accept a folder or the file itself
    let graph_location = if adapter.check_is_folder(location) { format!("{}/saved_model.pb", location.trim_end_matches('/')) } else { location.to_string() };
    // Read the graph file within the limit - Purpose: Bound memory use
    let bytes = storage_adapter_read_bytes(adapter, &graph_location, limits.maximum_graph_bytes)?;
    // Create an empty parsed model - Purpose: Fill it from the first meta graph
    let mut parsed = ParsedModel { format_name: "tensorflow_saved_model".to_string(), operations: Vec::new(), signatures: Vec::new(), transformed_column_names: Vec::new() };
    // Loop block: for the first meta graph found, decode it - Purpose: Use the serving meta graph, which is the first one in exports
    // For each field of the SavedModel - Purpose: Find meta graphs
    for field in protocol_buffer_reader_parse_fields(&bytes, &graph_location)? {
        // Conditional block: field two holds a meta graph and only the first is read - Purpose: Keep the reader simple and deterministic
        // Check for a meta graph field - Purpose: Select it
        if let (2, WireValue::Bytes(meta_graph)) = (field.number, field.value) {
            // Decode the meta graph - Purpose: Get the graph and signatures
            let (operations, signatures) = saved_model_reader_parse_meta_graph(meta_graph, &graph_location)?;
            // Store the operations - Purpose: Fill the parsed model
            parsed.operations = operations;
            // Store the signatures - Purpose: Fill the parsed model
            parsed.signatures = signatures;
            // Stop after the first meta graph - Purpose: Read one graph only
            break;
        }
    }
    // Return the assembled summary - Purpose: Add digests and assets
    model_assembler_assemble(parsed, adapter, location, scope, limits)
}
