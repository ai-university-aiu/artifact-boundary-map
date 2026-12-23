// Module cloud_object_adapter: serves gs://, s3://, and abfss:// locations through the storage interface - Purpose: Keep every cloud rule about sizes, listings, chunks, and error mapping in one place that knows no vendor
// Import the error helpers - Purpose: Report failures in the shared form with exit code three
use crate::error_model::{error_model_new, BoundaryError, ErrorKind, Outcome};
// Import the storage interface - Purpose: Implement it for cloud locations
use crate::storage_adapter::StorageAdapter;
// Import the location parser and the parsed type - Purpose: Split every location into platform, container, and path
use crate::storage_location::{storage_location_parse, storage_location_platform_name, CloudLocation};
// Import the cell for interior mutability - Purpose: Cache clients behind a shared reference
use std::cell::RefCell;
// Import the ordered map - Purpose: Cache one client per container in a stable order
use std::collections::BTreeMap;
// Import the Read trait and error types - Purpose: Return streams that read objects in pieces
use std::io::{Error as InputOutputError, ErrorKind as InputOutputErrorKind, Read};
// Import the shared pointer - Purpose: Let one client serve many calls
use std::rc::Rc;
// Create a constant called CLOUD_OBJECT_ADAPTER_CHUNK_BYTES - Purpose: Read objects eight megabytes at a time so large weight files are never held whole in memory
pub const CLOUD_OBJECT_ADAPTER_CHUNK_BYTES: u64 = 8 * 1024 * 1024;
// Derive debug printing, cloning, and equality - Purpose: Let tests compare failures
#[derive(Debug, Clone, PartialEq, Eq)]
// Define an enumeration called ObjectClientFailure - Purpose: Name the three ways an object request can fail without revealing vendor details
pub enum ObjectClientFailure {
    // Variant NotFound - Purpose: The object or bucket does not exist
    NotFound,
    // Variant Denied - Purpose: The credentials were refused or are missing
    Denied,
    // Variant Other - Purpose: Any other failure, with a short redacted description
    Other(String),
}
// Define a trait called ObjectClient - Purpose: The four requests the adapter needs from one container, so a hand written fake can replace the real client in tests
pub trait ObjectClient {
    // Method object_size - Purpose: Ask for the size of an object without reading it, so limits apply first
    fn object_size(&self, path: &str) -> Result<u64, ObjectClientFailure>;
    // Method read_range - Purpose: Read the bytes from start up to end of one object
    fn read_range(&self, path: &str, start: u64, end: u64) -> Result<Vec<u8>, ObjectClientFailure>;
    // Method list_objects - Purpose: List the full paths of every object under a folder path, empty for the container root
    fn list_objects(&self, prefix: &str) -> Result<Vec<String>, ObjectClientFailure>;
    // Method write_object - Purpose: Save the bytes of a result file as one object
    fn write_object(&self, path: &str, bytes: &[u8]) -> Result<(), ObjectClientFailure>;
}
// Define a trait called ObjectClientFactory - Purpose: Create the client for a container using the platform standard credential search
pub trait ObjectClientFactory {
    // Method client_for - Purpose: Return a client for the location container or a short reason it cannot be made
    fn client_for(&self, location: &CloudLocation) -> Result<Rc<dyn ObjectClient>, String>;
}
// Define a structure called CloudObjectAdapter - Purpose: The storage adapter for every cloud platform
pub struct CloudObjectAdapter {
    // Field factory - Purpose: Makes one client per container
    factory: Box<dyn ObjectClientFactory>,
    // Field clients - Purpose: Remember clients so credentials are searched once per container
    clients: RefCell<BTreeMap<String, Rc<dyn ObjectClient>>>,
    // Field chunk_bytes - Purpose: The size of each ranged read
    chunk_bytes: u64,
}
// Function cloud_object_adapter_new takes a factory and returns the adapter - Purpose: Build the adapter with the default chunk size
// Define a function called cloud_object_adapter_new - Purpose: Create the adapter
pub fn cloud_object_adapter_new(factory: Box<dyn ObjectClientFactory>) -> CloudObjectAdapter {
    // Return the adapter with an empty client cache - Purpose: Clients are made on first use
    CloudObjectAdapter { factory, clients: RefCell::new(BTreeMap::new()), chunk_bytes: CLOUD_OBJECT_ADAPTER_CHUNK_BYTES }
}
// Function cloud_object_adapter_with_chunk_bytes takes an adapter and a chunk size and returns the adapter - Purpose: Let tests prove multi chunk reads with tiny objects
// Define a function called cloud_object_adapter_with_chunk_bytes - Purpose: Change the chunk size
pub fn cloud_object_adapter_with_chunk_bytes(mut adapter: CloudObjectAdapter, chunk_bytes: u64) -> CloudObjectAdapter {
    // Set the chunk size, never below one byte - Purpose: A zero chunk would never finish
    adapter.chunk_bytes = chunk_bytes.max(1);
    // Return the adapter - Purpose: Hand it back to the caller
    adapter
}
// Function cloud_object_adapter_describe takes a failure and returns plain words - Purpose: Give one wording for every failure
// Define a function called cloud_object_adapter_describe - Purpose: Describe a failure
fn cloud_object_adapter_describe(failure: &ObjectClientFailure) -> String {
    // Match block: choose the words for the failure - Purpose: Never include anything secret
    match failure {
        // Describe a missing object - Purpose: Plain words
        ObjectClientFailure::NotFound => "the object was not found".to_string(),
        // Describe a refusal - Purpose: Plain words
        ObjectClientFailure::Denied => "access was denied or no credentials were found".to_string(),
        // Describe any other failure with its short redacted text - Purpose: Help the reader diagnose
        ObjectClientFailure::Other(text) => text.clone(),
    }
}
// Function cloud_object_adapter_failure takes a failure and a location and returns the shared error - Purpose: Map every failure to the storage error with exit code three
// Define a function called cloud_object_adapter_failure - Purpose: Build the error
fn cloud_object_adapter_failure(failure: &ObjectClientFailure, location: &str) -> BoundaryError {
    // Choose the hint - Purpose: Tell the reader what to try
    let hint = match failure {
        // Hint for a missing object - Purpose: Spelling and existence
        ObjectClientFailure::NotFound => "Check the spelling of the location and that the object exists.",
        // Hint for a refusal - Purpose: Credentials and permissions
        ObjectClientFailure::Denied => "Check that the standard credential environment variables, credential files, or attached service identity are set and may read this location.",
        // Hint for anything else - Purpose: Network and location
        ObjectClientFailure::Other(_) => "Check the network connection, the credentials, and the location.",
    };
    // Return the storage_unreachable error - Purpose: Never fall back to guessing
    error_model_new(ErrorKind::StorageUnreachable, &format!("The cloud location could not be read because {}.", cloud_object_adapter_describe(failure)), location, hint)
}
// Define a structure called RangedStream - Purpose: Read one object in chunks as a stream
struct RangedStream {
    // Field client - Purpose: Fetches each chunk
    client: Rc<dyn ObjectClient>,
    // Field path - Purpose: The object to read
    path: String,
    // Field size - Purpose: The total size found before reading
    size: u64,
    // Field offset - Purpose: How far the next chunk starts
    offset: u64,
    // Field chunk_bytes - Purpose: The size of each ranged read
    chunk_bytes: u64,
    // Field buffer - Purpose: The chunk being served
    buffer: Vec<u8>,
    // Field position - Purpose: How much of the buffer was served
    position: usize,
}
// Implement Read for RangedStream - Purpose: Let digests and readers pull bytes in pieces
impl Read for RangedStream {
    // Define read - Purpose: Fill the caller buffer, fetching the next chunk when the current one is used up
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        // Conditional block: the chunk is used up so fetch the next one - Purpose: Keep at most one chunk in memory
        // Check the buffer - Purpose: Detect a used up chunk
        if self.position >= self.buffer.len() {
            // Conditional block: the whole object was served - Purpose: Signal the end of the stream
            // Check the offset - Purpose: Detect the end
            if self.offset >= self.size {
                // Return zero bytes - Purpose: End of stream
                return Ok(0);
            }
            // Compute the end of the next chunk - Purpose: Never ask beyond the object
            let end = (self.offset + self.chunk_bytes).min(self.size);
            // Fetch the chunk - Purpose: Read the next range
            self.buffer = self.client.read_range(&self.path, self.offset, end).map_err(|failure| InputOutputError::other(cloud_object_adapter_describe(&failure)))?;
            // Conditional block: an empty answer for a non empty range is an error - Purpose: Never loop forever
            // Check the length - Purpose: Detect a short answer
            if self.buffer.is_empty() {
                // Return an end of file error - Purpose: The object ended early
                return Err(InputOutputError::new(InputOutputErrorKind::UnexpectedEof, "the object ended before its reported size"));
            }
            // Move the offset past the chunk - Purpose: Fetch the following chunk next time
            self.offset += self.buffer.len() as u64;
            // Restart the position - Purpose: Serve from the start of the new chunk
            self.position = 0;
        }
        // Count how many bytes to copy - Purpose: Fit the caller buffer
        let count = output.len().min(self.buffer.len() - self.position);
        // Copy the bytes - Purpose: Serve the caller
        output[..count].copy_from_slice(&self.buffer[self.position..self.position + count]);
        // Advance the position - Purpose: Remember what was served
        self.position += count;
        // Return the count - Purpose: Report the bytes served
        Ok(count)
    }
}
// Implement the helpers of CloudObjectAdapter - Purpose: Share the parsing and client lookup between operations
impl CloudObjectAdapter {
    // Define a method called prepare - Purpose: Parse a location and find or create the client for its container
    fn prepare(&self, location: &str) -> Outcome<(CloudLocation, Rc<dyn ObjectClient>)> {
        // Parse the location - Purpose: Refuse malformed and local text
        let parsed = match storage_location_parse(location) {
            // Take the cloud location - Purpose: The expected case
            Ok(Some(cloud)) => cloud,
            // Refuse a local path given to the cloud adapter - Purpose: Never guess
            Ok(None) => return Err(error_model_new(ErrorKind::StorageUnreachable, "The location is not a cloud location.", location, "Write gs://bucket/path, s3://bucket/path, or abfss://container@account.dfs.core.windows.net/path.")),
            // Refuse a malformed location - Purpose: Name the reason
            Err(reason) => return Err(error_model_new(ErrorKind::StorageUnreachable, &format!("The location is not a valid cloud location because {}.", reason), location, "Write gs://bucket/path, s3://bucket/path, or abfss://container@account.dfs.core.windows.net/path.")),
        };
        // Build the cache key - Purpose: One client per platform, account, and container
        let key = format!("{:?}/{}/{}", parsed.platform, parsed.account.clone().unwrap_or_default(), parsed.container);
        // Conditional block: reuse a cached client - Purpose: Search for credentials once
        // Check the cache - Purpose: Find an existing client
        if let Some(client) = self.clients.borrow().get(&key) {
            // Return the cached client - Purpose: Skip creation
            return Ok((parsed.clone(), client.clone()));
        }
        // Create the client - Purpose: Use the platform standard credential search
        let client = self.factory.client_for(&parsed).map_err(|reason| error_model_new(ErrorKind::StorageUnreachable, &format!("The {} client could not be created because {}.", storage_location_platform_name(parsed.platform), reason), location, "Check that the standard credential environment variables, credential files, or attached service identity are available."))?;
        // Remember the client - Purpose: Reuse it for later calls
        self.clients.borrow_mut().insert(key, client.clone());
        // Return the location and the client - Purpose: Hand them to the operation
        Ok((parsed, client))
    }
}
// Implement StorageAdapter for CloudObjectAdapter - Purpose: Serve cloud locations through the one storage interface
impl StorageAdapter for CloudObjectAdapter {
    // Define open_stream - Purpose: Open an object as a chunked stream after learning its size
    fn open_stream(&self, location: &str) -> Outcome<Box<dyn Read>> {
        // Prepare the client - Purpose: Parse and connect
        let (parsed, client) = self.prepare(location)?;
        // Conditional block: a container or folder is not an object - Purpose: Refuse to read a folder as a file
        // Check the path - Purpose: Detect a folder
        if parsed.path.is_empty() || parsed.folder_marked {
            // Return the error - Purpose: Name the problem
            return Err(error_model_new(ErrorKind::StorageUnreachable, "The cloud location names a folder, not a file.", location, "Write the full path of the object."));
        }
        // Ask for the size first - Purpose: Report a missing object before any read
        let size = client.object_size(&parsed.path).map_err(|failure| cloud_object_adapter_failure(&failure, location))?;
        // Return the chunked stream - Purpose: Never hold the whole object in memory
        Ok(Box::new(RangedStream { client, path: parsed.path, size, offset: 0, chunk_bytes: self.chunk_bytes, buffer: Vec::new(), position: 0 }))
    }
    // Define list_files - Purpose: List every object under a folder as sorted relative paths
    fn list_files(&self, location: &str) -> Outcome<Vec<String>> {
        // Prepare the client - Purpose: Parse and connect
        let (parsed, client) = self.prepare(location)?;
        // Ask for the objects - Purpose: Get the full paths
        let found = client.list_objects(&parsed.path).map_err(|failure| cloud_object_adapter_failure(&failure, location))?;
        // Build the folder prefix - Purpose: Strip it to make relative paths
        let prefix = if parsed.path.is_empty() { String::new() } else { format!("{}/", parsed.path) };
        // Make the relative paths, sorted and without repeats - Purpose: Give a deterministic listing on every platform
        let mut relative: Vec<String> = found.iter().filter_map(|full| full.strip_prefix(prefix.as_str()).map(|rest| rest.to_string())).filter(|rest| !rest.is_empty()).collect();
        // Sort the paths - Purpose: Make the order identical to the local adapter
        relative.sort();
        // Remove repeats - Purpose: Never list a file twice
        relative.dedup();
        // Conditional block: no objects means no such folder - Purpose: Cloud folders do not exist without objects
        // Check the list - Purpose: Detect an empty result
        if relative.is_empty() {
            // Return the error - Purpose: Fail closed instead of guessing an empty folder
            return Err(cloud_object_adapter_failure(&ObjectClientFailure::NotFound, location));
        }
        // Return the listing - Purpose: Hand the paths to the caller
        Ok(relative)
    }
    // Define read_size - Purpose: Report the size of an object before reading it
    fn read_size(&self, location: &str) -> Outcome<u64> {
        // Prepare the client - Purpose: Parse and connect
        let (parsed, client) = self.prepare(location)?;
        // Ask for the size - Purpose: One head request and no download
        client.object_size(&parsed.path).map_err(|failure| cloud_object_adapter_failure(&failure, location))
    }
    // Define check_exists - Purpose: Tell whether an object or a folder is present
    fn check_exists(&self, location: &str) -> bool {
        // Prepare the client, treating failures as absent - Purpose: The check never fails
        let Ok((parsed, client)) = self.prepare(location) else { return false };
        // Conditional block: an object of that name exists - Purpose: Answer with one head request
        // Check the size request - Purpose: Detect an object
        if !parsed.path.is_empty() && !parsed.folder_marked && client.object_size(&parsed.path).is_ok() {
            // Return true - Purpose: The object exists
            return true;
        }
        // Return whether any object lies under the path - Purpose: Folders exist when they hold objects
        client.list_objects(&parsed.path).map(|found| !found.is_empty()).unwrap_or(false)
    }
    // Define check_is_folder - Purpose: Tell a folder from a file
    fn check_is_folder(&self, location: &str) -> bool {
        // Prepare the client, treating failures as not a folder - Purpose: The check never fails
        let Ok((parsed, client)) = self.prepare(location) else { return false };
        // Conditional block: an object of that name means a file - Purpose: A file is never a folder
        // Check the size request - Purpose: Detect an object
        if !parsed.path.is_empty() && !parsed.folder_marked && client.object_size(&parsed.path).is_ok() {
            // Return false - Purpose: It is a file
            return false;
        }
        // Return whether any object lies under the path - Purpose: Folders are the paths that hold objects
        client.list_objects(&parsed.path).map(|found| !found.is_empty()).unwrap_or(false)
    }
    // Define write_bytes - Purpose: Save a result file as one object
    fn write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Prepare the client - Purpose: Parse and connect
        let (parsed, client) = self.prepare(location)?;
        // Conditional block: a folder cannot be written as a file - Purpose: Refuse nonsense targets
        // Check the path - Purpose: Detect a folder
        if parsed.path.is_empty() || parsed.folder_marked {
            // Return the error - Purpose: Name the problem
            return Err(error_model_new(ErrorKind::StorageUnreachable, "The output location names a folder, not a file.", location, "Write the full path of the output object."));
        }
        // Save the object - Purpose: Write the result
        client.write_object(&parsed.path, bytes).map_err(|failure| cloud_object_adapter_failure(&failure, location))
    }
}
