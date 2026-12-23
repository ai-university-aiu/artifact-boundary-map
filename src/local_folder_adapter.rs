// Module local_folder_adapter: reads plain local paths - Purpose: Give the open source path complete storage with no cloud account
// Import the error helpers - Purpose: Report failures in the shared form
use crate::error_model::{error_model_new, BoundaryError, ErrorKind, Outcome};
// Import the storage interface - Purpose: Implement it for local folders
use crate::storage_adapter::StorageAdapter;
// Import the file system module - Purpose: Read files and folders
use std::fs;
// Import the Read trait - Purpose: Return streams
use std::io::Read;
// Import the Path type - Purpose: Walk folders safely
use std::path::Path;
// Define a structure called LocalFolderAdapter - Purpose: The adapter for plain paths
pub struct LocalFolderAdapter;
// Function local_folder_adapter_unreachable takes a location and a reason and returns an error - Purpose: Report every local failure in one wording
// Define a function called local_folder_adapter_unreachable - Purpose: Build the shared storage error
fn local_folder_adapter_unreachable(location: &str, reason: &str) -> BoundaryError {
    // Return a storage_unreachable error - Purpose: Local failures use the same kind as cloud failures
    error_model_new(ErrorKind::StorageUnreachable, &format!("The location could not be read: {}.", reason), location, "Check that the path exists and that this program may read it.")
}
// Function local_folder_adapter_collect takes a folder, a prefix, and a list and adds every file path below - Purpose: Walk a folder in sorted order without following links
// Define a function called local_folder_adapter_collect - Purpose: Recurse through subfolders
fn local_folder_adapter_collect(folder: &Path, prefix: &str, found: &mut Vec<String>, location: &str) -> Outcome<()> {
    // Read the folder entries - Purpose: Get the children to visit
    let mut entries: Vec<_> = fs::read_dir(folder).map_err(|failure| local_folder_adapter_unreachable(location, &failure.to_string()))?.filter_map(|entry| entry.ok()).collect();
    // Sort the entries by name - Purpose: Make listings identical on every machine
    entries.sort_by_key(|entry| entry.file_name());
    // Loop block: for each entry, add files and recurse into folders - Purpose: Visit the whole tree
    // For each entry - Purpose: Visit every child
    for entry in entries {
        // Take the entry name as text - Purpose: Build the relative path
        let name = entry.file_name().to_string_lossy().to_string();
        // Read the entry kind without following links - Purpose: Never follow a link out of the folder
        let kind = entry.file_type().map_err(|failure| local_folder_adapter_unreachable(location, &failure.to_string()))?;
        // Build the relative path with slashes - Purpose: Use one separator on every platform
        let relative = if prefix.is_empty() { name.clone() } else { format!("{}/{}", prefix, name) };
        // Conditional block: files are listed, folders are entered, links are skipped - Purpose: Keep the walk inside the folder
        // Check for a plain file - Purpose: List it
        if kind.is_file() {
            // Add the relative path - Purpose: Include the file in the listing
            found.push(relative);
        // Check for a folder - Purpose: Enter it
        } else if kind.is_dir() {
            // Recurse into the folder - Purpose: List its files too
            local_folder_adapter_collect(&entry.path(), &relative, found, location)?;
        }
    }
    // Return success - Purpose: Signal the walk finished
    Ok(())
}
// Implement StorageAdapter for LocalFolderAdapter - Purpose: Serve local paths
impl StorageAdapter for LocalFolderAdapter {
    // Define open_stream - Purpose: Open a local file as a stream
    fn open_stream(&self, location: &str) -> Outcome<Box<dyn Read>> {
        // Open the file - Purpose: Fail with the shared error when absent
        let file = fs::File::open(location).map_err(|failure| local_folder_adapter_unreachable(location, &failure.to_string()))?;
        // Return the file as a stream - Purpose: Let callers read in pieces
        Ok(Box::new(file))
    }
    // Define list_files - Purpose: List files under a local folder
    fn list_files(&self, location: &str) -> Outcome<Vec<String>> {
        // Create an empty list - Purpose: Collect the paths
        let mut found: Vec<String> = Vec::new();
        // Walk the folder - Purpose: Fill the list
        local_folder_adapter_collect(Path::new(location), "", &mut found, location)?;
        // Return the list - Purpose: Hand the paths to the caller
        Ok(found)
    }
    // Define read_size - Purpose: Report a local file size
    fn read_size(&self, location: &str) -> Outcome<u64> {
        // Read the metadata - Purpose: Get the length
        let metadata = fs::metadata(location).map_err(|failure| local_folder_adapter_unreachable(location, &failure.to_string()))?;
        // Return the length - Purpose: Report the size
        Ok(metadata.len())
    }
    // Define check_exists - Purpose: Tell whether the path exists
    fn check_exists(&self, location: &str) -> bool {
        // Return whether the path exists - Purpose: Answer without failing
        Path::new(location).exists()
    }
    // Define check_is_folder - Purpose: Tell folders from files
    fn check_is_folder(&self, location: &str) -> bool {
        // Return whether the path is a folder - Purpose: Let digests treat folders correctly
        Path::new(location).is_dir()
    }
    // Define write_bytes - Purpose: Save a result file on the local disk
    fn write_bytes(&self, location: &str, bytes: &[u8]) -> Outcome<()> {
        // Write the file or report the failure in the original wording - Purpose: Keep local error output unchanged
        fs::write(location, bytes).map_err(|failure| error_model_new(ErrorKind::StorageUnreachable, &format!("The output could not be written: {}.", failure), location, "Check that the folder exists and may be written."))
    }
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the real local folder tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test with a long name - Purpose: Check real folder behavior
    fn lists_nested_files_in_sorted_order_and_reports_missing_paths() {
        // Create a temporary folder - Purpose: Provide a real folder to read
        let directory = tempfile::tempdir().unwrap();
        // Create a subfolder - Purpose: Test recursion
        fs::create_dir_all(directory.path().join("inner")).unwrap();
        // Write a nested file - Purpose: Provide content
        fs::write(directory.path().join("inner/z.txt"), b"z").unwrap();
        // Write a top file - Purpose: Provide content
        fs::write(directory.path().join("a.txt"), b"a").unwrap();
        // Take the folder path as text - Purpose: Pass it as a location
        let location = directory.path().to_str().unwrap().to_string();
        // Assert the sorted listing - Purpose: Check ordering and nesting
        assert_eq!(LocalFolderAdapter.list_files(&location).unwrap(), vec!["a.txt", "inner/z.txt"]);
        // Assert a file size - Purpose: Check size reading
        assert_eq!(LocalFolderAdapter.read_size(&format!("{}/a.txt", location)).unwrap(), 1);
        // Assert a missing file is unreachable - Purpose: Check the exit code three path
        assert_eq!(LocalFolderAdapter.open_stream(&format!("{}/missing", location)).err().unwrap().kind, ErrorKind::StorageUnreachable);
    }
}
