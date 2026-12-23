// Integration test cloud_storage_translation: shows that cloud style locations read through a simulated store give the same bytes, digests, and reports as the local path - Purpose: Chicago style proof of the adapter with real collaborators and no cloud, no network, and no credentials
// Compile this file only when a cloud feature is on - Purpose: The default build has no cloud adapter to test
#![cfg(feature = "cloud_storage_core")]
// Import the analysis loader and its request - Purpose: Run the whole analysis through any adapter
use artifact_boundary_map::analysis_loader::{analysis_loader_load, LoaderRequest};
// Import the report builder and its options - Purpose: Turn an analysis into the final report
use artifact_boundary_map::boundary_report::{boundary_report_assemble_report, ReportOptions};
// Import the client interfaces and the adapter - Purpose: Build the adapter over simulated stores
use artifact_boundary_map::cloud_object_adapter::{cloud_object_adapter_new, cloud_object_adapter_with_chunk_bytes, ObjectClient, ObjectClientFactory};
// Import the canonical JSON writer - Purpose: Compare reports byte for byte
use artifact_boundary_map::content_digest::content_digest_canonical_json;
// Import the error kinds - Purpose: Check error mapping
use artifact_boundary_map::error_model::ErrorKind;
// Import the local adapter - Purpose: The reference for every comparison
use artifact_boundary_map::local_folder_adapter::LocalFolderAdapter;
// Import the store client helpers - Purpose: Wrap simulated stores as clients
use artifact_boundary_map::object_store_client::{object_store_client_new, object_store_client_redact, object_store_client_runtime};
// Import the limits - Purpose: Build a loader request
use artifact_boundary_map::resource_limits::resource_limits_default;
// Import the storage interface and helpers - Purpose: Read through the adapters
use artifact_boundary_map::storage_adapter::{storage_adapter_digest_location, storage_adapter_read_bytes, StorageAdapter};
// Import the location types - Purpose: Choose a store by platform
use artifact_boundary_map::storage_location::{CloudLocation, CloudPlatform};
// Import the simulated store and the store trait - Purpose: Hold objects in memory
use object_store::{memory::InMemory, path::Path as ObjectPath, ObjectStoreExt};
// Import path and pointer types - Purpose: Find fixtures and share stores
use std::{path::{Path, PathBuf}, rc::Rc, sync::Arc};
// Define a structure called SimulatedFactory - Purpose: Give each platform its own in memory store holding the same files
struct SimulatedFactory {
    // Field stores - Purpose: One store per platform
    stores: Vec<(CloudPlatform, Arc<InMemory>)>,
    // Field runtime - Purpose: Drive the store requests
    runtime: Arc<tokio::runtime::Runtime>,
}
// Implement the factory interface - Purpose: Hand the adapter a client for the platform store
impl ObjectClientFactory for SimulatedFactory {
    // Define client_for - Purpose: Return the client of the platform store
    fn client_for(&self, location: &CloudLocation) -> Result<Rc<dyn ObjectClient>, String> {
        // Find the store of the platform - Purpose: Each platform has its own
        let store = self.stores.iter().find(|(platform, _)| *platform == location.platform).map(|(_, store)| store.clone()).ok_or_else(|| "no simulated store".to_string())?;
        // Return the client - Purpose: Wrap the store
        Ok(Rc::new(object_store_client_new(store, self.runtime.clone())))
    }
}
// Function fixture_root returns the conformance fixture folder - Purpose: Name the real example files
// Define a function called fixture_root - Purpose: Locate the fixtures
fn fixture_root() -> PathBuf {
    // Return the path - Purpose: Fixtures live in the conformance folder
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance")
}
// Function copy_into_store takes a store, a local folder, and a target prefix and copies every file - Purpose: Make the simulated cloud hold the same bytes as the disk
// Define a function called copy_into_store - Purpose: Upload a folder into a store
fn copy_into_store(store: &InMemory, runtime: &tokio::runtime::Runtime, folder: &Path, prefix: &str) {
    // Take the folder as text - Purpose: Use the local adapter
    let text = folder.to_str().unwrap();
    // Loop block: copy each file - Purpose: Fill the store
    // For each relative path - Purpose: Copy it
    for relative in LocalFolderAdapter.list_files(text).unwrap() {
        // Read the file bytes - Purpose: Get the content
        let bytes = std::fs::read(folder.join(&relative)).unwrap();
        // Put the object - Purpose: Store it under the prefix
        runtime.block_on(store.put(&ObjectPath::parse(format!("{}/{}", prefix, relative)).unwrap(), bytes.into())).unwrap();
    }
}
// Function simulated_adapter takes a chunk size and returns an adapter over three identical stores - Purpose: Build the adapter under test
// Define a function called simulated_adapter - Purpose: Create the simulated adapter
fn simulated_adapter(chunk_bytes: u64) -> artifact_boundary_map::cloud_object_adapter::CloudObjectAdapter {
    // Start a runtime - Purpose: Drive the stores
    let runtime = object_store_client_runtime().unwrap();
    // Create the stores - Purpose: One per platform
    let stores: Vec<(CloudPlatform, Arc<InMemory>)> = [CloudPlatform::GoogleCloud, CloudPlatform::AmazonWebServices, CloudPlatform::MicrosoftAzure].into_iter().map(|platform| (platform, Arc::new(InMemory::new()))).collect();
    // Loop block: fill every store with the same files - Purpose: Same input on every platform
    // For each store - Purpose: Fill it
    for (_, store) in &stores {
        // Copy the cases, exports, and training folders - Purpose: Provide a complete example
        for (folder, prefix) in [("cases/clean_embedded_transform", "case"), ("exports", "exports"), ("training", "training")] { copy_into_store(store, &runtime, &fixture_root().join(folder), prefix); }
    }
    // Return the adapter - Purpose: Hand it to the tests
    cloud_object_adapter_with_chunk_bytes(cloud_object_adapter_new(Box::new(SimulatedFactory { stores, runtime })), chunk_bytes)
}
// Create the three location roots - Purpose: The same tests run on every form
const FORM_ROOTS: [&str; 3] = ["gs://bucket", "s3://bucket", "abfss://container@account.dfs.core.windows.net"];
// Function built_form_roots returns the form roots whose adapter this build has - Purpose: The whole analysis checks each location against the build features, so only built platforms can be used there
// Define a function called built_form_roots - Purpose: Filter the roots by feature
fn built_form_roots() -> Vec<&'static str> {
    // Return the roots paired with their feature flags, keeping the built ones - Purpose: Work with any feature combination
    [(FORM_ROOTS[0], cfg!(feature = "google_cloud")), (FORM_ROOTS[1], cfg!(feature = "amazon_web_services")), (FORM_ROOTS[2], cfg!(feature = "microsoft_azure"))].into_iter().filter(|(_, built)| *built).map(|(root, _)| root).collect()
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called four_location_forms_read_identical_bytes_sizes_listings_and_digests - Purpose: The simulated four location forms acceptance idea
fn four_location_forms_read_identical_bytes_sizes_listings_and_digests() {
    // Build the adapter - Purpose: Use the default chunk size
    let adapter = simulated_adapter(8 * 1024 * 1024);
    // Take the local folder text - Purpose: The reference
    let local_folder = fixture_root().join("exports/clean_export").to_str().unwrap().to_string();
    // Take the local listing, size, bytes, and digest - Purpose: The reference answers
    let local_listing = LocalFolderAdapter.list_files(&local_folder).unwrap();
    // Take the local digest of the folder - Purpose: The reference answer
    let local_digest = storage_adapter_digest_location(&LocalFolderAdapter, &local_folder).unwrap();
    // Take the local bytes of the graph file - Purpose: The reference answer
    let local_bytes = std::fs::read(format!("{}/saved_model.pb", local_folder)).unwrap();
    // Loop block: every cloud form must agree with the local answers - Purpose: Same input, same output, everywhere
    // For each form root - Purpose: Check it
    for root in FORM_ROOTS {
        // Name the folder in this form - Purpose: The location under test
        let folder = format!("{}/exports/clean_export", root);
        // Assert the listing is identical - Purpose: Deterministic sorted listing
        assert_eq!(adapter.list_files(&folder).unwrap(), local_listing, "listing of {}", folder);
        // Assert the folder digest is identical - Purpose: Same digest everywhere
        assert_eq!(storage_adapter_digest_location(&adapter, &folder).unwrap(), local_digest, "digest of {}", folder);
        // Assert a trailing slash gives the same digest - Purpose: Folder forms agree
        assert_eq!(storage_adapter_digest_location(&adapter, &format!("{}/", folder)).unwrap(), local_digest);
        // Read the graph bytes - Purpose: Compare with the local bytes
        let bytes = storage_adapter_read_bytes(&adapter, &format!("{}/saved_model.pb", folder), 1 << 30).unwrap();
        // Assert the bytes are identical - Purpose: Byte identical reads
        assert_eq!(bytes, local_bytes, "bytes of {}", folder);
        // Assert the size is identical - Purpose: Sizes agree
        assert_eq!(adapter.read_size(&format!("{}/saved_model.pb", folder)).unwrap(), local_bytes.len() as u64);
        // Assert folder and file checks - Purpose: Folder logic works on the object model
        assert!(adapter.check_is_folder(&folder) && !adapter.check_is_folder(&format!("{}/saved_model.pb", folder)) && adapter.check_exists(&folder) && !adapter.check_exists(&format!("{}/nothing_here", folder)));
    }
}
// Function analysis_text takes an adapter, the contract location, the two overrides, and the root text and returns the canonical report with the root replaced - Purpose: Compare whole reports across forms
// Define a function called analysis_text - Purpose: Produce a comparable report
fn analysis_text(adapter: &dyn StorageAdapter, contract: &str, root: &str, export: &str, training: &str) -> String {
    // Build the request - Purpose: Read the contract and manifest from the form under test and the artifacts through overrides
    let request = LoaderRequest { contract_location: format!("{}/contract.yaml", contract), manifest_location: format!("{}/manifest.yaml", contract), saved_model_override: Some(format!("{}/exports/{}", root, export)), transform_function_override: Some(format!("{}/training/{}", root, training)), limits: resource_limits_default() };
    // Load the analysis - Purpose: Read every artifact through the adapter
    let analysis = analysis_loader_load(adapter, &request).unwrap();
    // Build the report - Purpose: Judge the boundary
    let report = boundary_report_assemble_report(&analysis, &ReportOptions { strict: false, as_of_seconds: 0, generated_at: "2026-12-23T00:00:00Z".to_string(), maximum_waiver_days: 90, extra_waivers: Vec::new() });
    // Turn the report into a JSON value - Purpose: Remove the one field that fingerprints the location text
    let mut value = serde_json::to_value(&report).unwrap();
    // Remove the report identifier - Purpose: It is a digest of the body including the location text, so it differs by design when only the location differs
    value.as_object_mut().unwrap().remove("report_identifier");
    // Return the canonical text with the root name replaced - Purpose: The only allowed difference is where the files live
    content_digest_canonical_json(&value).replace(root, "ROOT").replace(contract, "CONTRACT")
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called whole_reports_are_identical_for_local_and_every_cloud_form - Purpose: Same input gives byte identical report text on every form once the location prefix is masked
fn whole_reports_are_identical_for_local_and_every_cloud_form() {
    // Build the adapter - Purpose: Use the default chunk size
    let adapter = simulated_adapter(8 * 1024 * 1024);
    // Take the local root text - Purpose: The reference
    let local_root = fixture_root().to_str().unwrap().to_string();
    // Take the local contract folder - Purpose: The reference
    let local_contract = format!("{}/cases/clean_embedded_transform", local_root);
    // Loop block: a clean pair and a faulty pair - Purpose: Prove both passing and failing verdicts agree
    // For each export and training pair - Purpose: Check it
    for (export, training) in [("clean_export", "training_clean"), ("bypass_export", "training_clean")] {
        // Produce the local report - Purpose: The reference
        let reference = analysis_text(&LocalFolderAdapter, &local_contract, &local_root, export, training);
        // Loop block: each cloud form built into this binary - Purpose: Compare with the reference
        // For each form root - Purpose: Check it
        for root in built_form_roots() {
            // Produce the report through the cloud form - Purpose: The answer under test
            let report = analysis_text(&adapter, &format!("{}/case", root), root, export, training);
            // Assert byte equality - Purpose: Same input, same output
            assert_eq!(report, reference, "report for {} on {}", export, root);
        }
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called small_chunks_give_the_same_bytes_as_one_big_read - Purpose: Prove that chunked ranged reads reassemble exactly
fn small_chunks_give_the_same_bytes_as_one_big_read() {
    // Build an adapter with seven byte chunks - Purpose: Force many ranged reads
    let adapter = simulated_adapter(7);
    // Read the graph file through it - Purpose: Chunked read
    let bytes = storage_adapter_read_bytes(&adapter, "gs://bucket/exports/clean_export/saved_model.pb", 1 << 30).unwrap();
    // Assert equality with the disk - Purpose: Exact reassembly
    assert_eq!(bytes, std::fs::read(fixture_root().join("exports/clean_export/saved_model.pb")).unwrap());
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called errors_map_to_the_storage_error_and_name_the_location - Purpose: Check missing, folder, and bad location errors
fn errors_map_to_the_storage_error_and_name_the_location() {
    // Build the adapter - Purpose: Use the default chunk size
    let adapter = simulated_adapter(8 * 1024 * 1024);
    // Loop block: each failing call - Purpose: All map to storage_unreachable with the location named
    // For each failing location - Purpose: Check it
    for location in ["gs://bucket/exports/none.pb", "s3://bucket/missing_folder/", "abfss://container@account.dfs.core.windows.net/a/../b", "gs://bucket"] {
        // Take the error of a size request - Purpose: Every kind of failure ends here
        let failure = adapter.read_size(location).expect_err(location);
        // Assert the kind - Purpose: Exit code three
        assert_eq!(failure.kind, ErrorKind::StorageUnreachable, "{}", location);
        // Assert the location is named - Purpose: Tell the reader which location failed
        assert_eq!(failure.location, location);
    }
    // Assert a listing of a folder without objects fails - Purpose: Cloud folders only exist when they hold objects
    assert_eq!(adapter.list_files("gs://bucket/missing_folder").err().unwrap().kind, ErrorKind::StorageUnreachable);
    // Assert opening a folder as a file fails - Purpose: Never read a folder as a file
    assert_eq!(adapter.open_stream("gs://bucket/exports/clean_export/").err().unwrap().kind, ErrorKind::StorageUnreachable);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called written_bytes_read_back_unchanged_and_folders_cannot_be_written - Purpose: Check the write operation
fn written_bytes_read_back_unchanged_and_folders_cannot_be_written() {
    // Build the adapter - Purpose: Use the default chunk size
    let adapter = simulated_adapter(8 * 1024 * 1024);
    // Write a result file in each form - Purpose: Prove writes
    for root in FORM_ROOTS {
        // Name the output - Purpose: The location to write
        let location = format!("{}/results/report.json", root);
        // Write the bytes - Purpose: Save the result
        adapter.write_bytes(&location, b"{\"verdict\":\"pass\"}\n").unwrap();
        // Read them back - Purpose: Prove the round trip
        assert_eq!(storage_adapter_read_bytes(&adapter, &location, 1000).unwrap(), b"{\"verdict\":\"pass\"}\n");
        // Assert writing to a folder form fails - Purpose: Refuse nonsense
        assert_eq!(adapter.write_bytes(&format!("{}/results/", root), b"x").err().unwrap().kind, ErrorKind::StorageUnreachable);
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called failure_text_is_cut_at_question_marks_and_kept_short - Purpose: No signed address query or long text may reach a message
fn failure_text_is_cut_at_question_marks_and_kept_short() {
    // Redact a signed address - Purpose: The secret after the question mark must vanish
    let cleaned = object_store_client_redact("request to https://host/bucket/key?X-Signature=SECRET123&sig=abc failed");
    // Assert the secret is gone - Purpose: No secret in errors
    assert_eq!(cleaned, "request to https://host/bucket/key failed");
    // Assert long text is shortened - Purpose: Keep messages short
    assert!(object_store_client_redact(&"word ".repeat(500)).chars().count() <= 240);
}
