// Module content_digest: the one place that makes digests - Purpose: Make every digest in the tool in one way so they always agree
// Import the error helpers - Purpose: Report unreadable streams in the shared error form
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the JSON value type - Purpose: Write canonical JSON text
use serde_json::Value;
// Import the SHA-256 hasher - Purpose: Compute the Secure Hash Algorithm with 256-bit output
use sha2::{Digest, Sha256};
// Import the Read trait - Purpose: Stream large files through the hasher in pieces
use std::io::Read;
// Function content_digest_hex_of_bytes takes bytes and returns lowercase hexadecimal text - Purpose: Provide the raw hexadecimal digest used inside labelled digests
// Define a function called content_digest_hex_of_bytes with parameter bytes - Purpose: Hash a block of bytes
pub fn content_digest_hex_of_bytes(bytes: &[u8]) -> String {
    // Create a hasher - Purpose: Start a fresh digest
    let mut hasher = Sha256::new();
    // Feed the bytes to the hasher - Purpose: Include the content in the digest
    hasher.update(bytes);
    // Return the digest as lowercase hexadecimal text - Purpose: Make digests printable and comparable
    hasher.finalize().iter().map(|byte| format!("{:02x}", byte)).collect()
}
// Function content_digest_of_bytes takes bytes and returns a labelled digest - Purpose: Write digests as sha256 followed by a colon and the hexadecimal text
// Define a function called content_digest_of_bytes - Purpose: Label digests with their algorithm
pub fn content_digest_of_bytes(bytes: &[u8]) -> String {
    // Return the labelled digest - Purpose: Make the algorithm visible in every report
    format!("sha256:{}", content_digest_hex_of_bytes(bytes))
}
// Function content_digest_of_text takes text and returns a labelled digest - Purpose: Digest canonical strings such as lists of file hashes
// Define a function called content_digest_of_text - Purpose: Hash text as its exact bytes
pub fn content_digest_of_text(text: &str) -> String {
    // Return the digest of the bytes of text - Purpose: Reuse the one hashing path
    content_digest_of_bytes(text.as_bytes())
}
// Function content_digest_canonical_json takes a JSON value and returns compact text with sorted keys - Purpose: Give identical documents identical bytes everywhere
// Define a function called content_digest_canonical_json - Purpose: Write canonical JSON in one place
pub fn content_digest_canonical_json(value: &Value) -> String {
    // Return the compact text of the value, whose object keys are already sorted - Purpose: Satisfy the deterministic output requirement
    serde_json::to_string(value).unwrap_or_default()
}
// Function content_digest_of_stream takes a reader and returns its digest and byte count - Purpose: Hash huge weight files without holding them in memory
// Define a function called content_digest_of_stream - Purpose: Stream bytes through the hasher
pub fn content_digest_of_stream(reader: &mut dyn Read, location: &str) -> Outcome<(String, u64)> {
    // Create a hasher - Purpose: Start a fresh digest
    let mut hasher = Sha256::new();
    // Create a buffer of 65536 bytes - Purpose: Read in pieces so memory stays small
    let mut buffer = vec![0u8; 65536];
    // Create a number called total with initial value zero - Purpose: Count the bytes for the size field
    let mut total: u64 = 0;
    // Loop block: repeat reading pieces until the stream ends - Purpose: Visit every byte exactly once
    // Begin an endless loop - Purpose: Keep reading until the end of the stream
    loop {
        // Read the next piece or return a storage error - Purpose: Turn platform failures into the shared error
        let count = reader.read(&mut buffer).map_err(|failure| error_model_new(ErrorKind::StorageUnreachable, &format!("The file could not be read: {}.", failure), location, "Check that the file exists and can be read.") )?;
        // Conditional block: If nothing was read, the stream has ended - Purpose: Stop at the end of the stream
        // Check whether count is zero - Purpose: Detect the end of the stream
        if count == 0 {
            // Leave the loop - Purpose: All bytes have been hashed
            break;
        }
        // Feed the piece to the hasher - Purpose: Include the piece in the digest
        hasher.update(&buffer[..count]);
        // Add count to total - Purpose: Track the size
        total += count as u64;
    }
    // Convert the digest to hexadecimal text - Purpose: Make it printable
    let hex: String = hasher.finalize().iter().map(|byte| format!("{:02x}", byte)).collect();
    // Return the labelled digest and the total size - Purpose: Give callers both values
    Ok((format!("sha256:{}", hex), total))
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the Chicago style digest tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called digest_equals_value_from_independent_tool - Purpose: Check against the published SHA-256 test vector for abc
    fn digest_equals_value_from_independent_tool() {
        // Assert the known digest of abc - Purpose: Prove the hashing is the real algorithm
        assert_eq!(content_digest_of_text("abc"), "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called stream_digest_equals_whole_digest - Purpose: Check streaming gives the same answer as hashing in one piece
    fn stream_digest_equals_whole_digest() {
        // Create 200000 bytes - Purpose: Force several read pieces
        let data = vec![7u8; 200000];
        // Hash the bytes as a stream - Purpose: Obtain the streamed digest
        let (streamed, size) = content_digest_of_stream(&mut &data[..], "memory").unwrap();
        // Assert both digests are equal - Purpose: Streaming must not change the answer
        assert_eq!(streamed, content_digest_of_bytes(&data));
        // Assert the counted size - Purpose: Check the size field
        assert_eq!(size, 200000);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called canonical_json_sorts_keys - Purpose: Check object keys come out sorted with no spaces
    fn canonical_json_sorts_keys() {
        // Parse an unsorted object - Purpose: Provide input with keys out of order
        let value: Value = serde_json::from_str("{\"b\": 1, \"a\": [2, 3]}").unwrap();
        // Assert sorted compact text - Purpose: Check the canonical form
        assert_eq!(content_digest_canonical_json(&value), "{\"a\":[2,3],\"b\":1}");
    }
}
