// Test module google_write_checks: the checks that need an emulator which accepts the adapter write request - Purpose: Prove the real write of the Google adapter on storage-testbench
// Import everything the parent test file shares - Purpose: Reuse the seed, command, and comparison helpers
use super::*;
// Import the JSON read helper - Purpose: Read back through a route that does not use the adapter
use super::emulator_support::emulator_support_json_read;
// Function check_google_adapter_write_matches_json_interface writes through the adapter and reads back through both the adapter and the JSON interface - Purpose: Prove the real write request of the adapter stores exactly the bytes it was given
// Define a function called check_google_adapter_write_matches_json_interface - Purpose: Check the adapter write on storage-testbench
pub fn check_google_adapter_write_matches_json_interface(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "write");
    // Build the adapter - Purpose: The code under test
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Make binary content that is not valid text - Purpose: Catch any text conversion
    let bytes: Vec<u8> = (0..=255u8).cycle().take(100_003).collect();
    // List objects with awkward names and different sizes - Purpose: Names with spaces, accents, and symbols must survive the write
    let cases: Vec<(String, Vec<u8>)> = vec![("data/blob.bin".to_string(), bytes), ("data/empty.bin".to_string(), Vec::new()), ("data/one.bin".to_string(), vec![42]), ("data/caf\u{e9} mid dle+plus.txt".to_string(), "caf\u{e9}".as_bytes().to_vec()), ("data/ques?tion&amp#hash%.txt".to_string(), b"symbols".to_vec())];
    // Loop block: write each object and read it back both ways - Purpose: Two independent routes agree with the input
    // For each case - Purpose: Check it
    for (name, expected) in &cases {
        // Write through the adapter - Purpose: The real write request
        adapter.write_bytes(&format!("{}/{}", container.root, name), expected).unwrap();
        // Read back through the adapter - Purpose: The tool's own read route
        assert_eq!(&storage_adapter_read_bytes(&adapter, &format!("{}/{}", container.root, name), 1 << 30).unwrap(), expected, "adapter read of {}", name);
        // Read back through the JSON interface - Purpose: A route that does not use the adapter
        let (status, stored) = emulator_support_json_read(&container.name, name);
        // Assert the status - Purpose: The object exists
        assert_eq!(status, 200, "JSON read of {}", name);
        // Assert the bytes - Purpose: Byte for byte equal
        assert_eq!(&stored, expected, "JSON bytes of {}", name);
    }
    // Replace one object - Purpose: A second write replaces the first
    adapter.write_bytes(&format!("{}/data/one.bin", container.root), b"replaced").unwrap();
    // Assert both routes see the replacement - Purpose: Replacement is stored, not appended
    assert_eq!(emulator_support_json_read(&container.name, "data/one.bin").1, b"replaced".to_vec());
    // Assert the adapter agrees - Purpose: Same answer on both routes
    assert_eq!(storage_adapter_read_bytes(&adapter, &format!("{}/data/one.bin", container.root), 100).unwrap(), b"replaced".to_vec());
    // Assert a folder target is refused before any request - Purpose: The adapter guards its own writes
    assert!(adapter.write_bytes(&format!("{}/data/", container.root), b"x").is_err());
    // Assert the listing sees every written name - Purpose: The adapter lists what it wrote
    assert_eq!(adapter.list_files(&format!("{}/data", container.root)).unwrap().len(), cases.len());
}
// Function check_google_output_matches_local_file runs the real program with Google locations for input and for output and compares the written bytes with a local run - Purpose: Prove that results written to Google equal the local file result
// Define a function called check_google_output_matches_local_file - Purpose: Check the output flag and the create-only rule on storage-testbench
pub fn check_google_output_matches_local_file(platform: CloudPlatform) {
    // Make a container - Purpose: Isolated from other tests
    let container = emulator_support_container(platform, "output");
    // Build the adapter - Purpose: Seed with the real write path
    let adapter = emulator_support_adapter(8 * 1024 * 1024, None);
    // Seed the container through the adapter write path - Purpose: The input was written by the adapter itself
    seed(&adapter, &container);
    // Take the environment - Purpose: The standard variables
    let environment = emulator_support_environment(platform);
    // Take the local texts - Purpose: The reference locations
    let (local_root, local_case) = (fixture_root().to_str().unwrap().to_string(), format!("{}/cases/clean_embedded_transform", fixture_root().to_str().unwrap()));
    // Make a local output folder - Purpose: The reference result files
    let scratch = tempfile::tempdir().unwrap();
    // Loop block: the headline command for a passing and a failing pair - Purpose: Both verdicts write the same report
    // For each export - Purpose: Check it
    for export in ["clean_export", "bypass_export"] {
        // Name the local output file - Purpose: The reference
        let local_file = scratch.path().join(format!("{}.json", export));
        // Run locally with the output flag - Purpose: The reference result
        let mut local_arguments = verify_arguments(&local_case, &local_root, export);
        // Add the output flag - Purpose: Write a file
        local_arguments.extend(["--output".to_string(), local_file.to_str().unwrap().to_string()]);
        // Run it - Purpose: Produce the file
        let (local_code, _, _) = run_command(&local_arguments, &[]);
        // Name the Google output - Purpose: The location under test
        let cloud_location = format!("{}/results/{}.json", container.root, export);
        // Run against the testbench with the output flag - Purpose: The adapter write of the result
        let mut cloud_arguments = verify_arguments(&format!("{}/case", container.root), &container.root, export);
        // Add the output flag - Purpose: Write to Google
        cloud_arguments.extend(["--output".to_string(), cloud_location.clone()]);
        // Run it - Purpose: Produce the object
        let (cloud_code, _, cloud_error) = run_command(&cloud_arguments, &environment);
        // Assert the same verdict - Purpose: Same exit code
        assert_eq!(cloud_code, local_code, "exit code for {}: {}", export, cloud_error);
        // Read the written object through the adapter - Purpose: The tool's route
        let through_adapter = storage_adapter_read_bytes(&adapter, &cloud_location, 1 << 20).unwrap();
        // Read the written object through the JSON interface - Purpose: The independent route
        let (status, through_json) = emulator_support_json_read(&container.name, &format!("results/{}.json", export));
        // Assert the status - Purpose: The object exists
        assert_eq!(status, 200);
        // Assert both routes agree exactly - Purpose: What was written is what is read
        assert_eq!(through_adapter, through_json);
        // Assert the written text equals the local file once the location text is masked - Purpose: Same result wherever it is written
        assert_eq!(masked(&String::from_utf8(through_json).unwrap(), &format!("{}/case", container.root), &container.root), masked(&std::fs::read_to_string(&local_file).unwrap(), &local_case, &local_root), "written report for {}", export);
    }
    // Take the draft contract location - Purpose: The create-only command writes here
    let draft = format!("{}/drafts/contract.json", container.root);
    // Build the draft arguments - Purpose: Inspect the clean export and write a draft contract
    let draft_arguments = |output: &str, root: &str| -> Vec<String> { ["initialize_contract", "--saved_model", &format!("{}/exports/clean_export", root), "--transform_function", &format!("{}/training/training_clean", root), "--output", output].iter().map(|text| text.to_string()).collect() };
    // Run it locally - Purpose: The reference draft
    let local_draft = scratch.path().join("draft.json");
    // Run the local command - Purpose: Produce the file
    assert_eq!(run_command(&draft_arguments(local_draft.to_str().unwrap(), &local_root), &[]).0, 0);
    // Run it against Google - Purpose: The create-only write
    let (first_code, _, first_error) = run_command(&draft_arguments(&draft, &container.root), &environment);
    // Assert success - Purpose: The object did not exist, so it is created
    assert_eq!(first_code, 0, "{}", first_error);
    // Read the draft through the JSON interface - Purpose: The independent route
    let (draft_status, draft_json) = emulator_support_json_read(&container.name, "drafts/contract.json");
    // Assert the status - Purpose: The object exists
    assert_eq!(draft_status, 200);
    // Assert the draft equals the local draft with locations masked - Purpose: Same result wherever it is written
    assert_eq!(String::from_utf8(draft_json.clone()).unwrap().replace(&container.root, "ROOT"), std::fs::read_to_string(&local_draft).unwrap().replace(&local_root, "ROOT"));
    // Run it again without the overwrite flag - Purpose: The create-only rule must refuse
    let (second_code, _, _) = run_command(&draft_arguments(&draft, &container.root), &environment);
    // Assert the refusal - Purpose: Exit code two and the object untouched
    assert_eq!(second_code, 2);
    // Assert the object is unchanged - Purpose: Refusal left it alone
    assert_eq!(emulator_support_json_read(&container.name, "drafts/contract.json").1, draft_json);
    // Run it with the overwrite flag - Purpose: Replacement is allowed when asked
    let mut overwrite = draft_arguments(&draft, &container.root);
    // Add the flag - Purpose: Ask for replacement
    overwrite.push("--overwrite".to_string());
    // Run it - Purpose: Replace the object
    assert_eq!(run_command(&overwrite, &environment).0, 0);
}
