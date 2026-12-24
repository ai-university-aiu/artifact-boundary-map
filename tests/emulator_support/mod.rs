// Test support emulator_support: starts and stops containers on the free open source storage emulators and builds adapters that point at them - Purpose: Keep every emulator detail out of the test file so the tests read as plain checks
// Import the adapter, client, and factory pieces - Purpose: Build the real adapter around real clients
use artifact_boundary_map::cloud_object_adapter::{cloud_object_adapter_new, cloud_object_adapter_with_chunk_bytes, CloudObjectAdapter, ObjectClient, ObjectClientFactory, ObjectClientFailure};
// Import the location types - Purpose: Choose the platform of each client
use artifact_boundary_map::storage_location::{CloudLocation, CloudPlatform};
// Import the runtime helper - Purpose: Drive the requests
use artifact_boundary_map::object_store_client::object_store_client_runtime;
// Import the store trait and its extension requests - Purpose: Empty a container when a test ends
use object_store::{ObjectStore, ObjectStoreExt};
// Import standard types - Purpose: Share call logs and talk to the emulators over plain sockets
use std::{cell::RefCell, io::{Read, Write}, net::TcpStream, rc::Rc, sync::Arc};
// Create a constant called EMULATOR_SUPPORT_GOOGLE_HOST - Purpose: The address of the Google Cloud Storage look-alike on this computer only
pub const EMULATOR_SUPPORT_GOOGLE_HOST: &str = "127.0.0.1:4443";
// Declare the Google shim module - Purpose: Keep the testbench helpers in their own file
pub mod google_shim;
// Re-export its helpers - Purpose: Tests see one support module
pub use google_shim::*;
// Create a constant called EMULATOR_SUPPORT_AMAZON_HOST - Purpose: The address of the Amazon storage look-alike on this computer only
pub const EMULATOR_SUPPORT_AMAZON_HOST: &str = "127.0.0.1:5001";
// Create a constant called EMULATOR_SUPPORT_AZURE_HOST - Purpose: The address of the Azure Blob look-alike on this computer only
pub const EMULATOR_SUPPORT_AZURE_HOST: &str = "127.0.0.1:10000";
// Create a constant called EMULATOR_SUPPORT_AZURE_ACCOUNT - Purpose: The public development account that Azurite always serves
pub const EMULATOR_SUPPORT_AZURE_ACCOUNT: &str = "devstoreaccount1";
// Create a constant called EMULATOR_SUPPORT_AZURE_KEY - Purpose: The development key that Microsoft publishes in its documentation for the emulator, used only to create and delete test containers
const EMULATOR_SUPPORT_AZURE_KEY: &str = "Eby8vdM02xNOcqFlqUwJPLlmEtlCDXJ1OUzFT50uSRZ6IFsuFq2UVErCz4I6tq/K1SZFPTOtr/KBHBeksoGMGw==";
// Function emulator_support_enabled returns whether the emulator tests were asked for - Purpose: Keep cargo test hermetic unless EMULATOR_TESTS is one
// Define a function called emulator_support_enabled - Purpose: Gate the tests and print a note when skipping
pub fn emulator_support_enabled(test_name: &str) -> bool {
    // Read the switch - Purpose: Only the value one turns the tests on
    let on = std::env::var("EMULATOR_TESTS").map(|value| value == "1").unwrap_or(false);
    // Conditional block: say why the test does nothing - Purpose: A silent skip would look like a pass
    // Check the switch - Purpose: Detect the skip
    if !on {
        // Print the note - Purpose: Tell the reader how to run the test
        println!("SKIPPED {}: set EMULATOR_TESTS=1 to run it against the emulators", test_name);
    }
    // Return the switch - Purpose: Let the caller stop early
    on
}
// Function emulator_support_http takes a host, a method, a path, extra headers, and a body and returns the status and body - Purpose: Create and delete containers with plain requests, since the storage crate cannot
// Define a function called emulator_support_http - Purpose: Send one request to an emulator
pub fn emulator_support_http(host: &str, method: &str, path: &str, headers: &[(String, String)], body: &[u8]) -> (u16, Vec<u8>) {
    // Open the connection - Purpose: Emulators listen on this computer only
    let mut stream = TcpStream::connect(host).unwrap();
    // Build the request head - Purpose: Use the simplest protocol version so answers are never chunked
    let mut head = format!("{} {} HTTP/1.0\r\nHost: {}\r\nContent-Length: {}\r\n", method, path, host, body.len());
    // Loop block: add each extra header - Purpose: Carry the content type and the signature
    // For each header - Purpose: Append it
    for (name, value) in headers {
        // Append the header line - Purpose: Send it
        head.push_str(&format!("{}: {}\r\n", name, value));
    }
    // Send the head and the body - Purpose: Make the request
    stream.write_all(format!("{}\r\n", head).as_bytes()).and_then(|_| stream.write_all(body)).unwrap();
    // Read the whole answer - Purpose: The connection closes after the answer
    let mut answer = Vec::new();
    // Read to the end - Purpose: Collect the bytes
    stream.read_to_end(&mut answer).unwrap();
    // Find the end of the answer head - Purpose: Split head from body
    let split = answer.windows(4).position(|window| window == b"\r\n\r\n").map(|index| index + 4).unwrap_or(answer.len());
    // Take the status number from the first line - Purpose: Report success or failure
    let status = String::from_utf8_lossy(&answer[..split]).split_whitespace().nth(1).and_then(|word| word.parse().ok()).unwrap_or(0);
    // Return the status and the body - Purpose: Hand them to the caller
    (status, answer[split..].to_vec())
}
// Function emulator_support_hmac takes a key and a message and returns the keyed digest - Purpose: Sign Azure requests with the published development key
// Define a function called emulator_support_hmac - Purpose: Compute HMAC with SHA-256
fn emulator_support_hmac(key: &[u8], message: &[u8]) -> Vec<u8> {
    // Import the hash trait here - Purpose: Keep the import next to its only use
    use sha2::{Digest, Sha256};
    // Pad the key to one block - Purpose: Follow the keyed digest definition
    let mut block = [0u8; 64];
    // Copy the key - Purpose: Keys are shorter than a block here
    block[..key.len()].copy_from_slice(key);
    // Build the inner and outer pads - Purpose: Follow the definition
    let (inner_pad, outer_pad): (Vec<u8>, Vec<u8>) = (block.iter().map(|byte| byte ^ 0x36).collect(), block.iter().map(|byte| byte ^ 0x5c).collect());
    // Hash the inner pad and the message - Purpose: First pass
    let inner = Sha256::new().chain_update(&inner_pad).chain_update(message).finalize();
    // Hash the outer pad and the inner digest - Purpose: Second pass
    Sha256::new().chain_update(&outer_pad).chain_update(inner).finalize().to_vec()
}
// Function emulator_support_http_date returns the current time in the form web servers expect - Purpose: Azure signed requests carry a date within fifteen minutes of the server clock
// Define a function called emulator_support_http_date - Purpose: Format the current time
fn emulator_support_http_date() -> String {
    // Count seconds since the epoch - Purpose: The only clock the standard library offers
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    // Split into days and seconds of the day - Purpose: Calendar arithmetic
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // Shift the epoch to the start of a march based year - Purpose: Make leap days fall at the end of the year
    let shifted = days + 719468;
    // Find the era of four hundred years - Purpose: The calendar repeats every era
    let era = shifted.div_euclid(146097);
    // Find the day of the era - Purpose: Position inside the era
    let day_of_era = shifted.rem_euclid(146097);
    // Find the year of the era - Purpose: Account for the century and leap rules
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    // Find the day of the year counted from march - Purpose: Locate the month
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Find the month counted from march - Purpose: Convert to a calendar month
    let month_index = (5 * day_of_year + 2) / 153;
    // Find the day of the month - Purpose: One based day
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    // Convert to the january based month - Purpose: Name the month
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    // Find the year - Purpose: January and february belong to the next march based year
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    // Name the weekday and month - Purpose: The date format uses three letter names
    let weekday = ["Thu", "Fri", "Sat", "Sun", "Mon", "Tue", "Wed"][(days.rem_euclid(7)) as usize];
    // Name the month - Purpose: The date format uses three letter names
    let month_name = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(month - 1) as usize];
    // Return the formatted date - Purpose: Hand it to the signer
    format!("{}, {:02} {} {} {:02}:{:02}:{:02} GMT", weekday, day, month_name, year, rest / 3600, (rest % 3600) / 60, rest % 60)
}
// Function emulator_support_azure_container takes a method and a container and returns the status - Purpose: Create or delete one Azurite container with a shared key signature
// Define a function called emulator_support_azure_container - Purpose: Manage an Azure test container
fn emulator_support_azure_container(method: &str, container: &str) -> u16 {
    // Import the encoder here - Purpose: Keep the import next to its only use
    use base64::{engine::general_purpose::STANDARD, Engine};
    // Take the date - Purpose: Sign and send the same date
    let date = emulator_support_http_date();
    // Build the string to sign - Purpose: Follow the shared key rule with empty standard headers, then the signed headers, then the resource
    let to_sign = format!("{}\n\n\n\n\n\n\n\n\n\n\n\nx-ms-date:{}\nx-ms-version:2021-08-06\n/{}/{}/{}\nrestype:container", method, date, EMULATOR_SUPPORT_AZURE_ACCOUNT, EMULATOR_SUPPORT_AZURE_ACCOUNT, container);
    // Decode the published key and sign - Purpose: Prove the caller may manage the account
    let signature = STANDARD.encode(emulator_support_hmac(&STANDARD.decode(EMULATOR_SUPPORT_AZURE_KEY).unwrap(), to_sign.as_bytes()));
    // Build the headers - Purpose: Carry the date, the version, and the signature
    let headers = vec![("x-ms-date".to_string(), date), ("x-ms-version".to_string(), "2021-08-06".to_string()), ("Authorization".to_string(), format!("SharedKey {}:{}", EMULATOR_SUPPORT_AZURE_ACCOUNT, signature))];
    // Send the request and return its status - Purpose: Let the caller check it
    emulator_support_http(EMULATOR_SUPPORT_AZURE_HOST, method, &format!("/{}/{}?restype=container", EMULATOR_SUPPORT_AZURE_ACCOUNT, container), &headers, b"").0
}
// Function emulator_support_environment takes a platform and returns the standard environment variables that point the real command at its emulator - Purpose: Test the from-environment path of each adapter exactly as a user would
// Define a function called emulator_support_environment - Purpose: List the variables
pub fn emulator_support_environment(platform: CloudPlatform) -> Vec<(String, String)> {
    // Take the chosen Google address - Purpose: The command must reach the same emulator as the test
    let google_host = emulator_support_google_host();
    // Choose the pairs for the platform - Purpose: Each platform has its own standard names
    let pairs: Vec<(&str, &str)> = match platform {
        // Google style emulator host convention - Purpose: The variable the Google client libraries honor
        CloudPlatform::GoogleCloud => vec![("STORAGE_EMULATOR_HOST", google_host.as_str())],
        // Amazon style endpoint, plain http, region, and dummy keys - Purpose: The look-alike accepts any keys
        CloudPlatform::AmazonWebServices => vec![("AWS_ENDPOINT", "http://127.0.0.1:5001"), ("AWS_ALLOW_HTTP", "true"), ("AWS_REGION", "us-east-1"), ("AWS_ACCESS_KEY_ID", "emulator_dummy_key"), ("AWS_SECRET_ACCESS_KEY", "emulator_dummy_secret")],
        // Azure emulator switch - Purpose: The standard switch that selects the development account and its published key
        CloudPlatform::MicrosoftAzure => vec![("AZURE_STORAGE_USE_EMULATOR", "true")],
    };
    // Return owned pairs - Purpose: Hand them to the process runner
    pairs.into_iter().map(|(name, value)| (name.to_string(), value.to_string())).collect()
}
// Function emulator_support_root takes a platform and a container and returns the location root text - Purpose: Write locations in the form of each platform
// Define a function called emulator_support_root - Purpose: Build the root
pub fn emulator_support_root(platform: CloudPlatform, container: &str) -> String {
    // Match block: choose the form - Purpose: Three location forms
    match platform {
        // Google form - Purpose: gs://bucket
        CloudPlatform::GoogleCloud => format!("gs://{}", container),
        // Amazon form - Purpose: s3://bucket
        CloudPlatform::AmazonWebServices => format!("s3://{}", container),
        // Azure form with the development account - Purpose: abfss://container@account.dfs.core.windows.net
        CloudPlatform::MicrosoftAzure => format!("abfss://{}@{}.dfs.core.windows.net", container, EMULATOR_SUPPORT_AZURE_ACCOUNT),
    }
}
// Function emulator_support_client takes a platform, a container, and a runtime and returns the real adapter client pointed at the emulator - Purpose: Run the production build_client code of each adapter against an emulator
// Define a function called emulator_support_client - Purpose: Build one real client
pub fn emulator_support_client(platform: CloudPlatform, container: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Match block: choose the adapter file - Purpose: Each platform builds differently
    match platform {
        // Google adapter with a plain http base address and no signature - Purpose: The look-alike needs no credentials
        #[cfg(feature = "google_cloud")]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        CloudPlatform::GoogleCloud => artifact_boundary_map::google_cloud_adapter::google_cloud_adapter_build_client(artifact_boundary_map::google_cloud_adapter::google_cloud_adapter_apply_emulator_host(object_store::gcp::GoogleCloudStorageBuilder::new(), Some(&emulator_support_google_host())), container, runtime),
        // Amazon adapter with a plain http endpoint, path style, and dummy keys - Purpose: The look-alike accepts any keys
        #[cfg(feature = "amazon_web_services")]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        CloudPlatform::AmazonWebServices => artifact_boundary_map::amazon_web_services_adapter::amazon_web_services_adapter_build_client(object_store::aws::AmazonS3Builder::new().with_endpoint(format!("http://{}", EMULATOR_SUPPORT_AMAZON_HOST)).with_allow_http(true).with_region("us-east-1").with_access_key_id("emulator_dummy_key").with_secret_access_key("emulator_dummy_secret"), container, runtime),
        // Azure adapter in emulator mode with the development account - Purpose: Azurite serves only that account
        #[cfg(feature = "microsoft_azure")]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        CloudPlatform::MicrosoftAzure => artifact_boundary_map::microsoft_azure_adapter::microsoft_azure_adapter_build_client(object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true), container, EMULATOR_SUPPORT_AZURE_ACCOUNT, runtime),
        // A platform this build lacks - Purpose: The test file only asks for built platforms
        #[allow(unreachable_patterns)]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        _ => Err("platform not built".to_string()),
    }
}
// Function emulator_support_container_calls takes a platform, a container, a method, and returns the status - Purpose: Create or delete a bucket or container on the emulator
// Define a function called emulator_support_container_calls - Purpose: Manage one test container
fn emulator_support_container_calls(platform: CloudPlatform, container: &str, create: bool) -> u16 {
    // Match block: each emulator has its own request - Purpose: Three different interfaces
    match (platform, create) {
        // Create a Google bucket - Purpose: The JSON interface
        (CloudPlatform::GoogleCloud, true) => emulator_support_http(&emulator_support_google_host(), "POST", "/storage/v1/b?project=emulator", &[("Content-Type".to_string(), "application/json".to_string())], format!("{{\"name\":\"{}\"}}", container).as_bytes()).0,
        // Delete a Google bucket - Purpose: The JSON interface
        (CloudPlatform::GoogleCloud, false) => emulator_support_http(&emulator_support_google_host(), "DELETE", &format!("/storage/v1/b/{}", container), &[], b"").0,
        // Create an Amazon bucket - Purpose: A put of the bucket name
        (CloudPlatform::AmazonWebServices, true) => emulator_support_http(EMULATOR_SUPPORT_AMAZON_HOST, "PUT", &format!("/{}", container), &[], b"").0,
        // Delete an Amazon bucket - Purpose: A delete of the bucket name
        (CloudPlatform::AmazonWebServices, false) => emulator_support_http(EMULATOR_SUPPORT_AMAZON_HOST, "DELETE", &format!("/{}", container), &[], b"").0,
        // Create or delete an Azure container - Purpose: Signed requests
        (CloudPlatform::MicrosoftAzure, create) => emulator_support_azure_container(if create { "PUT" } else { "DELETE" }, container),
    }
}
// Define a structure called EmulatorContainer - Purpose: One uniquely named bucket or container that is deleted when the value goes away
pub struct EmulatorContainer {
    // Field platform - Purpose: Which emulator holds it
    pub platform: CloudPlatform,
    // Field name - Purpose: The unique container name
    pub name: String,
    // Field root - Purpose: The location root text for this container
    pub root: String,
    // Field runtime - Purpose: Shared request runtime
    pub runtime: Arc<tokio::runtime::Runtime>,
}
// Function emulator_support_container takes a platform and a short label and returns a fresh container - Purpose: Give every test its own empty container with a name that starts with the repository name
// Define a function called emulator_support_container - Purpose: Create the container
pub fn emulator_support_container(platform: CloudPlatform, label: &str) -> EmulatorContainer {
    // Count containers made by this process - Purpose: Two tests never share a name
    static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    // Take the next number - Purpose: Make the name unique
    let number = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    // Build the unique name from lowercase letters, digits, and hyphens - Purpose: Azure and Amazon refuse underscores
    let name = format!("artifact-boundary-map-{}-{}-{}-{}", label, match platform { CloudPlatform::GoogleCloud => "g", CloudPlatform::AmazonWebServices => "a", CloudPlatform::MicrosoftAzure => "z" }, std::process::id(), number);
    // Create the container and check the status - Purpose: A failed creation means the emulator is not usable
    let status = emulator_support_container_calls(platform, &name, true);
    // Assert success - Purpose: Stop with a clear message when an emulator does not answer
    assert!(status == 200 || status == 201, "creating {} on the emulator gave status {}", name, status);
    // Return the container - Purpose: Hand it to the test
    EmulatorContainer { platform, root: emulator_support_root(platform, &name), name, runtime: object_store_client_runtime().unwrap() }
}
// Implement Drop for EmulatorContainer - Purpose: Delete what a test created even when the test fails
impl Drop for EmulatorContainer {
    // Define drop - Purpose: Empty and delete the container
    fn drop(&mut self) {
        // Build a client for the container - Purpose: Reuse the real adapter client for listing
        let Ok(client) = emulator_support_client(self.platform, &self.name, self.runtime.clone()) else { return };
        // Loop block: delete every object through the raw store of the platform - Purpose: Buckets must be empty before deletion
        // For each listed path - Purpose: Delete it
        for path in client.list_objects("").unwrap_or_default() {
            // Delete through the cleanup helper - Purpose: The client trait has no delete
            emulator_support_delete_object(self.platform, &self.name, &path, &self.runtime);
        }
        // Delete the container - Purpose: Leave the emulator as found
        emulator_support_container_calls(self.platform, &self.name, false);
    }
}
// Function emulator_support_delete_object takes a platform, a container, a path, and a runtime - Purpose: Remove one object during cleanup using the storage crate directly
// Define a function called emulator_support_delete_object - Purpose: Delete one object
fn emulator_support_delete_object(platform: CloudPlatform, container: &str, path: &str, runtime: &tokio::runtime::Runtime) {
    // Build the raw store for the platform - Purpose: The storage crate offers deletes
    let store: Option<Arc<dyn ObjectStore>> = match platform {
        // Google: delete through the JSON interface - Purpose: storage-testbench does not implement the XML-style delete that the library sends, and the JSON delete works on both look-alikes
        CloudPlatform::GoogleCloud => {
            // Send the JSON delete - Purpose: Leave nothing behind
            emulator_support_http(&emulator_support_google_host(), "DELETE", &format!("/storage/v1/b/{}/o/{}", container, emulator_support_percent_encode(path)), &[], b"");
            // Stop here - Purpose: No raw store is needed
            return;
        }
        // Amazon store - Purpose: Same settings as the client
        #[cfg(feature = "amazon_web_services")]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        CloudPlatform::AmazonWebServices => object_store::aws::AmazonS3Builder::new().with_endpoint(format!("http://{}", EMULATOR_SUPPORT_AMAZON_HOST)).with_allow_http(true).with_region("us-east-1").with_access_key_id("emulator_dummy_key").with_secret_access_key("emulator_dummy_secret").with_bucket_name(container).build().ok().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
        // Azure store - Purpose: Same settings as the client
        #[cfg(feature = "microsoft_azure")]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        CloudPlatform::MicrosoftAzure => object_store::azure::MicrosoftAzureBuilder::new().with_use_emulator(true).with_account(EMULATOR_SUPPORT_AZURE_ACCOUNT).with_container_name(container).build().ok().map(|store| Arc::new(store) as Arc<dyn ObjectStore>),
        // A platform this build lacks - Purpose: Nothing to clean
        #[allow(unreachable_patterns)]
        // Handle the platform below - Purpose: Give the arm its own line of explanation
        _ => None,
    };
    // Conditional block: delete when a store exists - Purpose: Ignore failures during cleanup
    // Check the store - Purpose: Skip platforms that are not built
    if let Some(store) = store {
        // Delete the object - Purpose: Leave nothing behind
        let _ = runtime.block_on(store.delete(&object_store::path::Path::parse(path).unwrap_or_else(|_| object_store::path::Path::from(path))));
    }
}
// Define a structure called CallSpy - Purpose: A hand written spy around a real client that records which requests were made
pub struct CallSpy {
    // Field inner - Purpose: The real client talking to the emulator
    inner: Rc<dyn ObjectClient>,
    // Field calls - Purpose: The shared log of requests
    calls: Rc<RefCell<Vec<String>>>,
}
// Implement ObjectClient for CallSpy - Purpose: Record then forward every request
impl ObjectClient for CallSpy {
    // Define object_size - Purpose: Record a size request
    fn object_size(&self, path: &str) -> Result<u64, ObjectClientFailure> {
        // Record the call - Purpose: Tests read the log
        self.calls.borrow_mut().push(format!("size {}", path));
        // Forward the call - Purpose: Really talk to the emulator
        self.inner.object_size(path)
    }
    // Define read_range - Purpose: Record a ranged read
    fn read_range(&self, path: &str, start: u64, end: u64) -> Result<Vec<u8>, ObjectClientFailure> {
        // Record the call - Purpose: Tests read the log
        self.calls.borrow_mut().push(format!("range {} {}..{}", path, start, end));
        // Forward the call - Purpose: Really talk to the emulator
        self.inner.read_range(path, start, end)
    }
    // Define list_objects - Purpose: Record a listing
    fn list_objects(&self, prefix: &str) -> Result<Vec<String>, ObjectClientFailure> {
        // Record the call - Purpose: Tests read the log
        self.calls.borrow_mut().push(format!("list {}", prefix));
        // Forward the call - Purpose: Really talk to the emulator
        self.inner.list_objects(prefix)
    }
    // Define write_object - Purpose: Record a write
    fn write_object(&self, path: &str, bytes: &[u8]) -> Result<(), ObjectClientFailure> {
        // Record the call - Purpose: Tests read the log
        self.calls.borrow_mut().push(format!("write {} {} bytes", path, bytes.len()));
        // Forward the call - Purpose: Really talk to the emulator
        self.inner.write_object(path, bytes)
    }
}
// Define a structure called EmulatorFactory - Purpose: Hands the adapter real emulator clients, optionally wrapped in a spy
struct EmulatorFactory {
    // Field runtime - Purpose: Drives the requests
    runtime: Arc<tokio::runtime::Runtime>,
    // Field calls - Purpose: The log shared with the test
    calls: Option<Rc<RefCell<Vec<String>>>>,
}
// Implement the factory interface - Purpose: Serve the adapter
impl ObjectClientFactory for EmulatorFactory {
    // Define client_for - Purpose: Build the real client for the location
    fn client_for(&self, location: &CloudLocation) -> Result<Rc<dyn ObjectClient>, String> {
        // Build the real client - Purpose: Production code against the emulator
        let inner = emulator_support_client(location.platform, &location.container, self.runtime.clone())?;
        // Return the client, wrapped when a log was asked for - Purpose: The spy is optional
        Ok(match &self.calls { Some(calls) => Rc::new(CallSpy { inner, calls: calls.clone() }) as Rc<dyn ObjectClient>, None => inner })
    }
}
// Function emulator_support_adapter takes a chunk size and an optional call log and returns the real cloud adapter over the emulators - Purpose: The adapter under test
// Define a function called emulator_support_adapter - Purpose: Build the adapter
pub fn emulator_support_adapter(chunk_bytes: u64, calls: Option<Rc<RefCell<Vec<String>>>>) -> CloudObjectAdapter {
    // Return the adapter with the chosen chunk size - Purpose: Small chunks force many ranged reads
    cloud_object_adapter_with_chunk_bytes(cloud_object_adapter_new(Box::new(EmulatorFactory { runtime: object_store_client_runtime().unwrap(), calls })), chunk_bytes)
}
// Function emulator_support_percent_encode takes text and returns it percent encoded for a query value - Purpose: Send object names with slashes, spaces, and accents safely
// Define a function called emulator_support_percent_encode - Purpose: Encode every byte that is not unreserved
pub(crate) fn emulator_support_percent_encode(text: &str) -> String {
    // Encode byte by byte - Purpose: Follow the web address rules
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) { (byte as char).to_string() } else { format!("%{:02X}", byte) }).collect()
}
// Function emulator_support_adapter_can_write takes a platform and returns whether the emulator accepts the adapter write request - Purpose: Record the one known emulator limit in one place
// Define a function called emulator_support_adapter_can_write - Purpose: Answer for the platform
pub fn emulator_support_adapter_can_write(platform: CloudPlatform) -> bool {
    // Return false for fake-gcs-server only - Purpose: fake-gcs-server 1.56.1 answers the simple upload request of the storage crate with "invalid uploadType", although the real service accepts it, while storage-testbench accepts the upload
    platform != CloudPlatform::GoogleCloud || emulator_support_google_is_testbench()
}
// Function emulator_support_put takes a container, an adapter, a relative path, and bytes and stores the object - Purpose: Fill a container through the adapter when the emulator allows it and through the emulator's own interface when it does not
// Define a function called emulator_support_put - Purpose: Store one object for a test
pub fn emulator_support_put(container: &EmulatorContainer, adapter: &dyn artifact_boundary_map::storage_adapter::StorageAdapter, relative: &str, bytes: &[u8]) {
    // Conditional block: the adapter write path works - Purpose: Prefer the production code
    // Check the platform - Purpose: Choose the route
    if emulator_support_adapter_can_write(container.platform) {
        // Write through the adapter - Purpose: Exercise the real write request
        adapter.write_bytes(&format!("{}/{}", container.root, relative), bytes).unwrap();
        // Stop here - Purpose: Nothing more to do
        return;
    }
    // Upload through the emulator's JSON interface - Purpose: The only upload route this emulator supports
    let (status, _) = emulator_support_http(&emulator_support_google_host(), "POST", &format!("/upload/storage/v1/b/{}/o?uploadType=media&name={}", container.name, emulator_support_percent_encode(relative)), &[("Content-Type".to_string(), "application/octet-stream".to_string())], bytes);
    // Assert the upload worked - Purpose: A failed seed would blame the wrong code
    assert_eq!(status, 200, "emulator upload of {}", relative);
}
