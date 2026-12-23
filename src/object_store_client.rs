// Module object_store_client: talks to any object store through the open source object_store crate and the tool's own ObjectClient trait - Purpose: Translate between the tool's four requests and a store, using a small current thread runtime so the rest of the tool stays synchronous
// Import the client trait and failure type - Purpose: Implement the tool's own client interface
use crate::cloud_object_adapter::{ObjectClient, ObjectClientFailure};
// Import the stream collector - Purpose: Gather a listing into a list
use futures::TryStreamExt;
// Import the store trait, its extension requests, the path type, and the payload type - Purpose: Call the store
use object_store::{path::Path as ObjectPath, ObjectStore, ObjectStoreExt, PutPayload};
// Import the shared pointer - Purpose: Share one store and one runtime between requests
use std::sync::Arc;
// Import the runtime type - Purpose: Run the store requests to completion one at a time
use tokio::runtime::Runtime;
// Create a constant called OBJECT_STORE_CLIENT_MESSAGE_LIMIT - Purpose: Keep failure descriptions short so no long text can carry a secret into a report
const OBJECT_STORE_CLIENT_MESSAGE_LIMIT: usize = 240;
// Define a structure called ObjectStoreClient - Purpose: One store plus the runtime that drives it
pub struct ObjectStoreClient {
    // Field store - Purpose: The store holding the objects
    store: Arc<dyn ObjectStore>,
    // Field runtime - Purpose: Runs each request to completion
    runtime: Arc<Runtime>,
}
// Function object_store_client_new takes a store and a runtime and returns the client - Purpose: Pair them for the adapter
// Define a function called object_store_client_new - Purpose: Create the client
pub fn object_store_client_new(store: Arc<dyn ObjectStore>, runtime: Arc<Runtime>) -> ObjectStoreClient {
    // Return the client - Purpose: Hand it to the adapter
    ObjectStoreClient { store, runtime }
}
// Function object_store_client_runtime returns a new current thread runtime or a reason - Purpose: Provide the small runtime that drives requests without background threads
// Define a function called object_store_client_runtime - Purpose: Build the runtime
pub fn object_store_client_runtime() -> Result<Arc<Runtime>, String> {
    // Build the runtime and map its failure to text - Purpose: Report problems without a panic
    tokio::runtime::Builder::new_current_thread().enable_all().build().map(Arc::new).map_err(|failure| format!("the request runtime could not start: {}", failure))
}
// Function object_store_client_redact takes failure text and returns a short safe text - Purpose: Never let a signed address query or a long message carry a secret into an error
// Define a function called object_store_client_redact - Purpose: Shorten and clean failure text
pub fn object_store_client_redact(text: &str) -> String {
    // Cut every word at its question mark - Purpose: Signed addresses keep their secrets after the question mark
    let cleaned: Vec<&str> = text.split_whitespace().map(|word| word.split('?').next().unwrap_or("")).collect();
    // Join the words again - Purpose: Rebuild the sentence
    let joined = cleaned.join(" ");
    // Return the text cut to the limit on a character boundary - Purpose: Keep messages short
    joined.chars().take(OBJECT_STORE_CLIENT_MESSAGE_LIMIT).collect()
}
// Function object_store_client_failure takes a store error and returns the tool's failure - Purpose: Map store errors to the three failure kinds
// Define a function called object_store_client_failure - Purpose: Translate one error
fn object_store_client_failure(error: &object_store::Error) -> ObjectClientFailure {
    // Match block: choose the kind by the error variant - Purpose: Missing, denied, or other
    match error {
        // A missing object - Purpose: Report not found
        object_store::Error::NotFound { .. } => ObjectClientFailure::NotFound,
        // A refusal or missing credentials - Purpose: Report denied
        object_store::Error::PermissionDenied { .. } | object_store::Error::Unauthenticated { .. } => ObjectClientFailure::Denied,
        // Anything else - Purpose: Report a short redacted description
        other => ObjectClientFailure::Other(object_store_client_redact(&other.to_string())),
    }
}
// Function object_store_client_path takes path text and returns a store path - Purpose: Convert validated text to the store path type
// Define a function called object_store_client_path - Purpose: Convert one path
fn object_store_client_path(text: &str) -> Result<ObjectPath, ObjectClientFailure> {
    // Parse the text and map failures - Purpose: Never send an invalid path to a store
    ObjectPath::parse(text).map_err(|failure| ObjectClientFailure::Other(object_store_client_redact(&failure.to_string())))
}
// Implement ObjectClient for ObjectStoreClient - Purpose: Serve the adapter from a real or simulated store
impl ObjectClient for ObjectStoreClient {
    // Define object_size - Purpose: Ask for the size with a head request
    fn object_size(&self, path: &str) -> Result<u64, ObjectClientFailure> {
        // Convert the path - Purpose: Validate it
        let location = object_store_client_path(path)?;
        // Run the head request - Purpose: Learn the size without downloading
        self.runtime.block_on(self.store.head(&location)).map(|meta| meta.size).map_err(|error| object_store_client_failure(&error))
    }
    // Define read_range - Purpose: Read part of an object
    fn read_range(&self, path: &str, start: u64, end: u64) -> Result<Vec<u8>, ObjectClientFailure> {
        // Convert the path - Purpose: Validate it
        let location = object_store_client_path(path)?;
        // Run the ranged read - Purpose: Fetch only the chunk
        self.runtime.block_on(self.store.get_range(&location, start..end)).map(|bytes| bytes.to_vec()).map_err(|error| object_store_client_failure(&error))
    }
    // Define list_objects - Purpose: List every object under a folder path
    fn list_objects(&self, prefix: &str) -> Result<Vec<String>, ObjectClientFailure> {
        // Convert the prefix, using none for the container root - Purpose: List the right folder
        let location = if prefix.is_empty() { None } else { Some(object_store_client_path(prefix)?) };
        // Run the listing and collect it - Purpose: Gather every object
        let metas = self.runtime.block_on(async { self.store.list(location.as_ref()).try_collect::<Vec<_>>().await }).map_err(|error| object_store_client_failure(&error))?;
        // Return the full paths as text - Purpose: Hand them to the adapter
        Ok(metas.into_iter().map(|meta| meta.location.to_string()).collect())
    }
    // Define write_object - Purpose: Save bytes as one object
    fn write_object(&self, path: &str, bytes: &[u8]) -> Result<(), ObjectClientFailure> {
        // Convert the path - Purpose: Validate it
        let location = object_store_client_path(path)?;
        // Run the put request - Purpose: Save the object
        self.runtime.block_on(self.store.put(&location, PutPayload::from(bytes.to_vec()))).map(|_| ()).map_err(|error| object_store_client_failure(&error))
    }
}
