// Integration test repeated_json_keys: proves every place the tool reads JSON refuses an object that repeats a key - Purpose: Make sure a copy-paste mistake or a tampering attempt in a JSON file is reported and never silently resolved to the last value
// Import the document readers under test - Purpose: Call each entry point with a fake store
use artifact_boundary_map::artifact_declaration_reader::artifact_declaration_reader_read_declaration;
// Import the contract loader - Purpose: Test the contract entry point through a store
use artifact_boundary_map::boundary_contract::boundary_contract_load_contract;
// Import the error kinds - Purpose: Check the category of each refusal
use artifact_boundary_map::error_model::{ErrorKind, Outcome};
// Import the manifest reader - Purpose: Test the manifest entry point through a store
use artifact_boundary_map::runtime_manifest_reader::runtime_manifest_reader_read_manifest;
// Import the storage interface - Purpose: Write a hand-made fake of the storage boundary
use artifact_boundary_map::storage_adapter::StorageAdapter;
// Import the waiver loader - Purpose: Test the waiver entry point through a store
use artifact_boundary_map::waiver_registry::waiver_registry_load_waiver_file;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the Path type - Purpose: Name folders
use std::path::Path;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;
// Function conformance_path takes a relative path and returns it under the conformance folder - Purpose: Name fixtures
fn conformance_path(relative: &str) -> String { format!("{}/tests/conformance/{}", env!("CARGO_MANIFEST_DIR"), relative) }
// Define a valid JSON contract text - Purpose: One clean starting point that each test breaks in one way
fn contract_text() -> String { format!("{{\"contract_identifier\": \"edge_case\", \"expected_input_stage\": \"raw_bytes\", \"state_policy\": \"frozen_only\", \"required_artifact_location\": \"{}\", \"raw_column_names\": [\"customer_age\", \"monthly_spend\", \"plan_name\"], \"transformed_column_names\": [\"age_scaled\", \"spend_scaled\", \"plan_index\"]}}\n", conformance_path("training/training_clean")) }
// Define a valid JSON neutral manifest text - Purpose: One clean manifest pointing at the clean export
fn manifest_text() -> String { format!("{{\"runtime\": \"tf_serving\", \"artifacts\": [{{\"artifact_identifier\": \"model\", \"artifact_kind\": \"saved_model\", \"location\": \"{}\"}}]}}\n", conformance_path("exports/clean_export")) }
// Define a valid JSON waiver file text with two waivers - Purpose: Prove the same key in two different objects stays accepted
fn waivers_text() -> String { "{\"waivers\": [{\"waiver_identifier\": \"first\", \"violation_type\": \"raw_bypass\", \"edge_reference\": \"a\", \"owner\": \"team\", \"created_at\": \"2026-12-01T00:00:00Z\", \"expires_at\": \"2027-01-01T00:00:00Z\", \"reason\": \"why\"}, {\"waiver_identifier\": \"second\", \"violation_type\": \"raw_bypass\", \"edge_reference\": \"b\", \"owner\": \"team\", \"created_at\": \"2026-12-01T00:00:00Z\", \"expires_at\": \"2027-01-01T00:00:00Z\", \"reason\": \"why\"}]}\n".to_string() }
// Define a valid JSON declaration text - Purpose: One clean pipeline declaration
fn declaration_text() -> String { "{\"declaration_format\": \"scikit_learn\", \"frozen_artifact_name\": \"pipeline\", \"frozen_artifact_digest\": \"sha256:5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e\", \"raw_column_names\": [\"a\"], \"transformed_column_names\": [\"b\"]}\n".to_string() }
// Define a valid Kubernetes style JSON manifest - Purpose: Hold a nested object and an annotation that is itself a JSON text
fn kubernetes_text(annotation: &str) -> String { format!("{{\"apiVersion\": \"apps/v1\", \"kind\": \"Deployment\", \"metadata\": {{\"name\": \"one\", \"annotations\": {{\"artifact-boundary-map/artifacts\": {}}}}}, \"spec\": {{\"template\": {{\"spec\": {{\"containers\": [{{\"image\": \"tensorflow/serving\"}}]}}}}}}}}\n", serde_json::to_string(annotation).unwrap()) }
// Define the clean annotation text - Purpose: A JSON list with one artifact
fn annotation_text() -> String { format!("[{{\"artifact_identifier\": \"model\", \"artifact_kind\": \"saved_model\", \"location\": \"{}\"}}]", conformance_path("exports/clean_export")) }
// Function run_program takes arguments and a folder and returns the exit code, standard output, and standard error of the real program - Purpose: Test the compiled binary
fn run_program(arguments: &[&str], folder: &Path) -> (i32, String, String) {
    // Run the program - Purpose: Get its results
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(arguments).current_dir(folder).output().unwrap();
    // Return the three results - Purpose: Hand them to the tests
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).to_string(), String::from_utf8_lossy(&output.stderr).to_string())
}
// Function run_verify takes a folder and extra arguments and returns the program results for verify_boundary - Purpose: Share the command line across tests
fn run_verify(folder: &Path, extra: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: Read the contract and manifest from the folder
    let mut arguments = vec!["verify_boundary", "--contract", "contract.json", "--runtime_manifest", "manifest.json", "--as_of", "2026-12-23T00:00:00Z"];
    // Add the extra arguments - Purpose: Add waivers or a transform declaration
    arguments.extend_from_slice(extra);
    // Run the program - Purpose: Get the results
    run_program(&arguments, folder)
}
// Function write_files takes a folder and the four document texts and writes them - Purpose: Build a case inside a temporary folder
fn write_files(folder: &Path, contract: &str, manifest: &str, waivers: &str, declaration: &str) {
    // Write the contract - Purpose: Provide the input
    fs::write(folder.join("contract.json"), contract).unwrap();
    // Write the manifest - Purpose: Provide the input
    fs::write(folder.join("manifest.json"), manifest).unwrap();
    // Write the waiver file - Purpose: Provide the input
    fs::write(folder.join("waivers.json"), waivers).unwrap();
    // Write the declaration - Purpose: Provide the input
    fs::write(folder.join("declaration.json"), declaration).unwrap();
}
// Function assert_refused takes results, an error code, and the repeated key and checks the refusal is complete and quiet - Purpose: Share the checks of exit code, category, key name, position, and no partial output
fn assert_refused(result: &(i32, String, String), error_code: &str, key: &str) {
    // Assert the exit code for bad input - Purpose: Match the existing malformed input code
    assert_eq!(result.0, 2, "stderr was {}", result.2);
    // Assert nothing reached standard output - Purpose: No partial result
    assert_eq!(result.1, "", "no partial output");
    // Assert the error category - Purpose: Match the existing category of that entry point
    assert!(result.2.contains(&format!("\"error_code\":\"{}\"", error_code)), "stderr was {}", result.2);
    // Assert the message names the repeated key - Purpose: Tell the reader what to fix
    assert!(result.2.contains(&format!("repeats the key \\\"{}\\\"", key)), "stderr was {}", result.2);
    // Assert the message gives a line and a column - Purpose: Say where the repeat is
    assert!(result.2.contains("line ") && result.2.contains(" column "), "stderr was {}", result.2);
    // Assert no other file content is printed - Purpose: Never print more than the key
    assert!(!result.2.contains("SECRETVALUE"), "stderr was {}", result.2);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called the_clean_json_files_are_accepted_with_and_without_two_waivers - Purpose: Chicago style baseline that distinct keys behave as before, including the same key in two different objects
fn the_clean_json_files_are_accepted_with_and_without_two_waivers() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Write the clean files - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &manifest_text(), &waivers_text(), &declaration_text());
    // Run without waivers - Purpose: The baseline run
    let plain = run_verify(folder.path(), &[]);
    // Assert the clean files are judged and not refused - Purpose: Exit code zero or one is a normal result
    assert!(plain.0 == 0 || plain.0 == 1, "stderr was {}", plain.2);
    // Run with the two waivers - Purpose: Two objects in one list both use waiver_identifier
    let waived = run_verify(folder.path(), &["--waivers", "waivers.json"]);
    // Assert the same key in different objects is still accepted - Purpose: Only a repeat inside one object is refused
    assert!(waived.0 == 0 || waived.0 == 1, "stderr was {}", waived.2);
    // Inspect the declaration - Purpose: The declaration entry accepts a clean file
    assert_eq!(run_program(&["inspect", "--artifact_declaration", "declaration.json"], folder.path()).0, 0);
    // Write the Kubernetes style manifest with a clean annotation - Purpose: The annotation entry accepts distinct keys
    fs::write(folder.path().join("manifest.json"), kubernetes_text(&annotation_text())).unwrap();
    // Assert it is judged and not refused - Purpose: Distinct keys behave as before
    let kubernetes = run_verify(folder.path(), &[]);
    // Check the exit code - Purpose: Exit code zero or one is a normal result
    assert!(kubernetes.0 == 0 || kubernetes.0 == 1, "stderr was {}", kubernetes.2);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_the_json_contract_is_refused_before_any_output - Purpose: The contract entry point, top level and escaped
fn a_repeated_key_in_the_json_contract_is_refused_before_any_output() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Repeat the state policy with a different value - Purpose: The classic mistake
    let broken = contract_text().replace("\"state_policy\"", "\"state_policy\": \"SECRETVALUE\", \"state_policy\"");
    // Write the files - Purpose: Provide the input
    write_files(folder.path(), &broken, &manifest_text(), &waivers_text(), &declaration_text());
    // Run with an output file - Purpose: Prove no file is written either
    let result = run_verify(folder.path(), &["--output", "report.json"]);
    // Assert the refusal - Purpose: Check code, category, key, and quiet output
    assert_refused(&result, "contract_invalid", "state_policy");
    // Assert no output file exists - Purpose: No partial result
    assert!(!folder.path().join("report.json").exists());
    // Run list_waivers on the same contract - Purpose: A second command reads the same contract
    let listed = run_program(&["list_waivers", "--contract", "contract.json", "--as_of", "2026-12-23T00:00:00Z"], folder.path());
    // Assert the refusal there too - Purpose: Every command that loads a contract refuses
    assert_refused(&listed, "contract_invalid", "state_policy");
    // Write the same key once plainly and once with a unicode escape - Purpose: Keys are compared as decoded text
    let escaped = contract_text().replace("\"state_policy\"", "\"state_policy\": \"x\", \"state_polic\\u0079\"");
    // Write the files - Purpose: Provide the input
    write_files(folder.path(), &escaped, &manifest_text(), &waivers_text(), &declaration_text());
    // Assert the escaped pair is refused - Purpose: An escape cannot hide a repeat
    assert_refused(&run_verify(folder.path(), &[]), "contract_invalid", "state_policy");
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_malformed_json_contract_reports_its_original_error - Purpose: The checker must pass malformed JSON through so the old message and exit code stay
fn a_malformed_json_contract_reports_its_original_error() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Write a contract that stops in the middle - Purpose: Malformed input with a repeated key before the break
    write_files(folder.path(), "{\"a\": 1, \"a\": 2,", &manifest_text(), &waivers_text(), &declaration_text());
    // Run the check - Purpose: Capture the results
    let result = run_verify(folder.path(), &[]);
    // Work out the original message - Purpose: The old parser's own words
    let original = serde_json::from_str::<serde_json::Value>("{\"a\": 1, \"a\": 2,").unwrap_err().to_string();
    // Assert the exit code and the unchanged message - Purpose: Malformed input is reported as it always was
    assert_eq!(result.0, 2);
    // Assert the message holds the original text and no refusal - Purpose: Error text stays exactly as before
    assert!(result.2.contains(&format!("The contract could not be read as YAML or JSON: {}.", original)) && !result.2.contains("repeats the key"), "stderr was {}", result.2);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_a_json_manifest_is_refused_in_every_manifest_shape - Purpose: The manifest entry point, top level, inside a list of objects, nested, and inside the annotation text
fn a_repeated_key_in_a_json_manifest_is_refused_in_every_manifest_shape() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Repeat a top level key in a neutral manifest - Purpose: Top level case
    let top = manifest_text().replace("\"runtime\"", "\"runtime\": \"SECRETVALUE\", \"runtime\"");
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &top, &waivers_text(), &declaration_text());
    // Assert the refusal - Purpose: The category follows the declaration and waiver readers
    assert_refused(&run_verify(folder.path(), &[]), "input_unreadable", "runtime");
    // Repeat a key inside an object inside a list - Purpose: Object in a list case
    let inner = manifest_text().replace("\"artifact_kind\"", "\"artifact_kind\": \"SECRETVALUE\", \"artifact_kind\"");
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &inner, &waivers_text(), &declaration_text());
    // Assert the refusal - Purpose: Objects inside arrays are checked
    assert_refused(&run_verify(folder.path(), &[]), "input_unreadable", "artifact_kind");
    // Repeat a key in a nested object of a Kubernetes style manifest - Purpose: Nested object case
    let nested = kubernetes_text(&annotation_text()).replace("\"name\"", "\"name\": \"SECRETVALUE\", \"name\"");
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &nested, &waivers_text(), &declaration_text());
    // Assert the refusal - Purpose: Nested objects are checked
    assert_refused(&run_verify(folder.path(), &[]), "input_unreadable", "name");
    // Repeat a key inside the annotation, which is JSON text inside a string - Purpose: The annotation used to be read with errors ignored
    let annotation = annotation_text().replace("\"location\"", "\"location\": \"SECRETVALUE\", \"location\"");
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &kubernetes_text(&annotation), &waivers_text(), &declaration_text());
    // Assert the refusal rather than a silent skip - Purpose: The refusal is never swallowed
    assert_refused(&run_verify(folder.path(), &[]), "input_unreadable", "location");
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_a_json_waiver_file_or_declaration_is_refused - Purpose: The waiver and declaration entry points, in a list and at the top level
fn a_repeated_key_in_a_json_waiver_file_or_declaration_is_refused() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Repeat a key inside the second waiver - Purpose: Object in a list case
    let waivers = waivers_text().replace("\"edge_reference\": \"b\"", "\"edge_reference\": \"b\", \"owner\": \"SECRETVALUE\"");
    // Repeat a key in the declaration - Purpose: Top level case
    let declaration = declaration_text().replace("\"frozen_artifact_name\"", "\"frozen_artifact_name\": \"SECRETVALUE\", \"frozen_artifact_name\"");
    // Write the files - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &manifest_text(), &waivers, &declaration);
    // Assert the waiver refusal - Purpose: The waivers flag entry
    assert_refused(&run_verify(folder.path(), &["--waivers", "waivers.json"]), "input_unreadable", "owner");
    // Assert the inspect refusal - Purpose: The artifact_declaration entry
    assert_refused(&run_program(&["inspect", "--artifact_declaration", "declaration.json"], folder.path()), "input_unreadable", "frozen_artifact_name");
    // Assert the transform function refusal - Purpose: A declaration may also be the training transform
    assert_refused(&run_verify(folder.path(), &["--transform_function", "declaration.json"]), "input_unreadable", "frozen_artifact_name");
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_a_render_input_is_refused_and_a_clean_one_is_unchanged - Purpose: The render entry point, which reads a graph or report with its own JSON reader
fn a_repeated_key_in_a_render_input_is_refused_and_a_clean_one_is_unchanged() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Read the clean report - Purpose: A real input written by this tool
    let clean = fs::read_to_string(conformance_path("cases/render_svg/input_report.json")).unwrap();
    // Write it and render - Purpose: The baseline run
    fs::write(folder.path().join("report.json"), &clean).unwrap();
    // Render the clean input - Purpose: Capture the baseline
    let baseline = run_program(&["render", "--input", "report.json", "--output", "picture.svg"], folder.path());
    // Assert success and the recorded picture - Purpose: Output is identical to before
    assert_eq!(baseline.0, 0, "stderr was {}", baseline.2);
    // Compare the picture with the recorded one - Purpose: Byte identical output
    assert_eq!(fs::read(folder.path().join("picture.svg")).unwrap(), fs::read(conformance_path("cases/render_svg/picture.svg.expected")).unwrap());
    // Remove the picture - Purpose: Prove the refusals write nothing
    fs::remove_file(folder.path().join("picture.svg")).unwrap();
    // Repeat a top level key - Purpose: Top level case
    let top = clean.replacen("{\"", "{\"contract_identifier\":\"SECRETVALUE\",\"", 1);
    // Repeat a key in the nested graph object - Purpose: Nested object case
    let nested = clean.replacen("\"graph\":{", "\"graph\":{\"nodes\":[],", 1);
    // Repeat a key inside an object in an array - Purpose: Object in an array case
    let inner = clean.replacen("\"edge_verdict\"", "\"edge_verdict\":\"SECRETVALUE\",\"edge_verdict\"", 1);
    // Write the same key plainly and escaped - Purpose: Keys are compared as decoded text
    let escaped = clean.replacen("\"graph\":{", "\"graph\":{\"\\u006eodes\":[],", 1);
    // Check each broken input in turn - Purpose: Every shape is refused
    for (broken, key) in [(top, "contract_identifier"), (nested, "nodes"), (inner, "edge_verdict"), (escaped, "nodes")] {
        // Write the broken input - Purpose: Provide the input
        fs::write(folder.path().join("report.json"), broken).unwrap();
        // Render it - Purpose: Capture the results
        let result = run_program(&["render", "--input", "report.json", "--output", "picture.svg"], folder.path());
        // Assert the refusal - Purpose: Category, key, position, and quiet output
        assert_refused(&result, "input_unreadable", key);
        // Assert no picture was written - Purpose: No partial output
        assert!(!folder.path().join("picture.svg").exists());
    }
    // Write malformed JSON - Purpose: The original error must stay
    fs::write(folder.path().join("report.json"), "{\"a\": 1, \"a\": 2,").unwrap();
    // Render it - Purpose: Capture the results
    let malformed = run_program(&["render", "--input", "report.json", "--output", "picture.svg"], folder.path());
    // Work out the original message - Purpose: The old parser's own words
    let original = serde_json::from_slice::<serde_json::Value>(b"{\"a\": 1, \"a\": 2,").unwrap_err().to_string();
    // Assert the unchanged message and exit code - Purpose: Malformed input is reported as it always was
    assert!(malformed.0 == 2 && malformed.2.contains(&format!("The input is not valid JSON: {}.", original)), "stderr was {}", malformed.2);
}
// Define a hand-made fake of the storage boundary holding one file - Purpose: London style test double that stands for a location read from any store, cloud or local
struct OneFileStore { bytes: Vec<u8> }
// Implement the storage interface for the fake - Purpose: Serve the same bytes for every location
impl StorageAdapter for OneFileStore {
    // Open the bytes as a stream - Purpose: The readers read through streams
    fn open_stream(&self, _location: &str) -> Outcome<Box<dyn std::io::Read>> { Ok(Box::new(std::io::Cursor::new(self.bytes.clone()))) }
    // List nothing - Purpose: The readers under test never list
    fn list_files(&self, _location: &str) -> Outcome<Vec<String>> { Ok(vec![]) }
    // Report the size - Purpose: The readers check the size first
    fn read_size(&self, _location: &str) -> Outcome<u64> { Ok(self.bytes.len() as u64) }
    // Say the file exists - Purpose: Satisfy the interface
    fn check_exists(&self, _location: &str) -> bool { true }
    // Say it is a file - Purpose: Satisfy the interface
    fn check_is_folder(&self, _location: &str) -> bool { false }
    // Refuse writes - Purpose: The readers never write
    fn write_bytes(&self, _location: &str, _bytes: &[u8]) -> Outcome<()> { Ok(()) }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called every_reader_refuses_a_repeated_json_key_read_from_a_store_location - Purpose: A location read through the storage boundary gives the same refusal as a local file
fn every_reader_refuses_a_repeated_json_key_read_from_a_store_location() {
    // Build a store holding a broken contract - Purpose: Provide the input
    let contract_store = OneFileStore { bytes: contract_text().replace("\"state_policy\"", "\"state_policy\": \"x\", \"state_policy\"").into_bytes() };
    // Load the contract - Purpose: Call the contract entry
    let contract_failure = boundary_contract_load_contract(&contract_store, "gs://bucket/contract.json").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(contract_failure.kind == ErrorKind::ContractInvalid && contract_failure.message.contains("repeats the key \"state_policy\""), "{}", contract_failure.message);
    // Build a store holding a broken manifest - Purpose: Provide the input
    let manifest_store = OneFileStore { bytes: manifest_text().replace("\"runtime\"", "\"runtime\": \"x\", \"runtime\"").into_bytes() };
    // Read the manifest - Purpose: Call the manifest entry
    let manifest_failure = runtime_manifest_reader_read_manifest(&manifest_store, "s3://bucket/manifest.json").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(manifest_failure.kind == ErrorKind::InputUnreadable && manifest_failure.message.contains("repeats the key \"runtime\""), "{}", manifest_failure.message);
    // Build a store holding a broken waiver file - Purpose: Provide the input
    let waiver_store = OneFileStore { bytes: waivers_text().replace("\"owner\": \"team\"", "\"owner\": \"x\", \"owner\": \"team\"").into_bytes() };
    // Load the waivers - Purpose: Call the waiver entry
    let waiver_failure = waiver_registry_load_waiver_file(&waiver_store, "abfss://c@a.dfs.core.windows.net/w.json").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(waiver_failure.kind == ErrorKind::InputUnreadable && waiver_failure.message.contains("repeats the key \"owner\""), "{}", waiver_failure.message);
    // Build a store holding a broken declaration - Purpose: Provide the input
    let declaration_store = OneFileStore { bytes: declaration_text().replace("\"raw_column_names\"", "\"raw_column_names\": [\"z\"], \"raw_column_names\"").into_bytes() };
    // Read the declaration - Purpose: Call the declaration entry
    let declaration_failure = artifact_declaration_reader_read_declaration(&declaration_store, "gs://bucket/d.json", "scope").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(declaration_failure.kind == ErrorKind::InputUnreadable && declaration_failure.message.contains("repeats the key \"raw_column_names\""), "{}", declaration_failure.message);
}
// Import the shared parser - Purpose: Compare the tool's reading with the plain JSON reading
use artifact_boundary_map::boundary_contract::boundary_contract_parse_text;
// Import the checker - Purpose: Prove every distinct-key document passes it
use artifact_boundary_map::strict_json_checker::strict_json_checker_check_text_at;
// Import the property test tools - Purpose: Generate many distinct-key documents
use proptest::prelude::*;
// Define the property tests - Purpose: Chicago style proof that the checker changes nothing for valid documents
proptest! {
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random distinct-key documents - Purpose: The checker passes and the tool reads the same value as plain JSON reading
    fn a_json_document_with_distinct_keys_passes_and_reads_exactly_as_before(pairs in proptest::collection::btree_map("[a-z][a-z0-9_]{0,8}", (0i64..1000, "[a-z ]{0,10}", proptest::collection::vec(0u8..9, 0..4)), 0..8)) {
        // Write each key with a number, a nested object, and a list holding an object - Purpose: Exercise every nesting form
        let body: Vec<String> = pairs.iter().map(|(key, (number, word, list))| format!("\"{k}\": {n}, \"{k}_nested\": {{\"a\": \"{w}\", \"b\": {n}}}, \"{k}_list\": [{items}]", k = key, n = number, w = word, items = list.iter().map(|item| format!("{{\"id\": {}, \"a\": \"x\"}}", item)).collect::<Vec<String>>().join(", "))).collect();
        // Join them into one object - Purpose: One whole document
        let text = format!("{{{}}}", body.join(", "));
        // Read with the old reader - Purpose: The reference answer
        let before = serde_json::from_str::<serde_json::Value>(&text).unwrap();
        // Assert the checker passes - Purpose: No false refusal
        prop_assert!(strict_json_checker_check_text_at(&text, 0).is_ok());
        // Read with the tool's reader - Purpose: The answer under test
        let after = boundary_contract_parse_text(&text).unwrap();
        // Assert both are equal - Purpose: No change for valid documents
        prop_assert_eq!(before, after);
    }
}
