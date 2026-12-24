//! Minimal PNG writer for 8-bit RGBA.
use std::io::{self, Write};

use flate2::{Compression, Crc, write::ZlibEncoder};

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc = Crc::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc.sum().to_be_bytes());
}

pub fn encode(width: u32, height: u32, rgba: &[u8]) -> io::Result<Vec<u8>> {
    let row = width as usize * 4;
    if width == 0 || height == 0 || rgba.len() != row * height as usize {
        return Err(io::Error::other("pixel data does not match the size"));
    }
    let mut pixels = ZlibEncoder::new(Vec::new(), Compression::fast());
    for line in rgba.chunks(row) {
        pixels.write_all(&[0])?; // No filter.
        pixels.write_all(line)?;
    }
    let mut header = [0u8; 13];
    header[..4].copy_from_slice(&width.to_be_bytes());
    header[4..8].copy_from_slice(&height.to_be_bytes());
    header[8..10].copy_from_slice(&[8, 6]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &pixels.finish()?);
    chunk(&mut out, b"IEND", &[]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn writes_a_readable_image() {
        let png = encode(2, 1, &[1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        let length = u32::from_be_bytes(png[33..37].try_into().unwrap()) as usize;
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&png[41..41 + length])
            .read_to_end(&mut raw)
            .unwrap();
        assert_eq!(raw, [0, 1, 2, 3, 4, 5, 6, 7, 8]);
        assert!(encode(2, 2, &[0; 4]).is_err());
    }
}
