//! Decoding and encoding of text files. Unknown encodings are refused, never guessed,
//! so that saving cannot silently damage a file.
use crate::{Error, Result};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf8Bom,
    Utf16Le,
    Utf16Be,
}

impl Encoding {
    pub fn name(self) -> &'static str {
        match self {
            Self::Utf8 => "UTF-8",
            Self::Utf8Bom => "UTF-8 with BOM",
            Self::Utf16Le => "UTF-16 LE",
            Self::Utf16Be => "UTF-16 BE",
        }
    }
}

fn binary() -> Error {
    Error::Corrupt("not a UTF-8 or UTF-16 text file".into())
}

pub fn decode(bytes: &[u8]) -> Result<(String, Encoding)> {
    let utf16 = |rest: &[u8], big: bool| -> Result<String> {
        if !rest.len().is_multiple_of(2) {
            return Err(binary());
        }
        let units = rest.as_chunks::<2>().0.iter().map(|c| {
            let pair = [c[0], c[1]];
            if big {
                u16::from_be_bytes(pair)
            } else {
                u16::from_le_bytes(pair)
            }
        });
        char::decode_utf16(units)
            .collect::<std::result::Result<_, _>>()
            .map_err(|_| binary())
    };
    let (text, encoding) = match bytes {
        [0xFF, 0xFE, rest @ ..] => (utf16(rest, false)?, Encoding::Utf16Le),
        [0xFE, 0xFF, rest @ ..] => (utf16(rest, true)?, Encoding::Utf16Be),
        [0xEF, 0xBB, 0xBF, rest @ ..] => (
            String::from_utf8(rest.to_vec()).map_err(|_| binary())?,
            Encoding::Utf8Bom,
        ),
        _ => (
            String::from_utf8(bytes.to_vec()).map_err(|_| binary())?,
            Encoding::Utf8,
        ),
    };
    if text.contains('\0') {
        return Err(binary());
    }
    Ok((text, encoding))
}

pub fn encode(text: &str, encoding: Encoding) -> Vec<u8> {
    let wide = |big: bool| {
        std::iter::once(0xFEFFu16)
            .chain(text.encode_utf16())
            .flat_map(|u| {
                if big {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                }
            })
            .collect()
    };
    match encoding {
        Encoding::Utf8 => text.as_bytes().to_vec(),
        Encoding::Utf8Bom => [&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat(),
        Encoding::Utf16Le => wide(false),
        Encoding::Utf16Be => wide(true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_encoding_round_trips() {
        for e in [
            Encoding::Utf8,
            Encoding::Utf8Bom,
            Encoding::Utf16Le,
            Encoding::Utf16Be,
        ] {
            let bytes = encode("বাংলা 😀\r\n", e);
            assert_eq!(decode(&bytes).unwrap(), ("বাংলা 😀\r\n".to_string(), e));
        }
        assert!(decode(&[0x80, 0x81]).is_err());
        assert!(decode(b"a\0b").is_err());
    }
}
