// Integration test cloud_storage_loopback: runs the real Amazon style client code against a tiny mock web server on this computer's own loopback address - Purpose: Prove the wire translation of heads, ranged reads, and listings without any cloud, any real network, or any real credential
// Compile this file only with the amazon_web_services feature - Purpose: The default build has no cloud adapter to test
#![cfg(feature = "amazon_web_services")]
// Import the adapter pieces - Purpose: Build the adapter around the real client code
use artifact_boundary_map::amazon_web_services_adapter::amazon_web_services_adapter_build_client;
// Import the adapter and factory interfaces - Purpose: Wrap the client
use artifact_boundary_map::cloud_object_adapter::{cloud_object_adapter_new, ObjectClient, ObjectClientFactory};
// Import the error kinds - Purpose: Check error mapping
use artifact_boundary_map::error_model::ErrorKind;
// Import the local adapter - Purpose: The reference
use artifact_boundary_map::local_folder_adapter::LocalFolderAdapter;
// Import the runtime helper - Purpose: Drive the requests
use artifact_boundary_map::object_store_client::object_store_client_runtime;
// Import the storage interface - Purpose: Read through the adapter
use artifact_boundary_map::storage_adapter::{storage_adapter_digest_location, storage_adapter_read_bytes, StorageAdapter};
// Import the location type - Purpose: Implement the factory
use artifact_boundary_map::storage_location::CloudLocation;
// Import the Amazon builder - Purpose: Point the client at the mock with fake settings
use object_store::aws::AmazonS3Builder;
// Import standard types - Purpose: Run the mock server
use std::{collections::BTreeMap, io::{Read, Write}, net::{TcpListener, TcpStream}, path::Path, rc::Rc, sync::{Arc, Mutex}};
// Define the shared object table type - Purpose: Name the mock contents
type Objects = Arc<BTreeMap<String, Vec<u8>>>;
// Define the shared request log type - Purpose: Name the recorded requests
type RequestLog = Arc<Mutex<Vec<String>>>;
// Function reply takes a stream, a status line, extra headers, and a body and writes one response - Purpose: Keep the mock server short
// Define a function called reply - Purpose: Write a response and close
fn reply(stream: &mut TcpStream, status: &str, headers: &str, body: &[u8], head_only: bool) {
    // Write the status and headers - Purpose: Follow the web protocol
    let _ = stream.write_all(format!("HTTP/1.1 {}\r\n{}Connection: close\r\n\r\n", status, headers).as_bytes());
    // Write the body unless this was a head request - Purpose: Heads carry no body
    if !head_only { let _ = stream.write_all(body); }
}
// Function percent_decode takes text and returns it with percent escapes decoded - Purpose: Read the listing prefix
// Define a function called percent_decode - Purpose: Decode a query value
fn percent_decode(text: &str) -> String {
    // Create the output - Purpose: Collect decoded characters
    let mut out = String::new();
    // Take the bytes - Purpose: Walk them
    let bytes = text.as_bytes();
    // Create the index - Purpose: Walk the bytes
    let mut index = 0;
    // Loop block: decode each byte - Purpose: Handle escapes
    while index < bytes.len() {
        // Conditional block: an escape is three bytes - Purpose: Decode it
        if bytes[index] == b'%' && index + 2 < bytes.len() { out.push(u8::from_str_radix(&text[index + 1..index + 3], 16).unwrap_or(b'?') as char); index += 3; } else { out.push(bytes[index] as char); index += 1; }
    }
    // Return the text - Purpose: Hand it to the caller
    out
}
// Function serve_one takes a stream, the objects, and the log and answers one request - Purpose: The whole mock server logic
// Define a function called serve_one - Purpose: Answer one request
fn serve_one(mut stream: TcpStream, objects: Objects, log: RequestLog) {
    // Read the request head - Purpose: Learn what is asked
    let mut buffer = Vec::new();
    // Loop block: read until the blank line - Purpose: Get every header
    while !buffer.windows(4).any(|window| window == b"\r\n\r\n") { let mut chunk = [0u8; 1024]; match stream.read(&mut chunk) { Ok(0) | Err(_) => break, Ok(count) => buffer.extend_from_slice(&chunk[..count]) } }
    // Turn the head into text - Purpose: Parse it
    let text = String::from_utf8_lossy(&buffer).to_string();
    // Take the request line parts - Purpose: Method and target
    let mut first = text.lines().next().unwrap_or("").split_whitespace();
    // Take the method and the target - Purpose: Route the request
    let (method, target) = (first.next().unwrap_or("").to_string(), first.next().unwrap_or("").to_string());
    // Find the range header - Purpose: Serve ranged reads
    let range = text.lines().find_map(|line| line.to_lowercase().strip_prefix("range: bytes=").map(|rest| rest.trim().to_string()));
    // Log the request - Purpose: Let tests check which requests arrived
    log.lock().unwrap().push(format!("{} {} range={}", method, target, range.clone().unwrap_or_default()));
    // Split the target into path and query - Purpose: Tell objects from listings
    let (path, query) = target.split_once('?').map(|(a, b)| (a.to_string(), b.to_string())).unwrap_or((target.clone(), String::new()));
    // Common object headers - Purpose: The fields the client requires
    let common = "Last-Modified: Wed, 21 Oct 2026 07:28:00 GMT\r\nETag: \"mock\"\r\n";
    // Conditional block: a bucket level GET with list-type is a listing - Purpose: Answer listings
    if method == "GET" && query.contains("list-type=2") {
        // Find the prefix - Purpose: Filter the keys
        let prefix = query.split('&').find_map(|pair| pair.strip_prefix("prefix=")).map(percent_decode).unwrap_or_default();
        // Build the content entries - Purpose: One per matching key
        let entries: String = objects.iter().filter(|(key, _)| key.starts_with(&prefix)).map(|(key, bytes)| format!("<Contents><Key>{}</Key><LastModified>2026-01-01T00:00:00.000Z</LastModified><ETag>\"mock\"</ETag><Size>{}</Size></Contents>", key, bytes.len())).collect();
        // Build the document - Purpose: The list response
        let body = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult><Name>bucket</Name><Prefix></Prefix><IsTruncated>false</IsTruncated>{}</ListBucketResult>", entries);
        // Send it - Purpose: Answer
        return reply(&mut stream, "200 OK", &format!("Content-Type: application/xml\r\nContent-Length: {}\r\n", body.len()), body.as_bytes(), false);
    }
    // Take the object key from the path - Purpose: Look it up
    let key = percent_decode(path.trim_start_matches('/').strip_prefix("bucket/").unwrap_or("")).to_string();
    // Conditional block: refuse the denied folder - Purpose: Test the refusal mapping
    if key.starts_with("denied/") { return reply(&mut stream, "403 Forbidden", "Content-Length: 0\r\n", b"", method == "HEAD"); }
    // Find the object - Purpose: Answer or say not found
    let Some(bytes) = objects.get(&key) else { return reply(&mut stream, "404 Not Found", "Content-Length: 0\r\n", b"", method == "HEAD") };
    // Conditional block: a ranged read returns the slice - Purpose: Serve chunks
    if let (Some(range), "GET") = (range, method.as_str()) {
        // Parse the inclusive range - Purpose: Find the slice
        let (start, end) = range.split_once('-').map(|(a, b)| (a.parse::<usize>().unwrap_or(0), b.parse::<usize>().unwrap_or(bytes.len() - 1).min(bytes.len() - 1))).unwrap_or((0, bytes.len() - 1));
        // Send the slice - Purpose: Answer with partial content
        return reply(&mut stream, "206 Partial Content", &format!("{}Content-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n", common, start, end, bytes.len(), end - start + 1), &bytes[start..=end], false);
    }
    // Send the whole object or the head - Purpose: Answer plain requests
    reply(&mut stream, "200 OK", &format!("{}Content-Length: {}\r\n", common, bytes.len()), bytes, method == "HEAD");
}
// Define a structure called MockFactory - Purpose: Point the real Amazon client code at the mock
struct MockFactory {
    // Field port - Purpose: The loopback port of the mock
    port: u16,
    // Field runtime - Purpose: Drive the requests
    runtime: Arc<tokio::runtime::Runtime>,
}
// Implement the factory interface - Purpose: Build the real client with fake settings
impl ObjectClientFactory for MockFactory {
    // Define client_for - Purpose: Build the client against the mock address
    fn client_for(&self, location: &CloudLocation) -> Result<Rc<dyn ObjectClient>, String> {
        // Create the builder with fake settings and the mock endpoint - Purpose: No environment, no real credential
        let builder = AmazonS3Builder::new().with_endpoint(format!("http://127.0.0.1:{}", self.port)).with_allow_http(true).with_region("us-east-1").with_access_key_id("fake_test_key").with_secret_access_key("fake_test_secret");
        // Build the client - Purpose: The code under test
        amazon_web_services_adapter_build_client(builder, &location.container, self.runtime.clone())
    }
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called the_real_client_code_speaks_the_expected_requests_to_a_loopback_mock_and_matches_the_local_answers - Purpose: Check heads, ranged reads, and listings on the wire
fn the_real_client_code_speaks_the_expected_requests_to_a_loopback_mock_and_matches_the_local_answers() {
    // Take the local fixture folder - Purpose: The reference
    let local = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/conformance/exports/clean_export");
    // Build the object table from the local files - Purpose: Same input as the disk
    let mut table = BTreeMap::new();
    // Loop block: load each file - Purpose: Fill the table
    // For each relative path - Purpose: Load it
    for relative in LocalFolderAdapter.list_files(local.to_str().unwrap()).unwrap() { table.insert(format!("exports/clean_export/{}", relative), std::fs::read(local.join(&relative)).unwrap()); }
    // Add a denied object so the refusal path can be tested - Purpose: Test mapping of 403
    table.insert("denied/x".to_string(), b"secret".to_vec());
    // Share the table - Purpose: Give it to the server threads
    let objects: Objects = Arc::new(table);
    // Create the request log - Purpose: Record requests
    let log: RequestLog = Arc::new(Mutex::new(Vec::new()));
    // Bind to the loopback address - Purpose: Only this computer can reach the mock
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    // Take the port - Purpose: Tell the client where the mock is
    let port = listener.local_addr().unwrap().port();
    // Start the server thread - Purpose: Answer requests while the test runs
    let (server_objects, server_log) = (objects.clone(), log.clone());
    // Spawn the accept loop - Purpose: Serve each connection on its own thread
    std::thread::spawn(move || { for stream in listener.incoming().flatten() { let (o, l) = (server_objects.clone(), server_log.clone()); std::thread::spawn(move || serve_one(stream, o, l)); } });
    // Build the adapter around the real client code - Purpose: The code under test
    let adapter = cloud_object_adapter_new(Box::new(MockFactory { port, runtime: object_store_client_runtime().unwrap() }));
    // Name the folder in the Amazon form - Purpose: The location under test
    let folder = "s3://bucket/exports/clean_export";
    // Assert the folder digest equals the local digest - Purpose: Same input, same output over real wire code
    assert_eq!(storage_adapter_digest_location(&adapter, folder).unwrap(), storage_adapter_digest_location(&LocalFolderAdapter, local.to_str().unwrap()).unwrap());
    // Assert the listing equals the local listing - Purpose: Deterministic sorted listing
    assert_eq!(adapter.list_files(folder).unwrap(), LocalFolderAdapter.list_files(local.to_str().unwrap()).unwrap());
    // Assert the bytes equal the disk bytes - Purpose: Byte identical read
    assert_eq!(storage_adapter_read_bytes(&adapter, &format!("{}/saved_model.pb", folder), 1 << 30).unwrap(), std::fs::read(local.join("saved_model.pb")).unwrap());
    // Take the logged requests - Purpose: Check what was asked of the server
    let requests = log.lock().unwrap().clone();
    // Assert a head request for the object arrived - Purpose: The size is learned without a download
    assert!(requests.iter().any(|request| request.starts_with("HEAD /bucket/exports/clean_export/saved_model.pb")), "{:?}", requests);
    // Assert a ranged read arrived - Purpose: Objects are read in ranges
    assert!(requests.iter().any(|request| request.starts_with("GET /bucket/exports/clean_export/saved_model.pb") && request.contains("range=0-")), "{:?}", requests);
    // Assert a missing object maps to the storage error with the words not found - Purpose: Error mapping on the wire
    let missing = adapter.read_size("s3://bucket/exports/none.pb").unwrap_err();
    // Assert the kind and the words - Purpose: Exit code three and a clear reason
    assert_eq!((missing.kind, missing.message.contains("not found")), (ErrorKind::StorageUnreachable, true), "{}", missing.message);
    // Assert a refused object maps to the storage error - Purpose: Error mapping on the wire
    assert_eq!(adapter.read_size("s3://bucket/denied/x").unwrap_err().kind, ErrorKind::StorageUnreachable);
    // Assert the refusal is described as denied - Purpose: The reader learns to check permissions
    assert!(adapter.read_size("s3://bucket/denied/x").unwrap_err().message.contains("denied"));
    // Assert no secret value appears in any error text - Purpose: No secret in errors
    assert!(!adapter.read_size("s3://bucket/denied/x").unwrap_err().message.contains("fake_test_secret"));
}
