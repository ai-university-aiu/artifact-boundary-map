// Module storage_adapter: the stable interface to storage - Purpose: Hide which platform holds a location so the core never sees a platform
// Import the stream and text digest functions - Purpose: Digest files and folders one way
use crate::content_digest::{content_digest_of_stream, content_digest_of_text};
// Import the error helpers - Purpose: Report failures in the shared form
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the local folder adapter - Purpose: Serve plain paths with no cloud account
use crate::local_folder_adapter::LocalFolderAdapter;
// Import the Read trait - Purpose: Read streams in pieces
use std::io::Read;
// Define a trait called StorageAdapter - Purpose: Offer the five storage operations every platform must provide
pub trait StorageAdapter {
    // Method open_stream - Purpose: Open a file as a stream so large files are never held in memory
    fn open_stream(&self, location: &str) -> Outcome<Box<dyn Read>>;
    // Method list_files - Purpose: List every file under a folder as sorted relative paths
    fn list_files(&self, location: &str) -> Outcome<Vec<String>>;
    // Method read_size - Purpose: Report the size of a file in bytes before reading it
    fn read_size(&self, location: &str) -> Outcome<u64>;
    // Method check_exists - Purpose: Tell whether a location is present without failing
    fn check_exists(&self, location: &str) -> bool;
    // Method check_is_folder - Purpose: Tell a folder from a file so digests are made the right way
    fn check_is_folder(&self, location: &str) -> bool;
}
// Function storage_adapter_choose_adapter takes a location and returns the adapter for it - Purpose: Pick the platform from the start of the location text
// Define a function called storage_adapter_choose_adapter - Purpose: Choose among gs://, s3://, abfss://, and local paths
pub fn storage_adapter_choose_adapter(location: &str) -> Outcome<Box<dyn StorageAdapter>> {
    // Loop block: for each cloud prefix and platform name, check whether the location starts with it - Purpose: Recognize the three cloud forms required by the Portability Commandment
    // For each prefix and platform pair - Purpose: Name the platform in the message
    for (prefix, platform) in [("gs://", "Google Cloud Storage"), ("s3://", "Amazon Simple Storage Service"), ("abfss://", "Azure Blob Storage")] {
        // Conditional block: if the location starts with the prefix, report that no adapter is built - Purpose: Never pretend to read a cloud location
        // Check the prefix - Purpose: Detect a cloud location
        if location.starts_with(prefix) {
            // Return a storage_unreachable error - Purpose: Fail closed, never pass on an unread location
            return Err(error_model_new(ErrorKind::StorageUnreachable, &format!("The location uses the {} form for {}, and the adapter for it is not built into version 0.1.0.", prefix, platform), location, "Copy the artifact to a local folder and use a local path."));
        }
    }
    // Conditional block: if the location holds a scheme separator it is some other scheme - Purpose: Refuse unknown schemes rather than guess
    // Check for the scheme separator - Purpose: Detect unsupported schemes
    if location.contains("://") {
        // Return an unsupported_format error - Purpose: Tell the reader which forms exist
        return Err(error_model_new(ErrorKind::UnsupportedFormat, "The location uses a scheme that this tool does not know.", location, "Use a local path, gs://, s3://, or abfss://."));
    }
    // Return the local folder adapter - Purpose: Plain paths work with no cloud account
    Ok(Box::new(LocalFolderAdapter))
}
// Function storage_adapter_resolve takes the location of a document and a location written inside it and returns the location to read - Purpose: Let documents name neighbours with relative paths
// Define a function called storage_adapter_resolve - Purpose: Resolve relative locations against the document folder
pub fn storage_adapter_resolve(document_location: &str, written_location: &str) -> String {
    // Conditional block: absolute paths and scheme locations stand as written - Purpose: Never alter a complete location
    // Check for a complete location - Purpose: Detect locations that need no resolving
    if written_location.starts_with('/') || written_location.contains("://") {
        // Return the location unchanged - Purpose: Keep complete locations exact
        return written_location.to_string();
    }
    // Find the folder of the document, or keep the location when the document sits in the current folder - Purpose: Give readable paths
    let Some(index) = document_location.rfind('/') else { return written_location.to_string() };
    // Return the folder joined with the written location - Purpose: Resolve against the document folder
    format!("{}/{}", &document_location[..index], written_location)
}
// Function storage_adapter_read_bytes takes an adapter, a location, and a byte limit and returns the whole file - Purpose: Read small documents and graph files with a size guard
// Define a function called storage_adapter_read_bytes - Purpose: Read a bounded file into memory
pub fn storage_adapter_read_bytes(adapter: &dyn StorageAdapter, location: &str, maximum_bytes: u64) -> Outcome<Vec<u8>> {
    // Ask the adapter for the size - Purpose: Check the limit before reading
    let size = adapter.read_size(location)?;
    // Conditional block: if the size is above the limit, refuse - Purpose: Stop oversized hostile files
    // Compare the size with the limit - Purpose: Enforce the bounded resources requirement
    if size > maximum_bytes {
        // Return a resource_limit_exceeded error - Purpose: Never load a file above the limit
        return Err(error_model_new(ErrorKind::ResourceLimitExceeded, &format!("The file is {} bytes, which is larger than the limit of {} bytes.", size, maximum_bytes), location, "Raise --maximum_graph_bytes only if you trust this file."));
    }
    // Open the stream - Purpose: Read the bytes
    let stream = adapter.open_stream(location)?;
    // Create an empty byte list - Purpose: Collect the file contents
    let mut bytes: Vec<u8> = Vec::new();
    // Read the stream to the end - Purpose: Fill the byte list or report a storage error
    stream.take(maximum_bytes + 1).read_to_end(&mut bytes).map_err(|failure| error_model_new(ErrorKind::StorageUnreachable, &format!("The file could not be read: {}.", failure), location, "Check that the file can be read.") )?;
    // Return the bytes - Purpose: Hand the content to the caller
    Ok(bytes)
}
// Function storage_adapter_digest_location takes an adapter and a location and returns its digest and total size - Purpose: Make the byte digest of a file or a whole folder
// Define a function called storage_adapter_digest_location - Purpose: Digest files and folders in one way
pub fn storage_adapter_digest_location(adapter: &dyn StorageAdapter, location: &str) -> Outcome<(String, u64)> {
    // Conditional block: a single file is streamed straight through the hasher - Purpose: Hash large weight files in pieces
    // Check that the location is a file - Purpose: Choose the file path of the code
    if !adapter.check_is_folder(location) {
        // Return the streamed digest and size - Purpose: Keep memory small
        return content_digest_of_stream(&mut adapter.open_stream(location)?, location);
    }
    // Create an empty text called lines - Purpose: Collect one line per file for the folder digest
    let mut lines = String::new();
    // Create a number called total with initial value zero - Purpose: Add up the sizes of all files
    let mut total: u64 = 0;
    // Loop block: for each relative file path in sorted order, digest the file - Purpose: Make the folder digest independent of listing order
    // For each relative path - Purpose: Visit every file under the folder
    for relative in adapter.list_files(location)? {
        // Join the folder and the relative path - Purpose: Name the file to open
        let file_location = format!("{}/{}", location.trim_end_matches('/'), relative);
        // Stream the file through the hasher - Purpose: Obtain its digest and size
        let (file_digest, size) = content_digest_of_stream(&mut adapter.open_stream(&file_location)?, &file_location)?;
        // Add a line with the path and the file digest - Purpose: Bind each digest to its path
        lines.push_str(&format!("{}\0{}\n", relative, file_digest));
        // Add the size to total - Purpose: Report the folder size
        total += size;
    }
    // Return the digest of the lines and the total - Purpose: One digest for the whole folder
    Ok((content_digest_of_text(&lines), total))
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the storage adapter test group
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import RefCell - Purpose: Let the fake record calls through a shared reference
    use std::cell::RefCell;
    // Import BTreeMap - Purpose: Hold the fake's in-memory files in order
    use std::collections::BTreeMap;
    // Define a fake adapter holding files and a call log - Purpose: London style mock of the storage boundary
    struct FakeAdapter { files: BTreeMap<String, Vec<u8>>, calls: RefCell<Vec<String>> }
    // Implement StorageAdapter for the fake - Purpose: Stand in for a platform
    impl StorageAdapter for FakeAdapter {
        // Define open_stream for the fake - Purpose: Serve bytes and log the call
        fn open_stream(&self, location: &str) -> Outcome<Box<dyn Read>> {
            // Record the call - Purpose: Let the test check the conversation
            self.calls.borrow_mut().push(format!("open {}", location));
            // Return the stored bytes as a stream - Purpose: Mimic a platform stream
            Ok(Box::new(std::io::Cursor::new(self.files.get(location).cloned().unwrap_or_default())))
        }
        // Define list_files for the fake - Purpose: List stored files under the folder
        fn list_files(&self, location: &str) -> Outcome<Vec<String>> {
            // Record the call - Purpose: Let the test check the conversation
            self.calls.borrow_mut().push(format!("list {}", location));
            // Return the relative names - Purpose: Mimic a folder listing
            Ok(self.files.keys().filter_map(|key| key.strip_prefix(&format!("{}/", location)).map(|rest| rest.to_string())).collect())
        }
        // Define read_size for the fake - Purpose: Report stored sizes
        fn read_size(&self, location: &str) -> Outcome<u64> {
            // Return the stored length - Purpose: Mimic a platform size query
            Ok(self.files.get(location).map(|bytes| bytes.len() as u64).unwrap_or(0))
        }
        // Define check_exists for the fake - Purpose: Report presence
        fn check_exists(&self, location: &str) -> bool {
            // Return whether the file is stored - Purpose: Mimic a platform check
            self.files.contains_key(location)
        }
        // Define check_is_folder for the fake - Purpose: Tell folders from files
        fn check_is_folder(&self, location: &str) -> bool {
            // Treat anything that is not a stored file as a folder - Purpose: Keep the fake simple
            !self.files.contains_key(location)
        }
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called folder_digest_lists_once_and_opens_each_file_in_order - Purpose: Check the conversation with the adapter
    fn folder_digest_lists_once_and_opens_each_file_in_order() {
        // Create the stored files - Purpose: Provide a small folder
        let mut files = BTreeMap::new();
        // Store the second file - Purpose: Provide content
        files.insert("root/b.txt".to_string(), b"two".to_vec());
        // Store the first file - Purpose: Provide content
        files.insert("root/a.txt".to_string(), b"one".to_vec());
        // Create the fake - Purpose: Observe the calls
        let adapter = FakeAdapter { files, calls: RefCell::new(Vec::new()) };
        // Digest the folder - Purpose: Run the code under test
        let (_digest, size) = storage_adapter_digest_location(&adapter, "root").unwrap();
        // Assert the total size - Purpose: Check the sum
        assert_eq!(size, 6);
        // Assert one listing then ordered opens - Purpose: Check the calls made
        assert_eq!(*adapter.calls.borrow(), vec!["list root", "open root/a.txt", "open root/b.txt"]);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called oversized_file_is_refused_before_reading - Purpose: Check the bounded resources rule through the boundary
    fn oversized_file_is_refused_before_reading() {
        // Create the stored files - Purpose: Provide one big file
        let mut files = BTreeMap::new();
        // Store 100 bytes - Purpose: Exceed a small limit
        files.insert("big.pb".to_string(), vec![0u8; 100]);
        // Create the fake - Purpose: Observe the calls
        let adapter = FakeAdapter { files, calls: RefCell::new(Vec::new()) };
        // Read with a limit of ten bytes - Purpose: Trigger the limit
        let failure = storage_adapter_read_bytes(&adapter, "big.pb", 10).unwrap_err();
        // Assert the kind - Purpose: Check the error code
        assert_eq!(failure.kind, ErrorKind::ResourceLimitExceeded);
        // Assert nothing was opened - Purpose: Prove the file was refused before reading
        assert!(adapter.calls.borrow().is_empty());
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called chooser_accepts_all_four_location_forms - Purpose: Check the storage location requirement
    fn chooser_accepts_all_four_location_forms() {
        // Assert a local path is accepted - Purpose: The open source path comes first
        assert!(storage_adapter_choose_adapter("some/local/path").is_ok());
        // For each cloud form - Purpose: Check every form is recognized
        for location in ["gs://bucket/a", "s3://bucket/a", "abfss://container@account/a"] {
            // Choose the adapter and take the error - Purpose: The cloud adapters are not built
            let failure = storage_adapter_choose_adapter(location).err().unwrap();
            // Assert the honest error kind - Purpose: Never pass on an unread location
            assert_eq!(failure.kind, ErrorKind::StorageUnreachable);
        }
        // Assert unknown schemes are unsupported - Purpose: Refuse to guess
        assert_eq!(storage_adapter_choose_adapter("ftp://x").err().unwrap().kind, ErrorKind::UnsupportedFormat);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called relative_locations_resolve_against_the_document_folder - Purpose: Check location resolution
    fn relative_locations_resolve_against_the_document_folder() {
        // Assert a relative path is joined - Purpose: Documents may name neighbours
        assert_eq!(storage_adapter_resolve("cases/one/contract.yaml", "../exports/clean"), "cases/one/../exports/clean");
        // Assert a scheme location is unchanged - Purpose: Never alter complete locations
        assert_eq!(storage_adapter_resolve("a/b.yaml", "gs://bucket/x"), "gs://bucket/x");
        // Assert a bare document name keeps the location - Purpose: Handle documents in the current folder
        assert_eq!(storage_adapter_resolve("contract.yaml", "model"), "model");
    }
}
