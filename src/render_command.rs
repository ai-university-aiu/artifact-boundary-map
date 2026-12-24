// Module render_command: runs the render command - Purpose: Draw a boundary picture from a graph or a report
// Import the command line helpers - Purpose: Read flags and write output
use crate::command_line::{command_line_emit, command_line_required, Flags, OutputSink};
// Import the graph record - Purpose: Hold the graph to draw
use crate::boundary_types::BoundaryGraph;
// Import the DOT writer - Purpose: Support --format dot
use crate::dot_writer::dot_writer_write_dot;
// Import the error helpers - Purpose: Report bad input
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the validator - Purpose: Check the input shape
use crate::schema_catalog::schema_catalog_validate_document;
// Import the storage helpers - Purpose: Read the input
use crate::storage_adapter::{storage_adapter_choose_adapter, storage_adapter_read_bytes};
// Import the SVG writer - Purpose: Support --format svg
use crate::svg_writer::svg_writer_write_svg;
// Import the strict JSON checker - Purpose: Refuse repeated keys in the graph or report
use crate::strict_json_checker::strict_json_checker_check_bytes;
// Function render_command_run takes flags and a sink and returns the exit code - Purpose: Implement the command
// Define a function called render_command_run - Purpose: Run render
pub fn render_command_run(flags: &Flags, sink: &dyn OutputSink) -> Outcome<i32> {
    // Read the input location - Purpose: Know what to draw
    let input = command_line_required(flags, "input")?;
    // Choose the adapter - Purpose: Refuse cloud forms with no adapter
    let adapter = storage_adapter_choose_adapter(&input)?;
    // Read the input within 64 megabytes - Purpose: Bound memory use
    let bytes = storage_adapter_read_bytes(&*adapter, &input, 64 * 1024 * 1024)?;
    // Refuse an object that repeats a key before parsing - Purpose: The JSON parser would silently keep the last value
    strict_json_checker_check_bytes(&bytes).map_err(|failure| error_model_new(ErrorKind::InputUnreadable, &format!("The input could not be read: {}.", failure), &input, "Remove or rename the repeated key so every key in an object appears once."))?;
    // Parse the input - Purpose: Read the document
    let document: serde_json::Value = serde_json::from_slice(&bytes).map_err(|failure| error_model_new(ErrorKind::InputUnreadable, &format!("The input is not valid JSON: {}.", failure), &input, "Give a graph or report written by this tool."))?;
    // Take the graph out of a report, or use the document itself - Purpose: Accept both documents
    let graph_value = if document.get("graph").is_some() { document["graph"].clone() } else { document.clone() };
    // Validate the graph - Purpose: Never draw a malformed graph
    let problems = schema_catalog_validate_document(&graph_value, "boundary_graph");
    // Conditional block: any problem is a schema violation - Purpose: Fail closed
    // Check for problems - Purpose: Detect bad input
    if !problems.is_empty() {
        // Return a schema_violation error - Purpose: Tell the reader what to fix
        return Err(error_model_new(ErrorKind::SchemaViolation, &format!("The input is not a boundary graph or report. {}", problems.iter().take(3).cloned().collect::<Vec<String>>().join(" ")), &input, "Run print_schema with the name boundary_graph."));
    }
    // Convert to the graph record - Purpose: Hand typed data to the writers
    let graph: BoundaryGraph = serde_json::from_value(graph_value).map_err(|failure| error_model_new(ErrorKind::SchemaViolation, &format!("The graph could not be understood: {}.", failure), &input, "Run print_schema with the name boundary_graph."))?;
    // Choose the output form - Purpose: Support svg and dot
    let text = match flags.get("format").map(|text| text.as_str()).unwrap_or("svg") {
        // Draw SVG - Purpose: The default form
        "svg" => svg_writer_write_svg(&graph),
        // Write DOT - Purpose: Support free graph programs
        "dot" => dot_writer_write_dot(&graph),
        // Refuse other formats - Purpose: Exit with code two
        other => return Err(error_model_new(ErrorKind::UnsupportedFormat, &format!("The format {} is not one of svg or dot.", other), "", "Choose svg or dot.")),
    };
    // Write the picture - Purpose: Deliver the result
    command_line_emit(&text, flags.get("output"), sink)?;
    // Return zero - Purpose: Rendering finished
    Ok(0)
}
