// Module waiver_command: runs the list_waivers command - Purpose: Show every waiver with its owner, expiry, and days remaining
// Import the contract loader - Purpose: Read the waivers
use crate::boundary_contract::boundary_contract_load_contract;
// Import the clock helpers - Purpose: Judge expiry
use crate::clock::{clock_parse_instant, Clock};
// Import the command line helpers - Purpose: Read flags and write output
use crate::command_line::{command_line_as_of, command_line_emit, command_line_required, Flags, OutputSink};
// Import the canonical JSON writer - Purpose: Write identical bytes for identical inputs
use crate::content_digest::content_digest_canonical_json;
// Import the result type - Purpose: Return failures in the shared form
use crate::error_model::Outcome;
// Import the adapter chooser - Purpose: Refuse cloud locations with no adapter
use crate::storage_adapter::storage_adapter_choose_adapter;
// Import the days function - Purpose: Compute days remaining
use crate::waiver_registry::waiver_registry_days_remaining;
// Import the json macro - Purpose: Build the listing
use serde_json::json;
// Function waiver_command_run takes flags, a clock, and a sink and returns the exit code - Purpose: Implement the command
// Define a function called waiver_command_run - Purpose: Run list_waivers
pub fn waiver_command_run(flags: &Flags, clock: &dyn Clock, sink: &dyn OutputSink) -> Outcome<i32> {
    // Read the contract location - Purpose: Know where the waivers are
    let location = command_line_required(flags, "contract")?;
    // Choose the adapter - Purpose: Refuse cloud forms with no adapter
    let adapter = storage_adapter_choose_adapter(&location)?;
    // Load the contract - Purpose: Read its waivers
    let contract = boundary_contract_load_contract(&*adapter, &location)?;
    // Resolve the time - Purpose: Judge expiry
    let (as_of_seconds, _) = command_line_as_of(flags, clock)?;
    // Create a flag called any_expired with initial value false - Purpose: Decide the exit code
    let mut any_expired = false;
    // Create an empty list of rows - Purpose: Collect the listing
    let mut rows: Vec<serde_json::Value> = Vec::new();
    // Loop block: describe each waiver - Purpose: Show owner, expiry, and days remaining
    // For each waiver - Purpose: Describe it
    for waiver in &contract.waivers {
        // Compute the days remaining - Purpose: Show how long it lasts
        let days = waiver_registry_days_remaining(waiver, as_of_seconds);
        // Check for expiry - Purpose: Mark void waivers
        let expired = clock_parse_instant(&waiver.expires_at).map(|expires| expires < as_of_seconds).unwrap_or(false);
        // Remember any expiry - Purpose: Decide the exit code
        any_expired = any_expired || expired;
        // Add the row - Purpose: Show the waiver
        rows.push(json!({"waiver_identifier": waiver.waiver_identifier, "owner": waiver.owner, "expires_at": waiver.expires_at, "days_remaining": days, "status": if expired { "expired" } else if days.is_none() { "invalid_date" } else { "valid" }}));
    }
    // Print the listing - Purpose: Deliver the result
    command_line_emit(&format!("{}\n", content_digest_canonical_json(&json!({"waivers": rows}))), None, sink)?;
    // Return one only when asked to fail on expiry - Purpose: Follow the exit code table
    Ok(if any_expired && flags.contains_key("fail_on_expired") { 1 } else { 0 })
}
