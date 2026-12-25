// Module graph_digest: the canonical digest of a model graph - Purpose: Give equal graphs equal digests whatever their node order, node names, or volatile metadata
// Import the digest functions - Purpose: Hash node text in the one shared way
use crate::content_digest::{content_digest_of_text, content_digest_hex_of_bytes};
// Import the error helpers - Purpose: Report graphs that are too deep
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the model types - Purpose: Read operations, signatures, and scopes
use crate::model_summary::{model_summary_in_scope, GraphOperation, SignatureSummary};
// Import the limits type - Purpose: Bound the recursion depth
use crate::resource_limits::ResourceLimits;
// Import ordered maps and sets - Purpose: Keep results deterministic
use std::collections::{BTreeMap, BTreeSet};
// Define a structure called DigestContext - Purpose: Hold what the recursive hashing needs
struct DigestContext<'a> {
    // Field by_name - Purpose: Find operations by name
    by_name: BTreeMap<&'a str, &'a GraphOperation>,
    // Field included - Purpose: Say which operations count toward the digest
    included: BTreeSet<&'a str>,
    // Field labels - Purpose: Name external inputs by their logical input name
    labels: &'a BTreeMap<String, String>,
    // Field maximum_depth - Purpose: Bound the recursion
    maximum_depth: usize,
}
// Function graph_digest_attribute_text takes an operation and returns its stable attribute text - Purpose: Leave out volatile metadata such as shared names and underscore attributes
// Define a function called graph_digest_attribute_text - Purpose: Normalize attributes for hashing
fn graph_digest_attribute_text(operation: &GraphOperation) -> String {
    // Return the sorted key and value pairs joined by semicolons without volatile keys - Purpose: Make equivalent exports hash alike
    operation.attributes.iter().filter(|(key, _)| !key.starts_with('_') && key.as_str() != "shared_name" && key.as_str() != "container").map(|(key, value)| format!("{}={}", key, value)).collect::<Vec<String>>().join(";")
}
// Function graph_digest_node_hash takes an operation name and returns the structural hash of that operation - Purpose: Hash by structure so that node names and order do not matter
// Define a function called graph_digest_node_hash - Purpose: Hash one node from its inputs recursively
fn graph_digest_node_hash(name: &str, context: &DigestContext, memo: &mut BTreeMap<String, String>, visiting: &mut BTreeSet<String>, depth: usize) -> Outcome<String> {
    // Conditional block: operations outside the hashed region are named by their label - Purpose: Make a subgraph hash independent of what feeds it
    // Check membership in the hashed region - Purpose: Detect external inputs
    if !context.included.contains(name) {
        // Return the label text - Purpose: Bind the digest to the logical input names
        return Ok(format!("external:{}", context.labels.get(name).cloned().unwrap_or_else(|| "unlabelled".to_string())));
    }
    // Conditional block: a memoized hash is reused - Purpose: Hash each node once
    // Look the node up in the memo - Purpose: Avoid repeated work
    if let Some(known) = memo.get(name) {
        // Return the stored hash - Purpose: Reuse the answer
        return Ok(known.clone());
    }
    // Conditional block: a node already being hashed means a cycle - Purpose: Stop endless recursion on loops in the graph
    // Mark the node as in progress and check it was new - Purpose: Detect cycles
    if !visiting.insert(name.to_string()) {
        // Return a fixed cycle marker - Purpose: Keep the digest finite and deterministic
        return Ok("cycle".to_string());
    }
    // Conditional block: very deep chains are refused - Purpose: Protect the stack from hostile graphs
    // Compare the depth with the limit - Purpose: Enforce the bounded resources requirement
    if depth > context.maximum_depth {
        // Return a resource_limit_exceeded error - Purpose: Fail safely
        return Err(error_model_new(ErrorKind::ResourceLimitExceeded, "The model graph is nested more deeply than the limit allows.", "", "Check that the file is a real export from a trusted source."));
    }
    // Take the operation record - Purpose: Read its inputs and attributes
    let operation = context.by_name[name];
    // Create an empty list of input hashes - Purpose: Collect them in input order
    let mut parts: Vec<String> = Vec::new();
    // Loop block: hash each input in order, because input order is part of an operation's meaning - Purpose: Include the structure above this node
    // For each input - Purpose: Recurse into it
    for input in &operation.inputs {
        // Add the input hash - Purpose: Build the node text
        parts.push(graph_digest_node_hash(input, context, memo, visiting, depth + 1)?);
    }
    // Take the node's own label if it has one - Purpose: Bind named inputs into the digest
    let label = context.labels.get(name).cloned().unwrap_or_default();
    // Build the node text - Purpose: Describe the node by structure only
    let text = format!("{}|{}|{}|{}", operation.op_type, graph_digest_attribute_text(operation), label, parts.join(","));
    // Hash the text - Purpose: Shorten the node description
    let hash = content_digest_hex_of_bytes(text.as_bytes());
    // Mark the node as finished - Purpose: Allow reuse by other branches
    visiting.remove(name);
    // Store the hash - Purpose: Hash each node once
    memo.insert(name.to_string(), hash.clone());
    // Return the hash - Purpose: Hand it to the parent node
    Ok(hash)
}
// Function graph_digest_compute takes operations, a region test, and labels and returns the digest or none when the region is empty - Purpose: Digest any region of a graph
// Define a function called graph_digest_compute - Purpose: Digest a chosen region
pub fn graph_digest_compute(operations: &[GraphOperation], region: &dyn Fn(&GraphOperation) -> bool, labels: &BTreeMap<String, String>, limits: &ResourceLimits) -> Outcome<Option<String>> {
    // Collect the names inside the region - Purpose: Know what to hash
    let included: BTreeSet<&str> = operations.iter().filter(|operation| region(operation)).map(|operation| operation.name.as_str()).collect();
    // Conditional block: an empty region has no digest - Purpose: Say plainly that there is nothing to hash
    // Check for an empty region - Purpose: Detect missing transforms
    if included.is_empty() {
        // Return none - Purpose: Report that no region exists
        return Ok(None);
    }
    // Build the context - Purpose: Provide lookups to the recursion
    let context = DigestContext { by_name: operations.iter().map(|operation| (operation.name.as_str(), operation)).collect(), included: included.clone(), labels, maximum_depth: limits.maximum_depth };
    // Create an empty memo - Purpose: Hash each node once
    let mut memo: BTreeMap<String, String> = BTreeMap::new();
    // Loop block: hash every included node - Purpose: Make sure disconnected nodes also count
    // For each included name - Purpose: Visit every node
    for name in &included {
        // Hash the node - Purpose: Fill the memo
        graph_digest_node_hash(name, &context, &mut memo, &mut BTreeSet::new(), 0)?;
    }
    // Collect the node hashes - Purpose: Combine them into one digest
    let mut hashes: Vec<&String> = included.iter().filter_map(|name| memo.get(*name)).collect();
    // Sort the hashes - Purpose: Ignore node order
    hashes.sort();
    // Return the digest of the sorted hashes - Purpose: One digest for the region
    Ok(Some(content_digest_of_text(&hashes.iter().map(|hash| hash.as_str()).collect::<Vec<&str>>().join("\n"))))
}
// Function graph_digest_node_hashes takes operations, input labels, and limits and returns the hash of each step other than an input - Purpose: Compare single steps of two graphs
// Define a function called graph_digest_node_hashes - Purpose: Hash every step with all it depends on
pub fn graph_digest_node_hashes(operations: &[GraphOperation], labels: &BTreeMap<String, String>, limits: &ResourceLimits) -> Outcome<BTreeMap<String, String>> {
    // Choose every step except the inputs - Purpose: Inputs are identified by their labels
    let included: BTreeSet<&str> = operations.iter().filter(|operation| operation.op_type != "Placeholder").map(|operation| operation.name.as_str()).collect();
    // Gather what the hashing needs - Purpose: One context for all steps
    let context = DigestContext { by_name: operations.iter().map(|operation| (operation.name.as_str(), operation)).collect(), included: included.clone(), labels, maximum_depth: limits.maximum_depth };
    // Remember finished hashes - Purpose: Visit each step once
    let mut memo: BTreeMap<String, String> = BTreeMap::new();
    // Loop block: for each step, hash it - Purpose: Fill the map
    for name in &included { graph_digest_node_hash(name, &context, &mut memo, &mut BTreeSet::new(), 0)?; }
    // Return the hashes by name - Purpose: Hand them to the caller
    Ok(memo)
}
// Function graph_digest_input_labels takes signatures and returns a map from receiving operation to its logical input label - Purpose: Name external inputs the same way in training and serving
// Define a function called graph_digest_input_labels - Purpose: Build the label map
pub fn graph_digest_input_labels(signatures: &[SignatureSummary]) -> BTreeMap<String, String> {
    // Create an empty map - Purpose: Collect labels
    let mut labels: BTreeMap<String, String> = BTreeMap::new();
    // Loop block: for each signature input, label its receiving operation - Purpose: Use the first signature's names for shared operations
    // For each signature - Purpose: Visit every input
    for signature in signatures {
        // For each input pair - Purpose: Record the label
        for (logical_name, operation_name) in &signature.inputs {
            // Add the label if none exists - Purpose: Keep the first name stable
            labels.entry(operation_name.clone()).or_insert_with(|| format!("input:{}", logical_name));
        }
    }
    // Return the map - Purpose: Hand it to the caller
    labels
}
// Function graph_digest_whole takes operations and signatures and returns the digest of the whole graph - Purpose: Fill the graph_digest field of an artifact record
// Define a function called graph_digest_whole - Purpose: Digest everything
pub fn graph_digest_whole(operations: &[GraphOperation], signatures: &[SignatureSummary], limits: &ResourceLimits) -> Outcome<String> {
    // Return the digest of all operations or empty text for an empty graph - Purpose: Always give a value
    Ok(graph_digest_compute(operations, &|_| true, &graph_digest_input_labels(signatures), limits)?.unwrap_or_default())
}
// Function graph_digest_transform takes operations, signatures, and an optional scope and returns the digest of the transform region - Purpose: Compare a serving transform with the training transform
// Define a function called graph_digest_transform - Purpose: Digest the frozen transform region
pub fn graph_digest_transform(operations: &[GraphOperation], signatures: &[SignatureSummary], scope: Option<&str>, limits: &ResourceLimits) -> Outcome<Option<String>> {
    // Create a region test that skips placeholders and, when a scope is given, keeps only that scope - Purpose: Hash the same region in a transform export and in a serving model
    let region = |operation: &GraphOperation| operation.op_type != "Placeholder" && scope.map(|name| model_summary_in_scope(&operation.name, name)).unwrap_or(true);
    // Return the digest of the region - Purpose: Provide the transform digest
    graph_digest_compute(operations, &region, &graph_digest_input_labels(signatures), limits)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the Chicago style canonical digest tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import the default limits - Purpose: Provide limits to the digest
    use crate::resource_limits::resource_limits_default;
    // Define a helper that builds an operation - Purpose: Keep tests short
    fn operation(name: &str, op_type: &str, inputs: &[&str], value: &str) -> GraphOperation {
        // Create an empty attribute map - Purpose: Hold the value
        let mut attributes = BTreeMap::new();
        // Add the value attribute - Purpose: Make constants differ
        attributes.insert("value".to_string(), value.to_string());
        // Return the operation - Purpose: Provide test data
        GraphOperation { name: name.to_string(), op_type: op_type.to_string(), inputs: inputs.iter().map(|input| input.to_string()).collect(), attributes }
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test with a long name - Purpose: Check the canonical form on a pair of equivalent graphs
    fn order_and_names_do_not_change_the_digest_but_a_constant_does() {
        // Create the first graph - Purpose: Provide a baseline
        let first = vec![operation("a", "Const", &[], "1"), operation("b", "Sub", &["a"], "")];
        // Create the same graph renamed and reordered - Purpose: Provide an equivalent graph
        let renamed = vec![operation("y", "Sub", &["x"], ""), operation("x", "Const", &[], "1")];
        // Create a graph with a different constant - Purpose: Provide a different graph
        let changed = vec![operation("a", "Const", &[], "2"), operation("b", "Sub", &["a"], "")];
        // Take the default limits - Purpose: Provide limits
        let limits = resource_limits_default();
        // Define a digest helper - Purpose: Keep assertions short
        let digest = |operations: &Vec<GraphOperation>| graph_digest_transform(operations, &[], None, &limits).unwrap().unwrap();
        // Assert equivalent graphs agree - Purpose: Prove names and order are ignored
        assert_eq!(digest(&first), digest(&renamed));
        // Assert a changed constant disagrees - Purpose: Prove real differences are caught
        assert_ne!(digest(&first), digest(&changed));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called cycles_and_empty_regions_are_handled - Purpose: Check hostile and empty graphs
    fn cycles_and_empty_regions_are_handled() {
        // Create a two-node loop - Purpose: Provide a cyclic graph
        let looped = vec![operation("a", "Add", &["b"], ""), operation("b", "Add", &["a"], "")];
        // Assert a digest is still produced - Purpose: Never loop forever
        assert!(graph_digest_transform(&looped, &[], None, &resource_limits_default()).unwrap().is_some());
        // Create only a placeholder - Purpose: Provide an empty transform region
        let placeholders = vec![operation("p", "Placeholder", &[], "")];
        // Assert no digest exists - Purpose: Report a missing transform plainly
        assert!(graph_digest_transform(&placeholders, &[], None, &resource_limits_default()).unwrap().is_none());
    }
}
