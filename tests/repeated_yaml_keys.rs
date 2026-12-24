// Integration test repeated_yaml_keys: proves every place the tool reads YAML refuses a mapping that repeats a key - Purpose: Make sure a copy-paste mistake in a contract, manifest, waiver file, or declaration is reported and never silently resolved to the last value
// Import the document readers under test - Purpose: Call each entry point with a fake store
use artifact_boundary_map::artifact_declaration_reader::artifact_declaration_reader_read_declaration;
// Import the contract loader and the shared parser - Purpose: Test the contract entry point and the property
use artifact_boundary_map::boundary_contract::{boundary_contract_load_contract, boundary_contract_parse_text};
// Import the error kinds - Purpose: Check the category of each refusal
use artifact_boundary_map::error_model::{ErrorKind, Outcome};
// Import the manifest reader - Purpose: Test the manifest entry point
use artifact_boundary_map::runtime_manifest_reader::runtime_manifest_reader_read_manifest;
// Import the storage interface - Purpose: Write a hand-made fake of the storage boundary
use artifact_boundary_map::storage_adapter::StorageAdapter;
// Import the waiver loader - Purpose: Test the waiver entry point
use artifact_boundary_map::waiver_registry::waiver_registry_load_waiver_file;
// Import the file system module - Purpose: Write fixtures
use std::fs;
// Import the Path type - Purpose: Name folders
use std::path::Path;
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;
// Define a valid contract text - Purpose: One clean starting point that each test breaks in one way
fn contract_text() -> String { format!("contract_identifier: edge_case\nexpected_input_stage: raw_bytes\nstate_policy: frozen_only\nrequired_artifact_location: {}\nraw_column_names: [customer_age, monthly_spend, plan_name]\ntransformed_column_names: [age_scaled, spend_scaled, plan_index]\n", conformance_path("training/training_clean")) }
// Define a valid neutral manifest text - Purpose: One clean manifest pointing at the clean export
fn manifest_text() -> String { format!("runtime: tf_serving\nartifacts:\n  - artifact_identifier: model\n    artifact_kind: saved_model\n    location: {}\n", conformance_path("exports/clean_export")) }
// Define a valid waiver file text with two waivers - Purpose: Prove the same key in two different mappings stays accepted
fn waivers_text() -> String { "waivers:\n  - waiver_identifier: first\n    violation_type: raw_bypass\n    edge_reference: a\n    owner: team\n    created_at: 2026-12-01T00:00:00Z\n    expires_at: 2027-01-01T00:00:00Z\n    reason: why\n  - waiver_identifier: second\n    violation_type: raw_bypass\n    edge_reference: b\n    owner: team\n    created_at: 2026-12-01T00:00:00Z\n    expires_at: 2027-01-01T00:00:00Z\n    reason: why\n".to_string() }
// Define a valid declaration text - Purpose: One clean pipeline declaration
fn declaration_text() -> String { "declaration_format: scikit_learn\nfrozen_artifact_name: pipeline\nfrozen_artifact_digest: sha256:5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e5ca1ab1e\nraw_column_names: [a]\ntransformed_column_names: [b]\n".to_string() }
// Function conformance_path takes a relative path and returns it under the conformance folder - Purpose: Name fixtures
fn conformance_path(relative: &str) -> String { format!("{}/tests/conformance/{}", env!("CARGO_MANIFEST_DIR"), relative) }
// Function run_program takes arguments and a folder and returns the exit code, standard output, and standard error of the real program - Purpose: Test the compiled binary
// Define a function called run_program - Purpose: Run the real program
fn run_program(arguments: &[&str], folder: &Path) -> (i32, String, String) {
    // Run the program - Purpose: Get its results
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(arguments).current_dir(folder).output().unwrap();
    // Return the three results - Purpose: Hand them to the tests
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).to_string(), String::from_utf8_lossy(&output.stderr).to_string())
}
// Function run_verify takes a folder and extra arguments and returns the program results for verify_boundary - Purpose: Share the command line across tests
// Define a function called run_verify - Purpose: Run verify_boundary on the files in the folder
fn run_verify(folder: &Path, extra: &[&str]) -> (i32, String, String) {
    // Build the argument list - Purpose: Read the contract and manifest from the folder
    let mut arguments = vec!["verify_boundary", "--contract", "contract.yaml", "--runtime_manifest", "manifest.yaml", "--as_of", "2026-12-23T00:00:00Z"];
    // Add the extra arguments - Purpose: Add waivers or a transform declaration
    arguments.extend_from_slice(extra);
    // Run the program - Purpose: Get the results
    run_program(&arguments, folder)
}
// Function write_files takes a folder and the four document texts and writes them - Purpose: Build a case inside a temporary folder
// Define a function called write_files - Purpose: Write every input file
fn write_files(folder: &Path, contract: &str, manifest: &str, waivers: &str, declaration: &str) {
    // Write the contract - Purpose: Provide the input
    fs::write(folder.join("contract.yaml"), contract).unwrap();
    // Write the manifest - Purpose: Provide the input
    fs::write(folder.join("manifest.yaml"), manifest).unwrap();
    // Write the waiver file - Purpose: Provide the input
    fs::write(folder.join("waivers.yaml"), waivers).unwrap();
    // Write the declaration - Purpose: Provide the input
    fs::write(folder.join("declaration.yaml"), declaration).unwrap();
}
// Function assert_refused takes results, an error code, and the repeated key and checks the refusal is complete and quiet - Purpose: Share the checks of exit code, category, key name, and no partial output
// Define a function called assert_refused - Purpose: Check one refusal
fn assert_refused(result: &(i32, String, String), error_code: &str, key: &str) {
    // Assert the exit code for bad input - Purpose: Match the existing malformed input code
    assert_eq!(result.0, 2, "stderr was {}", result.2);
    // Assert nothing reached standard output - Purpose: No partial result
    assert_eq!(result.1, "", "no partial output");
    // Assert the error category - Purpose: Match the existing category of that entry point
    assert!(result.2.contains(&format!("\"error_code\":\"{}\"", error_code)), "stderr was {}", result.2);
    // Assert the message names the repeated key - Purpose: Tell the reader what to fix
    assert!(result.2.contains(&format!("repeats the key \\\"{}\\\"", key)), "stderr was {}", result.2);
    // Assert the message gives a line - Purpose: Say where the repeat is
    assert!(result.2.contains("line "), "stderr was {}", result.2);
    // Assert no other file content is printed - Purpose: Never print more than the key
    assert!(!result.2.contains("SECRETVALUE"), "stderr was {}", result.2);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called the_clean_files_are_accepted_with_and_without_two_waivers - Purpose: Chicago style baseline that distinct keys behave as before, including the same key in two different mappings
fn the_clean_files_are_accepted_with_and_without_two_waivers() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Write the clean files - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &manifest_text(), &waivers_text(), &declaration_text());
    // Run without waivers - Purpose: The baseline run
    let plain = run_verify(folder.path(), &[]);
    // Assert the clean files are judged and not refused - Purpose: Exit code zero or one is a normal result
    assert!(plain.0 == 0 || plain.0 == 1, "stderr was {}", plain.2);
    // Run with the two waivers - Purpose: Two mappings in one list both use waiver_identifier
    let waived = run_verify(folder.path(), &["--waivers", "waivers.yaml"]);
    // Assert the same key in different mappings is still accepted - Purpose: Only a repeat inside one mapping is refused
    assert!(waived.0 == 0 || waived.0 == 1, "stderr was {}", waived.2);
    // Inspect the declaration - Purpose: The declaration entry accepts a clean file
    assert_eq!(run_program(&["inspect", "--artifact_declaration", "declaration.yaml"], folder.path()).0, 0);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_the_contract_is_refused_before_any_output - Purpose: The contract entry point, top level
fn a_repeated_key_in_the_contract_is_refused_before_any_output() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Repeat the state policy with a different value - Purpose: The classic mistake
    let broken = format!("{}state_policy: SECRETVALUE\n", contract_text());
    // Write the files - Purpose: Provide the input
    write_files(folder.path(), &broken, &manifest_text(), &waivers_text(), &declaration_text());
    // Run with an output file - Purpose: Prove no file is written either
    let result = run_verify(folder.path(), &["--output", "report.json"]);
    // Assert the refusal - Purpose: Check code, category, key, and quiet output
    assert_refused(&result, "contract_invalid", "state_policy");
    // Assert no output file exists - Purpose: No partial result
    assert!(!folder.path().join("report.json").exists());
    // Run list_waivers on the same contract - Purpose: A second command reads the same contract
    let listed = run_program(&["list_waivers", "--contract", "contract.yaml", "--as_of", "2026-12-23T00:00:00Z"], folder.path());
    // Assert the refusal there too - Purpose: Every command that loads a contract refuses
    assert_refused(&listed, "contract_invalid", "state_policy");
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_the_manifest_is_refused_in_every_manifest_format - Purpose: The manifest entry point, neutral, in a list, and in a second Kubernetes document
fn a_repeated_key_in_the_manifest_is_refused_in_every_manifest_format() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Repeat a top level key in a neutral manifest - Purpose: Top level case
    let top = format!("{}runtime: SECRETVALUE\n", manifest_text());
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &top, &waivers_text(), &declaration_text());
    // Assert the refusal - Purpose: The category follows the declaration and waiver readers
    assert_refused(&run_verify(folder.path(), &[]), "input_unreadable", "runtime");
    // Repeat a key inside a mapping inside a list - Purpose: Mapping in a list case
    let inner = manifest_text().replace("    artifact_kind: saved_model\n", "    artifact_kind: saved_model\n    artifact_kind: SECRETVALUE\n");
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &inner, &waivers_text(), &declaration_text());
    // Assert the refusal - Purpose: Mappings inside sequences are checked
    assert_refused(&run_verify(folder.path(), &[]), "input_unreadable", "artifact_kind");
    // Build a Kubernetes style file whose second document repeats a key - Purpose: Multi document case that used to skip unreadable parts
    let kubernetes = "apiVersion: apps/v1\nkind: Deployment\nmetadata:\n  name: one\n---\napiVersion: v1\nkind: Service\nmetadata:\n  name: a\n  name: SECRETVALUE\n";
    // Write and run - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), kubernetes, &waivers_text(), &declaration_text());
    // Run the check - Purpose: Capture the results
    let kubernetes_result = run_verify(folder.path(), &[]);
    // Assert the refusal rather than a silent skip - Purpose: The refusal is never swallowed
    assert_refused(&kubernetes_result, "input_unreadable", "name");
    // Assert the line counts from the top of the whole file - Purpose: The repeat is on line ten of the file, not line four of its part
    assert!(kubernetes_result.2.contains("at line 10 column 3"), "stderr was {}", kubernetes_result.2);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_repeated_key_in_a_waiver_file_or_declaration_is_refused - Purpose: The waiver and declaration entry points, in a list and at the top level
fn a_repeated_key_in_a_waiver_file_or_declaration_is_refused() {
    // Create a temporary folder - Purpose: Provide real files
    let folder = tempfile::tempdir().unwrap();
    // Repeat a key inside the second waiver - Purpose: Mapping in a list case
    let waivers = format!("{}    owner: SECRETVALUE\n", waivers_text());
    // Repeat a key in the declaration - Purpose: Top level case
    let declaration = format!("{}frozen_artifact_name: SECRETVALUE\n", declaration_text());
    // Write the files - Purpose: Provide the input
    write_files(folder.path(), &contract_text(), &manifest_text(), &waivers, &declaration);
    // Assert the waiver refusal - Purpose: The waivers flag entry
    assert_refused(&run_verify(folder.path(), &["--waivers", "waivers.yaml"]), "input_unreadable", "owner");
    // Assert the inspect refusal - Purpose: The artifact_declaration entry
    assert_refused(&run_program(&["inspect", "--artifact_declaration", "declaration.yaml"], folder.path()), "input_unreadable", "frozen_artifact_name");
    // Assert the transform function refusal - Purpose: A declaration may also be the training transform
    assert_refused(&run_verify(folder.path(), &["--transform_function", "declaration.yaml"]), "input_unreadable", "frozen_artifact_name");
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
// Define a test called every_reader_refuses_a_repeated_key_read_from_a_store_location - Purpose: A location read through the storage boundary gives the same refusal as a local file
fn every_reader_refuses_a_repeated_key_read_from_a_store_location() {
    // Build a store holding a broken contract - Purpose: Provide the input
    let contract_store = OneFileStore { bytes: format!("{}state_policy: other\n", contract_text()).into_bytes() };
    // Load the contract - Purpose: Call the contract entry
    let contract_failure = boundary_contract_load_contract(&contract_store, "gs://bucket/contract.yaml").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(contract_failure.kind == ErrorKind::ContractInvalid && contract_failure.message.contains("repeats the key \"state_policy\""), "{}", contract_failure.message);
    // Build a store holding a broken manifest - Purpose: Provide the input
    let manifest_store = OneFileStore { bytes: format!("{}runtime: other\n", manifest_text()).into_bytes() };
    // Read the manifest - Purpose: Call the manifest entry
    let manifest_failure = runtime_manifest_reader_read_manifest(&manifest_store, "s3://bucket/manifest.yaml").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(manifest_failure.kind == ErrorKind::InputUnreadable && manifest_failure.message.contains("repeats the key \"runtime\""), "{}", manifest_failure.message);
    // Build a store holding a broken waiver file - Purpose: Provide the input
    let waiver_store = OneFileStore { bytes: format!("{}    owner: other\n", waivers_text()).into_bytes() };
    // Load the waivers - Purpose: Call the waiver entry
    let waiver_failure = waiver_registry_load_waiver_file(&waiver_store, "abfss://c@a.dfs.core.windows.net/w.yaml").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(waiver_failure.kind == ErrorKind::InputUnreadable && waiver_failure.message.contains("repeats the key \"owner\""), "{}", waiver_failure.message);
    // Build a store holding a broken declaration - Purpose: Provide the input
    let declaration_store = OneFileStore { bytes: format!("{}raw_column_names: [z]\n", declaration_text()).into_bytes() };
    // Read the declaration - Purpose: Call the declaration entry
    let declaration_failure = artifact_declaration_reader_read_declaration(&declaration_store, "gs://bucket/d.yaml", "scope").unwrap_err();
    // Assert the category and the key - Purpose: Check the refusal
    assert!(declaration_failure.kind == ErrorKind::InputUnreadable && declaration_failure.message.contains("repeats the key \"raw_column_names\""), "{}", declaration_failure.message);
}
// Import the property test tools - Purpose: Generate many distinct-key documents
use proptest::prelude::*;
// Define the property tests - Purpose: Chicago style proof that the strict reader changes nothing for valid documents
proptest! {
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random distinct-key documents - Purpose: The strict reader gives the same value as the old reader
    fn a_document_with_distinct_keys_reads_exactly_as_before(pairs in proptest::collection::btree_map("[a-z][a-z0-9_]{0,8}", (0i64..1000, "[a-z ]{0,10}", proptest::collection::vec(0u8..9, 0..4)), 0..8)) {
        // Write each key with a number, a nested mapping, and a list holding a mapping - Purpose: Exercise every nesting form
        let text: String = pairs.iter().map(|(key, (number, word, list))| format!("{k}: {n}\n{k}_nested:\n  a: \"{w}\"\n  b: {n}\n{k}_list:\n{items}", k = key, n = number, w = word, items = list.iter().map(|item| format!("  - id: {}\n    a: x\n", item)).collect::<String>())).collect();
        // Read with the old reader - Purpose: The reference answer
        let before = serde_yaml_ng::from_str::<serde_json::Value>(&text).unwrap();
        // Read with the strict reader - Purpose: The answer under test
        let after = boundary_contract_parse_text(&text).unwrap();
        // Assert both are equal - Purpose: No change for valid documents
        prop_assert_eq!(before, after);
    }
}
