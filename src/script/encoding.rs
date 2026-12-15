//! Text encodings a Script file may use, detected from its byte order mark.

/// The encoding a Script was read in, reused when it is saved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum TextEncoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

const UTF8_BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];
const UTF16_LE_BOM: [u8; 2] = [0xFF, 0xFE];
const UTF16_BE_BOM: [u8; 2] = [0xFE, 0xFF];

/// The bytes are not text in a supported encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotText;

/// Decodes UTF-8 (with or without BOM) or UTF-16 with a BOM.
pub fn decode(bytes: &[u8]) -> Result<(String, TextEncoding), NotText> {
    if let Some(rest) = bytes.strip_prefix(&UTF8_BOM) {
        let text = std::str::from_utf8(rest).map_err(|_| NotText)?;
        return Ok((text.to_owned(), TextEncoding::Utf8Bom));
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_LE_BOM) {
        return decode_utf16(rest, u16::from_le_bytes).map(|t| (t, TextEncoding::Utf16Le));
    }
    if let Some(rest) = bytes.strip_prefix(&UTF16_BE_BOM) {
        return decode_utf16(rest, u16::from_be_bytes).map(|t| (t, TextEncoding::Utf16Be));
    }
    let text = std::str::from_utf8(bytes).map_err(|_| NotText)?;
    Ok((text.to_owned(), TextEncoding::Utf8))
}

/// Decodes as UTF-8, replacing anything unreadable with U+FFFD. Saving then writes UTF-8.
pub fn decode_lossy(bytes: &[u8]) -> String {
    let rest = bytes.strip_prefix(&UTF8_BOM).unwrap_or(bytes);
    String::from_utf8_lossy(rest).into_owned()
}

pub fn encode(text: &str, encoding: TextEncoding) -> Vec<u8> {
    match encoding {
        TextEncoding::Utf8 => text.as_bytes().to_vec(),
        TextEncoding::Utf8Bom => [UTF8_BOM.as_slice(), text.as_bytes()].concat(),
        TextEncoding::Utf16Le => encode_utf16(&UTF16_LE_BOM, text, u16::to_le_bytes),
        TextEncoding::Utf16Be => encode_utf16(&UTF16_BE_BOM, text, u16::to_be_bytes),
    }
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, NotText> {
    if !bytes.len().is_multiple_of(2) {
        return Err(NotText);
    }
    let units = bytes.chunks_exact(2).map(|pair| unit([pair[0], pair[1]]));
    char::decode_utf16(units)
        .collect::<Result<String, _>>()
        .map_err(|_| NotText)
}

fn encode_utf16(bom: &[u8], text: &str, bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
    let mut out = bom.to_vec();
    out.extend(text.encode_utf16().flat_map(bytes));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_utf8() {
        assert_eq!(
            decode("héllo".as_bytes()),
            Ok(("héllo".into(), TextEncoding::Utf8))
        );
    }

    #[test]
    fn utf8_bom_is_stripped_and_remembered() {
        let bytes = [UTF8_BOM.as_slice(), b"hi"].concat();
        assert_eq!(decode(&bytes), Ok(("hi".into(), TextEncoding::Utf8Bom)));
    }

    #[test]
    fn utf16_both_byte_orders() {
        for encoding in [TextEncoding::Utf16Le, TextEncoding::Utf16Be] {
            let bytes = encode("Grüße [PAUSE] 👋", encoding);
            assert_eq!(decode(&bytes), Ok(("Grüße [PAUSE] 👋".into(), encoding)));
        }
    }

    #[test]
    fn invalid_utf8_without_bom_is_not_text() {
        assert_eq!(decode(&[0x61, 0xC3, 0x28]), Err(NotText));
    }

    #[test]
    fn odd_length_or_broken_utf16_is_not_text() {
        assert_eq!(decode(&[0xFF, 0xFE, 0x61]), Err(NotText));
        // A lone high surrogate.
        assert_eq!(decode(&[0xFF, 0xFE, 0x00, 0xD8]), Err(NotText));
    }

    #[test]
    fn lossy_decode_replaces_bad_bytes() {
        assert_eq!(decode_lossy(&[0x61, 0xFF, 0x62]), "a\u{FFFD}b");
    }

    #[test]
    fn every_encoding_round_trips() {
        for encoding in [
            TextEncoding::Utf8,
            TextEncoding::Utf8Bom,
            TextEncoding::Utf16Le,
            TextEncoding::Utf16Be,
        ] {
            let text = "Line one\nLine two – ✓";
            assert_eq!(
                decode(&encode(text, encoding)),
                Ok((text.to_owned(), encoding))
            );
        }
    }
}
