// Integration test emulator_storage: runs the real cloud adapters against free open source storage emulators on this computer - Purpose: Prove the wire behavior of every adapter with no real cloud, no real credential, and no cost, and skip cleanly unless EMULATOR_TESTS is one
// Compile this file only when a cloud feature is on - Purpose: The default build has no cloud adapter to test
#![cfg(feature = "cloud_storage_core")]
// Declare the support module - Purpose: Share the emulator helpers
mod emulator_support;
// Import the analysis loader and its request - Purpose: Run the whole analysis through the adapter
use artifact_boundary_map::analysis_loader::{analysis_loader_load, LoaderRequest};
// Import the report builder and its options - Purpose: Turn an analysis into the final report
use artifact_boundary_map::boundary_report::{boundary_report_assemble_report, ReportOptions};
// Import the canonical JSON writer - Purpose: Compare reports byte for byte
use artifact_boundary_map::content_digest::content_digest_canonical_json;
// Import the error helpers - Purpose: Check the kind and the exit code of each failure
use artifact_boundary_map::error_model::{error_model_exit_code, ErrorKind};
// Import the local adapter - Purpose: The reference for every comparison
use artifact_boundary_map::local_folder_adapter::LocalFolderAdapter;
// Import the limits - Purpose: Build a loader request
use artifact_boundary_map::resource_limits::resource_limits_default;
// Import the storage interface and helpers - Purpose: Read through the adapters
use artifact_boundary_map::storage_adapter::{storage_adapter_digest_location, storage_adapter_read_bytes, StorageAdapter};
// Import the platform type - Purpose: Choose the emulator
use artifact_boundary_map::storage_location::CloudPlatform;
// Import the helpers of the support module - Purpose: Containers, adapters, and environment
use emulator_support::{emulator_support_adapter, emulator_support_adapter_can_write, emulator_support_choose_fake_gcs, emulator_support_choose_testbench, emulator_support_container, emulator_support_enabled, emulator_support_environment, emulator_support_google_host, emulator_support_put, emulator_support_testbench_answers, emulator_support_testbench_host, EmulatorContainer};
// Import standard types - Purpose: Find fixtures, share call logs, and run the command
use std::{cell::RefCell, path::{Path, PathBuf}, process::Command, rc::Rc};
// Function fixture_root returns the conformance fixture folder - Purpose: Name the real example files
// Define a function called fixture_root - Purpose: Locate the fixtures
pub(crate) fn fixture_root() -> PathBuf {
    // Return the path - Purpose: Fixtures live in the conformance folder
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance")
}
// Function seed takes an adapter and a container and uploads the conformance example, through the adapter write path when the emulator allows it - Purpose: Fill the emulator with the same files as the disk
// Define a function called seed - Purpose: Upload the fixtures
pub(crate) fn seed(adapter: &dyn StorageAdapter, container: &EmulatorContainer) {
    // Loop block: upload the case, export, and training folders - Purpose: A complete example
    // For each folder and target prefix - Purpose: Copy it
    for (folder, prefix) in [("cases/clean_embedded_transform", "case"), ("exports", "exports"), ("training", "training")] {
        // Take the folder as text - Purpose: Use the local adapter
        let local = fixture_root().join(folder);
        // Loop block: copy each file - Purpose: Upload every object
        // For each relative path - Purpose: Copy it
        for relative in LocalFolderAdapter.list_files(local.to_str().unwrap()).unwrap() {
            // Store the object - Purpose: Use the production write path where the emulator allows it
            emulator_support_put(container, adapter, &format!("{}/{}", prefix, relative), &std::fs::read(local.join(&relative)).unwrap());
        }
    }
}
// Function check_write_and_read_back writes bytes and reads them back unchanged - Purpose: The most basic promise of a storage adapter
// Define a function called check_write_and_read_back - Purpose: Check the round trip
fn check_write_and_read_back(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "roundtrip");
    // Build the adapter with the default chunk - Purpose: Normal reads
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Make binary content that is not valid text - Purpose: Catch any text conversion
    let bytes: Vec<u8> = (0..=255u8).cycle().take(100_003).collect();
    // Name the object - Purpose: One location
    let location = format!("{}/data/blob.bin", container.root);
    // Store it - Purpose: Through the adapter write path where the emulator allows it
    emulator_support_put(&container, &adapter, "data/blob.bin", &bytes);
    // Read it back whole - Purpose: Compare byte for byte
    assert_eq!(storage_adapter_read_bytes(&adapter, &location, 1 << 30).unwrap(), bytes);
    // Assert the size - Purpose: A size request matches
    assert_eq!(adapter.read_size(&location).unwrap(), bytes.len() as u64);
    // Read it back with tiny chunks - Purpose: Many ranged reads reassemble exactly
    assert_eq!(storage_adapter_read_bytes(&emulator_support_adapter(4099, None), &location, 1 << 30).unwrap(), bytes);
    // Store an empty object - Purpose: Zero bytes is a legal object
    emulator_support_put(&container, &adapter, "data/empty.bin", b"");
    // Assert the empty read - Purpose: No hang and no error
    assert_eq!(storage_adapter_read_bytes(&adapter, &format!("{}/data/empty.bin", container.root), 10).unwrap(), Vec::<u8>::new());
    // Conditional block: replacement needs the adapter write path - Purpose: Skip honestly where the emulator cannot take it
    // Check the platform - Purpose: Detect the emulator limit
    if !emulator_support_adapter_can_write(platform) {
        // Say what was not tested - Purpose: A silent skip would look like a pass
        println!("NOTE {:?}: the adapter write request is not accepted by this emulator, so overwrite was not tested", platform);
        // Stop the check here - Purpose: The remaining lines need the write path
        return;
    }
    // Overwrite the object with new bytes - Purpose: A second write replaces the first
    adapter.write_bytes(&location, b"second").unwrap();
    // Assert the new content - Purpose: Replacement works
    assert_eq!(storage_adapter_read_bytes(&adapter, &location, 100).unwrap(), b"second");
}
// Function check_exists_true_and_false checks files, folders, and absent names - Purpose: The exists promise
// Define a function called check_exists_true_and_false - Purpose: Check existence answers
fn check_exists_true_and_false(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "exists");
    // Build the adapter - Purpose: Normal reads
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Write one object - Purpose: Something to find
    emulator_support_put(&container, &adapter, "folder/file.txt", b"x");
    // Assert true answers - Purpose: The object, its folder, and the folder with a slash exist
    assert!(adapter.check_exists(&format!("{}/folder/file.txt", container.root)) && adapter.check_exists(&format!("{}/folder", container.root)) && adapter.check_exists(&format!("{}/folder/", container.root)));
    // Assert false answers - Purpose: A missing file, a missing folder, and a prefix that is only part of a name do not exist
    assert!(!adapter.check_exists(&format!("{}/folder/nothing.txt", container.root)) && !adapter.check_exists(&format!("{}/other", container.root)) && !adapter.check_exists(&format!("{}/fold", container.root)));
    // Assert the folder and file kinds - Purpose: A file is not a folder and a folder is not a file
    assert!(adapter.check_is_folder(&format!("{}/folder", container.root)) && !adapter.check_is_folder(&format!("{}/folder/file.txt", container.root)));
    // Assert a missing container does not exist - Purpose: Absent containers answer false instead of failing
    assert!(!adapter.check_exists(&format!("{}/folder/file.txt", container.root.replace("artifact-boundary-map", "artifact-boundary-map-absent"))));
}
// Function check_sorted_listing checks the listing against the local folder with awkward names - Purpose: Deterministic sorted listing
// Define a function called check_sorted_listing - Purpose: Check listing order and names
fn check_sorted_listing(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "listing");
    // Build the adapter - Purpose: Normal reads
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Make a local reference folder - Purpose: The local adapter is the reference
    let local = tempfile::tempdir().unwrap();
    // Name files out of order, with nesting, capitals, a space, and a non English letter - Purpose: Sorting and name handling
    let names = ["zeta.txt", "alpha/two.txt", "Beta.txt", "alpha/one.txt", "mid dle.txt", "caf\u{e9}.txt", "deep/er/still/leaf.txt", "plus+sign.txt", "hash#mark.txt", "ques?tion.txt", "amp&ersand.txt", "100%.txt", "semi;colon.txt", "eq=ual.txt"];
    // Loop block: write each name to both places - Purpose: Same files in both
    // For each name - Purpose: Write it
    for name in names {
        // Write to the emulator - Purpose: Fill the container
        emulator_support_put(&container, &adapter, &format!("set/{}", name), name.as_bytes());
        // Make the local folders - Purpose: Mirror the layout
        std::fs::create_dir_all(local.path().join(name).parent().unwrap()).unwrap();
        // Write the local file - Purpose: Mirror the content
        std::fs::write(local.path().join(name), name).unwrap();
    }
    // Take the local listing - Purpose: The reference
    let expected = LocalFolderAdapter.list_files(local.path().to_str().unwrap()).unwrap();
    // Assert identical listings - Purpose: Same order and same names
    assert_eq!(adapter.list_files(&format!("{}/set", container.root)).unwrap(), expected);
    // Assert the listing is sorted - Purpose: Determinism is the promise
    let mut sorted = expected.clone();
    // Sort the copy - Purpose: Compare with the original
    sorted.sort();
    // Assert equality - Purpose: Already sorted
    assert_eq!(expected, sorted);
    // Assert a nested prefix lists only its own files - Purpose: Prefixes cut correctly
    assert_eq!(adapter.list_files(&format!("{}/set/alpha", container.root)).unwrap(), vec!["one.txt".to_string(), "two.txt".to_string()]);
    // Assert the awkward names read back - Purpose: Names survive the trip
    assert_eq!(storage_adapter_read_bytes(&adapter, &format!("{}/set/caf\u{e9}.txt", container.root), 100).unwrap(), "caf\u{e9}.txt".as_bytes());
}
// Function check_missing_object_is_exit_three checks every missing thing gives the storage error - Purpose: Failures map to exit code three and name the location
// Define a function called check_missing_object_is_exit_three - Purpose: Check error mapping
fn check_missing_object_is_exit_three(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "missing");
    // Build the adapter - Purpose: Normal reads
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Write one object - Purpose: A neighbor of the missing names
    emulator_support_put(&container, &adapter, "here.txt", b"x");
    // Name the absent things - Purpose: A missing object, a missing folder, and a missing container
    let missing = [format!("{}/gone.txt", container.root), format!("{}/gone_folder/gone.txt", container.root), format!("{}/x.txt", container.root.replace("artifact-boundary-map", "artifact-boundary-map-absent"))];
    // Loop block: every kind of read must fail the same way - Purpose: One rule for all
    // For each missing location - Purpose: Check it
    for location in &missing {
        // Collect the three failures - Purpose: Size, open, and bounded read
        let failures = [adapter.read_size(location).err().unwrap(), adapter.open_stream(location).err().unwrap(), storage_adapter_read_bytes(&adapter, location, 100).err().unwrap()];
        // Loop block: check each failure - Purpose: Same kind, same code, location named
        // For each failure - Purpose: Check it
        for failure in failures {
            // Assert the kind - Purpose: The unreachable location error
            assert_eq!(failure.kind, ErrorKind::StorageUnreachable, "{}", location);
            // Assert the exit code - Purpose: Exit code three
            assert_eq!(error_model_exit_code(failure.kind), 3);
            // Assert the location is named - Purpose: Tell the reader where
            assert_eq!(&failure.location, location);
        }
    }
    // Assert a listing of an empty prefix fails the same way - Purpose: Absent folders are not empty folders
    assert_eq!(adapter.list_files(&format!("{}/gone_folder", container.root)).err().unwrap().kind, ErrorKind::StorageUnreachable);
}
// Function check_oversized_object_is_refused_without_download checks the size guard with a spy over the real client - Purpose: Large hostile objects must never be downloaded
// Define a function called check_oversized_object_is_refused_without_download - Purpose: Check the size limit
fn check_oversized_object_is_refused_without_download(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "oversize");
    // Make the shared call log - Purpose: The spy writes into it
    let calls = Rc::new(RefCell::new(Vec::new()));
    // Build the adapter with the spy - Purpose: Record every request
    let adapter = emulator_support_adapter(8 * 1024 * 1024, Some(calls.clone()));
    // Write ten thousand bytes - Purpose: An object above the limit
    let location = format!("{}/big.bin", container.root);
    // Upload it - Purpose: Fill the container
    emulator_support_put(&container, &adapter, "big.bin", &vec![7u8; 10_000]);
    // Forget the write request - Purpose: Only the read path is under test
    calls.borrow_mut().clear();
    // Read with a limit of five thousand bytes - Purpose: Must be refused
    let failure = storage_adapter_read_bytes(&adapter, &location, 5_000).err().unwrap();
    // Assert the kind - Purpose: The resource limit error
    assert_eq!(failure.kind, ErrorKind::ResourceLimitExceeded);
    // Assert only a size request was made - Purpose: Nothing was downloaded
    assert!(calls.borrow().iter().all(|call| call.starts_with("size ")) && !calls.borrow().is_empty(), "calls: {:?}", calls.borrow());
    // Read with a limit equal to the size - Purpose: The boundary value is allowed
    assert_eq!(storage_adapter_read_bytes(&adapter, &location, 10_000).unwrap().len(), 10_000);
}
// Function analysis_text takes an adapter and locations and returns the canonical report with the roots masked - Purpose: Compare whole reports across forms
// Define a function called analysis_text - Purpose: Produce a comparable report
fn analysis_text(adapter: &dyn StorageAdapter, contract: &str, root: &str, export: &str) -> String {
    // Build the request - Purpose: Read the contract and manifest from the form under test
    let request = LoaderRequest { contract_location: format!("{}/contract.yaml", contract), manifest_location: format!("{}/manifest.yaml", contract), saved_model_override: Some(format!("{}/exports/{}", root, export)), transform_function_override: Some(format!("{}/training/training_clean", root)), limits: resource_limits_default() };
    // Load the analysis - Purpose: Read every artifact through the adapter
    let analysis = analysis_loader_load(adapter, &request).unwrap();
    // Build the report - Purpose: Judge the boundary
    let report = boundary_report_assemble_report(&analysis, &ReportOptions { strict: false, as_of_seconds: 0, generated_at: "2026-12-23T00:00:00Z".to_string(), maximum_waiver_days: 90, extra_waivers: Vec::new() });
    // Turn the report into JSON - Purpose: Remove the identifier that fingerprints the location text
    let mut value = serde_json::to_value(&report).unwrap();
    // Remove the identifier - Purpose: It differs by design when only the location differs
    value.as_object_mut().unwrap().remove("report_identifier");
    // Return the canonical text with the locations masked - Purpose: The only allowed difference is where the files live
    content_digest_canonical_json(&value).replace(contract, "CASE").replace(root, "ROOT")
}
// Function run_command takes arguments and environment and returns the exit code, standard output, and standard error - Purpose: Run the real program the way a user would, with a clean environment so no real credential can leak in
// Define a function called run_command - Purpose: Run the binary
pub(crate) fn run_command(arguments: &[String], environment: &[(String, String)]) -> (i32, String, String) {
    // Build the process with an empty environment - Purpose: Only the listed variables exist
    let output = Command::new(env!("CARGO_BIN_EXE_artifact_boundary_map")).args(arguments).env_clear().envs(environment.iter().cloned()).output().unwrap();
    // Return the three parts - Purpose: Compare them
    (output.status.code().unwrap_or(-1), String::from_utf8_lossy(&output.stdout).to_string(), String::from_utf8_lossy(&output.stderr).to_string())
}
// Function verify_arguments takes a case folder, a root, an export name, and extra flags and returns the verify_boundary arguments - Purpose: One command in two places
// Define a function called verify_arguments - Purpose: Build the arguments
pub(crate) fn verify_arguments(case: &str, root: &str, export: &str) -> Vec<String> {
    // Return the arguments - Purpose: The contract and manifest come from the case, the artifacts from the root
    ["verify_boundary", "--contract", &format!("{}/contract.yaml", case), "--runtime_manifest", &format!("{}/manifest.yaml", case), "--saved_model", &format!("{}/exports/{}", root, export), "--transform_function", &format!("{}/training/training_clean", root), "--as_of", "2026-12-23T00:00:00Z"].iter().map(|text| text.to_string()).collect()
}
// Function masked takes standard output and the two location texts and returns comparable text - Purpose: Compare modulo only the location text and the identifier that digests it
// Define a function called masked - Purpose: Mask locations
pub(crate) fn masked(text: &str, case: &str, root: &str) -> String {
    // Parse the report - Purpose: Remove the identifier field
    let mut value: serde_json::Value = serde_json::from_str(text).unwrap();
    // Remove the identifier - Purpose: It digests the location text
    value.as_object_mut().unwrap().remove("report_identifier");
    // Return the masked text - Purpose: Case first because it is longer
    serde_json::to_string(&value).unwrap().replace(case, "CASE").replace(root, "ROOT")
}
// Function check_headline_command_matches_local runs the analysis in process and the real program, both against the emulator, and compares them with local runs - Purpose: The headline promise: same input, same answer, wherever the files live
// Define a function called check_headline_command_matches_local - Purpose: Check the headline command
fn check_headline_command_matches_local(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "headline");
    // Build the adapter - Purpose: Seed and read
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Seed the container - Purpose: Same files as the disk
    seed(&adapter, &container);
    // Take the local texts - Purpose: The reference locations
    let (local_root, local_case) = (fixture_root().to_str().unwrap().to_string(), format!("{}/cases/clean_embedded_transform", fixture_root().to_str().unwrap()));
    // Take the cloud case folder - Purpose: The contract and manifest location
    let cloud_case = format!("{}/case", container.root);
    // Assert folder digests agree - Purpose: Byte identical content
    assert_eq!(storage_adapter_digest_location(&adapter, &format!("{}/exports/clean_export", container.root)).unwrap(), storage_adapter_digest_location(&LocalFolderAdapter, &format!("{}/exports/clean_export", local_root)).unwrap());
    // Take the real command environment - Purpose: The standard variables of the platform
    let environment = emulator_support_environment(platform);
    // Loop block: a passing pair and a failing pair - Purpose: Both verdicts must agree
    // For each export - Purpose: Check it
    for export in ["clean_export", "bypass_export"] {
        // Compare the in process reports - Purpose: Library level equality
        assert_eq!(analysis_text(&adapter, &cloud_case, &container.root, export), analysis_text(&LocalFolderAdapter, &local_case, &local_root, export), "in process report for {}", export);
        // Run the program locally - Purpose: The reference
        let (local_code, local_out, _) = run_command(&verify_arguments(&local_case, &local_root, export), &[]);
        // Run the program against the emulator - Purpose: The answer under test
        let (cloud_code, cloud_out, cloud_err) = run_command(&verify_arguments(&cloud_case, &container.root, export), &environment);
        // Assert the local verdict is the expected one - Purpose: A clean pair passes and a bypass pair is a finding, so the comparison is not between two failures
        assert_eq!(local_code, if export == "clean_export" { 0 } else { 1 });
        // Assert the exit codes agree - Purpose: Same verdict
        assert_eq!(cloud_code, local_code, "exit code for {}: {}", export, cloud_err);
        // Assert the reports agree - Purpose: Same bytes modulo the location text
        assert_eq!(masked(&cloud_out, &cloud_case, &container.root), masked(&local_out, &local_case, &local_root), "program report for {}", export);
    }
}
// Function check_command_writes_output_and_fails_with_exit_three runs the real program with a cloud output and a missing input - Purpose: Writes and failures through the standard environment
// Define a function called check_command_writes_output_and_fails_with_exit_three - Purpose: Check the output flag and the failure code
fn check_command_writes_output_and_fails_with_exit_three(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "command");
    // Build the adapter - Purpose: Seed and read
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Seed the container - Purpose: Same files as the disk
    seed(&adapter, &container);
    // Take the environment - Purpose: The standard variables
    let environment = emulator_support_environment(platform);
    // Take the arguments - Purpose: The program writes through the adapter when the emulator allows it
    let mut arguments = verify_arguments(&format!("{}/case", container.root), &container.root, "clean_export");
    // Conditional block: test the cloud output only where the emulator takes writes - Purpose: Skip honestly where it cannot
    // Check the platform - Purpose: Detect the emulator limit
    if emulator_support_adapter_can_write(platform) {
        // Add the output flag - Purpose: Write the report to the emulator
        arguments.extend(["--output".to_string(), format!("{}/results/report.json", container.root)]);
        // Run it - Purpose: Exercise the write path
        let (code, _, error) = run_command(&arguments, &environment);
        // Assert success - Purpose: The clean pair passes
        assert_eq!(code, 0, "{}", error);
        // Read the written report - Purpose: It is a report
        let written = storage_adapter_read_bytes(&adapter, &format!("{}/results/report.json", container.root), 1 << 20).unwrap();
        // Assert it parses and names the verdict - Purpose: Real content was written
        assert!(serde_json::from_slice::<serde_json::Value>(&written).unwrap().get("verdict").is_some());
    }
    // Conditional block: say what was not tested - Purpose: A silent skip would look like a pass
    // Check the platform - Purpose: Detect the emulator limit
    if !emulator_support_adapter_can_write(platform) {
        // Print the note - Purpose: Tell the reader about the limit
        println!("NOTE {:?}: the cloud output flag was not tested because this emulator does not accept the adapter write request", platform);
    }
    // Run against a missing contract - Purpose: Unreachable input is exit code three
    let (missing_code, _, missing_error) = run_command(&verify_arguments(&format!("{}/nothing_here", container.root), &container.root, "clean_export"), &environment);
    // Assert the code - Purpose: Exit code three
    assert_eq!(missing_code, 3, "{}", missing_error);
    // Run with a tiny graph limit locally and in the cloud - Purpose: The limit applies the same way
    let mut limited = verify_arguments(&format!("{}/case", container.root), &container.root, "clean_export");
    // Add the limit - Purpose: Smaller than the graph file
    limited.extend(["--maximum_graph_bytes".to_string(), "100".to_string()]);
    // Run it in the cloud - Purpose: The answer under test
    let (limit_code, _, _) = run_command(&limited, &environment);
    // Assert refusal - Purpose: A non zero exit code, the same as a local run gives
    assert_ne!(limit_code, 0);
    // Run it locally - Purpose: The reference
    let local_case = format!("{}/cases/clean_embedded_transform", fixture_root().to_str().unwrap());
    // Build the local arguments - Purpose: Same flags
    let mut local_limited = verify_arguments(&local_case, fixture_root().to_str().unwrap(), "clean_export");
    // Add the limit - Purpose: Same limit
    local_limited.extend(["--maximum_graph_bytes".to_string(), "100".to_string()]);
    // Assert the same exit code - Purpose: Same verdict everywhere
    assert_eq!(run_command(&local_limited, &[]).0, limit_code);
}
// Declare the write checks module - Purpose: Keep this file within the line limit
// Point at the file in the folder named like this test - Purpose: Integration tests resolve modules next to the tests folder by default
#[path = "emulator_storage/google_write_checks.rs"]
// Declare the module - Purpose: Load the write checks
mod google_write_checks;
// Import the two write checks - Purpose: The testbench test runs them
use google_write_checks::{check_google_adapter_write_matches_json_interface, check_google_output_matches_local_file};
// Define a type called NamedCheck - Purpose: Name a check and its function in one readable pair
type NamedCheck = (&'static str, fn(CloudPlatform));
// Function run_checks runs every check for one platform plus any extra checks and reports each result - Purpose: Give a pass or fail line per check and fail the test when any check failed
// Define a function called run_checks - Purpose: Run the checks
fn run_checks(platform: CloudPlatform, extra: &[NamedCheck]) {
    // List the checks - Purpose: One table
    let mut checks: Vec<NamedCheck> = vec![("write_and_read_back", check_write_and_read_back), ("exists_true_and_false", check_exists_true_and_false), ("sorted_listing", check_sorted_listing), ("missing_object_is_exit_three", check_missing_object_is_exit_three), ("oversized_object_refused_without_download", check_oversized_object_is_refused_without_download), ("headline_command_matches_local", check_headline_command_matches_local), ("command_output_and_exit_three", check_command_writes_output_and_fails_with_exit_three)];
    // Add the extra checks - Purpose: The testbench has write checks that the others cannot run
    checks.extend_from_slice(extra);
    // Create an empty list of failures - Purpose: Report them all at the end
    let mut failed: Vec<&str> = Vec::new();
    // Loop block: run each check - Purpose: One failure must not hide the others
    // For each check - Purpose: Run it
    for (name, check) in checks {
        // Run it and catch a panic - Purpose: Keep going after a failure
        let passed = std::panic::catch_unwind(|| check(platform)).is_ok();
        // Print the line - Purpose: Per check counts for the report
        println!("EMULATOR {:?} {} {}", platform, name, if passed { "PASS" } else { "FAIL" });
        // Conditional block: remember a failure - Purpose: Fail the test at the end
        // Check the result - Purpose: Detect the failure
        if !passed {
            // Record the name - Purpose: Name it in the failure message
            failed.push(name);
        }
    }
    // Assert nothing failed - Purpose: The test result
    assert!(failed.is_empty(), "failed checks on {:?}: {:?}", platform, failed);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Compile only with the Google feature - Purpose: Optional adapter
#[cfg(feature = "google_cloud")]
// Define a test called google_cloud_emulator_checks - Purpose: Every check against the Google Cloud Storage look-alike
fn google_cloud_emulator_checks() {
    // Conditional block: skip unless asked - Purpose: Keep cargo test hermetic
    // Check the switch - Purpose: Detect the skip
    if emulator_support_enabled("google_cloud_emulator_checks") {
        // Choose fake-gcs-server explicitly - Purpose: The emulator is never an accident
        emulator_support_choose_fake_gcs();
        // Run the checks - Purpose: Real requests
        run_checks(CloudPlatform::GoogleCloud, &[]);
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Compile only with the Google feature - Purpose: Optional adapter
#[cfg(feature = "google_cloud")]
// Define a test called google_cloud_testbench_checks - Purpose: Every check, plus the adapter write checks, against Google's own storage-testbench
fn google_cloud_testbench_checks() {
    // Conditional block: skip unless asked - Purpose: Keep cargo test hermetic
    // Check the switch - Purpose: Detect the skip
    if !emulator_support_enabled("google_cloud_testbench_checks") {
        // Stop here - Purpose: The note was printed
        return;
    }
    // Conditional block: skip when the testbench does not answer - Purpose: A missing emulator is a skip with a note, not a failure
    // Check the address - Purpose: Detect the missing emulator
    if !emulator_support_testbench_answers() {
        // Print the note - Purpose: A silent skip would look like a pass
        println!("SKIPPED google_cloud_testbench_checks: storage-testbench does not answer at {}; set GOOGLE_TESTBENCH_HOST or start it as the README explains", emulator_support_testbench_host());
        // Stop here - Purpose: Nothing to test against
        return;
    }
    // Choose storage-testbench explicitly - Purpose: The emulator is never an accident
    emulator_support_choose_testbench();
    // Say which emulator runs - Purpose: Make the log self explaining
    println!("NOTE Google checks run against storage-testbench at {}", emulator_support_google_host());
    // Run the checks and the write checks - Purpose: Real requests including the adapter write
    run_checks(CloudPlatform::GoogleCloud, &[("adapter_write_matches_json_interface", check_google_adapter_write_matches_json_interface), ("output_matches_local_file_and_create_only", check_google_output_matches_local_file)]);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Compile only with the Amazon feature - Purpose: Optional adapter
#[cfg(feature = "amazon_web_services")]
// Define a test called amazon_web_services_emulator_checks - Purpose: Every check against the Amazon storage look-alike
fn amazon_web_services_emulator_checks() {
    // Conditional block: skip unless asked - Purpose: Keep cargo test hermetic
    // Check the switch - Purpose: Detect the skip
    if emulator_support_enabled("amazon_web_services_emulator_checks") {
        // Run the checks - Purpose: Real requests
        run_checks(CloudPlatform::AmazonWebServices, &[]);
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Compile only with the Azure feature - Purpose: Optional adapter
#[cfg(feature = "microsoft_azure")]
// Define a test called microsoft_azure_emulator_checks - Purpose: Every check against the Azure Blob look-alike
fn microsoft_azure_emulator_checks() {
    // Conditional block: skip unless asked - Purpose: Keep cargo test hermetic
    // Check the switch - Purpose: Detect the skip
    if emulator_support_enabled("microsoft_azure_emulator_checks") {
        // Run the checks - Purpose: Real requests
        run_checks(CloudPlatform::MicrosoftAzure, &[]);
    }
}
