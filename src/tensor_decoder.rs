// Module tensor_decoder: reads the small constant tensors of a TensorFlow graph - Purpose: Learn which axes a reduction uses and which file a table loads, without running anything
// Import the result type - Purpose: Return decoding failures in the shared form
use crate::error_model::Outcome;
// Import the decoder helpers - Purpose: Walk the tensor message
use crate::protocol_buffer_reader::{protocol_buffer_reader_packed_varints, protocol_buffer_reader_parse_fields, protocol_buffer_reader_text, WireValue};
// Derive debug printing, cloning, and defaults - Purpose: Let callers hold empty results
#[derive(Debug, Clone, Default)]
// Define a structure called DecodedConstant - Purpose: Hold what could be read from a constant tensor
pub struct DecodedConstant {
    // Field integers - Purpose: Whole number values such as reduction axes
    pub integers: Vec<i64>,
    // Field strings - Purpose: Text values such as vocabulary file names
    pub strings: Vec<String>,
    // Field floats - Purpose: Numbers used as arithmetic operands, such as a mean or an identity value
    pub floats: Vec<f64>,
}
// Function tensor_decoder_half_to_f64 takes a half precision bit pattern and returns its number - Purpose: Read a DT_HALF constant used as an arithmetic operand
pub fn tensor_decoder_half_to_f64(bits: u16) -> f64 {
    // Read the sign, exponent, and mantissa - Purpose: The three parts of a half precision number
    let (sign, exponent, mantissa) = (if bits & 0x8000 != 0 { -1.0 } else { 1.0 }, ((bits >> 10) & 0x1f) as i32, (bits & 0x3ff) as f64);
    // Choose by the exponent - Purpose: Zero and the smallest numbers are written differently from the rest
    if exponent == 0 {
        // A zero exponent means a subnormal number, or zero itself - Purpose: Neither has the usual leading one
        sign * mantissa * 2f64.powi(-24)
    // Check for the highest exponent - Purpose: It marks infinity, or not a number
    } else if exponent == 0x1f {
        // A nonzero mantissa marks not a number - Purpose: Otherwise it is infinity
        if mantissa == 0.0 { sign * f64::INFINITY } else { f64::NAN }
    // Otherwise it is an ordinary number - Purpose: Read it with its own bias
    } else {
        // The leading one is implied, and the bias is fifteen - Purpose: Convert the exponent and mantissa together
        sign * (1.0 + mantissa / 1024.0) * 2f64.powi(exponent - 15)
    }
}
// Function tensor_decoder_bfloat16_to_f64 takes a bfloat16 bit pattern and returns its number - Purpose: Read a DT_BFLOAT16 constant used as an arithmetic operand
pub fn tensor_decoder_bfloat16_to_f64(bits: u16) -> f64 {
    // Place the sixteen bits in the upper half of a single precision number - Purpose: bfloat16 is single precision with its lower mantissa bits dropped
    f32::from_bits((bits as u32) << 16) as f64
}
// Function tensor_decoder_decode_constant takes the bytes of a TensorProto and returns its integer and text values - Purpose: Read axes and file names from constant operations
// Define a function called tensor_decoder_decode_constant - Purpose: Decode one constant tensor
pub fn tensor_decoder_decode_constant(bytes: &[u8], location: &str) -> Outcome<DecodedConstant> {
    // Create an empty result - Purpose: Collect values
    let mut decoded = DecodedConstant::default();
    // Create a number called data_type with initial value zero - Purpose: Know how to read raw content
    let mut data_type: u64 = 0;
    // Create empty raw content - Purpose: Hold tensor_content bytes
    let mut content: &[u8] = &[];
    // Create an empty half precision bit list - Purpose: Field thirteen holds DT_HALF and DT_BFLOAT16 values this way, each zero-extended into a whole number
    let mut half_bits: Vec<u16> = Vec::new();
    // Loop block: for each field of the tensor, collect the values it holds - Purpose: Support both packed lists and raw content
    // For each field - Purpose: Visit the whole message
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number and value shape - Purpose: Handle each storage form
        // Select by number and value - Purpose: Pick the right decoder
        match (field.number, field.value) {
            // Field one is the data type - Purpose: Remember it for raw content
            (1, WireValue::Varint(kind)) => data_type = kind,
            // Field four is the raw content - Purpose: Remember it for decoding below
            (4, WireValue::Bytes(raw)) => content = raw,
            // Fields seven and ten hold packed integers - Purpose: Read the integer list
            (7, WireValue::Bytes(packed)) | (10, WireValue::Bytes(packed)) => decoded.integers.extend(protocol_buffer_reader_packed_varints(packed, location)?),
            // Unpacked integers arrive one by one - Purpose: Read them too
            (7, WireValue::Varint(number)) | (10, WireValue::Varint(number)) => decoded.integers.push(number as i64),
            // Field eight holds strings - Purpose: Read file names
            (8, value) => decoded.strings.extend(protocol_buffer_reader_text(&value)),
            // Field five holds single precision numbers, packed - Purpose: Read a constant used as an arithmetic operand
            (5, WireValue::Bytes(packed)) => decoded.floats.extend(packed.chunks_exact(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])) as f64)),
            // Field five holds a single precision number, written on its own - Purpose: Read a writer that does not pack a lone value
            (5, WireValue::Fixed(bits)) => decoded.floats.push(f32::from_bits(bits as u32) as f64),
            // Field six holds double precision numbers, packed - Purpose: Read a constant used as an arithmetic operand
            (6, WireValue::Bytes(packed)) => decoded.floats.extend(packed.chunks_exact(8).map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))),
            // Field six holds a double precision number, written on its own - Purpose: Read a writer that does not pack a lone value
            (6, WireValue::Fixed(bits)) => decoded.floats.push(f64::from_bits(bits)),
            // Field thirteen holds half precision numbers, packed as whole numbers - Purpose: Read a constant stored at half precision
            (13, WireValue::Bytes(packed)) => half_bits.extend(protocol_buffer_reader_packed_varints(packed, location)?.into_iter().map(|number| number as u16)),
            // Field thirteen holds a half precision number, written on its own - Purpose: Read a writer that does not pack a lone value
            (13, WireValue::Varint(number)) => half_bits.push(number as u16),
            // Ignore other fields - Purpose: Tolerate shapes and versions
            _ => {}
        }
    }
    // Conditional block: raw content of 32-bit or 64-bit integers is decoded when no list was given - Purpose: Support the common raw form
    // Check for integer raw content - Purpose: Detect when raw decoding applies
    if decoded.integers.is_empty() && (data_type == 3 || data_type == 9) {
        // Choose the integer width - Purpose: Know how many bytes make one number
        let width = if data_type == 3 { 4 } else { 8 };
        // Loop block: for each chunk of the right width, decode a little-endian integer - Purpose: Read every value
        // For each chunk - Purpose: Visit each number
        for chunk in content.chunks_exact(width) {
            // Create a number called value with initial value zero - Purpose: Assemble the bytes
            let mut value: i64 = 0;
            // Add each byte at its shift - Purpose: Build the little-endian value
            for (index, byte) in chunk.iter().enumerate() { value |= (*byte as i64) << (8 * index); }
            // Conditional block: sign-extend 32-bit values - Purpose: Read negative axes correctly
            // Check the sign bit of a 32-bit value - Purpose: Detect negatives
            if width == 4 && value >= 1 << 31 {
                // Subtract two to the power of 32 - Purpose: Convert to a negative number
                value -= 1 << 32;
            }
            // Add the value - Purpose: Keep it for the caller
            decoded.integers.push(value);
        }
    }
    // Conditional block: raw content of single or double precision numbers is decoded when no list was given - Purpose: Support the common raw form
    // Check for float raw content - Purpose: Detect when raw decoding applies
    if decoded.floats.is_empty() && (data_type == 1 || data_type == 2) {
        // Decode single precision raw content - Purpose: Field one is DT_FLOAT
        if data_type == 1 { decoded.floats.extend(content.chunks_exact(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])) as f64)); }
        // Decode double precision raw content - Purpose: Field two is DT_DOUBLE
        else { decoded.floats.extend(content.chunks_exact(8).map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))); }
    }
    // Conditional block: half precision values are decoded only for the two sixteen bit float types - Purpose: Tell which bit layout applies
    // Check for a half precision type - Purpose: DT_HALF is nineteen, DT_BFLOAT16 is fourteen
    if data_type == 19 || data_type == 14 {
        // Choose the conversion - Purpose: The two types place their sign, exponent, and mantissa differently
        let convert = if data_type == 19 { tensor_decoder_half_to_f64 } else { tensor_decoder_bfloat16_to_f64 };
        // Conditional block: the packed whole-number list is read first when present - Purpose: A writer that names this type's own field is trusted over raw content
        // Check for a packed list - Purpose: Field thirteen already holds every value
        if !half_bits.is_empty() { decoded.floats.extend(half_bits.iter().map(|bits| convert(*bits))); }
        // Otherwise read the raw content, two bytes per value - Purpose: Support the common raw form
        else { decoded.floats.extend(content.chunks_exact(2).map(|chunk| convert(u16::from_le_bytes(chunk.try_into().unwrap_or([0; 2]))))); }
    }
    // Return the decoded values - Purpose: Hand them to the caller
    Ok(decoded)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the Chicago style decoder tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called reads_raw_and_packed_integers_and_strings - Purpose: Check each storage form
    fn reads_raw_and_packed_integers_and_strings() {
        // Create a tensor with raw content holding 0 and -1 as 32-bit integers - Purpose: Provide real encoded input
        let raw_int32 = [0x08, 0x03, 0x22, 0x08, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff];
        // Assert both values - Purpose: Check raw decoding and sign extension
        assert_eq!(tensor_decoder_decode_constant(&raw_int32, "memory").unwrap().integers, vec![0, -1]);
        // Create a tensor with packed integers 0 and 1 in field seven - Purpose: Provide a packed list
        let packed = [0x3a, 0x02, 0x00, 0x01];
        // Assert both values - Purpose: Check packed decoding
        assert_eq!(tensor_decoder_decode_constant(&packed, "memory").unwrap().integers, vec![0, 1]);
        // Create a tensor with one string abc in field eight - Purpose: Provide a string
        let text = [0x42, 0x03, b'a', b'b', b'c'];
        // Assert the string - Purpose: Check string decoding
        assert_eq!(tensor_decoder_decode_constant(&text, "memory").unwrap().strings, vec!["abc"]);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called reads_half_precision_raw_content - Purpose: A DT_HALF constant of exactly one must still read as a number
    fn reads_half_precision_raw_content() {
        // Create a tensor with data type 19, DT_HALF, and raw content holding 1.0 as a half precision bit pattern - Purpose: Provide real encoded input
        let raw_half = [0x08, 19, 0x22, 0x02, 0x00, 0x3c];
        // Assert the value - Purpose: Check half precision raw decoding
        assert_eq!(tensor_decoder_decode_constant(&raw_half, "memory").unwrap().floats, vec![1.0]);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called converts_every_half_precision_bit_pattern_this_tool_relies_on - Purpose: The identity check depends on zero, one, and their negatives reading correctly
    fn converts_every_half_precision_bit_pattern_this_tool_relies_on() {
        // Assert the half precision bit patterns for zero, one, minus one, and minus zero - Purpose: Every one the identity check could meet
        assert_eq!(tensor_decoder_half_to_f64(0x0000), 0.0);
        // Assert one - Purpose: The multiplicative identity
        assert_eq!(tensor_decoder_half_to_f64(0x3c00), 1.0);
        // Assert minus one - Purpose: Not an identity, but must still read correctly
        assert_eq!(tensor_decoder_half_to_f64(0xbc00), -1.0);
        // Assert minus zero - Purpose: Still the additive identity
        assert_eq!(tensor_decoder_half_to_f64(0x8000), -0.0);
        // Assert the bfloat16 bit patterns for the same four values - Purpose: bfloat16 shares none of half precision's bit layout
        assert_eq!(tensor_decoder_bfloat16_to_f64(0x0000), 0.0);
        // Assert one - Purpose: The multiplicative identity, written as bfloat16's own bit pattern
        assert_eq!(tensor_decoder_bfloat16_to_f64(0x3f80), 1.0);
        // Assert minus one - Purpose: Not an identity, but must still read correctly
        assert_eq!(tensor_decoder_bfloat16_to_f64(0xbf80), -1.0);
    }
}
