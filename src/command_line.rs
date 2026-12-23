// Module command_line: parses arguments and turns results into exit codes - Purpose: Hide how flags are read and how failures become exit codes
// Import the clock helpers - Purpose: Read the as_of flag and the current time
use crate::clock::{clock_format_instant, clock_parse_instant, Clock};
// Import the error helpers - Purpose: Map failures to exit codes
use crate::error_model::{error_model_document, error_model_exit_code, error_model_new, ErrorKind, Outcome};
// Import the initialize_contract handler - Purpose: Dispatch to it
use crate::initialize_contract_command::initialize_contract_command_run;
// Import the inspect handler - Purpose: Dispatch to it
use crate::inspect_command::inspect_command_run;
// Import the print_schema handler - Purpose: Dispatch to it
use crate::print_schema_command::print_schema_command_run;
// Import the render handler - Purpose: Dispatch to it
use crate::render_command::render_command_run;
// Import the limits - Purpose: Read the limit flags
use crate::resource_limits::{resource_limits_default, ResourceLimits};
// Import the serve handler - Purpose: Dispatch to it
use crate::rest_interface::rest_interface_serve;
// Import the adapter chooser - Purpose: Refuse cloud locations that have no adapter
use crate::storage_adapter::storage_adapter_choose_adapter;
// Import the verify_boundary handler - Purpose: Dispatch to it
use crate::verify_boundary_command::verify_boundary_command_run;
// Import the list_waivers handler - Purpose: Dispatch to it
use crate::waiver_command::waiver_command_run;
// Import the ordered map - Purpose: Hold parsed flags
use std::collections::BTreeMap;
// Define a trait called OutputSink - Purpose: Let tests replace the console with a recorder
pub trait OutputSink {
    // Method write_output - Purpose: Send text to standard output
    fn write_output(&self, text: &str);
    // Method write_error - Purpose: Send text to standard error
    fn write_error(&self, text: &str);
}
// Define a structure called ConsoleSink - Purpose: The real console
pub struct ConsoleSink;
// Implement OutputSink for ConsoleSink - Purpose: Print to the real streams
impl OutputSink for ConsoleSink {
    // Print text to standard output - Purpose: Show results
    fn write_output(&self, text: &str) { print!("{}", text); }
    // Print text to standard error - Purpose: Show errors
    fn write_error(&self, text: &str) { eprint!("{}", text); }
}
// Define a type alias called CommandRow - Purpose: Name one row of the command table so the table type stays readable
type CommandRow = (&'static str, &'static [(&'static str, bool)], &'static [&'static str]);
// Define a type alias called Flags - Purpose: Hold flag names and values
pub type Flags = BTreeMap<String, String>;
// Table of commands, each with its flags (name and whether it takes a value) and its required flags - Purpose: Declare the whole command line in one place
// Create a constant table called COMMANDS - Purpose: List every command
const COMMANDS: [CommandRow; 7] = [
    // Row for verify_boundary - Purpose: Judge a boundary
    ("verify_boundary", &[("contract", true), ("runtime_manifest", true), ("saved_model", true), ("transform_function", true), ("waivers", true), ("strict", false), ("format", true), ("output", true), ("as_of", true), ("maximum_graph_bytes", true), ("maximum_node_count", true), ("maximum_waiver_days", true)], &["contract", "runtime_manifest"]),
    // Row for inspect - Purpose: Report what is on the boundary
    ("inspect", &[("saved_model", true), ("transform_function", true), ("onnx_model", true), ("artifact_declaration", true), ("output", true), ("format", true), ("transform_scope_name", true), ("maximum_graph_bytes", true), ("maximum_node_count", true)], &[]),
    // Row for render - Purpose: Draw a picture
    ("render", &[("input", true), ("output", true), ("format", true)], &["input", "output"]),
    // Row for list_waivers - Purpose: List exceptions
    ("list_waivers", &[("contract", true), ("as_of", true), ("fail_on_expired", false)], &["contract"]),
    // Row for print_schema - Purpose: Print a schema
    ("print_schema", &[("name", true), ("all", false)], &[]),
    // Row for initialize_contract - Purpose: Write a draft contract
    ("initialize_contract", &[("saved_model", true), ("transform_function", true), ("output", true), ("overwrite", false), ("transform_scope_name", true)], &["saved_model", "output"]),
    // Row for serve - Purpose: Run the web interface
    ("serve", &[("listen_address", true), ("storage_roots", true), ("bearer_token_location", true), ("tls_certificate_location", true), ("tls_private_key_location", true)], &[]),
];
// Function command_line_parse_flags takes the arguments after the command name and the allowed flags and returns the parsed flags - Purpose: Read snake_case flags without any outside library
// Define a function called command_line_parse_flags - Purpose: Parse one command's flags
pub fn command_line_parse_flags(arguments: &[String], allowed: &[(&str, bool)]) -> Result<Flags, String> {
    // Create an empty flag map - Purpose: Collect the flags
    let mut flags: Flags = BTreeMap::new();
    // Create a number called index with initial value zero - Purpose: Walk the arguments
    let mut index = 0;
    // Loop block: read each argument as a flag, with a value when the flag takes one - Purpose: Parse the whole list
    // Check that arguments remain - Purpose: Stop at the end
    while index < arguments.len() {
        // Take the flag name - Purpose: Reject stray words
        let name = arguments[index].strip_prefix("--").ok_or_else(|| format!("The argument {} is not a flag that starts with two dashes.", arguments[index]))?;
        // Find the flag in the table - Purpose: Reject unknown flags
        let Some((_, takes_value)) = allowed.iter().find(|(known, _)| *known == name) else { return Err(format!("The flag --{} is not known for this command.", name)) };
        // Conditional block: flags that take a value read the next argument - Purpose: Pair names with values
        // Check the flag kind - Purpose: Choose how to read it
        if *takes_value {
            // Take the next argument - Purpose: Read the value
            let value = arguments.get(index + 1).ok_or_else(|| format!("The flag --{} needs a value.", name))?;
            // Store the pair - Purpose: Keep the flag
            flags.insert(name.to_string(), value.clone());
            // Skip the flag and its value - Purpose: Move on
            index += 2;
        // Otherwise the flag stands alone - Purpose: Read a switch
        } else {
            // Store the switch - Purpose: Keep the flag
            flags.insert(name.to_string(), "true".to_string());
            // Skip the flag - Purpose: Move on
            index += 1;
        }
    }
    // Return the flags - Purpose: Hand them to the caller
    Ok(flags)
}
// Function command_line_required takes flags and a name and returns the value or a clear error - Purpose: Report a missing required flag in plain words
// Define a function called command_line_required - Purpose: Read a required flag
pub fn command_line_required(flags: &Flags, name: &str) -> Outcome<String> {
    // Return the value or an error - Purpose: Fail with exit code two
    flags.get(name).cloned().ok_or_else(|| error_model_new(ErrorKind::InputUnreadable, &format!("The flag --{} is required for this command.", name), "", "Run the program with --help to see every flag."))
}
// Function command_line_limits takes flags and returns the resource limits they set - Purpose: Read the limit flags with their defaults
// Define a function called command_line_limits - Purpose: Build the limits
pub fn command_line_limits(flags: &Flags) -> Outcome<ResourceLimits> {
    // Start from the defaults - Purpose: Change only what was given
    let mut limits = resource_limits_default();
    // Conditional block: a graph byte limit flag replaces the default - Purpose: Support --maximum_graph_bytes
    // Check for the flag - Purpose: Apply it
    if let Some(text) = flags.get("maximum_graph_bytes") {
        // Parse the number - Purpose: Reject bad values
        limits.maximum_graph_bytes = text.parse().map_err(|_| error_model_new(ErrorKind::InputUnreadable, "The flag --maximum_graph_bytes needs a whole number.", "", "Give the limit in bytes."))?;
    }
    // Conditional block: a node count flag replaces the default - Purpose: Support --maximum_node_count
    // Check for the flag - Purpose: Apply it
    if let Some(text) = flags.get("maximum_node_count") {
        // Parse the number - Purpose: Reject bad values
        limits.maximum_node_count = text.parse().map_err(|_| error_model_new(ErrorKind::InputUnreadable, "The flag --maximum_node_count needs a whole number.", "", "Give the limit as a count of operations."))?;
    }
    // Return the limits - Purpose: Hand them to the caller
    Ok(limits)
}
// Function command_line_as_of takes flags and a clock and returns the time in seconds and its text - Purpose: Fix the clock when --as_of is given so that runs repeat exactly
// Define a function called command_line_as_of - Purpose: Resolve the time of the run
pub fn command_line_as_of(flags: &Flags, clock: &dyn Clock) -> Outcome<(i64, String)> {
    // Conditional block: an explicit time is parsed and must be valid - Purpose: Fail closed on a bad date
    // Check for the flag - Purpose: Use it
    if let Some(text) = flags.get("as_of") {
        // Parse the time - Purpose: Reject bad dates
        let seconds = clock_parse_instant(text).ok_or_else(|| error_model_new(ErrorKind::InputUnreadable, "The flag --as_of is not a valid date.", "", "Write it like 2026-12-23T00:00:00Z."))?;
        // Return the time and its normal text - Purpose: Write one form of every date
        return Ok((seconds, clock_format_instant(seconds)));
    }
    // Read the clock - Purpose: Use the real time otherwise
    let seconds = clock.now_seconds();
    // Return the time and its text - Purpose: Hand them to the caller
    Ok((seconds, clock_format_instant(seconds)))
}
// Function command_line_emit takes text, an optional output location, and a sink and writes the text there - Purpose: Write results to a file or to standard output
// Define a function called command_line_emit - Purpose: Deliver one result
pub fn command_line_emit(text: &str, output: Option<&String>, sink: &dyn OutputSink) -> Outcome<()> {
    // Conditional block: an output location means write a file - Purpose: Support --output
    // Check for a location - Purpose: Write to it
    if let Some(location) = output {
        // Refuse cloud forms that have no adapter - Purpose: Fail closed rather than write nowhere
        storage_adapter_choose_adapter(location)?;
        // Write the file - Purpose: Save the result
        std::fs::write(location, text).map_err(|failure| error_model_new(ErrorKind::StorageUnreachable, &format!("The output could not be written: {}.", failure), location, "Check that the folder exists and may be written."))?;
        // Return success - Purpose: Nothing more to print
        return Ok(());
    }
    // Print the text - Purpose: Default to standard output
    sink.write_output(text);
    // Return success - Purpose: Finish
    Ok(())
}
// Function command_line_usage takes nothing and returns the usage text - Purpose: Answer --help with every command and flag
// Define a function called command_line_usage - Purpose: Build the help text
fn command_line_usage() -> String {
    // Start the help text - Purpose: Say what the program does
    let mut text = String::from("artifact_boundary_map checks the handoff from training to serving.\nUsage: artifact_boundary_map <command> [flags]\nCommands and flags:\n");
    // Loop block: list each command with its flags - Purpose: Document the whole command line
    // For each command - Purpose: List it
    for (name, flags, _) in COMMANDS {
        // Write the command and its flags - Purpose: Show what is allowed
        text.push_str(&format!("  {}: {}\n", name, flags.iter().map(|(flag, _)| format!("--{}", flag)).collect::<Vec<String>>().join(" ")));
    }
    // Mention the global flag - Purpose: Document --version
    text.push_str("Global flag: --version prints the tool version.\n");
    // Return the text - Purpose: Hand it to the caller
    text
}
// Function command_line_dispatch takes a command name, its flags, a clock, and a sink and runs the command - Purpose: Call the module that implements each command
// Define a function called command_line_dispatch - Purpose: Route one command
fn command_line_dispatch(name: &str, flags: &Flags, clock: &dyn Clock, sink: &dyn OutputSink) -> Outcome<i32> {
    // Match block: choose the handler by command name - Purpose: One module per command
    // Select by name - Purpose: Choose the handler
    match name {
        // Run verify_boundary - Purpose: Judge a boundary
        "verify_boundary" => verify_boundary_command_run(flags, clock, sink),
        // Run inspect - Purpose: Report a boundary
        "inspect" => inspect_command_run(flags, sink),
        // Run render - Purpose: Draw a boundary
        "render" => render_command_run(flags, sink),
        // Run list_waivers - Purpose: List exceptions
        "list_waivers" => waiver_command_run(flags, clock, sink),
        // Run print_schema - Purpose: Print schemas
        "print_schema" => print_schema_command_run(flags, sink),
        // Run initialize_contract - Purpose: Write a draft contract
        "initialize_contract" => initialize_contract_command_run(flags, sink),
        // Run serve - Purpose: The web interface
        _ => rest_interface_serve(flags),
    }
}
// Function command_line_run takes the arguments, a clock, and a sink and returns the exit code - Purpose: The one entry point of the command line, with every failure turned into an exit code
// Define a function called command_line_run - Purpose: Run one command
pub fn command_line_run(arguments: &[String], clock: &dyn Clock, sink: &dyn OutputSink) -> i32 {
    // Take the first argument - Purpose: Choose between a flag and a command
    let first = arguments.first().map(|text| text.as_str()).unwrap_or("--help");
    // Conditional block: version and help answer immediately - Purpose: Support the global flags
    // Check for the global flags - Purpose: Answer them
    if first == "--version" || first == "--help" || first == "help" {
        // Print the version or the usage - Purpose: Satisfy the Specification
        sink.write_output(&if first == "--version" { format!("artifact_boundary_map {}\n", crate::boundary_report::TOOL_VERSION) } else { command_line_usage() });
        // Return zero - Purpose: Asking for help is success
        return 0;
    }
    // Find the command or report it unknown - Purpose: Refuse unknown commands
    let Some((name, allowed, required)) = COMMANDS.iter().find(|row| row.0 == first) else {
        // Print the known commands - Purpose: Help the reader
        sink.write_error(&format!("Unknown command {}. Known commands: {}.\n", first, COMMANDS.iter().map(|row| row.0).collect::<Vec<&str>>().join(", ")));
        // Return two - Purpose: Bad arguments are exit code two
        return 2;
    };
    // Parse the flags and check the required ones - Purpose: Reject bad arguments before any work
    let parsed = command_line_parse_flags(&arguments[1..], allowed).and_then(|flags| match required.iter().find(|flag| !flags.contains_key(**flag)) { Some(missing) => Err(format!("The flag --{} is required for {}.", missing, name)), None => Ok(flags) });
    // Take the flags or print the problem - Purpose: Exit with code two on bad arguments
    let flags = match parsed { Ok(flags) => flags, Err(message) => { sink.write_error(&format!("{}\n", message)); return 2; } };
    // Match block: a failure becomes an error document on standard error and an exit code - Purpose: Never show a stack trace
    // Run the command - Purpose: Do the work
    match command_line_dispatch(name, &flags, clock, sink) {
        // Success returns its own code - Purpose: Zero or one
        Ok(code) => code,
        // A failure - Purpose: Report it
        Err(error) => {
            // Print the error document - Purpose: Give people and libraries the same facts
            sink.write_error(&format!("{}\n", crate::content_digest::content_digest_canonical_json(&error_model_document(&error))));
            // Return the exit code of the error kind - Purpose: Follow the Specification table
            error_model_exit_code(error.kind)
        }
    }
}
