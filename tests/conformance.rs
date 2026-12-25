// Integration test conformance: replays every conformance case against the real program - Purpose: Make the conformance suite the single judge of the core, byte for byte
// Import the schema validator - Purpose: Prove every output obeys its published schema
use artifact_boundary_map::schema_catalog::schema_catalog_validate_document;
// Import the file system module - Purpose: Read case folders
use std::fs;
// Import path types - Purpose: Name case folders
use std::path::{Path, PathBuf};
// Import the process launcher - Purpose: Run the compiled program
use std::process::Command;
// Define a static lock called CASE_LOCK - Purpose: Let only one test at a time run a case, because some cases write a file into their own folder and parallel tests would otherwise delete each other's output
static CASE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
// Function run_case_unlocked takes a case folder and returns standard output, standard error, and the exit code without taking the lock - Purpose: Let a caller that already holds the lock run a case
// Define a function called run_case_unlocked - Purpose: Run one case
fn run_case_unlocked(folder: &Path) -> (String, String, i32) {
    // Remove any file a failed earlier run left behind - Purpose: Start every case from a clean folder so a rerun cannot fail on a stale file
    if let Ok(list) = fs::read_to_string(folder.join("expected_files.txt")) { for file in list.lines().filter(|line| !line.is_empty()) { let _ = fs::remove_file(folder.join(file)); } }
    // Read the command arguments one per line - Purpose: Follow the case definition
    let arguments: Vec<String> = fs::read_to_string(folder.join("command.txt")).unwrap().lines().filter(|line| !line.is_empty()).map(|line| line.to_string()).collect();
    // Run the program inside the case folder - Purpose: Resolve relative locations as a user would
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(&arguments).current_dir(folder).output().unwrap();
    // Return the three results - Purpose: Hand them to the comparisons
    (String::from_utf8_lossy(&output.stdout).to_string(), String::from_utf8_lossy(&output.stderr).to_string(), output.status.code().unwrap_or(-1))
}
// Function run_case takes a case folder and returns standard output, standard error, and the exit code - Purpose: Run the command that the case describes while holding the lock
// Define a function called run_case - Purpose: Run one case safely beside other tests
fn run_case(folder: &Path) -> (String, String, i32) {
    // Take the lock - Purpose: Keep other tests out of the case folder while it runs
    let _guard = CASE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    // Run the case - Purpose: Get the results
    let result = run_case_unlocked(folder);
    // Remove any file the case wrote - Purpose: Leave the folder clean for the next test
    if let Ok(list) = fs::read_to_string(folder.join("expected_files.txt")) { for file in list.lines().filter(|line| !line.is_empty()) { let _ = fs::remove_file(folder.join(file)); } }
    // Return the results - Purpose: Hand them to the caller
    result
}
// Function case_expects_missing_cloud_adapter takes a case folder and returns true when the case records the default build refusal of a cloud location - Purpose: Skip that one case in builds with cloud features, because there it would try to reach a real cloud, which the tests must never do
// Define a function called case_expects_missing_cloud_adapter - Purpose: Detect the refusal case
fn case_expects_missing_cloud_adapter(folder: &Path) -> bool {
    // Return true only in builds with a cloud feature when the recorded error says the adapter is not built - Purpose: The default build still replays the case byte for byte
    cfg!(feature = "cloud_storage") && fs::read_to_string(folder.join("expected_stderr.txt")).map(|text| text.contains("is not built into version")).unwrap_or(false)
}
// Function case_folders returns every case folder in order - Purpose: Discover the suite without a hand written list
// Define a function called case_folders - Purpose: List the cases
fn case_folders() -> Vec<PathBuf> {
    // Read the case folder names - Purpose: Find every case
    let mut folders: Vec<PathBuf> = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/conformance/cases")).unwrap().map(|entry| entry.unwrap().path()).collect();
    // Sort the folders - Purpose: Run in a stable order
    folders.sort();
    // Return the folders - Purpose: Hand them to the tests
    folders
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called every_case_reproduces_its_expected_bytes_exit_code_and_files - Purpose: The conformance replay
fn every_case_reproduces_its_expected_bytes_exit_code_and_files() {
    // List the cases - Purpose: Know what to run
    let folders = case_folders();
    // Assert the suite is not empty - Purpose: Never pass by running nothing
    assert!(folders.len() >= 40, "the suite must hold at least forty cases");
    // Loop block: replay each case and compare everything it records - Purpose: Check stdout, stderr, exit code, and written files
    // For each case - Purpose: Replay it
    for folder in &folders {
        // Conditional block: skip the cloud refusal case in cloud builds - Purpose: Never reach a real cloud from a test
        // Check the case - Purpose: Detect the refusal case
        if case_expects_missing_cloud_adapter(folder) {
            // Move to the next case - Purpose: It is replayed in the default build
            continue;
        }
        // Take the lock for the whole case - Purpose: The written file must still be there when it is compared
        let _guard = CASE_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // Run the case - Purpose: Get the actual results
        let (standard_output, standard_error, code) = run_case_unlocked(folder);
        // Take the case name - Purpose: Name failures
        let name = folder.file_name().unwrap().to_string_lossy().to_string();
        // Compare standard output byte for byte - Purpose: The deterministic output requirement
        assert_eq!(standard_output, fs::read_to_string(folder.join("expected_stdout.txt")).unwrap(), "stdout of {}", name);
        // Compare the exit code - Purpose: The exit code requirement
        assert_eq!(code.to_string(), fs::read_to_string(folder.join("expected_exit_code.txt")).unwrap().trim(), "exit code of {}", name);
        // Conditional block: failures also record their error document - Purpose: Check the error output of exit codes two and above
        // Check for a failure code - Purpose: Select those cases
        if code >= 2 {
            // Compare standard error - Purpose: Check the error document
            assert_eq!(standard_error, fs::read_to_string(folder.join("expected_stderr.txt")).unwrap(), "stderr of {}", name);
        }
        // Conditional block: some cases write files that must also match - Purpose: Check file outputs such as pictures and drafts
        // Read the list of written files - Purpose: Find them
        if let Ok(list) = fs::read_to_string(folder.join("expected_files.txt")) {
            // Loop block: compare and remove each written file - Purpose: Leave the case folder clean
            // For each file name - Purpose: Check it
            for file in list.lines().filter(|line| !line.is_empty()) {
                // Read the file the command wrote - Purpose: Get the actual bytes
                let written = fs::read_to_string(folder.join(file)).unwrap();
                // Compare with the expected bytes - Purpose: Check file outputs
                assert_eq!(written, fs::read_to_string(folder.join(format!("{}.expected", file))).unwrap(), "file {} of {}", file, name);
                // Remove the written file - Purpose: Keep the repository clean
                fs::remove_file(folder.join(file)).unwrap();
            }
        }
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called every_json_output_validates_against_its_published_schema - Purpose: The schema test group
fn every_json_output_validates_against_its_published_schema() {
    // Loop block: validate the output of each case by the kind of document it holds - Purpose: Prove all outputs obey their schemas
    // For each case - Purpose: Check it
    for folder in case_folders() {
        // Conditional block: skip the cloud refusal case in cloud builds - Purpose: Never reach a real cloud from a test
        // Check the case - Purpose: Detect the refusal case
        if case_expects_missing_cloud_adapter(&folder) {
            // Move to the next case - Purpose: It is replayed in the default build
            continue;
        }
        // Run the case - Purpose: Get the actual results
        let (standard_output, standard_error, code) = run_case(&folder);
        // Read the command - Purpose: Know which document to expect
        let arguments = fs::read_to_string(folder.join("command.txt")).unwrap();
        // Conditional block: error codes of two and above write an error document on standard error - Purpose: Validate error documents
        // Check for a JSON error - Purpose: Select error cases
        if code >= 2 && standard_error.starts_with('{') {
            // Validate the error document - Purpose: The error_document schema
            assert!(schema_catalog_validate_document(&serde_json::from_str(&standard_error).unwrap(), "error_document").is_empty(), "error document of {:?}", folder);
        }
        // Parse standard output as JSON or move on - Purpose: Skip DOT and schema output
        let Ok(document) = serde_json::from_str::<serde_json::Value>(&standard_output) else { continue };
        // Choose the schema by command and format - Purpose: Validate the right document
        let name = if arguments.starts_with("verify_boundary") && arguments.contains("admission_verdict") { "admission_verdict" } else if arguments.starts_with("verify_boundary") && !arguments.contains("sarif") { "boundary_report" } else if arguments.starts_with("inspect") { "boundary_graph" } else { continue };
        // Validate the document - Purpose: The schema publication requirement
        assert!(schema_catalog_validate_document(&document, name).is_empty(), "{} of {:?}: {:?}", name, folder, schema_catalog_validate_document(&document, name));
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: The manifest and determinism checks
fn three_manifest_formats_give_identical_reports_and_runs_repeat_exactly() {
    // Take the cases folder - Purpose: Find the three cases
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance/cases");
    // Run the Kubernetes case - Purpose: Get its report
    let kubernetes = run_case(&base.join("manifest_kubernetes")).0;
    // Compare with Cloud Run - Purpose: Equal reports for equal deployments
    assert_eq!(kubernetes, run_case(&base.join("manifest_cloud_run")).0);
    // Compare with the neutral manifest - Purpose: Equal reports for equal deployments
    assert_eq!(kubernetes, run_case(&base.join("manifest_neutral")).0);
    // Run the neutral case again - Purpose: Identical bytes across runs
    assert_eq!(kubernetes, run_case(&base.join("manifest_neutral")).0);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: Check the success measure seeded_defects_found
fn every_seeded_fault_is_found_and_no_clean_case_reports_a_blocker() {
    // Take the cases folder - Purpose: Find the cases
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance/cases");
    // List each faulty case with the type it must report - Purpose: Name the seeded faults
    let expectations = [("raw_bypass_missing_transform", "raw_bypass"), ("dynamic_batch_mean", "dynamic_batch_statistic"), ("missing_vocabulary_asset", "missing_vocabulary_asset"), ("version_mismatch_digest", "version_mismatch"), ("state_policy_frozen_only", "raw_bypass"), ("split_preprocessing_interpolation_differs", "version_mismatch"), ("onnx_raw_bypass", "raw_bypass"), ("partial_raw_bypass", "raw_bypass"), ("onnx_partial_raw_bypass", "raw_bypass")];
    // Loop block: each faulty case must report a blocker of the expected type - Purpose: Prove the seeded faults are found
    // For each pair - Purpose: Check it
    for (case, expected_type) in expectations {
        // Parse the report - Purpose: Read the violations
        let report: serde_json::Value = serde_json::from_str(&run_case(&base.join(case)).0).unwrap();
        // Assert a blocker of the expected type - Purpose: Prove the fault is found
        assert!(report["violations"].as_array().unwrap().iter().any(|violation| violation["violation_type"] == expected_type && violation["severity"] == "blocker"), "case {}", case);
    }
    // Loop block: each clean case must pass with no blocker - Purpose: Prove there are no false blockers
    // For each clean case - Purpose: Check it
    for case in ["clean_embedded_transform", "state_policy_stateless_allowed", "manifest_kubernetes", "split_preprocessing_declared", "onnx_clean", "scikit_learn_declaration_clean", "waiver_valid"] {
        // Parse the report - Purpose: Read the verdict
        let report: serde_json::Value = serde_json::from_str(&run_case(&base.join(case)).0).unwrap();
        // Assert no blocker - Purpose: Prove there are no false blockers
        assert_eq!(report["summary"]["blocker_count"], 0, "case {}", case);
    }
}
