// Module print_schema_command: runs the print_schema command - Purpose: Publish the JSON schemas to anyone who asks
// Import the command line helpers - Purpose: Write output
use crate::command_line::{command_line_emit, Flags, OutputSink};
// Import the canonical JSON writer - Purpose: Write the combined document
use crate::content_digest::content_digest_canonical_json;
// Import the error helpers - Purpose: Report unknown names
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the schema catalog - Purpose: Read the schemas
use crate::schema_catalog::{schema_catalog_schema_text, SCHEMA_NAMES};
// Function print_schema_command_run takes flags and a sink and returns the exit code - Purpose: Implement the command
// Define a function called print_schema_command_run - Purpose: Run print_schema
pub fn print_schema_command_run(flags: &Flags, sink: &dyn OutputSink) -> Outcome<i32> {
    // Conditional block: --all prints every schema in one document keyed by name - Purpose: Support --all
    // Check the flag - Purpose: Select the all form
    if flags.contains_key("all") {
        // Create an empty map - Purpose: Collect the schemas
        let mut combined = serde_json::Map::new();
        // Loop block: add each schema under its name - Purpose: Include all eight
        // For each name - Purpose: Add it
        for name in SCHEMA_NAMES {
            // Parse and add the schema - Purpose: Keep valid JSON
            combined.insert(name.to_string(), serde_json::from_str(schema_catalog_schema_text(name).unwrap_or("null")).unwrap_or_default());
        }
        // Print the combined document - Purpose: Deliver the result
        command_line_emit(&format!("{}\n", content_digest_canonical_json(&serde_json::Value::Object(combined))), None, sink)?;
        // Return zero - Purpose: Printing succeeded
        return Ok(0);
    }
    // Take the requested name - Purpose: Look it up
    let name = flags.get("name").cloned().unwrap_or_default();
    // Find the schema or report the unknown name - Purpose: Exit with code two for unknown names
    let Some(text) = schema_catalog_schema_text(&name) else {
        // Return an error - Purpose: Tell the reader the choices
        return Err(error_model_new(ErrorKind::UnsupportedFormat, &format!("There is no schema named {}. The names are {}.", name, SCHEMA_NAMES.join(", ")), "", "Choose one of the listed names or use --all."));
    };
    // Print the schema text - Purpose: Deliver the result
    command_line_emit(text, None, sink)?;
    // Return zero - Purpose: Printing succeeded
    Ok(0)
}
