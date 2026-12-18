use crate::{invalid, read_varint, write_varint};
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit};
use anyhow::{Result, ensure};
use flate2::{Compression, Decompress, FlushDecompress, Status, write::ZlibEncoder};
use std::io::{Read, Write};

const MAX_FRAME: usize = 0x1fffff;
const MAX_DATA: usize = 8 * 1024 * 1024;

pub type Encoder = cfb8::Encryptor<aes::Aes128>;
pub type Decoder = cfb8::Decryptor<aes::Aes128>;

pub struct Ciphers {
    pub rx: Decoder,
    pub tx: Encoder,
}

impl Ciphers {
    pub fn new(rx: [u8; 16], tx: [u8; 16], iv: [u8; 32]) -> Self {
        Self {
            rx: Decoder::new_from_slices(&rx, &iv[..16]).unwrap(),
            tx: Encoder::new_from_slices(&tx, &iv[16..]).unwrap(),
        }
    }
}

pub struct Wire<S> {
    pub(crate) stream: S,
    pub crypto: Option<Ciphers>,
    pub threshold: Option<usize>,
}

impl<S: Read + Write> Wire<S> {
    pub fn new(stream: S) -> Self {
        Self {
            stream,
            crypto: None,
            threshold: None,
        }
    }

    pub fn send(&mut self, id: u8, data: &[u8]) -> Result<()> {
        ensure!(id < 128 && data.len() < MAX_DATA, "bad outgoing packet");
        let mut body = Vec::new();
        if self.threshold.is_some_and(|t| data.len() + 1 >= t) {
            write_varint((data.len() + 1) as u32, &mut body);
            let mut enc = ZlibEncoder::new(&mut body, Compression::fast());
            enc.write_all(&[id])?;
            enc.write_all(data)?;
            enc.finish()?;
        } else {
            if self.threshold.is_some() {
                body.push(0);
            }
            body.push(id);
            body.extend(data);
        }
        ensure!(body.len() <= MAX_FRAME, "frame too large");
        let mut frame = Vec::with_capacity(body.len() + 3);
        write_varint(body.len() as u32, &mut frame);
        frame.extend(body);
        if let Some(keys) = &mut self.crypto {
            for b in &mut frame {
                keys.tx
                    .encrypt_block_mut(aes::cipher::Block::<Encoder>::from_mut_slice(
                        std::slice::from_mut(b),
                    ));
            }
        }
        self.stream.write_all(&frame)?;
        self.stream.flush()?;
        Ok(())
    }

    fn exact(&mut self, data: &mut [u8]) -> Result<()> {
        self.stream.read_exact(data)?;
        if let Some(keys) = &mut self.crypto {
            for b in data {
                keys.rx
                    .decrypt_block_mut(aes::cipher::Block::<Decoder>::from_mut_slice(
                        std::slice::from_mut(b),
                    ));
            }
        }
        Ok(())
    }

    pub fn recv(&mut self) -> Result<Vec<u8>> {
        let mut len = 0;
        for shift in [0, 7, 14] {
            let mut b = [0];
            self.exact(&mut b)?;
            len |= usize::from(b[0] & 127) << shift;
            if b[0] & 128 == 0 {
                ensure!(len != 0, "empty frame");
                let mut body = vec![0; len];
                self.exact(&mut body)?;
                return match self.threshold {
                    None => Ok(body),
                    Some(t) => uncompress(&body, t),
                };
            }
        }
        Err(invalid("frame size exceeds 21 bits").into())
    }
}

fn uncompress(mut data: &[u8], threshold: usize) -> Result<Vec<u8>> {
    let n = read_varint(&mut data)? as usize;
    if n == 0 {
        ensure!(!data.is_empty(), "empty packet");
        return Ok(data.to_vec());
    }
    ensure!(
        (threshold..=MAX_DATA).contains(&n),
        "invalid uncompressed size {n}"
    );
    let mut out = vec![0; n + 1];
    let mut z = Decompress::new(true);
    let status = z.decompress(data, &mut out, FlushDecompress::Finish)?;
    ensure!(
        status == Status::StreamEnd
            && z.total_out() == n as u64
            && z.total_in() == data.len() as u64,
        "invalid zlib payload"
    );
    out.truncate(n);
    Ok(out)
}

pub fn take<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8]> {
    let (a, b) = input
        .split_at_checked(n)
        .ok_or_else(|| invalid("truncated packet"))?;
    *input = b;
    Ok(a)
}

pub fn array<const N: usize>(input: &mut &[u8]) -> Result<[u8; N]> {
    Ok(take(input, N)?.try_into()?)
}

pub fn byte(input: &mut &[u8]) -> Result<u8> {
    Ok(take(input, 1)?[0])
}

pub fn count(input: &mut &[u8], limit: usize) -> Result<usize> {
    let n = read_varint(input)? as usize;
    ensure!(n <= limit, "count {n} exceeds {limit}");
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn rejects_bad_frames() {
        for bytes in [&[0][..], &[0x80, 0x80, 0x80, 0], &[3, 0]] {
            assert!(Wire::new(Cursor::new(bytes.to_vec())).recv().is_err());
        }
        assert!(uncompress(&[1, 0], 5).is_err());
        assert!(uncompress(&[0x81, 0x80, 0x80, 4], 0).is_err());
        assert!(uncompress(&[2, 0x78, 0x9c], 1).is_err());
    }

    #[test]
    fn zlib_exact_lengths() {
        let mut w = Wire::new(Cursor::new(vec![]));
        w.threshold = Some(3);
        w.send(5, &[1, 2]).unwrap();
        let data = &w.stream.into_inner()[1..];
        assert_eq!(uncompress(data, 3).unwrap(), [5, 1, 2]);
        for n in [2, 4] {
            let mut wrong = data.to_vec();
            wrong[0] = n;
            assert!(uncompress(&wrong, 1).is_err());
        }
        assert!(uncompress(&data[..data.len() - 1], 3).is_err());
        assert!(uncompress(&[data, &[1]].concat(), 3).is_err());
    }
}
