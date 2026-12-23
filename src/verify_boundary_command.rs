// Module verify_boundary_command: runs the verify_boundary command - Purpose: Judge a boundary against a contract and a runtime manifest
// Import the loader - Purpose: Read all the evidence
use crate::analysis_loader::{analysis_loader_load, LoaderRequest};
// Import the report functions - Purpose: Judge and write the result
use crate::boundary_report::{boundary_report_admission_verdict, boundary_report_assemble_report, ReportOptions};
// Import the command line helpers - Purpose: Read flags and write output
use crate::command_line::{command_line_as_of, command_line_emit, command_line_limits, command_line_required, Flags, OutputSink};
// Import the clock trait - Purpose: Read the time
use crate::clock::Clock;
// Import the canonical JSON writer - Purpose: Write identical bytes for identical reports
use crate::content_digest::content_digest_canonical_json;
// Import the DOT writer - Purpose: Support --format dot
use crate::dot_writer::dot_writer_write_dot;
// Import the error helpers - Purpose: Report bad flags
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the SARIF writer - Purpose: Support --format sarif
use crate::sarif_writer::sarif_writer_write_sarif;
// Import the adapter chooser - Purpose: Refuse cloud locations with no adapter
use crate::storage_adapter::storage_adapter_choose_adapter;
// Import the waiver file loader - Purpose: Read --waivers
use crate::waiver_registry::waiver_registry_load_waiver_file;
// Function verify_boundary_command_run takes flags, a clock, and a sink and returns the exit code - Purpose: Implement the command
// Define a function called verify_boundary_command_run - Purpose: Run verify_boundary
pub fn verify_boundary_command_run(flags: &Flags, clock: &dyn Clock, sink: &dyn OutputSink) -> Outcome<i32> {
    // Read the contract location - Purpose: Know where the promise is
    let contract_location = command_line_required(flags, "contract")?;
    // Read the manifest location - Purpose: Know what is deployed
    let manifest_location = command_line_required(flags, "runtime_manifest")?;
    // Choose the adapter for the contract - Purpose: Refuse cloud forms with no adapter
    let adapter = storage_adapter_choose_adapter(&contract_location)?;
    // Check the manifest location too - Purpose: Fail closed on unreachable forms
    storage_adapter_choose_adapter(&manifest_location)?;
    // Build the loader request - Purpose: Pass the flags to the loader
    let request = LoaderRequest { contract_location, manifest_location, saved_model_override: flags.get("saved_model").cloned(), transform_function_override: flags.get("transform_function").cloned(), limits: command_line_limits(flags)? };
    // Load the evidence - Purpose: Gather the artifacts
    let analysis = analysis_loader_load(&*adapter, &request)?;
    // Resolve the time of the run - Purpose: Judge waivers and stamp the report
    let (as_of_seconds, generated_at) = command_line_as_of(flags, clock)?;
    // Read the waiver file when given - Purpose: Apply waivers kept outside the contract
    let extra_waivers = match flags.get("waivers") { Some(location) => { storage_adapter_choose_adapter(location)?; waiver_registry_load_waiver_file(&*adapter, location)? } None => Vec::new() };
    // Read the longest waiver in days - Purpose: Keep exceptions temporary
    let maximum_waiver_days: i64 = flags.get("maximum_waiver_days").map(|text| text.parse().unwrap_or(-1)).unwrap_or(90);
    // Conditional block: a bad number is refused - Purpose: Fail closed on typos
    // Check the number - Purpose: Detect a bad value
    if maximum_waiver_days < 0 {
        // Return an error - Purpose: Exit with code two
        return Err(error_model_new(ErrorKind::InputUnreadable, "The flag --maximum_waiver_days needs a whole number of days.", "", "Write for example --maximum_waiver_days 90."));
    }
    // Judge the boundary - Purpose: Produce the report
    let report = boundary_report_assemble_report(&analysis, &ReportOptions { strict: flags.contains_key("strict"), as_of_seconds, generated_at, maximum_waiver_days, extra_waivers });
    // Choose the output form - Purpose: Support four formats
    let text = match flags.get("format").map(|text| text.as_str()).unwrap_or("json") {
        // Write the report as canonical JSON - Purpose: The default form
        "json" => content_digest_canonical_json(&serde_json::to_value(&report).unwrap_or_default()),
        // Write the report as SARIF - Purpose: Show findings in review tools
        "sarif" => content_digest_canonical_json(&sarif_writer_write_sarif(&report)),
        // Write the graph as DOT - Purpose: Draw the boundary
        "dot" => dot_writer_write_dot(&report.graph),
        // Write the admission verdict - Purpose: Give deployment systems a decision
        "admission_verdict" => content_digest_canonical_json(&serde_json::to_value(boundary_report_admission_verdict(&report)).unwrap_or_default()),
        // Refuse other formats - Purpose: Exit with code two
        other => return Err(error_model_new(ErrorKind::UnsupportedFormat, &format!("The format {} is not one of json, sarif, dot, or admission_verdict.", other), "", "Choose one of the four formats.")),
    };
    // Write the output with one final newline - Purpose: Deliver the result
    command_line_emit(&format!("{}{}", text, if text.ends_with('\n') { "" } else { "\n" }), flags.get("output"), sink)?;
    // Return zero for pass and one for fail - Purpose: Follow the exit code table
    Ok(if report.verdict == "pass" { 0 } else { 1 })
}
