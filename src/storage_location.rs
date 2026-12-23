// Module storage_location: turns gs://, s3://, and abfss:// text into a platform, a container, and a path - Purpose: Keep every cloud location rule in the core with no vendor code so the adapters receive clean, safe values
// Derive debug printing, copying, and equality - Purpose: Let tests compare platforms and let the platform be passed around cheaply
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define an enumeration called CloudPlatform - Purpose: Name the three cloud platforms the tool can read from
pub enum CloudPlatform {
    // Variant GoogleCloud - Purpose: The gs:// form
    GoogleCloud,
    // Variant AmazonWebServices - Purpose: The s3:// form
    AmazonWebServices,
    // Variant MicrosoftAzure - Purpose: The abfss:// form
    MicrosoftAzure,
}
// Derive debug printing, cloning, and equality - Purpose: Let tests compare parsed locations
#[derive(Debug, Clone, PartialEq, Eq)]
// Define a structure called CloudLocation - Purpose: Hold the parsed parts of one cloud location
pub struct CloudLocation {
    // Field platform - Purpose: Tells which adapter must serve the location
    pub platform: CloudPlatform,
    // Field container - Purpose: The bucket or container name
    pub container: String,
    // Field account - Purpose: The Azure storage account name, absent for the other platforms
    pub account: Option<String>,
    // Field path - Purpose: The object path or folder path without leading or trailing slashes, empty for the container root
    pub path: String,
    // Field folder_marked - Purpose: Remember that the written location ended with a slash so it is treated as a folder
    pub folder_marked: bool,
}
// Function storage_location_scheme takes a platform and returns its location prefix - Purpose: Name the prefix in messages
// Define a function called storage_location_scheme - Purpose: Map a platform to its prefix
pub fn storage_location_scheme(platform: CloudPlatform) -> &'static str {
    // Match block: choose the prefix for the platform - Purpose: One table for the three prefixes
    match platform {
        // Google Cloud Storage uses gs:// - Purpose: The documented prefix
        CloudPlatform::GoogleCloud => "gs://",
        // Amazon Simple Storage Service uses s3:// - Purpose: The documented prefix
        CloudPlatform::AmazonWebServices => "s3://",
        // Azure Blob Storage uses abfss:// - Purpose: The documented prefix
        CloudPlatform::MicrosoftAzure => "abfss://",
    }
}
// Function storage_location_platform_name takes a platform and returns its full name - Purpose: Write whole names in messages
// Define a function called storage_location_platform_name - Purpose: Map a platform to its name
pub fn storage_location_platform_name(platform: CloudPlatform) -> &'static str {
    // Match block: choose the name for the platform - Purpose: One table for the three names
    match platform {
        // Name Google Cloud Storage - Purpose: Whole words for the reader
        CloudPlatform::GoogleCloud => "Google Cloud Storage",
        // Name Amazon Simple Storage Service - Purpose: Whole words for the reader
        CloudPlatform::AmazonWebServices => "Amazon Simple Storage Service",
        // Name Azure Blob Storage - Purpose: Whole words for the reader
        CloudPlatform::MicrosoftAzure => "Azure Blob Storage",
    }
}
// Function storage_location_feature_name takes a platform and returns its Cargo feature name - Purpose: Tell the reader which feature to build with
// Define a function called storage_location_feature_name - Purpose: Map a platform to its feature
pub fn storage_location_feature_name(platform: CloudPlatform) -> &'static str {
    // Match block: choose the feature for the platform - Purpose: One table for the three features
    match platform {
        // Google Cloud uses google_cloud - Purpose: The documented feature
        CloudPlatform::GoogleCloud => "google_cloud",
        // Amazon uses amazon_web_services - Purpose: The documented feature
        CloudPlatform::AmazonWebServices => "amazon_web_services",
        // Azure uses microsoft_azure - Purpose: The documented feature
        CloudPlatform::MicrosoftAzure => "microsoft_azure",
    }
}
// Function storage_location_clean_path takes the text after the container and returns the safe path and a folder mark - Purpose: Reject traversal and empty segments before any adapter sees the path
// Define a function called storage_location_clean_path - Purpose: Validate the path part of a location
fn storage_location_clean_path(text: &str) -> Result<(String, bool), String> {
    // Remove the leading slash that separates the container from the path - Purpose: Keep stored paths relative to the container
    let without_leading = text.strip_prefix('/').unwrap_or(text);
    // Note whether the path ends with a slash - Purpose: A trailing slash marks a folder
    let folder_marked = without_leading.ends_with('/');
    // Remove every trailing slash - Purpose: Store one canonical form for folders
    let trimmed = without_leading.trim_end_matches('/');
    // Conditional block: an empty path means the container root - Purpose: Accept the container root without segment checks
    // Check for the empty path - Purpose: Skip validation of nothing
    if trimmed.is_empty() {
        // Return the empty path - Purpose: The container root is a folder
        return Ok((String::new(), true));
    }
    // Loop block: check each segment of the path - Purpose: Reject empty segments, dotted segments, backslashes, and control characters
    // For each segment between slashes - Purpose: Inspect it
    for segment in trimmed.split('/') {
        // Conditional block: an empty segment is refused - Purpose: Double slashes make ambiguous object names
        // Check the segment - Purpose: Detect a double slash or a leading slash
        if segment.is_empty() {
            // Return the reason - Purpose: Tell the reader what is wrong
            return Err("the path holds an empty segment".to_string());
        }
        // Conditional block: dotted segments are refused - Purpose: Block path traversal out of the container
        // Check the segment - Purpose: Detect a dot or double dot
        if segment == "." || segment == ".." {
            // Return the reason - Purpose: Tell the reader what is wrong
            return Err("the path holds a dotted segment, which is not allowed".to_string());
        }
        // Conditional block: backslashes and control characters are refused - Purpose: Keep paths portable across the three platforms
        // Check every character - Purpose: Detect characters that platforms treat differently
        if segment.chars().any(|character| character == '\\' || character.is_control()) {
            // Return the reason - Purpose: Tell the reader what is wrong
            return Err("the path holds a backslash or a control character".to_string());
        }
    }
    // Return the cleaned path and the folder mark - Purpose: Hand the safe values to the caller
    Ok((trimmed.to_string(), folder_marked))
}
// Function storage_location_check_name takes a container or account name and returns a reason when it is unusable - Purpose: Refuse empty or odd container names early
// Define a function called storage_location_check_name - Purpose: Validate one name
fn storage_location_check_name(name: &str, label: &str) -> Result<(), String> {
    // Conditional block: an empty name is refused - Purpose: A location needs a container
    // Check for the empty name - Purpose: Detect the missing part
    if name.is_empty() {
        // Return the reason - Purpose: Tell the reader what is missing
        return Err(format!("the {} name is empty", label));
    }
    // Conditional block: unusual characters are refused - Purpose: Keep names to letters, digits, dots, dashes, and underscores
    // Check every character - Purpose: Detect spaces, at signs, colons, and similar
    if !name.chars().all(|character| character.is_ascii_alphanumeric() || character == '.' || character == '-' || character == '_') {
        // Return the reason - Purpose: Tell the reader what is wrong
        return Err(format!("the {} name holds a character that is not a letter, digit, dot, dash, or underscore", label));
    }
    // Return success - Purpose: The name is usable
    Ok(())
}
// Function storage_location_parse takes a location and returns a cloud location, nothing for local paths, or a reason - Purpose: The one place that understands the three cloud forms
// Define a function called storage_location_parse - Purpose: Parse gs://, s3://, and abfss:// locations
pub fn storage_location_parse(location: &str) -> Result<Option<CloudLocation>, String> {
    // Loop block: find the platform whose prefix starts the location - Purpose: Recognize the three cloud forms
    // For each platform - Purpose: Try its prefix
    for platform in [CloudPlatform::GoogleCloud, CloudPlatform::AmazonWebServices, CloudPlatform::MicrosoftAzure] {
        // Remove the prefix when present - Purpose: Work with the text after the scheme
        let Some(rest) = location.strip_prefix(storage_location_scheme(platform)) else { continue };
        // Split the authority from the path at the first slash - Purpose: Separate the container from the object path
        let (authority, path_text) = match rest.find('/') { Some(index) => (&rest[..index], &rest[index..]), None => (rest, "") };
        // Validate and clean the path - Purpose: Reject traversal and empty segments
        let (path, folder_marked) = storage_location_clean_path(path_text)?;
        // Conditional block: Azure needs container@account.dfs.core.windows.net - Purpose: Take the account from the location itself
        // Check the platform - Purpose: Azure has the longer authority form
        if platform == CloudPlatform::MicrosoftAzure {
            // Split the container from the host at the at sign - Purpose: Read the two parts
            let Some((container, host)) = authority.split_once('@') else { return Err("an abfss location must look like abfss://container@account.dfs.core.windows.net/path".to_string()) };
            // Take the account from the host - Purpose: Reject hosts other than the standard Azure endpoint
            let Some(account) = host.strip_suffix(".dfs.core.windows.net") else { return Err("the host must be account.dfs.core.windows.net".to_string()) };
            // Validate the container name - Purpose: Refuse empty or odd names
            storage_location_check_name(container, "container")?;
            // Validate the account name - Purpose: Refuse empty or odd names
            storage_location_check_name(account, "account")?;
            // Return the Azure location - Purpose: Hand the parts to the adapter
            return Ok(Some(CloudLocation { platform, container: container.to_string(), account: Some(account.to_string()), path, folder_marked }));
        }
        // Validate the bucket name - Purpose: Refuse empty or odd names
        storage_location_check_name(authority, "bucket")?;
        // Return the location - Purpose: Hand the parts to the adapter
        return Ok(Some(CloudLocation { platform, container: authority.to_string(), account: None, path, folder_marked }));
    }
    // Return nothing for non cloud text - Purpose: Local paths and unknown schemes are handled by the caller
    Ok(None)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the location parsing tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called good_forms_map_to_platform_container_and_path - Purpose: Check the three documented forms
    fn good_forms_map_to_platform_container_and_path() {
        // Parse a Google Cloud location - Purpose: Check the gs form
        let google = storage_location_parse("gs://bucket/a/b.pb").unwrap().unwrap();
        // Assert the parts - Purpose: Check platform, container, and path
        assert_eq!((google.platform, google.container.as_str(), google.path.as_str(), google.account.clone()), (CloudPlatform::GoogleCloud, "bucket", "a/b.pb", None));
        // Parse an Amazon location - Purpose: Check the s3 form
        let amazon = storage_location_parse("s3://my-bucket/x").unwrap().unwrap();
        // Assert the parts - Purpose: Check platform, container, and path
        assert_eq!((amazon.platform, amazon.container.as_str(), amazon.path.as_str()), (CloudPlatform::AmazonWebServices, "my-bucket", "x"));
        // Parse an Azure location - Purpose: Check the abfss form
        let azure = storage_location_parse("abfss://data@store1.dfs.core.windows.net/m/saved_model.pb").unwrap().unwrap();
        // Assert the parts - Purpose: Check platform, container, account, and path
        assert_eq!((azure.platform, azure.container.as_str(), azure.account.as_deref(), azure.path.as_str()), (CloudPlatform::MicrosoftAzure, "data", Some("store1"), "m/saved_model.pb"));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called trailing_slashes_and_empty_paths_are_folders - Purpose: Check folder marking and the container root
    fn trailing_slashes_and_empty_paths_are_folders() {
        // Parse a location with a trailing slash - Purpose: Check the folder mark
        let folder = storage_location_parse("s3://bucket/dir/sub/").unwrap().unwrap();
        // Assert the cleaned path and the mark - Purpose: One canonical form
        assert_eq!((folder.path.as_str(), folder.folder_marked), ("dir/sub", true));
        // Parse a location with several trailing slashes - Purpose: Check they collapse
        assert_eq!(storage_location_parse("gs://bucket/dir///").unwrap().unwrap().path, "dir");
        // Parse the container root without a slash - Purpose: Check the empty path
        let root = storage_location_parse("gs://bucket").unwrap().unwrap();
        // Assert the root - Purpose: Empty path and folder mark
        assert_eq!((root.path.as_str(), root.folder_marked), ("", true));
        // Parse the container root with a slash - Purpose: Check the same result
        assert_eq!(storage_location_parse("gs://bucket/").unwrap().unwrap(), root);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called bad_forms_are_refused_with_a_reason - Purpose: Check every refusal
    fn bad_forms_are_refused_with_a_reason() {
        // List bad locations - Purpose: Cover empty names, odd names, wrong hosts, and missing parts
        let bad = ["gs://", "gs:///x", "s3://bu cket/x", "s3://bucket:80/x", "abfss://container/x", "abfss://@acct.dfs.core.windows.net/x", "abfss://c@.dfs.core.windows.net/x", "abfss://c@acct.example.com/x", "abfss://c@acct.dfs.core.windows.net.evil.com/x", "gs://bucket//x", "gs://bucket/a\\b"];
        // Loop block: each bad location must fail - Purpose: Prove no bad form is accepted
        // For each bad location - Purpose: Check it
        for location in bad {
            // Assert the parse fails - Purpose: Bad forms never reach an adapter
            assert!(storage_location_parse(location).is_err(), "{} should be refused", location);
        }
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called dotted_segments_are_rejected_everywhere - Purpose: Check path traversal defence
    fn dotted_segments_are_rejected_everywhere() {
        // Loop block: try dotted segments at each position and on each platform - Purpose: Prove traversal is blocked
        // For each prefix - Purpose: Cover the three forms
        for prefix in ["gs://b", "s3://b", "abfss://b@a.dfs.core.windows.net"] {
            // For each path - Purpose: Cover leading, middle, trailing, and single dots
            for path in ["/../x", "/a/../b", "/a/..", "/./x", "/a/./", "/.."] {
                // Assert the parse fails - Purpose: Traversal is never accepted
                assert!(storage_location_parse(&format!("{}{}", prefix, path)).is_err(), "{}{} should be refused", prefix, path);
            }
        }
        // Assert names that only contain dots inside a segment are fine - Purpose: Do not over refuse
        assert!(storage_location_parse("gs://b/a..b/.hidden/c.").is_ok());
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called local_paths_and_unknown_schemes_are_not_cloud_locations - Purpose: Check the nothing result
    fn local_paths_and_unknown_schemes_are_not_cloud_locations() {
        // Loop block: none of these is a cloud location - Purpose: Leave them to the caller
        // For each text - Purpose: Check it
        for text in ["some/local/path", "/absolute/path", "ftp://x/y", "GS://bucket/x", ""] {
            // Assert nothing is returned - Purpose: Not a cloud form
            assert_eq!(storage_location_parse(text), Ok(None));
        }
    }
}
