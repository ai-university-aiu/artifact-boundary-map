// Test support google_shim: chooses between the two free open source Google look-alikes and puts a small header and list translating shim in front of storage-testbench - Purpose: Keep the testbench details out of the general support module
// Import the sibling helpers - Purpose: Send plain requests, encode names, and name the fake-gcs-server address
use super::{emulator_support_http, emulator_support_percent_encode, EMULATOR_SUPPORT_GOOGLE_HOST};
// Import standard types - Purpose: Share the choice per thread and talk over plain sockets
use std::{cell::RefCell, io::{Read, Write}, net::TcpStream};
// Create a constant called EMULATOR_SUPPORT_TESTBENCH_DEFAULT_HOST - Purpose: The default address of Google's own storage-testbench on this computer only, which accepts the XML-style upload that the adapter sends
pub const EMULATOR_SUPPORT_TESTBENCH_DEFAULT_HOST: &str = "127.0.0.1:9000";
// Declare a per-thread setting - Purpose: Each Google test names the emulator it talks to, and tests on other threads are never affected
thread_local! {
    // Create a cell called GOOGLE_HOST_CHOICE - Purpose: Hold the address of the Google look-alike chosen by the running test
    static GOOGLE_HOST_CHOICE: RefCell<String> = RefCell::new(EMULATOR_SUPPORT_GOOGLE_HOST.to_string());
}
// Declare a second per-thread setting - Purpose: Remember whether the running Google test talks to storage-testbench through the header shim
thread_local! {
    // Create a cell called GOOGLE_IS_TESTBENCH - Purpose: True when the chosen Google address is the shim in front of storage-testbench
    static GOOGLE_IS_TESTBENCH: RefCell<bool> = const { RefCell::new(false) };
}
// Function emulator_support_shim_read_request takes a client connection and returns the request head text and the request bytes - Purpose: Read exactly one request, head and declared body
// Define a function called emulator_support_shim_read_request - Purpose: Read one request
fn emulator_support_shim_read_request(client: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    // Read the request head and any body already received - Purpose: Find where the head ends
    let mut received: Vec<u8> = Vec::new();
    // Make a small buffer - Purpose: Read in pieces
    let mut buffer = [0u8; 65536];
    // Create the length that must be complete - Purpose: The head first, then the body once the head tells its length
    let mut needed = usize::MAX;
    // Create the end of the head - Purpose: Filled in once the blank line appears
    let mut head_end = 0;
    // Loop block: read until the whole request arrived - Purpose: Requests arrive in pieces
    // Repeat until enough bytes were read - Purpose: Complete request
    while received.len() < needed {
        // Conditional block: learn the lengths once the blank line appears - Purpose: The head tells how long the body is
        // Check for the blank line - Purpose: Detect the end of the head
        if let (usize::MAX, Some(position)) = (needed, received.windows(4).position(|window| window == b"\r\n\r\n")) {
            // Record the end of the head - Purpose: Split head from body
            head_end = position + 4;
            // Read the declared body length - Purpose: Know how many body bytes follow
            let length: usize = String::from_utf8_lossy(&received[..head_end]).lines().find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").and_then(|value| value.trim().parse().ok())).unwrap_or(0);
            // Record the total needed - Purpose: Stop reading at the end of the body
            needed = head_end + length;
            // Continue so the loop condition is checked again - Purpose: The body may already be complete
            continue;
        }
        // Read more - Purpose: Fill the buffer
        let count = client.read(&mut buffer).unwrap_or(0);
        // Conditional block: a closed connection ends the relay - Purpose: Nothing to forward
        // Check for the end - Purpose: Detect a closed connection
        if count == 0 {
            // Give up quietly - Purpose: The client went away
            return None;
        }
        // Keep the bytes - Purpose: Accumulate the request
        received.extend_from_slice(&buffer[..count]);
    }
    // Return the head text and the bytes cut to the request - Purpose: Hand them to the relay
    Some((String::from_utf8_lossy(&received[..head_end]).to_string(), received[..needed].to_vec()))
}
// Function emulator_support_shim_exchange takes the testbench address, the head text, and the request bytes and returns the answer bytes - Purpose: Relay one request with a close header so the answer ends with the stream
// Define a function called emulator_support_shim_exchange - Purpose: Talk to the testbench
fn emulator_support_shim_exchange(upstream_host: &str, head_text: &str, request: &[u8]) -> Option<Vec<u8>> {
    // Rewrite the head so the upstream closes after answering - Purpose: Read the answer until the end of the stream
    let mut forwarded: Vec<u8> = head_text.lines().filter(|line| !line.to_ascii_lowercase().starts_with("connection:") && !line.is_empty()).map(|line| format!("{}\r\n", line)).collect::<String>().into_bytes();
    // Add the close header and the blank line - Purpose: Finish the head
    forwarded.extend_from_slice(b"Connection: close\r\n\r\n");
    // Add the body - Purpose: Forward it unchanged
    forwarded.extend_from_slice(&request[head_text.len()..]);
    // Connect to the testbench - Purpose: Relay the request
    let mut upstream = TcpStream::connect(upstream_host).ok()?;
    // Create the answer buffer - Purpose: The testbench closes the connection after answering
    let mut answer = Vec::new();
    // Do the exchange - Purpose: Failures show to the client as a closed connection
    upstream.write_all(&forwarded).ok()?;
    // Read the whole answer - Purpose: Collect the bytes
    upstream.read_to_end(&mut answer).ok()?;
    // Return the answer - Purpose: Hand it to the header step
    Some(answer)
}
// Function emulator_support_shim_complete takes the answer bytes and returns them with the headers the real service always sends - Purpose: Add ETag and Last-Modified to successful answers that lack them
// Define a function called emulator_support_shim_complete - Purpose: Add the missing headers
fn emulator_support_shim_complete(answer: &[u8]) -> Option<Vec<u8>> {
    // Find the end of the answer head - Purpose: Add headers there
    let split = answer.windows(4).position(|window| window == b"\r\n\r\n").map(|index| index + 4)?;
    // Collect the head lines without the connection header and the blank lines - Purpose: Rebuild the head
    let mut lines: Vec<String> = String::from_utf8_lossy(&answer[..split]).lines().filter(|line| !line.is_empty() && !line.to_ascii_lowercase().starts_with("connection:")).map(|line| line.to_string()).collect();
    // Read a header value by name - Purpose: Derive the missing headers from present ones
    let header = |name: &str| -> Option<String> { lines.iter().find_map(|line| line.to_ascii_lowercase().strip_prefix(&format!("{}:", name)).map(|_| line[name.len() + 1..].trim().to_string())) };
    // Decide whether the answer is a success - Purpose: Only successful answers need the headers
    let succeeded = lines.first().map(|line| line.split_whitespace().nth(1).map(|code| code.starts_with('2')).unwrap_or(false)).unwrap_or(false);
    // Take the values to derive from - Purpose: The generation identifies the stored version and the date stands in for the modification time
    let (generation, date, has_etag, has_modified) = (header("x-goog-generation"), header("date"), header("etag").is_some(), header("last-modified").is_some());
    // Conditional block: add the entity tag when absent - Purpose: The real service always sends one, and an upload answer here names no generation
    // Check the case - Purpose: Detect the omission
    if !has_etag && succeeded {
        // Add the header - Purpose: A quoted tag derived from the generation, or a fixed tag
        lines.push(format!("ETag: \"{}\"", generation.unwrap_or_else(|| "shim".to_string())));
    }
    // Conditional block: add the modification time when absent - Purpose: The real service always sends one
    // Check the case - Purpose: Detect the omission
    if !has_modified && succeeded {
        // Add the header - Purpose: Use the date of the answer
        lines.push(format!("Last-Modified: {}", date.unwrap_or_else(|| "Thu, 01 Jan 2026 00:00:00 GMT".to_string())));
    }
    // Add the close header - Purpose: One request per connection
    lines.push("Connection: close".to_string());
    // Return the rebuilt head and the unchanged body - Purpose: Answer the client
    Some([format!("{}\r\n\r\n", lines.join("\r\n")).into_bytes(), answer[split..].to_vec()].concat())
}
// Function emulator_support_shim_forward takes one client connection and the testbench address and relays one request and its answer, adding what the testbench omits - Purpose: Let the adapter read, write, and list on storage-testbench, which omits ETag and Last-Modified headers and the XML-style list that the real service always provides
// Define a function called emulator_support_shim_forward - Purpose: Relay one request
fn emulator_support_shim_forward(mut client: TcpStream, upstream_host: &str) {
    // Read the request - Purpose: Head text and bytes
    let Some((head_text, request)) = emulator_support_shim_read_request(&mut client) else { return };
    // Take the request line - Purpose: Detect the list request
    let request_line = head_text.lines().next().unwrap_or("").to_string();
    // Conditional block: an XML-style list request is translated - Purpose: storage-testbench answers it with 404, and the adapter lists through it
    // Check the request line - Purpose: Detect the list request
    if request_line.starts_with("GET /") && request_line.contains("list-type=2") {
        // Answer it from the JSON list - Purpose: The adapter gets a standard answer
        emulator_support_shim_list(&mut client, upstream_host, &request_line);
        // Stop here - Purpose: Nothing to forward
        return;
    }
    // Relay the request and complete the answer - Purpose: Add the missing headers
    if let Some(answer) = emulator_support_shim_exchange(upstream_host, &head_text, &request).and_then(|answer| emulator_support_shim_complete(&answer)) {
        // Send the answer - Purpose: Reply to the client
        let _ = client.write_all(&answer);
    }
}
// Function emulator_support_shim_list takes a client, the testbench address, and a list request line and answers with an XML-style listing built from the JSON listing - Purpose: Let the adapter list objects on storage-testbench, which does not implement the XML-style list
// Define a function called emulator_support_shim_list - Purpose: Translate one list request
fn emulator_support_shim_list(client: &mut TcpStream, upstream_host: &str, request_line: &str) {
    // Take the target part of the request line - Purpose: Split the path from the query
    let target = request_line.split_whitespace().nth(1).unwrap_or("/");
    // Split the bucket path from the query - Purpose: Reuse the query values
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // Take the bucket segment as written - Purpose: It is already percent encoded
    let bucket = path.trim_start_matches('/');
    // Translate the query names - Purpose: The JSON interface uses different parameter names
    let translated: Vec<String> = query.split('&').filter_map(|pair| pair.split_once('=')).filter_map(|(name, value)| match name { "prefix" => Some(format!("prefix={}", value)), "delimiter" => Some(format!("delimiter={}", value)), "continuation-token" => Some(format!("pageToken={}", value)), "max-keys" => Some(format!("maxResults={}", value)), _ => None }).collect();
    // Ask the JSON interface - Purpose: The one list route the testbench supports
    let (status, body) = emulator_support_http(upstream_host, "GET", &format!("/storage/v1/b/{}/o?{}", bucket, translated.join("&")), &[], b"");
    // Conditional block: pass failures through - Purpose: A missing bucket stays a not found answer
    // Check the status - Purpose: Detect failure
    if status != 200 {
        // Send the failure status - Purpose: The adapter maps it to its own error
        let _ = client.write_all(format!("HTTP/1.1 {} Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", status).as_bytes());
        // Stop here - Purpose: Nothing more to say
        return;
    }
    // Parse the JSON listing - Purpose: Read the objects and prefixes
    let value: serde_json::Value = serde_json::from_slice(&body).unwrap_or(serde_json::Value::Null);
    // Escape text for XML - Purpose: Names may contain ampersands and angle brackets
    let escape = |text: &str| text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    // Start the XML document - Purpose: The list answer format
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?><ListBucketResult>");
    // Loop block: one entry per object - Purpose: Name, size, time, and tag
    // For each object - Purpose: Add its entry
    for item in value.get("items").and_then(|items| items.as_array()).cloned().unwrap_or_default() {
        // Add the entry - Purpose: The fields the library requires
        xml.push_str(&format!("<Contents><Key>{}</Key><Size>{}</Size><LastModified>{}</LastModified><ETag>\"{}\"</ETag></Contents>", escape(item["name"].as_str().unwrap_or("")), item["size"].as_str().unwrap_or("0"), item["updated"].as_str().unwrap_or("2026-01-01T00:00:00Z"), item["etag"].as_str().unwrap_or("shim")));
    }
    // Loop block: one entry per folder prefix - Purpose: Delimited listings
    // For each prefix - Purpose: Add its entry
    for prefix in value.get("prefixes").and_then(|items| items.as_array()).cloned().unwrap_or_default() {
        // Add the entry - Purpose: The folder name
        xml.push_str(&format!("<CommonPrefixes><Prefix>{}</Prefix></CommonPrefixes>", escape(prefix.as_str().unwrap_or(""))));
    }
    // Add the next page token when present - Purpose: Paging continues
    if let Some(token) = value.get("nextPageToken").and_then(|token| token.as_str()) {
        // Add the token - Purpose: The library asks for the next page with it
        xml.push_str(&format!("<NextContinuationToken>{}</NextContinuationToken>", escape(token)));
    }
    // Close the document - Purpose: Well formed XML
    xml.push_str("</ListBucketResult>");
    // Send the answer - Purpose: Reply to the client
    let _ = client.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}", xml.len(), xml).as_bytes());
}
// Function emulator_support_shim_start binds a free local port, serves it in the background, and returns its address - Purpose: Start the shim
// Define a function called emulator_support_shim_start - Purpose: Start one shim
fn emulator_support_shim_start() -> String {
    // Bind to a free local port - Purpose: Never listen beyond this computer
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    // Take the address text - Purpose: Hand it to the adapter
    let address = listener.local_addr().unwrap().to_string();
    // Take the testbench address now - Purpose: The thread must not read the environment later
    let upstream = emulator_support_testbench_host();
    // Serve in the background - Purpose: The tests continue
    std::thread::spawn(move || {
        // Loop block: accept connections for ever - Purpose: Serve every request of the process
        // For each connection - Purpose: Relay it on its own thread
        for connection in listener.incoming().flatten() {
            // Copy the upstream address - Purpose: Move it into the thread
            let target = upstream.clone();
            // Relay on a thread - Purpose: Requests are independent
            std::thread::spawn(move || emulator_support_shim_forward(connection, &target));
        }
    });
    // Return the address - Purpose: Cache it
    address
}
// Function emulator_support_shim_address starts the shim once per process and returns its address - Purpose: Give the adapter an address that adds the missing headers in front of storage-testbench
// Define a function called emulator_support_shim_address - Purpose: Start or find the shim
pub fn emulator_support_shim_address() -> String {
    // Remember the address for the whole process - Purpose: One shim serves every test
    static ADDRESS: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    // Start it on first use and return a copy - Purpose: One shim per process
    ADDRESS.get_or_init(emulator_support_shim_start).clone()
}
// Function emulator_support_choose_testbench points the running test at storage-testbench through the shim - Purpose: The one place that knows the testbench needs the shim
// Define a function called emulator_support_choose_testbench - Purpose: Choose the testbench
pub fn emulator_support_choose_testbench() {
    // Choose the shim address - Purpose: Every request goes through it
    emulator_support_choose_google_host(&emulator_support_shim_address());
    // Remember the testbench was chosen - Purpose: Enable the write checks
    GOOGLE_IS_TESTBENCH.with(|flag| *flag.borrow_mut() = true);
}
// Function emulator_support_choose_fake_gcs points the running test at fake-gcs-server - Purpose: Make the other choice explicit too
// Define a function called emulator_support_choose_fake_gcs - Purpose: Choose fake-gcs-server
pub fn emulator_support_choose_fake_gcs() {
    // Choose the address - Purpose: Direct requests
    emulator_support_choose_google_host(EMULATOR_SUPPORT_GOOGLE_HOST);
    // Remember it is not the testbench - Purpose: Keep the old write limit note
    GOOGLE_IS_TESTBENCH.with(|flag| *flag.borrow_mut() = false);
}
// Function emulator_support_google_host returns the address of the Google look-alike chosen by the running test - Purpose: Let every helper follow the choice without passing it around
// Define a function called emulator_support_google_host - Purpose: Read the choice
pub fn emulator_support_google_host() -> String {
    // Return a copy of the choice - Purpose: Hand it to the caller
    GOOGLE_HOST_CHOICE.with(|choice| choice.borrow().clone())
}
// Function emulator_support_choose_google_host takes an address and records it for the running test - Purpose: Pick fake-gcs-server or storage-testbench explicitly
// Define a function called emulator_support_choose_google_host - Purpose: Write the choice
fn emulator_support_choose_google_host(host: &str) {
    // Store the address - Purpose: Later helpers read it
    GOOGLE_HOST_CHOICE.with(|choice| *choice.borrow_mut() = host.to_string());
}
// Function emulator_support_testbench_host returns the address of storage-testbench - Purpose: Honor the documented variable GOOGLE_TESTBENCH_HOST and default to the local address
// Define a function called emulator_support_testbench_host - Purpose: Find the address
pub fn emulator_support_testbench_host() -> String {
    // Read the variable and ignore a blank value - Purpose: A blank means the default
    std::env::var("GOOGLE_TESTBENCH_HOST").ok().filter(|text| !text.trim().is_empty()).unwrap_or_else(|| EMULATOR_SUPPORT_TESTBENCH_DEFAULT_HOST.to_string())
}
// Function emulator_support_testbench_answers returns whether storage-testbench answers - Purpose: Skip the testbench cases with a printed note when it is not running
// Define a function called emulator_support_testbench_answers - Purpose: Probe the address
pub fn emulator_support_testbench_answers() -> bool {
    // Try to connect with a short timeout - Purpose: A closed port must not hang the test
    let host = emulator_support_testbench_host();
    // Resolve the address text - Purpose: The connect call needs a socket address
    let Some(address) = std::net::ToSocketAddrs::to_socket_addrs(&host.as_str()).ok().and_then(|mut found| found.next()) else { return false };
    // Connect and report - Purpose: True when something listens
    TcpStream::connect_timeout(&address, std::time::Duration::from_secs(2)).is_ok()
}
// Function emulator_support_google_is_testbench returns whether the running test talks to storage-testbench - Purpose: The two Google look-alikes differ in what they accept
// Define a function called emulator_support_google_is_testbench - Purpose: Compare the choice with the testbench address
pub fn emulator_support_google_is_testbench() -> bool {
    // Read the flag - Purpose: True only for the testbench
    GOOGLE_IS_TESTBENCH.with(|flag| *flag.borrow())
}
// Function emulator_support_json_read takes a container and an object name and returns the stored bytes read through the JSON interface - Purpose: Read back what the adapter wrote by a route that does not use the adapter
// Define a function called emulator_support_json_read - Purpose: Fetch the media of one object
pub fn emulator_support_json_read(container: &str, name: &str) -> (u16, Vec<u8>) {
    // Send the request - Purpose: GET with alt media returns the raw bytes
    emulator_support_http(&emulator_support_google_host(), "GET", &format!("/storage/v1/b/{}/o/{}?alt=media", container, emulator_support_percent_encode(name)), &[], b"")
}
