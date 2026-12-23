//! Base64 as Node reads it, for the files a page sends in a JSON body.
use base64::{
    Engine,
    alphabet::STANDARD,
    engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig},
};

/// Without its padding, and whatever the bits left over.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &STANDARD,
    GeneralPurposeConfig::new()
        .with_decode_allow_trailing_bits(true)
        .with_decode_padding_mode(DecodePaddingMode::RequireNone),
);

/// The bytes `text` holds: both alphabets, what isn't a letter of theirs
/// skipped, up to the first `=`.
pub fn bytes_in(text: &str) -> Vec<u8> {
    let mut letters: Vec<u8> = text
        .bytes()
        .take_while(|letter| *letter != b'=')
        .filter_map(|letter| match letter {
            b'-' => Some(b'+'),
            b'_' => Some(b'/'),
            b'+' | b'/' => Some(letter),
            _ => letter.is_ascii_alphanumeric().then_some(letter),
        })
        .collect();
    // A letter alone holds less than a byte.
    if letters.len() % 4 == 1 {
        letters.pop();
    }
    BASE64.decode(letters).unwrap_or_default()
}
