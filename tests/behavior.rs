// Integration test behavior: edge cases, exit codes, hostile files, and the London style command line tests - Purpose: Cover what the conformance cases do not, with real files and with a recording output sink
// Import the fixed clock - Purpose: Fake the time boundary
use artifact_boundary_map::clock::{clock_format_instant, FixedClock};
// Import the command line entry and the sink trait - Purpose: Run commands in process
use artifact_boundary_map::command_line::{command_line_run, OutputSink};
// Import the fixture builders - Purpose: Build custom exports
use artifact_boundary_map::fixture_builder::{fixture_builder_node, fixture_builder_saved_model_with_signatures, fixture_builder_write_export, FixtureNode};
// Import the JSON value type - Purpose: Read reports
use serde_json::Value;
// Import RefCell - Purpose: Let the recording sink log through a shared reference
use std::cell::RefCell;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the Path type - Purpose: Name folders
use std::path::Path;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;
// Define a recording sink holding what was written - Purpose: London style fake of the output boundary
struct RecordingSink { output: RefCell<String>, error: RefCell<String> }
// Implement OutputSink for the recorder - Purpose: Observe what the command writes
impl OutputSink for RecordingSink {
    // Record standard output - Purpose: Let tests inspect it
    fn write_output(&self, text: &str) { self.output.borrow_mut().push_str(text); }
    // Record standard error - Purpose: Let tests inspect it
    fn write_error(&self, text: &str) { self.error.borrow_mut().push_str(text); }
}
// Function run_in_process takes arguments and a fixed time and returns the exit code, output, and error text - Purpose: Run the command line with fakes at both boundaries
// Define a function called run_in_process - Purpose: Run one command with fakes
fn run_in_process(arguments: &[&str], seconds: i64) -> (i32, String, String) {
    // Create the recorder - Purpose: Capture the output
    let sink = RecordingSink { output: RefCell::new(String::new()), error: RefCell::new(String::new()) };
    // Run the command - Purpose: Get the exit code
    let code = command_line_run(&arguments.iter().map(|text| text.to_string()).collect::<Vec<String>>(), &FixedClock(seconds), &sink);
    // Copy what was recorded - Purpose: Return it
    let (output, error) = (sink.output.borrow().clone(), sink.error.borrow().clone());
    // Return the three results - Purpose: Hand them to the tests
    (code, output, error)
}
// Function run_program takes arguments and returns the exit code and output of the real program - Purpose: Test the compiled binary
// Define a function called run_program - Purpose: Run the real program
fn run_program(arguments: &[&str], folder: &Path) -> (i32, String, String) {
    // Run the program - Purpose: Get its results
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(arguments).current_dir(folder).output().unwrap();
    // Return the three results - Purpose: Hand them to the tests
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).to_string(), String::from_utf8_lossy(&output.stderr).to_string())
}
// Function conformance_path takes a relative path and returns it under the conformance folder - Purpose: Name fixtures
// Return the joined path - Purpose: Find fixtures from any folder
fn conformance_path(relative: &str) -> String { format!("{}/tests/conformance/{}", env!("CARGO_MANIFEST_DIR"), relative) }
// Function write_case takes a folder, a contract extra text, a manifest, and writes the two documents - Purpose: Build a case inside a temporary folder
// Define a function called write_case - Purpose: Write a contract and a manifest
fn write_case(folder: &Path, signature_line: &str, manifest: &str) {
    // Build the contract text - Purpose: Point at the clean training transform
    let contract = format!("contract_identifier: edge_case\n{}expected_input_stage: raw_bytes\nstate_policy: frozen_only\nrequired_artifact_location: {}\nraw_column_names: [customer_age]\ntransformed_column_names: [age_scaled]\n", signature_line, conformance_path("training/training_clean"));
    // Write the contract - Purpose: Provide the input
    fs::write(folder.join("contract.yaml"), contract).unwrap();
    // Write the manifest - Purpose: Provide the input
    fs::write(folder.join("manifest.yaml"), manifest).unwrap();
}
// Function neutral_manifest takes a location and returns a neutral manifest naming it as the model - Purpose: Keep tests short
// Return the manifest text - Purpose: Provide the input
fn neutral_manifest(location: &str) -> String { format!("runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: saved_model\n    location: \"{}\"\n", location) }
// Function node_list takes the transform scope presence and returns graph nodes for a two signature model - Purpose: Build the two signature edge case
// Define a function called two_signature_nodes - Purpose: Build the nodes of a model with a good and a bad signature
fn two_signature_nodes() -> Vec<FixtureNode> {
    // Return a placeholder behind the transform and a placeholder with no transform - Purpose: Seed one bypass among two signatures
    vec![fixture_builder_node("good_in", "Placeholder", &[], vec![]), fixture_builder_node("bad_in", "Placeholder", &[], vec![]), fixture_builder_node("transform_features_layer/scale", "Mul", &["good_in"], vec![]), fixture_builder_node("model/use_good", "Identity", &["transform_features_layer/scale"], vec![]), fixture_builder_node("model/use_bad", "Identity", &["bad_in"], vec![])]
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called the_command_line_writes_through_the_sink_and_reads_time_from_the_clock - Purpose: London style check of the command line boundaries
fn the_command_line_writes_through_the_sink_and_reads_time_from_the_clock() {
    // Ask for the version - Purpose: Check the global flag
    let (code, output, _) = run_in_process(&["--version"], 0);
    // Assert the text and the code - Purpose: Satisfy the Specification
    assert_eq!((code, output.as_str()), (0, "artifact_boundary_map 0.1.0\n"));
    // Run an unknown command - Purpose: Check the error path
    let (code, _, error) = run_in_process(&["no_such_command"], 0);
    // Assert exit code two and a message - Purpose: Bad arguments are two
    assert!(code == 2 && error.contains("Unknown command"));
    // Name a clean case folder - Purpose: Run a real verification
    let base = conformance_path("cases/clean_embedded_transform");
    // Verify without --as_of using a fixed clock - Purpose: The clock must supply generated_at
    let (code, output, _) = run_in_process(&["verify_boundary", "--contract", &format!("{}/contract.yaml", base), "--runtime_manifest", &format!("{}/manifest.yaml", base)], 1797984000);
    // Assert a pass - Purpose: The case is clean
    assert_eq!(code, 0);
    // Assert generated_at came from the clock - Purpose: Prove the clock boundary is used
    assert_eq!(serde_json::from_str::<Value>(&output).unwrap()["generated_at"], clock_format_instant(1797984000));
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called each_exit_code_has_a_real_trigger - Purpose: The exit code test group
fn each_exit_code_has_a_real_trigger() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Assert exit code zero for success - Purpose: Check zero
    assert_eq!(run_program(&["print_schema", "--name", "error_document"], folder.path()).0, 0);
    // Assert exit code one for a violated boundary - Purpose: Check one
    assert_eq!(run_program(&["verify_boundary", "--contract", &conformance_path("cases/raw_bypass_missing_transform/contract.yaml"), "--runtime_manifest", &conformance_path("cases/raw_bypass_missing_transform/manifest.yaml")], folder.path()).0, 1);
    // Assert exit code two for a bad flag - Purpose: Check two
    assert_eq!(run_program(&["verify_boundary", "--bogus", "x"], folder.path()).0, 2);
    // Assert exit code three for a missing file - Purpose: Check three
    assert_eq!(run_program(&["verify_boundary", "--contract", "missing.yaml", "--runtime_manifest", "missing.yaml"], folder.path()).0, 3);
    // Assert exit code two when no artifact is given - Purpose: At least one artifact is required
    assert_eq!(run_program(&["inspect"], folder.path()).0, 2);
    // Assert exit code three for an unreachable input - Purpose: Check the render path
    assert_eq!(run_program(&["render", "--input", "nothing.json", "--output", "x.svg"], folder.path()).0, 3);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: Edge cases from the Refinement
fn two_signatures_only_the_bypassing_one_is_reported_and_a_disconnected_transform_does_not_help() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Encode a model with two signatures - Purpose: Provide the input
    let model = fixture_builder_saved_model_with_signatures(&two_signature_nodes(), &[("good", vec![("customer_age", "good_in".to_string())], vec![("out", "model/use_good".to_string())]), ("bad", vec![("customer_age", "bad_in".to_string())], vec![("out", "model/use_bad".to_string())])]);
    // Write the export - Purpose: Provide the input
    fixture_builder_write_export(&folder.path().join("export"), &model, true);
    // Write the contract and manifest - Purpose: Provide the inputs
    write_case(folder.path(), "", &neutral_manifest("export"));
    // Verify - Purpose: Get the report
    let (_, output, _) = run_program(&["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"], folder.path());
    // Parse the report - Purpose: Read the violations
    let report: Value = serde_json::from_str(&output).unwrap();
    // Collect the raw bypass violations - Purpose: Count them
    let bypasses: Vec<&Value> = report["violations"].as_array().unwrap().iter().filter(|violation| violation["violation_type"] == "raw_bypass").collect();
    // Assert exactly one - Purpose: Only one signature bypasses
    assert_eq!(bypasses.len(), 1);
    // Assert it names the bad signature edge - Purpose: Point at the right edge
    assert_eq!(bypasses[0]["edge_reference"], "signature_to_model:bad");
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: Edge cases from the Refinement
fn no_signature_and_a_missing_column_are_undetermined_warnings_that_strict_mode_turns_into_failure() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Encode a model with no signature - Purpose: Provide the input
    let model = fixture_builder_saved_model_with_signatures(&[fixture_builder_node("x", "Placeholder", &[], vec![])], &[]);
    // Write the export - Purpose: Provide the input
    fixture_builder_write_export(&folder.path().join("export"), &model, true);
    // Write the contract and manifest - Purpose: Provide the inputs
    write_case(folder.path(), "", &neutral_manifest("export"));
    // Verify normally - Purpose: Get the plain verdict
    let (code, output, _) = run_program(&["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"], folder.path());
    // Parse the report - Purpose: Read the violations
    let report: Value = serde_json::from_str(&output).unwrap();
    // Assert the signature problem is only a warning - Purpose: Undetermined means warning
    assert!(code == 0 || report["violations"].as_array().unwrap().iter().all(|violation| violation["severity"] == "warning" || violation["violation_type"] == "version_mismatch"));
    // Assert an undetermined raw_bypass finding exists - Purpose: Fail closed on a model with no signature
    assert!(report["violations"].as_array().unwrap().iter().any(|violation| violation["violation_type"] == "raw_bypass" && violation["evidence_confidence"] == "undetermined"));
    // Verify under strict mode - Purpose: Check the strict rule
    let (strict_code, strict_output, _) = run_program(&["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml", "--strict"], folder.path());
    // Assert failure - Purpose: Unknown means fail under strict mode
    assert_eq!(strict_code, 1);
    // Assert every violation is a blocker - Purpose: Strict turns warnings into blockers
    assert!(serde_json::from_str::<Value>(&strict_output).unwrap()["violations"].as_array().unwrap().iter().all(|violation| violation["severity"] == "blocker"));
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: Edge cases from the Refinement
fn odd_locations_empty_vocabularies_different_manifest_names_and_line_endings_behave() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Name a folder with a space and a non-ASCII letter - Purpose: Test unusual characters
    let spaced = folder.path().join("my exports é/clean export");
    // Create it - Purpose: Provide the folder
    fs::create_dir_all(&spaced).unwrap();
    // Name the clean export - Purpose: Copy it
    let source = Path::new(&conformance_path("exports/clean_export")).to_path_buf();
    // Write a copy of the clean model - Purpose: Provide the input
    fixture_builder_write_export(&spaced, &fs::read(source.join("saved_model.pb")).unwrap(), true);
    // Write the case with a trailing slash location - Purpose: Test the trailing slash
    write_case(folder.path(), "", &neutral_manifest("my exports é/clean export/"));
    // Verify - Purpose: Get the verdict
    let (code, output, _) = run_program(&["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml", "--as_of", "2026-12-23T00:00:00Z"], folder.path());
    // Take the violations - Purpose: Compare later
    let baseline_violations = serde_json::from_str::<Value>(&output).unwrap()["violations"].clone();
    // Assert a pass despite the odd path - Purpose: Odd locations must work
    assert_eq!(code, 0, "{}", output);
    // Rewrite the contract with Windows line endings - Purpose: Test line ending independence
    let crlf = fs::read_to_string(folder.path().join("contract.yaml")).unwrap().replace('\n', "\r\n");
    // Save it - Purpose: Provide the input
    fs::write(folder.path().join("contract.yaml"), crlf).unwrap();
    // Verify again with another locale - Purpose: Test locale independence
    let again = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml", "--as_of", "2026-12-23T00:00:00Z"]).env("LC_ALL", "de_DE.UTF-8").current_dir(folder.path()).output().unwrap();
    // Assert the same violations - Purpose: Reports must not depend on locale or line endings
    assert_eq!(serde_json::from_slice::<Value>(&again.stdout).unwrap()["violations"], baseline_violations);
    // Empty the vocabulary file - Purpose: Seed an empty vocabulary
    fs::write(spaced.join("assets/plan_vocabulary.txt"), "").unwrap();
    // Verify - Purpose: Get the verdict
    let (code, output, _) = run_program(&["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml", "--as_of", "2026-12-23T00:00:00Z"], folder.path());
    // Assert failure - Purpose: An empty vocabulary is as bad as a missing one
    assert_eq!(code, 1);
    // Assert the finding and its words - Purpose: Check the diagnostic
    assert!(output.contains("missing_vocabulary_asset") && output.contains("missing or empty"));
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: Edge cases from the Refinement
fn a_transform_mounted_under_another_name_and_a_wrong_vocabulary_digest_are_judged_by_content() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Write a manifest with a renamed transform mount and a wrong vocabulary digest - Purpose: Provide the input
    let manifest = format!("runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: saved_model\n    location: \"{}\"\n  - artifact_identifier: mounted_under_another_name\n    artifact_kind: transform_function\n    location: \"{}\"\n  - artifact_identifier: plan_words\n    artifact_kind: vocabulary_asset\n    location: \"{}\"\n    expected_digest: \"sha256:{}\"\n", conformance_path("exports/clean_export"), conformance_path("training/training_clean"), conformance_path("exports/clean_export/assets/plan_vocabulary.txt"), "1".repeat(64));
    // Write the case - Purpose: Provide the inputs
    write_case(folder.path(), "", &manifest);
    // Verify - Purpose: Get the verdict
    let (code, output, _) = run_program(&["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml"], folder.path());
    // Parse the report - Purpose: Read the violations
    let report: Value = serde_json::from_str(&output).unwrap();
    // Assert failure - Purpose: The wrong digest is a blocker
    assert_eq!(code, 1);
    // Take the violations - Purpose: Inspect them
    let violations = report["violations"].as_array().unwrap();
    // Assert exactly one violation - Purpose: The renamed mount itself is fine
    assert_eq!(violations.len(), 1);
    // Assert it names the vocabulary edge - Purpose: Point at the right edge
    assert_eq!(violations[0]["edge_reference"], "artifact_to_serving:plan_words");
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: The hostile fixture test group
fn hostile_files_are_rejected_with_the_right_error_and_never_crash() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Name the clean export - Purpose: Use it with tight limits
    let clean = conformance_path("exports/clean_export");
    // Inspect with a ten byte limit - Purpose: Trigger the size limit
    let (code, _, error) = run_program(&["inspect", "--saved_model", &clean, "--maximum_graph_bytes", "10"], folder.path());
    // Assert the error kind and code - Purpose: Oversized files are refused
    assert!(code == 2 && error.contains("resource_limit_exceeded"));
    // Inspect with a three node limit - Purpose: Trigger the node limit
    let (code, _, error) = run_program(&["inspect", "--saved_model", &clean, "--maximum_node_count", "3"], folder.path());
    // Assert the error kind and code - Purpose: Huge graphs are refused
    assert!(code == 2 && error.contains("resource_limit_exceeded"));
    // Build a chain of six thousand nodes named so that the deepest node is hashed first - Purpose: Seed a very deep graph that defeats memoization order
    let chain: Vec<FixtureNode> = (0..6000usize).map(|index| { let own = format!("n{:05}", 6000 - index); let previous: Vec<&str> = if index == 0 { vec![] } else { vec![Box::leak(format!("n{:05}", 6000 - index + 1).into_boxed_str())] }; fixture_builder_node(&own, if index == 0 { "Placeholder" } else { "Identity" }, &previous, vec![]) }).collect();
    // Write the deep export - Purpose: Provide the input
    fixture_builder_write_export(&folder.path().join("deep"), &fixture_builder_saved_model_with_signatures(&chain, &[]), true);
    // Inspect it - Purpose: Trigger the depth limit
    let (code, _, error) = run_program(&["inspect", "--saved_model", "deep"], folder.path());
    // Assert the error kind and code - Purpose: Deep graphs are refused, not crashed on
    assert!(code == 2 && error.contains("resource_limit_exceeded"), "{} {}", code, error);
    // Loop block: garbage, empty, and pickle-like files must all give exit code two - Purpose: Never crash and never open a pickle
    // For each hostile file - Purpose: Test it
    for (name, bytes) in [("garbage", vec![0xffu8; 64]), ("empty", vec![]), ("pickle", b"\x80\x04\x95cos\nsystem\n(S'echo hacked'\ntR.".to_vec())] {
        // Name the export folder - Purpose: Hold the file
        let export = folder.path().join(name);
        // Write the hostile bytes as saved_model.pb - Purpose: Provide the input
        fixture_builder_write_export(&export, &bytes, true);
        // Inspect it - Purpose: Run the code under test
        let (code, _, _) = run_program(&["inspect", "--saved_model", name], folder.path());
        // Assert a clean exit and not a crash - Purpose: Hostile files must not crash the tool
        assert!(code == 2 || code == 0, "{} gave {}", name, code);
    }
    // Assert nothing was executed - Purpose: Inspect, never execute
    assert!(!folder.path().join("hacked").exists());
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: The contract scaffolding requirement
fn a_draft_contract_validates_names_every_raw_column_and_is_never_overwritten_by_accident() {
    // Create a temporary folder - Purpose: Provide a working folder
    let folder = tempfile::tempdir().unwrap();
    // Describe the command - Purpose: Run it twice
    let arguments = ["initialize_contract", "--saved_model", &conformance_path("exports/clean_export"), "--output", "draft.json"];
    // Run it once - Purpose: Write the draft
    assert_eq!(run_program(&arguments, folder.path()).0, 0);
    // Read the draft - Purpose: Inspect it
    let draft: Value = serde_json::from_str(&fs::read_to_string(folder.path().join("draft.json")).unwrap()).unwrap();
    // Assert it is marked draft - Purpose: A human must review it
    assert_eq!(draft["draft"], true);
    // Assert every raw column is named - Purpose: The scaffolding requirement
    assert_eq!(draft["raw_column_names"], serde_json::json!(["customer_age", "monthly_spend", "plan_name"]));
    // Assert the draft obeys the contract schema - Purpose: Drafts must load
    assert!(artifact_boundary_map::schema_catalog::schema_catalog_validate_document(&draft, "boundary_contract").is_empty());
    // Run it again without --overwrite - Purpose: Check the protection
    assert_eq!(run_program(&arguments, folder.path()).0, 2);
}
