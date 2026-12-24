// Module strict_json_checker: walks a JSON document and refuses any object that repeats a key - Purpose: Enforce the repeated key rule once, for every JSON document the tool reads, without changing how valid documents are parsed
// Import the serde traits for walking a document by hand - Purpose: Write a visitor that sees every key as it arrives
use serde::de::{Deserialize, DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the hash set type - Purpose: Remember the keys of one object
use std::collections::HashSet;
// Import the formatter type - Purpose: Name the visitor's expectation
use std::fmt;
// Define the refusal prefix constant - Purpose: Give the refusal one fixed opening that callers can recognize without a second error type
pub const REPEATED_KEY_PREFIX: &str = "the object repeats the key";
// Define the longest key text shown in a refusal - Purpose: Never print more than the key, even when the key is enormous
const LONGEST_SHOWN_KEY: usize = 200;
// Define a walker that reads and discards a value - Purpose: Give the checking its own Deserialize implementation without building any value
struct Walk;
// Define a seed that reads one key and records it in the set of its object - Purpose: Raise the refusal while the reader is on the key itself, so the reported position is the repeated key
struct KeySeed<'a> { seen: &'a mut HashSet<String> }
// Define the visitor for a key - Purpose: Receive the decoded key text, whether it was written plainly or with escapes
struct KeyVisitor<'a> { seen: &'a mut HashSet<String> }
// Function strict_json_checker_shown_key takes a key and returns the text to print - Purpose: Name the key exactly as written, cut only when it is very long
fn strict_json_checker_shown_key(key: &str) -> String {
    // Conditional block: a very long key is cut - Purpose: Keep the message short and never echo a large part of the file
    // Compare the length with the limit - Purpose: Detect a long key
    if key.chars().count() > LONGEST_SHOWN_KEY {
        // Return the first characters and a mark that the key goes on - Purpose: Still name the key
        return format!("{:?}...", key.chars().take(LONGEST_SHOWN_KEY).collect::<String>());
    }
    // Return the key in quotes - Purpose: Show the key exactly, with control characters made visible
    format!("{:?}", key)
}
// Implement the key visitor - Purpose: Accept a text key and refuse it when its object already holds it
impl<'de, 'a> Visitor<'de> for KeyVisitor<'a> {
    // Name the result type - Purpose: Nothing is kept
    type Value = ();
    // Describe what the visitor expects - Purpose: Give serde a message for keys that are not text
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result { formatter.write_str("a text key") }
    // Receive the decoded key - Purpose: Check it against the keys seen so far
    fn visit_str<E: Error>(self, key: &str) -> Result<(), E> {
        // Conditional block: a key that is already present is a repeat - Purpose: Refuse the whole document at the first repeat
        // Try to add the key - Purpose: The set says whether it was new
        if !self.seen.insert(key.to_string()) {
            // Return the refusal naming the key - Purpose: The reader attaches the line and column
            return Err(E::custom(format!("{} {}", REPEATED_KEY_PREFIX, strict_json_checker_shown_key(key))));
        }
        // Accept the key - Purpose: It was new
        Ok(())
    }
}
// Implement the seed for a key - Purpose: Let the map reader hand each key to the visitor
impl<'de, 'a> DeserializeSeed<'de> for KeySeed<'a> {
    // Name the result type - Purpose: Nothing is kept
    type Value = ();
    // Read the key - Purpose: Ask for text so escapes are decoded before comparing
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> { deserializer.deserialize_str(KeyVisitor { seen: self.seen }) }
}
// Implement Deserialize for the walker - Purpose: Let serde_json drive the visitor
impl<'de> Deserialize<'de> for Walk {
    // Define the deserialize method - Purpose: Ask the reader for whatever comes next and let the visitor consume it
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Hand the visitor to the reader - Purpose: Walk the document in one pass
        deserializer.deserialize_any(WalkVisitor)
    }
}
// Define the visitor that consumes any value - Purpose: Hold the code that watches every object for a repeated key
struct WalkVisitor;
// Implement the visitor - Purpose: Accept every kind of JSON value and recurse into arrays and objects
impl<'de> Visitor<'de> for WalkVisitor {
    // Name the result type - Purpose: Only the walk itself matters
    type Value = Walk;
    // Describe what the visitor expects - Purpose: Give serde a message
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result { formatter.write_str("any JSON value") }
    // Accept a boolean - Purpose: Nothing to check
    fn visit_bool<E: Error>(self, _value: bool) -> Result<Walk, E> { Ok(Walk) }
    // Accept a signed integer - Purpose: Nothing to check
    fn visit_i64<E: Error>(self, _value: i64) -> Result<Walk, E> { Ok(Walk) }
    // Accept an unsigned integer - Purpose: Nothing to check
    fn visit_u64<E: Error>(self, _value: u64) -> Result<Walk, E> { Ok(Walk) }
    // Accept a floating point number - Purpose: Nothing to check
    fn visit_f64<E: Error>(self, _value: f64) -> Result<Walk, E> { Ok(Walk) }
    // Accept text - Purpose: Nothing to check
    fn visit_str<E: Error>(self, _value: &str) -> Result<Walk, E> { Ok(Walk) }
    // Accept null - Purpose: Nothing to check
    fn visit_unit<E: Error>(self) -> Result<Walk, E> { Ok(Walk) }
    // Walk an array - Purpose: Objects inside arrays are checked too
    fn visit_seq<A: SeqAccess<'de>>(self, mut sequence: A) -> Result<Walk, A::Error> {
        // Loop block: walk each element - Purpose: Reach every nested object
        // For each element - Purpose: Recurse into it
        while sequence.next_element::<Walk>()?.is_some() {}
        // Return the walker - Purpose: The array holds no repeat
        Ok(Walk)
    }
    // Walk an object - Purpose: Track the keys of this object and recurse into its values
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Walk, A::Error> {
        // Create the set of keys of this object - Purpose: Each object has its own set, so the same key in two objects is fine
        let mut seen: HashSet<String> = HashSet::new();
        // Loop block: read each key and its value - Purpose: Check every key and reach every nested value
        // For each key - Purpose: Refuse a repeat and walk the value
        while map.next_key_seed(KeySeed { seen: &mut seen })?.is_some() {
            // Walk the value - Purpose: Objects nested in values are checked too
            map.next_value::<Walk>()?;
        }
        // Return the walker - Purpose: The object holds no repeat
        Ok(Walk)
    }
}
// Function strict_json_checker_check_bytes_at takes JSON bytes and the number of lines that come before them in their file and returns Ok or the refusal text - Purpose: The one place the tool looks for repeated keys, with positions that count from the top of the file
pub fn strict_json_checker_check_bytes_at(bytes: &[u8], lines_before: usize) -> Result<(), String> {
    // Walk the first value of the document - Purpose: Find the first repeated key anywhere in it
    let failure = match Walk::deserialize(&mut serde_json::Deserializer::from_slice(bytes)) { Ok(_) => return Ok(()), Err(failure) => failure };
    // Take the failure text - Purpose: Decide whether it is ours
    let text = failure.to_string();
    // Conditional block: any failure that is not the repeated key refusal is malformed input - Purpose: Let the existing parser report its usual error so messages and exit codes stay the same
    // Check for the refusal sentence - Purpose: Pass everything else through
    if !strict_json_checker_is_refusal(&text) { return Ok(()); }
    // Conditional block: a document that is also malformed is left to the existing parser - Purpose: Error text and exit codes for malformed input stay exactly as they were
    // Parse the whole text once more, ignoring the content - Purpose: Only a well formed document is refused for a repeat
    if serde_json::from_slice::<serde::de::IgnoredAny>(bytes).is_err() { return Ok(()); }
    // Conditional block: move the position to file lines - Purpose: A part of a multi document file reports lines of the whole file
    // Check for a position - Purpose: Only a message with a position can be adjusted
    if let Some(cut) = text.rfind(" at line ") {
        // Split the message and the position - Purpose: Adjust only the line number
        let (message, position) = text.split_at(cut);
        // Read the line number from the position text - Purpose: Add the offset to it
        let line: usize = position.trim_start_matches(" at line ").split(' ').next().and_then(|digits| digits.parse().ok()).unwrap_or(0);
        // Take the column text after the line - Purpose: Keep it as the reader gave it
        let column = position.split(" column ").nth(1).unwrap_or("1");
        // Return the message with the adjusted position - Purpose: Name the line in the whole file
        return Err(format!("{} at line {} column {}", message, line + lines_before, column));
    }
    // Return the refusal unchanged - Purpose: It has no position to adjust
    Err(text)
}
// Function strict_json_checker_check_bytes takes JSON bytes and returns Ok or the refusal text - Purpose: The common case of a whole file
pub fn strict_json_checker_check_bytes(bytes: &[u8]) -> Result<(), String> {
    // Check with no lines before - Purpose: Positions count from the top
    strict_json_checker_check_bytes_at(bytes, 0)
}
// Function strict_json_checker_check_text_at takes JSON text and the number of lines before it and returns Ok or the refusal text - Purpose: Check text that was already decoded
pub fn strict_json_checker_check_text_at(text: &str, lines_before: usize) -> Result<(), String> {
    // Check the bytes of the text - Purpose: Share the one implementation
    strict_json_checker_check_bytes_at(text.as_bytes(), lines_before)
}
// Function strict_json_checker_is_refusal takes a failure text and returns true for a repeated key refusal - Purpose: Let a reader that skips unreadable parts still stop on this refusal
pub fn strict_json_checker_is_refusal(failure: &str) -> bool {
    // Return whether the text holds the refusal sentence - Purpose: The reader may put other words around it
    failure.contains(REPEATED_KEY_PREFIX)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the unit tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test - Purpose: A repeat at the top level, in a nested object, in an object in an array, and in an array in an object is refused
    fn a_repeat_is_refused_in_every_position() {
        // Check each document - Purpose: Every position is covered
        for (text, key) in [("{\"a\": 1, \"b\": 2, \"a\": 3}", "a"), ("{\"o\": {\"i\": 1, \"i\": 2}}", "i"), ("[{\"id\": 1, \"id\": 2}]", "id"), ("{\"l\": [[{\"k\": 1, \"k\": 2}]]}", "k"), ("{\"a\": 1, \"\\u0061\": 2}", "a")] {
            // Run the checker - Purpose: Get the refusal
            let failure = strict_json_checker_check_text_at(text, 0).unwrap_err();
            // Assert the key and a position - Purpose: Name what to fix and where
            assert!(failure.contains(&format!("the object repeats the key {:?} at line 1 column ", key)), "{}", failure);
        }
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test - Purpose: The same key in different objects and distinct keys are accepted
    fn distinct_keys_and_the_same_key_in_different_objects_are_accepted() {
        // Check each document - Purpose: Nothing here is a repeat
        for text in ["{}", "[]", "null", "7", "{\"a\": 1, \"b\": {\"a\": 2}, \"c\": [{\"a\": 3}, {\"a\": 4}]}", "{\"a\": \"a\", \"A\": 1}"] {
            // Assert acceptance - Purpose: No false refusal
            assert!(strict_json_checker_check_text_at(text, 0).is_ok(), "{}", text);
        }
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test - Purpose: Malformed JSON passes through so the existing parser reports its usual error
    fn malformed_documents_pass_through() {
        // Check each document - Purpose: None may be refused by this checker
        for text in ["", "{", "{\"a\": 1,", "{\"a\": 1 \"a\": 2}", "{\"a\": 1, \"a\": 2,", "{\"a\": 1, \"a\": 2} x", "\u{ff}", "{1: 2}", "[1e999]"] {
            // Assert the checker says nothing - Purpose: The old error text stays
            assert!(strict_json_checker_check_text_at(text, 0).is_ok(), "{}", text);
        }
        // Check bytes that are not UTF-8 - Purpose: The old parser reports those
        assert!(strict_json_checker_check_bytes(&[b'{', b'"', 0xff, b'"', b':', b'1', b'}']).is_ok());
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test - Purpose: Positions name the line in the whole file and the refusal never prints values or long keys
    fn positions_count_from_the_file_and_the_message_is_short() {
        // Run on two lines after ten lines of earlier text - Purpose: The offset is added
        let failure = strict_json_checker_check_text_at("{\"a\": 1,\n \"a\": \"SECRETVALUE\"}", 10).unwrap_err();
        // Assert the line and no value - Purpose: Line twelve, nothing but the key
        assert!(failure.contains("at line 12 column ") && !failure.contains("SECRETVALUE"), "{}", failure);
        // Build a document with a huge repeated key - Purpose: The message must stay short
        let huge = format!("{{\"{k}\": 1, \"{k}\": 2}}", k = "k".repeat(1000));
        // Assert the message is cut - Purpose: Never print more than the key
        assert!(strict_json_checker_check_text_at(&huge, 0).unwrap_err().len() < 400);
        // Assert the recognizer - Purpose: Callers can tell this refusal apart
        assert!(strict_json_checker_is_refusal(&failure) && !strict_json_checker_is_refusal("EOF while parsing"));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test - Purpose: A very deep document is left to the existing parser, which has its own depth limit
    fn a_very_deep_document_passes_through_without_a_crash() {
        // Build a document nested one thousand levels - Purpose: Prove the recursion limit protects the walk
        let deep = format!("{}1{}", "[".repeat(1000), "]".repeat(1000));
        // Assert the checker returns normally - Purpose: No stack overflow
        assert!(strict_json_checker_check_text_at(&deep, 0).is_ok());
    }
}
