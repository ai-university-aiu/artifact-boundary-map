// Module onnx_model_reader: reads an Open Neural Network Exchange model file - Purpose: Apply the same gates to ONNX models as to TensorFlow models, with no ONNX library
// Import the hex digest function - Purpose: Summarize initializer tensors by content
use crate::content_digest::content_digest_hex_of_bytes;
// Import the result type - Purpose: Return failures in the shared form
use crate::error_model::Outcome;
// Import the assembler - Purpose: Finish the summary
use crate::model_assembler::{model_assembler_assemble, ParsedModel};
// Import the model types - Purpose: Build operations and signatures
use crate::model_summary::{GraphOperation, ModelSummary, SignatureSummary};
// Import the half precision converters - Purpose: ONNX and TensorFlow share the same two sixteen bit float layouts
use crate::tensor_decoder::{tensor_decoder_bfloat16_to_f64, tensor_decoder_half_to_f64};
// Import the decoder helpers - Purpose: Walk the protocol buffer messages
use crate::protocol_buffer_reader::{protocol_buffer_reader_packed_varints, protocol_buffer_reader_parse_fields, protocol_buffer_reader_text, WireValue};
// Import the limits type - Purpose: Bound sizes
use crate::resource_limits::ResourceLimits;
// Import the storage helpers - Purpose: Read the model file
use crate::storage_adapter::{storage_adapter_read_bytes, StorageAdapter};
// Import the ordered map - Purpose: Map tensor names to producers
use std::collections::BTreeMap;
// Function onnx_model_reader_parse_attribute takes the bytes of an AttributeProto and returns its name and text form - Purpose: Normalize one node attribute
// Define a function called onnx_model_reader_parse_attribute - Purpose: Read one attribute
fn onnx_model_reader_parse_attribute(bytes: &[u8], location: &str) -> Outcome<(String, String)> {
    // Create an empty name - Purpose: Fill it from field one
    let mut name = String::new();
    // Create default text from a digest - Purpose: Cover unusual attribute kinds by content
    let mut text = format!("other:{}", content_digest_hex_of_bytes(bytes));
    // Create an empty integer list - Purpose: Collect repeated integers
    let mut integers: Vec<i64> = Vec::new();
    // Loop block: for each field, take the name or the value - Purpose: Decode every supported attribute kind
    // For each field - Purpose: Visit the whole message
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number and value shape - Purpose: Handle each kind
        // Select by number and value - Purpose: Pick the right decoder
        match (field.number, field.value) {
            // Field one is the name - Purpose: Identify the attribute
            (1, value) => name = protocol_buffer_reader_text(&value).unwrap_or_default(),
            // Field two is a float - Purpose: Compare floats exactly
            (2, WireValue::Fixed(bits)) => text = format!("f:{:08x}", bits),
            // Field three is an integer - Purpose: Keep integers readable
            (3, WireValue::Varint(number)) => text = format!("i:{}", number as i64),
            // Field four is a string - Purpose: Keep strings readable
            (4, WireValue::Bytes(raw)) => text = format!("s:{}", String::from_utf8_lossy(raw)),
            // Field eight holds integers one by one - Purpose: Collect them
            (8, WireValue::Varint(number)) => integers.push(number as i64),
            // Field eight may be packed - Purpose: Collect them
            (8, WireValue::Bytes(packed)) => integers.extend(protocol_buffer_reader_packed_varints(packed, location)?),
            // Ignore other fields - Purpose: Tolerate extras
            _ => {}
        }
    }
    // Conditional block: an integer list becomes comma-joined text - Purpose: Let the catalog read axes
    // Check for integers - Purpose: Detect list attributes
    if !integers.is_empty() {
        // Join the integers - Purpose: Provide the axes text
        text = integers.iter().map(|number| number.to_string()).collect::<Vec<String>>().join(",");
    }
    // Return the pair - Purpose: Hand it to the caller
    Ok((name, text))
}
// Function onnx_model_reader_parse_node takes the bytes of a NodeProto and an index and returns the operation and its output names - Purpose: Decode one node
// Define a function called onnx_model_reader_parse_node - Purpose: Read one operation
fn onnx_model_reader_parse_node(bytes: &[u8], index: usize, location: &str) -> Outcome<(GraphOperation, Vec<String>, Vec<String>)> {
    // Create an empty operation - Purpose: Fill it from the fields
    let mut operation = GraphOperation { name: String::new(), op_type: String::new(), inputs: Vec::new(), attributes: BTreeMap::new() };
    // Create an empty list of input tensor names - Purpose: Resolve them later to producers
    let mut input_tensors: Vec<String> = Vec::new();
    // Create an empty list of output tensor names - Purpose: Register this node as their producer
    let mut output_tensors: Vec<String> = Vec::new();
    // Loop block: for each field of the node, store it - Purpose: Read inputs, outputs, name, type, and attributes
    // For each field - Purpose: Visit the whole node
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number - Purpose: Handle each part
        // Select by number and value - Purpose: Pick the right part
        match (field.number, field.value) {
            // Field one is an input tensor - Purpose: Record the edge
            (1, value) => input_tensors.push(protocol_buffer_reader_text(&value).unwrap_or_default()),
            // Field two is an output tensor - Purpose: Record the products
            (2, value) => output_tensors.push(protocol_buffer_reader_text(&value).unwrap_or_default()),
            // Field three is the node name - Purpose: Identify the operation
            (3, value) => operation.name = protocol_buffer_reader_text(&value).unwrap_or_default(),
            // Field four is the operation type - Purpose: Classify the operation
            (4, value) => operation.op_type = protocol_buffer_reader_text(&value).unwrap_or_default(),
            // Field five is an attribute - Purpose: Record the setting
            (5, WireValue::Bytes(attribute)) => { let (key, text) = onnx_model_reader_parse_attribute(attribute, location)?; operation.attributes.insert(key, text); }
            // Ignore other fields - Purpose: Tolerate documentation strings
            _ => {}
        }
    }
    // Conditional block: a constant node may hold the axes of a later reduction - Purpose: Read them as we read an initializer
    // Check for a constant node - Purpose: Only it holds a value this way
    if operation.op_type == "Constant" {
        // Read its integers into keys the graph digest skips - Purpose: Pinned digests stay the same
        onnx_model_reader_read_constant(bytes, &mut operation, location)?;
    }
    // Conditional block: unnamed nodes get a stable generated name - Purpose: Every operation needs a unique name
    // Check for an empty name - Purpose: Detect unnamed nodes
    if operation.name.is_empty() {
        // Generate a name from the position - Purpose: Keep names stable
        operation.name = format!("node_{}", index);
    }
    // Return the node and its tensors - Purpose: Hand them to the caller
    Ok((operation, input_tensors, output_tensors))
}
// Function onnx_model_reader_read_constant takes the bytes of a Constant node and its operation and stores the integers it holds - Purpose: Exporters often write reduction axes this way
// Define a function called onnx_model_reader_read_constant - Purpose: Read one constant node
fn onnx_model_reader_read_constant(bytes: &[u8], operation: &mut GraphOperation, location: &str) -> Outcome<()> {
    // Loop block: find the attribute that carries the value - Purpose: It is a tensor, a list, or one number
    // For each field of the node - Purpose: Visit the attributes
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Conditional block: only attributes matter - Purpose: Field five of a node is an attribute
        // Check for an attribute - Purpose: Skip the other fields
        if let (5, WireValue::Bytes(attribute)) = (field.number, field.value) {
            // Take the name and text form - Purpose: Learn which kind of value this is
            let (key, text) = onnx_model_reader_parse_attribute(attribute, location)?;
            // Match block: each kind of constant keeps its integers elsewhere - Purpose: Gather them
            // Select by the attribute name - Purpose: Pick the reading
            match key.as_str() {
                // A tensor sits in field five of the attribute - Purpose: Read it as an initializer
                "value" => for inner in protocol_buffer_reader_parse_fields(attribute, location)? {
                    // Conditional block: only the tensor field holds numbers - Purpose: Skip the name and kind
                    // Check for the tensor - Purpose: Decode it
                    if let (5, WireValue::Bytes(tensor)) = (inner.number, inner.value) {
                        // Copy the integers and the markers - Purpose: Skip the content digest of the tensor
                        for (name, value) in onnx_model_reader_parse_initializer(tensor, location)?.attributes {
                            // Store the integers under the skipped key - Purpose: Keep the digest unchanged
                            if name == "value_integers" { operation.attributes.insert("_value_integers".to_string(), value); } else if name.starts_with('_') { operation.attributes.insert(name, value); }
                        }
                    }
                },
                // A list of integers is already comma joined text - Purpose: An empty list has no digits
                "value_ints" => {
                    // Mark a list that holds nothing - Purpose: An empty axes list means every axis
                    if text.starts_with("other:") { operation.attributes.insert("_empty".to_string(), "true".to_string()); }
                    // Store the digits under the skipped key - Purpose: Keep the digest unchanged
                    operation.attributes.insert("_value_integers".to_string(), if text.starts_with("other:") { String::new() } else { text });
                }
                // A single integer carries a prefix - Purpose: Remove it
                "value_int" => { operation.attributes.insert("_value_integers".to_string(), text.trim_start_matches("i:").to_string()); }
                // Other kinds hold no axes - Purpose: Leave them unread
                _ => {}
            }
        }
    }
    // Report success - Purpose: Continue with the node
    Ok(())
}
// Function onnx_model_reader_parse_initializer takes the bytes of a TensorProto and returns a constant operation - Purpose: Model weights and constants as constant operations
// Define a function called onnx_model_reader_parse_initializer - Purpose: Read one initializer
fn onnx_model_reader_parse_initializer(bytes: &[u8], location: &str) -> Outcome<GraphOperation> {
    // Create an empty constant - Purpose: Fill it from the fields
    let mut operation = GraphOperation { name: String::new(), op_type: "Const".to_string(), inputs: Vec::new(), attributes: BTreeMap::new() };
    // Create a number called data_type with initial value zero - Purpose: Know how to read raw data
    let mut data_type: u64 = 0;
    // Create an empty integer list - Purpose: Collect integer values
    let mut integers: Vec<i64> = Vec::new();
    // Create an empty number list - Purpose: Collect single and double precision values, to tell an identity constant from any other
    let mut numbers: Vec<f64> = Vec::new();
    // Loop block: for each field, take the name, type, or values - Purpose: Read what the catalog needs
    // For each field - Purpose: Visit the whole message
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number - Purpose: Handle each part
        // Select by number and value - Purpose: Pick the right part
        match (field.number, field.value) {
            // Field one is a dimension, and a zero means the tensor holds nothing - Purpose: Tell an empty list from unread data
            (1, WireValue::Varint(0)) => { operation.attributes.insert("_empty".to_string(), "true".to_string()); }
            // Field two is the data type - Purpose: Know how to read raw data
            (2, WireValue::Varint(kind)) => data_type = kind,
            // Field seven holds packed 64-bit integers - Purpose: Read axes
            (7, WireValue::Bytes(packed)) => integers.extend(protocol_buffer_reader_packed_varints(packed, location)?),
            // Field eight is the tensor name - Purpose: Identify the constant
            (8, value) => operation.name = protocol_buffer_reader_text(&value).unwrap_or_default(),
            // Field nine holds raw 64-bit integers - Purpose: Read axes stored as raw data
            (9, WireValue::Bytes(raw)) if data_type == 7 => integers.extend(raw.chunks_exact(8).map(|chunk| i64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))),
            // Field nine holds raw single precision numbers - Purpose: Read a constant used as an arithmetic operand
            (9, WireValue::Bytes(raw)) if data_type == 1 => numbers.extend(raw.chunks_exact(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])) as f64)),
            // Field nine holds raw double precision numbers - Purpose: Read a constant used as an arithmetic operand
            (9, WireValue::Bytes(raw)) if data_type == 11 => numbers.extend(raw.chunks_exact(8).map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))),
            // Field nine holds raw half precision numbers - Purpose: Read a constant stored as ONNX FLOAT16
            (9, WireValue::Bytes(raw)) if data_type == 10 => numbers.extend(raw.chunks_exact(2).map(|chunk| tensor_decoder_half_to_f64(u16::from_le_bytes(chunk.try_into().unwrap_or([0; 2]))))),
            // Field nine holds raw bfloat16 numbers - Purpose: Read a constant stored as ONNX BFLOAT16
            (9, WireValue::Bytes(raw)) if data_type == 16 => numbers.extend(raw.chunks_exact(2).map(|chunk| tensor_decoder_bfloat16_to_f64(u16::from_le_bytes(chunk.try_into().unwrap_or([0; 2]))))),
            // Field four holds packed single precision numbers, written apart from the raw bytes - Purpose: Read a constant some writers store this way
            (4, WireValue::Bytes(packed)) => numbers.extend(packed.chunks_exact(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])) as f64)),
            // Field ten holds packed double precision numbers, written apart from the raw bytes - Purpose: Read a constant some writers store this way
            (10, WireValue::Bytes(packed)) => numbers.extend(packed.chunks_exact(8).map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))),
            // Ignore other fields - Purpose: Tolerate data this tool has no use for
            _ => {}
        }
    }
    // Describe every field except the name - Purpose: Make the digest independent of what the constant is called
    let nameless: Vec<String> = protocol_buffer_reader_parse_fields(bytes, location)?.iter().filter(|field| field.number != 8).map(|field| format!("{}:{:?}", field.number, field.value)).collect();
    // Store a digest of the tensor content - Purpose: Detect changed constants
    operation.attributes.insert("value".to_string(), format!("tensor:{}", content_digest_hex_of_bytes(nameless.join(";").as_bytes())));
    // Store the integers as text - Purpose: Let the catalog read them
    operation.attributes.insert("value_integers".to_string(), integers.iter().map(|number| number.to_string()).collect::<Vec<String>>().join(","));
    // Store the numbers as text - Purpose: Let a reader tell an identity constant from any other
    operation.attributes.insert("value_floats".to_string(), numbers.iter().map(|number| number.to_string()).collect::<Vec<String>>().join(","));
    // Return the constant - Purpose: Hand it to the caller
    Ok(operation)
}
// Function onnx_model_reader_parse_graph takes the bytes of a GraphProto and returns the operations and the signature - Purpose: Convert an ONNX graph to the common description
// Define a function called onnx_model_reader_parse_graph - Purpose: Read the graph
fn onnx_model_reader_parse_graph(bytes: &[u8], location: &str) -> Outcome<(Vec<GraphOperation>, SignatureSummary)> {
    // Create an empty node list - Purpose: Collect the nodes
    let mut nodes: Vec<(GraphOperation, Vec<String>, Vec<String>)> = Vec::new();
    // Create an empty initializer list - Purpose: Collect the constants
    let mut initializers: Vec<GraphOperation> = Vec::new();
    // Create an empty input name list - Purpose: Collect graph inputs
    let mut input_names: Vec<String> = Vec::new();
    // Create an empty output name list - Purpose: Collect graph outputs
    let mut output_names: Vec<String> = Vec::new();
    // Loop block: for each field of the graph, collect nodes, initializers, inputs, and outputs - Purpose: Read all four parts
    // For each field - Purpose: Visit the whole graph
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number - Purpose: Route each part
        // Select by number and value - Purpose: Pick the right part
        match (field.number, field.value) {
            // Field one is a node - Purpose: Decode it
            (1, WireValue::Bytes(node)) => nodes.push(onnx_model_reader_parse_node(node, nodes.len(), location)?),
            // Field five is an initializer - Purpose: Decode it
            (5, WireValue::Bytes(tensor)) => initializers.push(onnx_model_reader_parse_initializer(tensor, location)?),
            // Fields eleven and twelve are graph inputs and outputs - Purpose: Read their names
            (11, WireValue::Bytes(info)) | (12, WireValue::Bytes(info)) => {
                // Take the name from field one - Purpose: Identify the value
                let name = protocol_buffer_reader_parse_fields(info, location)?.iter().find(|inner| inner.number == 1).and_then(|inner| protocol_buffer_reader_text(&inner.value)).unwrap_or_default();
                // File the name under inputs or outputs - Purpose: Keep the lists apart
                if field.number == 11 { input_names.push(name); } else { output_names.push(name); }
            }
            // Ignore other fields - Purpose: Tolerate documentation
            _ => {}
        }
    }
    // Create an empty producer map - Purpose: Resolve tensor names to operation names
    let mut producers: BTreeMap<String, String> = BTreeMap::new();
    // Register each initializer as its own producer - Purpose: Constants produce tensors of the same name
    for initializer in &initializers { producers.insert(initializer.name.clone(), initializer.name.clone()); }
    // Keep graph inputs that are not initializers - Purpose: Only real inputs receive requests
    let data_inputs: Vec<String> = input_names.into_iter().filter(|name| !producers.contains_key(name)).collect();
    // Register each input as its own producer - Purpose: Inputs produce tensors of the same name
    for name in &data_inputs { producers.insert(name.clone(), name.clone()); }
    // Register each node as the producer of its outputs - Purpose: Resolve edges between nodes
    for (operation, _, outputs) in &nodes { for output in outputs { producers.insert(output.clone(), operation.name.clone()); } }
    // Create placeholder operations for the inputs - Purpose: Match the TensorFlow description
    let mut operations: Vec<GraphOperation> = data_inputs.iter().map(|name| GraphOperation { name: name.clone(), op_type: "Placeholder".to_string(), inputs: vec![], attributes: BTreeMap::new() }).collect();
    // Add the constants - Purpose: Include them in the graph
    operations.extend(initializers);
    // Loop block: add each node with its inputs resolved to producing operations - Purpose: Build the data edges
    // For each node - Purpose: Resolve its inputs
    for (mut operation, inputs, _) in nodes {
        // Replace tensor names with producer names - Purpose: Name the producing operations
        operation.inputs = inputs.iter().filter(|name| !name.is_empty()).map(|name| producers.get(name).cloned().unwrap_or_else(|| name.clone())).collect();
        // Add the operation - Purpose: Include it in the graph
        operations.push(operation);
    }
    // Build the single signature - Purpose: ONNX models have one set of inputs and outputs
    let signature = SignatureSummary { name: "default".to_string(), inputs: data_inputs.iter().map(|name| (name.clone(), name.clone())).collect(), outputs: output_names.iter().map(|name| (name.clone(), producers.get(name).cloned().unwrap_or_else(|| name.clone()))).collect() };
    // Return the operations and signature - Purpose: Hand them to the caller
    Ok((operations, signature))
}
// Function onnx_model_reader_read_onnx_model takes an adapter, a location, a scope, and limits and returns a model summary - Purpose: The public entry for reading an ONNX file
// Define a function called onnx_model_reader_read_onnx_model - Purpose: Read one ONNX model
pub fn onnx_model_reader_read_onnx_model(adapter: &dyn StorageAdapter, location: &str, scope: Option<&str>, limits: &ResourceLimits) -> Outcome<ModelSummary> {
    // Read the file within the limit - Purpose: Bound memory use
    let bytes = storage_adapter_read_bytes(adapter, location, limits.maximum_graph_bytes)?;
    // Create an empty parsed model - Purpose: Fill it from the graph field
    let mut parsed = ParsedModel { format_name: "onnx".to_string(), operations: Vec::new(), signatures: Vec::new(), transformed_column_names: Vec::new() };
    // Loop block: field seven of the model holds the graph - Purpose: Find and decode it
    // For each field - Purpose: Visit the whole model
    for field in protocol_buffer_reader_parse_fields(&bytes, location)? {
        // Conditional block: only the graph field matters - Purpose: Skip producer and version metadata
        // Check for the graph field - Purpose: Select it
        if let (7, WireValue::Bytes(graph)) = (field.number, field.value) {
            // Decode the graph - Purpose: Get operations and the signature
            let (operations, signature) = onnx_model_reader_parse_graph(graph, location)?;
            // Store the operations - Purpose: Fill the parsed model
            parsed.operations = operations;
            // Store the signature - Purpose: Fill the parsed model
            parsed.signatures = vec![signature];
        }
    }
    // Return the assembled summary - Purpose: Add digests
    model_assembler_assemble(parsed, adapter, location, scope, limits)
}
