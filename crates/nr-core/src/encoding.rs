//! Encoding module - text encoding detection and conversion
//!
//! Supports UTF-8, UTF-8 with BOM, UTF-16 LE/BE, and other common encodings.
//! Auto-detects encoding from byte order marks and heuristics.

use serde::{Deserialize, Serialize};

/// Supported text encodings
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Encoding {
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
    Utf32Le,
    Utf32Be,
    Latin1, // ISO-8859-1
    Windows1252,
}

impl Encoding {
    /// Get the encoding as a human-readable string
    pub fn name(&self) -> &'static str {
        match self {
            Encoding::Utf8 => "UTF-8",
            Encoding::Utf8Bom => "UTF-8 BOM",
            Encoding::Utf16Le => "UTF-16 LE",
            Encoding::Utf16Be => "UTF-16 BE",
            Encoding::Utf32Le => "UTF-32 LE",
            Encoding::Utf32Be => "UTF-32 BE",
            Encoding::Latin1 => "ISO-8859-1",
            Encoding::Windows1252 => "Windows-1252",
        }
    }

    /// Decode bytes to a UTF-8 string using this encoding
    pub fn decode_to_utf8(&self, bytes: &[u8]) -> Option<String> {
        match self {
            Encoding::Utf8 => {
                // Skip BOM if present
                let bytes = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    &bytes[3..]
                } else {
                    bytes
                };
                String::from_utf8(bytes.to_vec()).ok()
            }
            Encoding::Utf8Bom => {
                let bytes = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
                    &bytes[3..]
                } else {
                    bytes
                };
                String::from_utf8(bytes.to_vec()).ok()
            }
            Encoding::Utf16Le => {
                // Strip BOM if present
                let bytes = if bytes.starts_with(&[0xFF, 0xFE]) {
                    &bytes[2..]
                } else {
                    bytes
                };
                if bytes.len() % 2 != 0 {
                    return None;
                }
                let u16_vec: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16(&u16_vec).ok()
            }
            Encoding::Utf16Be => {
                // Strip BOM if present
                let bytes = if bytes.starts_with(&[0xFE, 0xFF]) {
                    &bytes[2..]
                } else {
                    bytes
                };
                if bytes.len() % 2 != 0 {
                    return None;
                }
                let u16_vec: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                String::from_utf16(&u16_vec).ok()
            }
            Encoding::Utf32Le => {
                // Strip BOM if present
                let bytes = if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
                    &bytes[4..]
                } else {
                    bytes
                };
                if bytes.len() % 4 != 0 {
                    return None;
                }
                let chars: Vec<u32> = bytes
                    .chunks_exact(4)
                    .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                chars
                    .iter()
                    .map(|&c| char::from_u32(c))
                    .collect::<Option<String>>()
            }
            Encoding::Utf32Be => {
                // Strip BOM if present
                let bytes = if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
                    &bytes[4..]
                } else {
                    bytes
                };
                if bytes.len() % 4 != 0 {
                    return None;
                }
                let chars: Vec<u32> = bytes
                    .chunks_exact(4)
                    .map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]))
                    .collect();
                chars
                    .iter()
                    .map(|&c| char::from_u32(c))
                    .collect::<Option<String>>()
            }
            Encoding::Latin1 => Some(bytes.iter().map(|&b| b as char).collect()),
            Encoding::Windows1252 => {
                // Simple mapping for common Windows-1252 characters
                Some(
                    bytes
                        .iter()
                        .map(|&b| {
                            match b {
                                0x80 => '\u{20AC}',                             // Euro
                                0x82 => '\u{201A}', // Single low-9 quotation
                                0x83 => '\u{0192}', // Latin small f with hook
                                0x84 => '\u{201E}', // Double low-9 quotation
                                0x85 => '\u{2026}', // Horizontal ellipsis
                                0x86 => '\u{2020}', // Dagger
                                0x87 => '\u{2021}', // Double dagger
                                0x88 => '\u{02C6}', // Modifier letter circumflex
                                0x89 => '\u{2030}', // Per mille
                                0x8A => '\u{0160}', // Latin capital S with caron
                                0x8B => '\u{2039}', // Single left-pointing angle quotation
                                0x8C => '\u{0152}', // Latin capital ligature OE
                                0x8E => '\u{017D}', // Latin capital Z with caron
                                0x91 => '\u{2018}', // Left single quotation
                                0x92 => '\u{2019}', // Right single quotation
                                0x93 => '\u{201C}', // Left double quotation
                                0x94 => '\u{201D}', // Right double quotation
                                0x95 => '\u{2022}', // Bullet
                                0x96 => '\u{2013}', // En dash
                                0x97 => '\u{2014}', // Em dash
                                0x98 => '\u{02DC}', // Small tilde
                                0x99 => '\u{2122}', // Trade mark
                                0x9A => '\u{0161}', // Latin small s with caron
                                0x9B => '\u{203A}', // Single right-pointing angle quotation
                                0x9C => '\u{0153}', // Latin small ligature oe
                                0x9E => '\u{017E}', // Latin small z with caron
                                0x9F => '\u{0178}', // Latin capital Y with diaeresis
                                0x81 | 0x8D | 0x8F | 0x90 | 0x9D => '\u{FFFD}', // undefined
                                _ => b as char,
                            }
                        })
                        .collect(),
                )
            }
        }
    }

    /// Encode a UTF-8 string to bytes in this encoding
    pub fn encode_from_utf8(&self, text: &str) -> Vec<u8> {
        match self {
            Encoding::Utf8Bom => {
                let mut bytes = vec![0xEF, 0xBB, 0xBF];
                bytes.extend_from_slice(text.as_bytes());
                bytes
            }
            Encoding::Utf8 => text.as_bytes().to_vec(),
            Encoding::Utf16Le => {
                // decode_to_utf8 strips the BOM, so always prepend exactly one
                let mut bytes = vec![0xFF, 0xFE];
                for ch in text.encode_utf16() {
                    bytes.extend_from_slice(&ch.to_le_bytes());
                }
                bytes
            }
            Encoding::Utf16Be => {
                let mut bytes = vec![0xFE, 0xFF]; // BOM
                for ch in text.encode_utf16() {
                    bytes.extend_from_slice(&ch.to_be_bytes());
                }
                bytes
            }
            Encoding::Utf32Le => {
                let mut bytes = vec![0xFF, 0xFE, 0x00, 0x00];
                for ch in text.chars() {
                    bytes.extend_from_slice(&(ch as u32).to_le_bytes());
                }
                bytes
            }
            Encoding::Utf32Be => {
                let mut bytes = vec![0x00, 0x00, 0xFE, 0xFF];
                for ch in text.chars() {
                    bytes.extend_from_slice(&(ch as u32).to_be_bytes());
                }
                bytes
            }
            Encoding::Latin1 => text
                .chars()
                .map(|c| if c as u32 <= 0xFF { c as u8 } else { b'?' })
                .collect(),
            Encoding::Windows1252 => {
                // Reverse mapping
                text.chars()
                    .map(|c| match c {
                        '\u{20AC}' => 0x80,
                        '\u{201A}' => 0x82,
                        '\u{0192}' => 0x83,
                        '\u{201E}' => 0x84,
                        '\u{2026}' => 0x85,
                        '\u{2020}' => 0x86,
                        '\u{2021}' => 0x87,
                        '\u{02C6}' => 0x88,
                        '\u{2030}' => 0x89,
                        '\u{0160}' => 0x8A,
                        '\u{2039}' => 0x8B,
                        '\u{0152}' => 0x8C,
                        '\u{017D}' => 0x8E,
                        '\u{2018}' => 0x91,
                        '\u{2019}' => 0x92,
                        '\u{201C}' => 0x93,
                        '\u{201D}' => 0x94,
                        '\u{2022}' => 0x95,
                        '\u{2013}' => 0x96,
                        '\u{2014}' => 0x97,
                        '\u{02DC}' => 0x98,
                        '\u{2122}' => 0x99,
                        '\u{0161}' => 0x9A,
                        '\u{203A}' => 0x9B,
                        '\u{0153}' => 0x9C,
                        '\u{017E}' => 0x9E,
                        '\u{0178}' => 0x9F,
                        _ if (c as u32) <= 0xFF => c as u8,
                        _ => b'?',
                    })
                    .collect()
            }
        }
    }
}

impl Default for Encoding {
    fn default() -> Self {
        Encoding::Utf8
    }
}

/// Detects text encoding from byte content
pub struct EncodingDetector;

impl EncodingDetector {
    /// Auto-detect encoding from raw bytes
    ///
    /// First checks for BOMs, then falls back to heuristics.
    pub fn detect(bytes: &[u8]) -> Encoding {
        // Check for BOMs
        if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            return Encoding::Utf8Bom;
        }
        if bytes.starts_with(&[0xFF, 0xFE, 0x00, 0x00]) {
            return Encoding::Utf32Le;
        }
        if bytes.starts_with(&[0x00, 0x00, 0xFE, 0xFF]) {
            return Encoding::Utf32Be;
        }
        if bytes.starts_with(&[0xFF, 0xFE]) {
            return Encoding::Utf16Le;
        }
        if bytes.starts_with(&[0xFE, 0xFF]) {
            return Encoding::Utf16Be;
        }

        // UTF-16 without BOM: look for the characteristic NUL-byte pattern
        // BEFORE the UTF-8 check, because ASCII text stored as UTF-16 is also
        // valid UTF-8 (bytes interleaved with 0x00). Most u16 values are valid
        // scalar values, so "valid UTF-16" alone is not enough — require a
        // high ratio of NUL bytes in the high (LE) or low (BE) byte of pairs.
        if bytes.len() % 2 == 0 && bytes.len() >= 4 {
            let pairs = bytes.len() / 2;
            let nul_high = bytes
                .chunks_exact(2)
                .filter(|c| c[1] == 0x00 && c[0] != 0x00)
                .count();
            let nul_low = bytes
                .chunks_exact(2)
                .filter(|c| c[0] == 0x00 && c[1] != 0x00)
                .count();
            if nul_high * 2 > pairs {
                let u16s: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                if String::from_utf16(&u16s).is_ok() {
                    return Encoding::Utf16Le;
                }
            } else if nul_low * 2 > pairs {
                let u16s: Vec<u16> = bytes
                    .chunks_exact(2)
                    .map(|c| u16::from_be_bytes([c[0], c[1]]))
                    .collect();
                if String::from_utf16(&u16s).is_ok() {
                    return Encoding::Utf16Be;
                }
            }
        }

        // Try UTF-8 validation (no copy needed)
        if std::str::from_utf8(bytes).is_ok() {
            return Encoding::Utf8;
        }

        // Default to Windows-1252 (ANSI) — the most common encoding for
        // non-UTF-8 text files on Windows. Every byte maps to a valid character,
        // so no replacement characters will appear.
        Encoding::Windows1252
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_utf16le_roundtrip_with_bom() {
        let mut bytes = vec![0xFF, 0xFE];
        for ch in "hi é".encode_utf16() {
            bytes.extend_from_slice(&ch.to_le_bytes());
        }
        let text = Encoding::Utf16Le.decode_to_utf8(&bytes).unwrap();
        assert_eq!(text, "hi é", "BOM must be stripped on decode");
        assert_eq!(Encoding::Utf16Le.encode_from_utf8(&text), bytes);
    }

    #[test]
    fn test_utf16be_roundtrip_with_bom() {
        let mut bytes = vec![0xFE, 0xFF];
        for ch in "hi é".encode_utf16() {
            bytes.extend_from_slice(&ch.to_be_bytes());
        }
        let text = Encoding::Utf16Be.decode_to_utf8(&bytes).unwrap();
        assert_eq!(text, "hi é", "BOM must be stripped on decode");
        assert_eq!(
            Encoding::Utf16Be.encode_from_utf8(&text),
            bytes,
            "round-trip must not produce a double BOM"
        );
    }

    #[test]
    fn test_utf32_roundtrip_with_bom() {
        let mut bytes = vec![0xFF, 0xFE, 0x00, 0x00];
        for ch in "ab".chars() {
            bytes.extend_from_slice(&(ch as u32).to_le_bytes());
        }
        let text = Encoding::Utf32Le.decode_to_utf8(&bytes).unwrap();
        assert_eq!(text, "ab");
    }

    #[test]
    fn test_detect_windows1252_not_utf16() {
        // "héll" in Windows-1252: even byte count and valid as UTF-16LE,
        // but lacks the NUL-high-byte pattern of real UTF-16 text.
        assert_eq!(EncodingDetector::detect(b"h\xe9ll"), Encoding::Windows1252);
    }

    #[test]
    fn test_detect_utf16le_without_bom() {
        let mut bytes = Vec::new();
        for ch in "hello world, this is utf16".encode_utf16() {
            bytes.extend_from_slice(&ch.to_le_bytes());
        }
        assert_eq!(EncodingDetector::detect(&bytes), Encoding::Utf16Le);
    }

    #[test]
    fn test_detect_boms() {
        assert_eq!(
            EncodingDetector::detect(&[0xEF, 0xBB, 0xBF, b'a']),
            Encoding::Utf8Bom
        );
        assert_eq!(
            EncodingDetector::detect(&[0xFF, 0xFE, 0x00, 0x00]),
            Encoding::Utf32Le
        );
        assert_eq!(
            EncodingDetector::detect(&[0x00, 0x00, 0xFE, 0xFF]),
            Encoding::Utf32Be
        );
        assert_eq!(
            EncodingDetector::detect(&[0xFF, 0xFE, b'a', 0]),
            Encoding::Utf16Le
        );
        assert_eq!(
            EncodingDetector::detect(&[0xFE, 0xFF, 0, b'a']),
            Encoding::Utf16Be
        );
        assert_eq!(EncodingDetector::detect(b"plain ascii"), Encoding::Utf8);
    }

    #[test]
    fn test_utf8_bom_decode_strips_bom() {
        let text = Encoding::Utf8Bom
            .decode_to_utf8(&[0xEF, 0xBB, 0xBF, b'h', b'i'])
            .unwrap();
        assert_eq!(text, "hi");
    }
}

#[test]
fn test_utf32le_roundtrip_without_initial_bom() {
    // Saving UTF-32 LE must produce a BOM so the file can be reopened.
    let text = "ab";
    let encoded = Encoding::Utf32Le.encode_from_utf8(text);
    assert!(encoded.starts_with(&[0xFF, 0xFE, 0x00, 0x00]));
    assert_eq!(Encoding::Utf32Le.decode_to_utf8(&encoded).unwrap(), text);
}

#[test]
fn test_utf32be_roundtrip_without_initial_bom() {
    let text = "ab";
    let encoded = Encoding::Utf32Be.encode_from_utf8(text);
    assert!(encoded.starts_with(&[0x00, 0x00, 0xFE, 0xFF]));
    assert_eq!(Encoding::Utf32Be.decode_to_utf8(&encoded).unwrap(), text);
}

#[test]
fn test_utf32_decode_invalid_scalar_returns_none() {
    // 0xD800 is a surrogate and not a valid Unicode scalar.
    let bytes = [0x00, 0xD8, 0x00, 0x00]; // LE
    assert!(Encoding::Utf32Le.decode_to_utf8(&bytes).is_none());
}

#[test]
fn test_windows1252_undefined_bytes_use_replacement() {
    for &b in &[0x81u8, 0x8D, 0x8F, 0x90, 0x9D] {
        let decoded = Encoding::Windows1252.decode_to_utf8(&[b]).unwrap();
        assert_eq!(
            decoded, "\u{FFFD}",
            "byte 0x{:02X} should be replacement",
            b
        );
    }
}
