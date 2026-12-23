// Module inspect_command: runs the inspect command - Purpose: Report what is on a boundary without judging it
// Import the inspection function - Purpose: Build the graph
use crate::boundary_graph::boundary_graph_inspect_artifacts;
// Import the command line helpers - Purpose: Read flags and write output
use crate::command_line::{command_line_emit, command_line_limits, Flags, OutputSink};
// Import the canonical JSON writer - Purpose: Write identical bytes for identical inputs
use crate::content_digest::content_digest_canonical_json;
// Import the DOT writer - Purpose: Support --format dot
use crate::dot_writer::dot_writer_write_dot;
// Import the error helpers - Purpose: Report bad flags
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the adapter chooser - Purpose: Refuse cloud locations with no adapter
use crate::storage_adapter::storage_adapter_choose_adapter;
// Function inspect_command_run takes flags and a sink and returns the exit code - Purpose: Implement the command
// Define a function called inspect_command_run - Purpose: Run inspect
pub fn inspect_command_run(flags: &Flags, sink: &dyn OutputSink) -> Outcome<i32> {
    // Create an empty list of kind and location pairs - Purpose: Collect the artifacts to read
    let mut items: Vec<(String, String)> = Vec::new();
    // Loop block: collect each artifact flag that was given - Purpose: Support the four artifact kinds
    // For each artifact flag - Purpose: Check it
    for kind in ["saved_model", "transform_function", "onnx_model", "artifact_declaration"] {
        // Conditional block: a given flag adds an item - Purpose: Read what was supplied
        // Check for the flag - Purpose: Add the item
        if let Some(location) = flags.get(kind) {
            // Refuse cloud forms with no adapter - Purpose: Fail closed
            storage_adapter_choose_adapter(location)?;
            // Add the pair - Purpose: Read it later
            items.push((kind.to_string(), location.clone()));
        }
    }
    // Conditional block: at least one artifact is required - Purpose: Spec says at least one is required
    // Check for an empty list - Purpose: Detect the mistake
    if items.is_empty() {
        // Return an error - Purpose: Exit with code two
        return Err(error_model_new(ErrorKind::InputUnreadable, "Give at least one of --saved_model, --transform_function, --onnx_model, or --artifact_declaration.", "", "Name the artifact you want to inspect."));
    }
    // Take the scope name - Purpose: Find embedded transforms
    let scope = flags.get("transform_scope_name").cloned().unwrap_or_else(|| "transform_features_layer".to_string());
    // Choose the adapter - Purpose: Read the artifacts
    let adapter = storage_adapter_choose_adapter(&items[0].1)?;
    // Inspect the artifacts - Purpose: Build the graph
    let (graph, _records) = boundary_graph_inspect_artifacts(&*adapter, &items, &scope, &command_line_limits(flags)?)?;
    // Choose the output form - Purpose: Support json and dot
    let text = match flags.get("format").map(|text| text.as_str()).unwrap_or("json") {
        // Write canonical JSON - Purpose: The default form
        "json" => content_digest_canonical_json(&serde_json::to_value(&graph).unwrap_or_default()),
        // Write DOT - Purpose: Draw the graph
        "dot" => dot_writer_write_dot(&graph),
        // Refuse other formats - Purpose: Exit with code two
        other => return Err(error_model_new(ErrorKind::UnsupportedFormat, &format!("The format {} is not one of json or dot.", other), "", "Choose json or dot.")),
    };
    // Write the output with one final newline - Purpose: Deliver the result
    command_line_emit(&format!("{}{}", text, if text.ends_with('\n') { "" } else { "\n" }), flags.get("output"), sink)?;
    // Return zero - Purpose: Inspection finished
    Ok(0)
}
