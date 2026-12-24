// Module strict_yaml_reader: reads YAML into a JSON value and refuses any mapping that repeats a key - Purpose: Enforce the repeated key rule once, for every contract, manifest, waiver file, and declaration the tool reads
// Import the serde traits for building a value by hand - Purpose: Write a visitor that sees every key as it arrives
use serde::de::{Deserialize, Deserializer, Error, MapAccess, SeqAccess, Visitor};
// Import the JSON value and map types - Purpose: Build the same value the tool built before this rule
use serde_json::{Map, Number, Value};
// Import the formatter type - Purpose: Name the visitor's expectation
use std::fmt;
// Define the refusal prefix constant - Purpose: Give the refusal one fixed opening that callers can recognize without a second error type
pub const REPEATED_KEY_PREFIX: &str = "the mapping repeats the key";
// Define the longest key text shown in a refusal - Purpose: Never print more than the key, even when the key is enormous
const LONGEST_SHOWN_KEY: usize = 200;
// Define a wrapper around a JSON value - Purpose: Give the strict reading its own Deserialize implementation without touching serde_json
struct StrictValue(Value);
// Define the visitor that builds a strict value - Purpose: Hold the code that watches every mapping for a repeated key
struct StrictVisitor;
// Implement Deserialize for the wrapper - Purpose: Let serde_yaml_ng drive the visitor
impl<'de> Deserialize<'de> for StrictValue {
    // Define the deserialize method - Purpose: Ask the YAML reader for whatever comes next and let the visitor build it
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Hand the visitor to the reader - Purpose: Build the value in one pass
        deserializer.deserialize_any(StrictVisitor)
    }
}
// Function strict_yaml_reader_shown_key takes a key and returns the text to print - Purpose: Name the key exactly as written, cut only when it is very long
// Define a function called strict_yaml_reader_shown_key - Purpose: Prepare the key for the message
fn strict_yaml_reader_shown_key(key: &str) -> String {
    // Conditional block: a very long key is cut - Purpose: Keep the message short and never echo a large part of the file
    // Compare the length with the limit - Purpose: Detect a long key
    if key.chars().count() > LONGEST_SHOWN_KEY {
        // Return the first characters and a mark that the key goes on - Purpose: Still name the key
        return format!("{:?}...", key.chars().take(LONGEST_SHOWN_KEY).collect::<String>());
    }
    // Return the key in quotes - Purpose: Show the key exactly, with control characters made visible
    format!("{:?}", key)
}
// Define a visitor that reads one key as text and refuses it when the mapping already holds it - Purpose: Raise the refusal while the YAML reader is on the key itself, so the reported position is the repeated key
struct KeyVisitor<'a> { map: &'a Map<String, Value> }
// Implement the key visitor - Purpose: Accept only text keys, as the JSON value reader does
impl<'de, 'a> Visitor<'de> for KeyVisitor<'a> {
    // Name the key type - Purpose: Keys are text in the tool
    type Value = String;
    // Say what is expected - Purpose: Give serde a sentence for its own error messages
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result { formatter.write_str("a string key") }
    // Accept a text key unless it repeats - Purpose: The check itself
    fn visit_str<E: Error>(self, value: &str) -> Result<String, E> {
        // Conditional block: a key already present is a repeat - Purpose: Refuse instead of letting the last value win
        // Check whether this mapping already holds the key - Purpose: Detect the repeat, comparing keys as the tool sees them
        if self.map.contains_key(value) {
            // Return the refusal naming the key - Purpose: The YAML reader adds the position of the key
            return Err(E::custom(format!("{} {}", REPEATED_KEY_PREFIX, strict_yaml_reader_shown_key(value))));
        }
        // Return the key text - Purpose: Hand it to the map builder
        Ok(value.to_string())
    }
}
// Define a seed that reads a key through the key visitor - Purpose: Pass the map built so far to the key check
struct KeySeed<'a> { map: &'a Map<String, Value> }
// Implement the seed - Purpose: Let next_key_seed use the key visitor
impl<'de, 'a> serde::de::DeserializeSeed<'de> for KeySeed<'a> {
    // Name the produced type - Purpose: A text key
    type Value = String;
    // Define the deserialize method - Purpose: Ask for a string key in the way serde_json does
    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<String, D::Error> {
        // Hand the key visitor to the reader - Purpose: Check the key as it is read
        deserializer.deserialize_str(KeyVisitor { map: self.map })
    }
}
// Implement the visitor - Purpose: Mirror what serde_json builds for every kind of YAML node
impl<'de> Visitor<'de> for StrictVisitor {
    // Name the value type - Purpose: The visitor produces a strict value
    type Value = StrictValue;
    // Say what is expected - Purpose: Give serde a sentence for its own error messages
    fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result { formatter.write_str("any valid YAML value") }
    // Build a boolean - Purpose: Same as the JSON value reader
    fn visit_bool<E>(self, value: bool) -> Result<StrictValue, E> { Ok(StrictValue(Value::Bool(value))) }
    // Build a signed number - Purpose: Same as the JSON value reader
    fn visit_i64<E>(self, value: i64) -> Result<StrictValue, E> { Ok(StrictValue(Value::Number(value.into()))) }
    // Build an unsigned number - Purpose: Same as the JSON value reader
    fn visit_u64<E>(self, value: u64) -> Result<StrictValue, E> { Ok(StrictValue(Value::Number(value.into()))) }
    // Build a decimal number, or null when it has no JSON form - Purpose: Same as the JSON value reader
    fn visit_f64<E>(self, value: f64) -> Result<StrictValue, E> { Ok(StrictValue(Number::from_f64(value).map_or(Value::Null, Value::Number))) }
    // Build text from a borrowed string - Purpose: Same as the JSON value reader
    fn visit_str<E>(self, value: &str) -> Result<StrictValue, E> { Ok(StrictValue(Value::String(value.to_string()))) }
    // Build text from an owned string - Purpose: Same as the JSON value reader
    fn visit_string<E>(self, value: String) -> Result<StrictValue, E> { Ok(StrictValue(Value::String(value))) }
    // Build null from a missing value - Purpose: Same as the JSON value reader
    fn visit_none<E>(self) -> Result<StrictValue, E> { Ok(StrictValue(Value::Null)) }
    // Build a value from a present optional - Purpose: Same as the JSON value reader
    fn visit_some<D: Deserializer<'de>>(self, deserializer: D) -> Result<StrictValue, D::Error> { StrictValue::deserialize(deserializer) }
    // Build null from an empty value - Purpose: Same as the JSON value reader
    fn visit_unit<E>(self) -> Result<StrictValue, E> { Ok(StrictValue(Value::Null)) }
    // Build a list, checking each element, which may itself hold mappings - Purpose: Reach mappings inside sequences
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<StrictValue, A::Error> {
        // Create an empty list - Purpose: Collect the elements in order
        let mut items: Vec<Value> = Vec::new();
        // Loop block: read each element in turn - Purpose: Visit every element, however deep
        // Take the next element while there is one - Purpose: Walk the whole sequence
        while let Some(item) = access.next_element::<StrictValue>()? {
            // Keep the element - Purpose: Preserve the document order
            items.push(item.0);
        }
        // Return the list - Purpose: Hand the finished value to the caller
        Ok(StrictValue(Value::Array(items)))
    }
    // Build a mapping and refuse a key that has already been seen in it - Purpose: The whole rule, applied at every nesting level
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<StrictValue, A::Error> {
        // Create an empty map - Purpose: Collect the pairs of this one mapping only
        let mut map: Map<String, Value> = Map::new();
        // Loop block: read each key in turn - Purpose: See every key of this mapping as it arrives
        // Take the next key as text and refuse it when it repeats - Purpose: Keep the tool's key model unchanged and see every key of this mapping
        while let Some(key) = access.next_key_seed(KeySeed { map: &map })? {
            // Read the value, which may be a mapping of its own - Purpose: Check the deeper levels too
            let value = access.next_value::<StrictValue>()?;
            // Store the pair - Purpose: Build the same map as before
            map.insert(key, value.0);
        }
        // Return the mapping - Purpose: Hand the finished value to the caller
        Ok(StrictValue(Value::Object(map)))
    }
}
// Function strict_yaml_reader_parse_at takes YAML text and the number of lines that come before it in its file and returns a JSON value or a plain-English failure - Purpose: The one place the tool reads YAML, with positions that count from the top of the file
// Define a function called strict_yaml_reader_parse_at - Purpose: Read YAML and refuse repeated keys
pub fn strict_yaml_reader_parse_at(text: &str, lines_before: usize) -> Result<Value, String> {
    // Read through the visitor - Purpose: Build the value and watch every mapping
    let result = serde_yaml_ng::from_str::<StrictValue>(text);
    // Conditional block: on success return the value - Purpose: The normal path
    // Check for success - Purpose: Detect the normal path
    if let Ok(strict) = result { return Ok(strict.0); }
    // Take the failure text - Purpose: Report it
    let failure = result.err().map(|failure| failure.to_string()).unwrap_or_default();
    // Conditional block: move the position of a repeated key refusal to file lines - Purpose: A part of a multi document file reports lines of the whole file
    // Check for the refusal and a position - Purpose: Only these messages carry a position that is ours to adjust
    if let (true, Some(cut)) = (strict_yaml_reader_is_repeated_key_refusal(&failure), failure.rfind(" at line ")) {
        // Split the message and the position - Purpose: Adjust only the line number
        let (message, position) = failure.split_at(cut);
        // Read the line number from the position text - Purpose: Add the offset to it
        let line: usize = position.trim_start_matches(" at line ").split(' ').next().and_then(|digits| digits.parse().ok()).unwrap_or(0);
        // Take the column text after the line - Purpose: Keep it as the reader gave it
        let column = position.split(" column ").nth(1).unwrap_or("1");
        // Return the message with the adjusted position - Purpose: Name the line in the whole file
        return Err(format!("{} at line {} column {}", message, line + lines_before, column));
    }
    // Return the failure unchanged - Purpose: Other failures keep their wording
    Err(failure)
}
// Function strict_yaml_reader_parse takes YAML text and returns a JSON value or a plain-English failure - Purpose: The common case of a whole file
// Define a function called strict_yaml_reader_parse - Purpose: Read a whole document
pub fn strict_yaml_reader_parse(text: &str) -> Result<Value, String> {
    // Read with no lines before - Purpose: Positions count from the top
    strict_yaml_reader_parse_at(text, 0)
}
// Function strict_yaml_reader_is_repeated_key_refusal takes a failure text and returns true for a repeated key refusal - Purpose: Let a reader that skips unreadable parts still stop on this refusal
// Define a function called strict_yaml_reader_is_repeated_key_refusal - Purpose: Recognize the refusal
pub fn strict_yaml_reader_is_repeated_key_refusal(failure: &str) -> bool {
    // Return whether the text holds the refusal sentence - Purpose: The YAML reader may put the path of a nested mapping in front of it, so look anywhere in the text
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
    // Define a test about the three nesting forms - Purpose: A repeat is refused at the top, in a nested mapping, and in a mapping inside a list
    fn a_repeated_key_is_refused_at_every_nesting_level() {
        // Check the top level - Purpose: The simplest case
        assert!(strict_yaml_reader_parse("a: 1\nb: 2\na: 3\n").unwrap_err().contains("the mapping repeats the key \"a\""));
        // Check a nested mapping - Purpose: Deeper levels count
        assert!(strict_yaml_reader_parse("outer:\n  inner: 1\n  inner: 2\n").unwrap_err().contains("\"inner\""));
        // Check a mapping inside a list - Purpose: Sequences do not hide a repeat
        assert!(strict_yaml_reader_parse("items:\n  - id: 1\n    id: 2\n").unwrap_err().contains("\"id\""));
        // Check a flow style mapping - Purpose: The short form is checked too
        assert!(strict_yaml_reader_parse("items: [{id: 1, id: 2}]\n").unwrap_err().contains("\"id\""));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test about keys that only look the same - Purpose: The same key in two different mappings is accepted, and keys equal as text collide
    fn the_same_key_in_different_mappings_is_accepted_and_text_equal_keys_collide() {
        // Check two sibling mappings - Purpose: Different mappings never clash
        assert!(strict_yaml_reader_parse("first:\n  id: 1\nsecond:\n  id: 2\nlist:\n  - id: 1\n  - id: 2\n").is_ok());
        // Check the plain key one against the quoted key one - Purpose: The tool keeps every key as text, so these two would silently merge and are refused
        assert!(strict_yaml_reader_parse("1: a\n\"1\": b\n").is_err());
        // Check the merge key written twice - Purpose: The tool does not support merge keys, so the two are ordinary repeated keys
        assert!(strict_yaml_reader_parse("<<: {a: 1}\n<<: {b: 2}\n").unwrap_err().contains("\"<<\""));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test about the message - Purpose: The message names the key and the place and nothing else
    fn the_refusal_names_the_key_and_the_line_and_is_recognized() {
        // Take the failure - Purpose: Inspect it
        let failure = strict_yaml_reader_parse("a: 1\nb: SECRETVALUE\nb: 2\n").unwrap_err();
        // Assert the key and the position are present - Purpose: Tell the reader where to look
        assert!(failure.contains("\"b\"") && failure.contains("at line 3 column 1"), "{}", failure);
        // Assert a later part of a file reports lines of the whole file - Purpose: The manifest reader passes the lines before each part
        assert!(strict_yaml_reader_parse_at("a: 1\na: 2\n", 10).unwrap_err().contains("at line 12 column 1"));
        // Assert no other content is echoed - Purpose: Never print more than the key
        assert!(!failure.contains("SECRETVALUE"));
        // Assert the recognizer works and ignores other failures - Purpose: The manifest reader relies on it
        assert!(strict_yaml_reader_is_repeated_key_refusal(&failure) && !strict_yaml_reader_is_repeated_key_refusal("did not find expected key"));
        // Assert a very long key is cut - Purpose: Bound the message
        assert!(strict_yaml_reader_parse(&format!("{k}: 1\n{k}: 2\n", k = "k".repeat(1000))).unwrap_err().len() < 400);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test about equality with the old reader on odd but valid documents - Purpose: Chicago style check that scalars, nulls, anchors, and empty text read as before
    fn valid_documents_read_exactly_as_the_old_reader_read_them() {
        // Loop block: compare each sample - Purpose: Cover every scalar kind
        // For each sample document - Purpose: Compare the two readers
        for sample in ["", "a: 1", "a: ~\nb: true\nc: 1.5\nd: .nan\ne: 'x'\n", "a: &x {b: 1}\nc: *x\n", "- 1\n- [a, {b: c}]\n", "1: a\ntrue: b\n~: c\n", "k: 18446744073709551615\nj: -9223372036854775808\n"] {
            // Assert the two results agree - Purpose: No change for valid documents
            assert_eq!(strict_yaml_reader_parse(sample).map_err(|_| ()), serde_yaml_ng::from_str::<Value>(sample).map_err(|_| ()), "{}", sample);
        }
    }
}
