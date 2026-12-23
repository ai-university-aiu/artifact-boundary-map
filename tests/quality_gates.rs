// Integration test quality_gates: checks the rules of the commandments on the source itself - Purpose: Make the annotation, size, naming, and dependency rules fail the build when broken
// Import the file system module - Purpose: Read the source files
use std::fs;
// Import path types - Purpose: Walk the source folders
use std::path::{Path, PathBuf};
// Function source_files returns every Rust source file of the crate - Purpose: Find what the gates must check
// Define a function called source_files - Purpose: List the files
fn source_files() -> Vec<PathBuf> {
    // Create an empty list - Purpose: Collect the paths
    let mut files: Vec<PathBuf> = Vec::new();
    // Loop block: read each source folder - Purpose: Cover source, tests, and examples
    // For each folder - Purpose: Read it
    for folder in ["src", "tests", "examples"] {
        // Build the folder path - Purpose: Read it
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(folder);
        // Loop block: keep the files that end in rs - Purpose: Skip fixtures and data
        // For each entry - Purpose: Check it
        for entry in fs::read_dir(path).unwrap() {
            // Take the path - Purpose: Check the extension
            let file = entry.unwrap().path();
            // Conditional block: only Rust files count - Purpose: Skip folders
            // Check the extension - Purpose: Select Rust files
            if file.extension().map(|extension| extension == "rs").unwrap_or(false) {
                // Add the file - Purpose: Check it later
                files.push(file);
            }
        }
    }
    // Sort the files - Purpose: Report in a stable order
    files.sort();
    // Return the files - Purpose: Hand them to the tests
    files
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called annotation_verification_every_code_line_has_its_purpose_comment_above - Purpose: The annotation verification group
fn annotation_verification_every_code_line_has_its_purpose_comment_above() {
    // Name the delimiter - Purpose: Find the Purpose clause
    let delimiter = " - Purpose: ";
    // Create an empty list - Purpose: Collect every violation
    let mut violations: Vec<String> = Vec::new();
    // Loop block: check each file line by line - Purpose: Apply the English Readable Code rule everywhere
    // For each file - Purpose: Check it
    for file in source_files() {
        // Read the file - Purpose: Check its lines
        let text = fs::read_to_string(&file).unwrap();
        // Split into lines - Purpose: Look at neighbours
        let lines: Vec<&str> = text.lines().collect();
        // Loop block: check each line - Purpose: Find lines without comments
        // For each line - Purpose: Check it
        for (index, line) in lines.iter().enumerate() {
            // Take the line without margins - Purpose: Classify it
            let trimmed = line.trim();
            // Measure the indentation - Purpose: Compare with the comment above
            let indent = line.len() - line.trim_start().len();
            // Conditional block: comment lines must carry exactly one non-empty Purpose clause - Purpose: Every comment explains why
            // Check for a comment - Purpose: Validate it
            if trimmed.starts_with("//") {
                // Split at the delimiter - Purpose: Count the clauses
                let parts: Vec<&str> = trimmed.split(delimiter).collect();
                // Conditional block: exactly one delimiter and a non-empty reason - Purpose: Enforce the format
                // Check the clause count - Purpose: Detect a bad comment
                if parts.len() != 2 || parts[1].trim().is_empty() {
                    // Record the violation - Purpose: Report it
                    violations.push(format!("{}:{} bad comment", file.display(), index + 1));
                }
                // Move to the next line - Purpose: Comments need no comment
                continue;
            }
            // Conditional block: blank lines and closing delimiters need no comment - Purpose: Follow the exemption in the rule
            // Check for exempt lines - Purpose: Skip them
            if trimmed.is_empty() || trimmed.chars().all(|character| ")]};,".contains(character)) {
                // Move to the next line - Purpose: Nothing to check
                continue;
            }
            // Find the nearest non-blank line above - Purpose: Check it is the comment
            let above = (0..index).rev().map(|position| lines[position]).find(|candidate| !candidate.trim().is_empty());
            // Check it is a comment with the same indentation - Purpose: Apply the rule
            let good = above.map(|candidate| candidate.trim().starts_with("//") && candidate.len() - candidate.trim_start().len() == indent).unwrap_or(false);
            // Conditional block: record lines without their comment - Purpose: Report the violation
            // Check the flag - Purpose: Detect the violation
            if !good {
                // Record the violation - Purpose: Report it
                violations.push(format!("{}:{} code line without comment above", file.display(), index + 1));
            }
        }
    }
    // Assert there are none - Purpose: The rule must hold
    assert!(violations.is_empty(), "{} violations, first ones: {:?}", violations.len(), &violations[..violations.len().min(10)]);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called files_stay_at_or_under_five_hundred_lines_and_functions_at_or_under_fifty - Purpose: The size rules of the quality rules
fn files_stay_at_or_under_five_hundred_lines_and_functions_at_or_under_fifty() {
    // Create an empty list - Purpose: Collect offenders
    let mut offenders: Vec<String> = Vec::new();
    // Loop block: check each file and each function in it - Purpose: Apply both limits
    // For each file - Purpose: Check it
    for file in source_files() {
        // Read the file - Purpose: Count lines
        let text = fs::read_to_string(&file).unwrap();
        // Split into lines - Purpose: Measure functions
        let lines: Vec<&str> = text.lines().collect();
        // Conditional block: a file over the limit is an offender - Purpose: Apply the file limit
        // Compare with the limit - Purpose: Detect the violation
        if lines.len() > 500 {
            // Record the offender - Purpose: Report it
            offenders.push(format!("{} has {} lines", file.display(), lines.len()));
        }
        // Loop block: measure each function from its header to its closing brace - Purpose: Apply the function limit
        // For each line - Purpose: Find function headers
        for (index, line) in lines.iter().enumerate() {
            // Take the line without margin - Purpose: Match the header
            let trimmed = line.trim_start();
            // Conditional block: only function headers that open a body count - Purpose: Skip trait method declarations
            // Check for a header with a body - Purpose: Select functions
            if (trimmed.starts_with("fn ") || trimmed.starts_with("pub fn ")) && trimmed.contains('{') {
                // Measure the indentation - Purpose: Find the matching closing brace
                let indent = line.len() - trimmed.len();
                // Find the closing brace line - Purpose: Bound the function
                let end = if line.trim_end().ends_with('}') && line.matches('{').count() == line.matches('}').count() { index } else { lines[index + 1..].iter().position(|candidate| candidate.len() - candidate.trim_start().len() == indent && candidate.trim_start().starts_with('}')).map(|position| position + index + 1).unwrap_or(index) };
                // Count the lines that are code and not comments - Purpose: Measure the function by its code, since every code line carries a comment line above it
                let length = lines[index..=end].iter().filter(|candidate| !candidate.trim().is_empty() && !candidate.trim_start().starts_with("//")).count();
                // Conditional block: a function over the limit is an offender - Purpose: Apply the function limit
                // Compare with the limit - Purpose: Detect the violation
                if length > 50 {
                    // Record the offender - Purpose: Report it
                    offenders.push(format!("{}:{} function has {} lines", file.display(), index + 1, length));
                }
            }
        }
    }
    // Assert there are none - Purpose: The rule must hold
    assert!(offenders.is_empty(), "{:?}", offenders);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test with a long name - Purpose: The whole word naming requirement
fn public_functions_begin_with_their_module_name_and_no_retired_short_names_appear() {
    // List the retired short names - Purpose: They must appear nowhere
    let retired = ["tpg", "flsl", "abm", "sgg", "cta", "opfp"];
    // Create an empty list - Purpose: Collect offenders
    let mut offenders: Vec<String> = Vec::new();
    // Loop block: check each source file - Purpose: Apply both naming rules
    // For each file - Purpose: Check it
    for file in source_files() {
        // Take the module name - Purpose: Compare function names with it
        let module = file.file_stem().unwrap().to_string_lossy().to_string();
        // Read the file - Purpose: Scan it
        let text = fs::read_to_string(&file).unwrap();
        // Loop block: check each public function in a source module - Purpose: Apply the prefix rule
        // For each top level public function - Purpose: Check its name
        for line in text.lines().filter(|line| line.starts_with("pub fn ")) {
            // Take the function name - Purpose: Compare it
            let name: String = line["pub fn ".len()..].chars().take_while(|character| character.is_alphanumeric() || *character == '_').collect();
            // Conditional block: source modules other than the roots must use their name as prefix - Purpose: Apply the prefix rule
            // Check the prefix - Purpose: Detect the violation
            if file.to_string_lossy().contains("/src/") && module != "lib" && module != "main" && !name.starts_with(&module) {
                // Record the offender - Purpose: Report it
                offenders.push(format!("{} in {}", name, module));
            }
        }
        // Conditional block: this file lists the retired names as data, so it is not scanned - Purpose: Avoid a self-match
        // Skip this file - Purpose: Its list is the rule itself
        if module == "quality_gates" { continue; }
        // Loop block: check each word of the file against the retired names - Purpose: Apply the retired name rule
        // For each word - Purpose: Compare it
        for word in text.split(|character: char| !character.is_alphanumeric() && character != '_') {
            // Conditional block: a retired name is an offender - Purpose: Report it
            // Check the word - Purpose: Detect the violation
            if retired.contains(&word.to_lowercase().as_str()) {
                // Record the offender - Purpose: Report it
                offenders.push(format!("retired name {} in {}", word, module));
            }
        }
    }
    // Assert there are none - Purpose: The rule must hold
    assert!(offenders.is_empty(), "{:?}", offenders);
}
// Mark the next function as a test - Purpose: Let cargo test run it
#[test]
// Define a test called dependency_check_no_vendor_sdk_and_no_network_library_is_in_the_dependency_list - Purpose: The dependency check group and the offline requirement
fn dependency_check_no_vendor_sdk_and_no_network_library_is_in_the_dependency_list() {
    // Read the lock file - Purpose: Check every dependency, direct or not
    let lock = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.lock")).unwrap();
    // List vendor and network names - Purpose: None may appear
    let forbidden = ["aws-", "aws_", "azure", "google-cloud", "gcloud", "rusoto", "reqwest", "hyper", "tokio", "ureq", "curl", "openssl", "native-tls"];
    // Collect every package name - Purpose: Check them
    let names: Vec<String> = lock.lines().filter_map(|line| line.strip_prefix("name = \"")).map(|rest| rest.trim_end_matches('"').to_string()).collect();
    // Assert the lock file was read - Purpose: Never pass by reading nothing
    assert!(names.len() > 3, "the lock file must list packages");
    // Loop block: each package name is compared with the forbidden list - Purpose: Find any vendor SDK or network library
    // For each package - Purpose: Check it
    for name in &names {
        // Assert the name is clean - Purpose: Portability and offline rules
        assert!(!forbidden.iter().any(|bad| name.contains(bad)), "forbidden dependency {}", name);
    }
}
