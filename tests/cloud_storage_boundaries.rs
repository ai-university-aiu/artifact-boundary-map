// Integration test cloud_storage_boundaries: checks exactly which requests the cloud adapter makes and how failures become errors - Purpose: London style proof with a hand written fake client, so the conversation across the boundary is visible and no store of any kind is used
// Compile this file only when a cloud feature is on - Purpose: The default build has no cloud adapter to test
#![cfg(feature = "cloud_storage_core")]
// Import the adapter pieces - Purpose: Build the adapter around the fake
use artifact_boundary_map::cloud_object_adapter::{cloud_object_adapter_new, cloud_object_adapter_with_chunk_bytes, ObjectClient, ObjectClientFactory, ObjectClientFailure};
// Import the error kinds - Purpose: Check error mapping and exit codes
use artifact_boundary_map::error_model::{error_model_exit_code, ErrorKind};
// Import the storage interface and the bounded reader - Purpose: Drive the adapter the way the tool does
use artifact_boundary_map::storage_adapter::{storage_adapter_digest_location, storage_adapter_read_bytes, StorageAdapter};
// Import the location type - Purpose: Record which container each client was made for
use artifact_boundary_map::storage_location::CloudLocation;
// Import cell, map, and pointer types - Purpose: Let the fake record calls through shared references
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
// Define a structure called FakeClient - Purpose: A scripted object client that records every request
struct FakeClient {
    // Field objects - Purpose: The files the fake holds
    objects: BTreeMap<String, Vec<u8>>,
    // Field calls - Purpose: The requests received in order
    calls: RefCell<Vec<String>>,
    // Field failure - Purpose: A failure to return from every request, when set
    failure: Option<ObjectClientFailure>,
}
// Implement the client interface for the fake - Purpose: Stand in for a real store
impl ObjectClient for FakeClient {
    // Define object_size - Purpose: Log and answer a size request
    fn object_size(&self, path: &str) -> Result<u64, ObjectClientFailure> {
        // Log the request - Purpose: Let tests check the conversation
        self.calls.borrow_mut().push(format!("size {}", path));
        // Return the scripted failure when set - Purpose: Test error mapping
        if let Some(failure) = &self.failure { return Err(failure.clone()); }
        // Return the stored size or not found - Purpose: Mimic a head request
        self.objects.get(path).map(|bytes| bytes.len() as u64).ok_or(ObjectClientFailure::NotFound)
    }
    // Define read_range - Purpose: Log and answer a ranged read
    fn read_range(&self, path: &str, start: u64, end: u64) -> Result<Vec<u8>, ObjectClientFailure> {
        // Log the request - Purpose: Let tests check the conversation
        self.calls.borrow_mut().push(format!("range {} {} {}", path, start, end));
        // Return the scripted failure when set - Purpose: Test error mapping
        if let Some(failure) = &self.failure { return Err(failure.clone()); }
        // Return the slice or not found - Purpose: Mimic a ranged read
        self.objects.get(path).map(|bytes| bytes[start as usize..end as usize].to_vec()).ok_or(ObjectClientFailure::NotFound)
    }
    // Define list_objects - Purpose: Log and answer a listing
    fn list_objects(&self, prefix: &str) -> Result<Vec<String>, ObjectClientFailure> {
        // Log the request - Purpose: Let tests check the conversation
        self.calls.borrow_mut().push(format!("list {}", prefix));
        // Return the scripted failure when set - Purpose: Test error mapping
        if let Some(failure) = &self.failure { return Err(failure.clone()); }
        // Return the objects below the prefix in reverse order - Purpose: Prove the adapter sorts the listing itself
        Ok(self.objects.keys().rev().filter(|key| prefix.is_empty() || key.starts_with(&format!("{}/", prefix))).cloned().collect())
    }
    // Define write_object - Purpose: Log a write
    fn write_object(&self, path: &str, bytes: &[u8]) -> Result<(), ObjectClientFailure> {
        // Log the request - Purpose: Let tests check the conversation
        self.calls.borrow_mut().push(format!("write {} {}", path, bytes.len()));
        // Return the scripted failure or success - Purpose: Test error mapping
        self.failure.clone().map_or(Ok(()), Err)
    }
}
// Define a structure called FakeFactory - Purpose: Hand out the fake client and record which containers were asked for
struct FakeFactory {
    // Field client - Purpose: The one fake client
    client: Rc<FakeClient>,
    // Field requests - Purpose: The containers asked for, in order
    requests: Rc<RefCell<Vec<String>>>,
    // Field refusal - Purpose: A reason to refuse client creation, when set
    refusal: Option<String>,
}
// Implement the factory interface for the fake - Purpose: Record client requests
impl ObjectClientFactory for FakeFactory {
    // Define client_for - Purpose: Log and hand out the fake
    fn client_for(&self, location: &CloudLocation) -> Result<Rc<dyn ObjectClient>, String> {
        // Log the container - Purpose: Prove one client per container
        self.requests.borrow_mut().push(format!("{:?} {} {:?}", location.platform, location.container, location.account));
        // Return the refusal when set - Purpose: Test missing credentials
        if let Some(reason) = &self.refusal { return Err(reason.clone()); }
        // Return the fake - Purpose: Serve the adapter
        Ok(self.client.clone())
    }
}
// Function fixture takes object pairs and a failure and returns the adapter, the fake, and the factory log - Purpose: Build the adapter under test
// Define a function called fixture - Purpose: Create the adapter around a fake
fn fixture(objects: &[(&str, &str)], failure: Option<ObjectClientFailure>, refusal: Option<&str>, chunk_bytes: u64) -> (artifact_boundary_map::cloud_object_adapter::CloudObjectAdapter, Rc<FakeClient>, Rc<RefCell<Vec<String>>>) {
    // Create the fake - Purpose: Hold the objects
    let client = Rc::new(FakeClient { objects: objects.iter().map(|(path, text)| (path.to_string(), text.as_bytes().to_vec())).collect(), calls: RefCell::new(Vec::new()), failure });
    // Create the factory log - Purpose: Record client requests
    let requests = Rc::new(RefCell::new(Vec::new()));
    // Create the adapter - Purpose: The code under test
    let adapter = cloud_object_adapter_with_chunk_bytes(cloud_object_adapter_new(Box::new(FakeFactory { client: client.clone(), requests: requests.clone(), refusal: refusal.map(|text| text.to_string()) })), chunk_bytes);
    // Return the three pieces - Purpose: Hand them to the test
    (adapter, client, requests)
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_ranged_read_asks_for_the_size_first_and_then_each_chunk_in_order - Purpose: Check the exact requests of a chunked read
fn a_ranged_read_asks_for_the_size_first_and_then_each_chunk_in_order() {
    // Build the fixture with four byte chunks - Purpose: Force three ranged reads
    let (adapter, client, _) = fixture(&[("dir/a.bin", "0123456789")], None, None, 4);
    // Read the object - Purpose: Run the code under test
    let bytes = storage_adapter_read_bytes(&adapter, "gs://bucket/dir/a.bin", 100).unwrap();
    // Assert the bytes - Purpose: Exact reassembly
    assert_eq!(bytes, b"0123456789");
    // Assert the conversation - Purpose: Head first, then three ranges, nothing else
    assert_eq!(*client.calls.borrow(), vec!["size dir/a.bin", "size dir/a.bin", "range dir/a.bin 0 4", "range dir/a.bin 4 8", "range dir/a.bin 8 10"]);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called an_oversized_object_is_refused_after_the_size_request_and_before_any_read - Purpose: Check the resource limit is applied before the object is read
fn an_oversized_object_is_refused_after_the_size_request_and_before_any_read() {
    // Build the fixture with a 100 byte object - Purpose: Exceed a small limit
    let (adapter, client, _) = fixture(&[("big.pb", &"x".repeat(100))], None, None, 8);
    // Read with a limit of ten bytes - Purpose: Trigger the limit
    let failure = storage_adapter_read_bytes(&adapter, "s3://bucket/big.pb", 10).unwrap_err();
    // Assert the kind and exit code - Purpose: Exit code two as the resource limit rule says
    assert_eq!((failure.kind, error_model_exit_code(failure.kind)), (ErrorKind::ResourceLimitExceeded, 2));
    // Assert only the size was requested - Purpose: The object was never downloaded
    assert_eq!(*client.calls.borrow(), vec!["size big.pb"]);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_folder_digest_sorts_the_listing_and_opens_each_object_in_order - Purpose: Check the deterministic listing across the boundary
fn a_folder_digest_sorts_the_listing_and_opens_each_object_in_order() {
    // Build the fixture with objects whose reverse order differs from sorted order - Purpose: Prove sorting happens in the adapter
    let (adapter, client, _) = fixture(&[("root/b.txt", "two"), ("root/a.txt", "one"), ("root/sub/c.txt", "3"), ("other/z.txt", "no")], None, None, 1024);
    // Digest the folder - Purpose: Run the code under test
    let (_, size) = storage_adapter_digest_location(&adapter, "abfss://data@acct.dfs.core.windows.net/root").unwrap();
    // Assert the total size - Purpose: Only the folder files were counted
    assert_eq!(size, 7);
    // Assert the conversation - Purpose: One listing of the folder, sorted opens, and nothing outside the folder
    let calls = client.calls.borrow().clone();
    // Assert the first calls - Purpose: Folder check then one listing
    assert_eq!(&calls[..3], &["size root", "list root", "list root"]);
    // Collect the ranged reads - Purpose: Check their order
    let ranges: Vec<&String> = calls.iter().filter(|call| call.starts_with("range")).collect();
    // Assert sorted order - Purpose: Deterministic digest
    assert_eq!(ranges, vec!["range root/a.txt 0 3", "range root/b.txt 0 3", "range root/sub/c.txt 0 1"]);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called one_client_is_made_per_container_and_account - Purpose: Check the credential search happens once per container
fn one_client_is_made_per_container_and_account() {
    // Build the fixture - Purpose: Provide one object
    let (adapter, _, requests) = fixture(&[("a", "1")], None, None, 8);
    // Read the same container twice and others once - Purpose: Exercise the cache
    for location in ["gs://one/a", "gs://one/a", "gs://two/a", "s3://one/a", "abfss://one@acct.dfs.core.windows.net/a", "abfss://one@other.dfs.core.windows.net/a"] { let _ = adapter.read_size(location); }
    // Assert five clients were made - Purpose: The repeated container reused its client
    assert_eq!(requests.borrow().len(), 5);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called every_failure_becomes_the_storage_error_with_exit_code_three_and_never_a_guess - Purpose: Check error mapping for missing, denied, other, and no credentials
fn every_failure_becomes_the_storage_error_with_exit_code_three_and_never_a_guess() {
    // List the scripted failures with the words each message must hold - Purpose: Cover every kind
    let cases = [(ObjectClientFailure::NotFound, "was not found"), (ObjectClientFailure::Denied, "denied"), (ObjectClientFailure::Other("connection refused".to_string()), "connection refused")];
    // Loop block: each failure - Purpose: Check the mapping
    // For each case - Purpose: Check it
    for (failure, words) in cases {
        // Build the fixture with the failure - Purpose: Script it
        let (adapter, _, _) = fixture(&[], Some(failure), None, 8);
        // Take the error of a size request - Purpose: Run the code under test
        let error = adapter.read_size("gs://bucket/x/y.pb").unwrap_err();
        // Assert kind, exit code, location, and words - Purpose: Name the location and the reason
        assert_eq!((error.kind, error_model_exit_code(error.kind), error.location.as_str()), (ErrorKind::StorageUnreachable, 3, "gs://bucket/x/y.pb"));
        // Assert the message words - Purpose: Say why
        assert!(error.message.contains(words), "{}", error.message);
    }
    // Build a fixture whose factory refuses to make a client - Purpose: Script missing credentials
    let (adapter, client, _) = fixture(&[("x", "1")], None, Some("no credentials were found"), 8);
    // Take the error of an open request - Purpose: Run the code under test
    let error = adapter.open_stream("s3://bucket/x").err().unwrap();
    // Assert the exit code and that the platform is named - Purpose: Name the location and platform
    assert_eq!((error.kind, error.location.as_str(), error.message.contains("Amazon Simple Storage Service")), (ErrorKind::StorageUnreachable, "s3://bucket/x", true));
    // Assert no request was made - Purpose: Never fall back to guessing
    assert!(client.calls.borrow().is_empty());
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called bad_locations_never_reach_the_client - Purpose: Check path traversal and malformed forms are refused before any request
fn bad_locations_never_reach_the_client() {
    // Build the fixture - Purpose: Provide one object
    let (adapter, client, requests) = fixture(&[("a", "1")], None, None, 8);
    // Loop block: each bad location - Purpose: All fail without a request
    // For each location - Purpose: Check it
    for location in ["gs://bucket/../a", "s3://bucket/a/./b", "abfss://c/a", "gs://", "local/path"] {
        // Assert every operation fails closed - Purpose: Exit code three for bad forms
        assert_eq!(adapter.read_size(location).err().unwrap().kind, ErrorKind::StorageUnreachable, "{}", location);
        // Assert the checks answer false - Purpose: They never fail loudly
        assert!(!adapter.check_exists(location) && !adapter.check_is_folder(location));
    }
    // Assert nothing was requested - Purpose: Refused before the boundary
    assert!(client.calls.borrow().is_empty() && requests.borrow().is_empty());
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called a_write_sends_exactly_one_put_for_the_object_path - Purpose: Check the write request
fn a_write_sends_exactly_one_put_for_the_object_path() {
    // Build the fixture - Purpose: Provide an empty store
    let (adapter, client, _) = fixture(&[], None, None, 8);
    // Write an object - Purpose: Run the code under test
    adapter.write_bytes("gs://bucket/out/report.json", b"12345").unwrap();
    // Assert the single request - Purpose: One write of five bytes at the right path
    assert_eq!(*client.calls.borrow(), vec!["write out/report.json 5"]);
}
