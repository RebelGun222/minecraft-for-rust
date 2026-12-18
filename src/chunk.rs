use crate::{read_varint, wire::*};
use anyhow::{Result, bail, ensure};

pub struct Column {
    pub x: i32,
    pub z: i32,
    pub sections: Vec<Section>,
}

pub struct Section {
    pub blocks: Vec<u32>,
    pub biomes: Vec<u32>,
    pub non_air: u16,
    pub fluids: u16,
}

fn palette(data: &mut &[u8], size: usize, min: usize, max: usize) -> Result<Vec<u32>> {
    let bits = byte(data)? as usize;
    if bits == 0 {
        return Ok(vec![read_varint(data)?; size]);
    }
    ensure!((min..=31).contains(&bits), "invalid palette width {bits}");
    let mut ids = Vec::new();
    if bits <= max {
        let n = count(data, 1 << bits)?;
        ensure!(n > 0, "empty local palette");
        for _ in 0..n {
            ids.push(read_varint(data)?);
        }
    }
    let per_word = 64 / bits;
    let mask = (1u64 << bits) - 1;
    let mut out = Vec::with_capacity(size);
    // Entries never span two longs. Protocol 779 has no separate long count here.
    while out.len() < size {
        let mut word = u64::from_be_bytes(array(data)?);
        for _ in 0..per_word.min(size - out.len()) {
            let item = (word & mask) as u32;
            out.push(if ids.is_empty() {
                item
            } else {
                *ids.get(item as usize)
                    .ok_or_else(|| crate::invalid("unknown palette index"))?
            });
            word >>= bits;
        }
    }
    Ok(out)
}

fn nbt_string(data: &mut &[u8]) -> Result<()> {
    let n = u16::from_be_bytes(array(data)?) as usize;
    take(data, n)?;
    Ok(())
}

// Network NBT has an unnamed root. Walk the payload without allocating a tag tree.
fn nbt(data: &mut &[u8], kind: u8, depth: u8) -> Result<()> {
    ensure!(depth < 64, "NBT nesting limit");
    match kind {
        1..=6 => {
            take(data, [0, 1, 2, 4, 8, 4, 8][kind as usize])?;
        }
        7 | 11 | 12 => {
            let len = u32::from_be_bytes(array(data)?) as usize;
            ensure!(len <= 8_388_608, "NBT array size");
            take(
                data,
                len * match kind {
                    7 => 1,
                    11 => 4,
                    _ => 8,
                },
            )?;
        }
        8 => nbt_string(data)?,
        9 => {
            let item = byte(data)?;
            let n = u32::from_be_bytes(array(data)?) as usize;
            ensure!(n <= data.len(), "invalid NBT list");
            for _ in 0..n {
                nbt(data, item, depth + 1)?;
            }
        }
        10 => loop {
            let tag = byte(data)?;
            if tag == 0 {
                break;
            }
            nbt_string(data)?;
            nbt(data, tag, depth + 1)?;
        },
        _ => bail!("invalid NBT tag {kind}"),
    }
    Ok(())
}

pub fn decode(mut data: &[u8]) -> Result<Column> {
    let x = i32::from_be_bytes(array(&mut data)?);
    let z = i32::from_be_bytes(array(&mut data)?);
    for _ in 0..count(&mut data, 32)? {
        read_varint(&mut data)?;
        let words = count(&mut data, 256)?;
        take(&mut data, words * 8)?;
    }
    let n = count(&mut data, 2_097_152)?;
    let mut buf = take(&mut data, n)?;
    let mut sections = Vec::new();
    while !buf.is_empty() {
        ensure!(sections.len() < 256, "too many sections");
        let non_air = u16::from_be_bytes(array(&mut buf)?);
        let fluids = u16::from_be_bytes(array(&mut buf)?);
        ensure!(non_air <= 4096 && fluids <= 4096, "invalid section counts");
        sections.push(Section {
            non_air,
            fluids,
            blocks: palette(&mut buf, 4096, 4, 8)?,
            biomes: palette(&mut buf, 64, 1, 3)?,
        });
    }
    ensure!(!sections.is_empty(), "chunk has no sections");
    for _ in 0..count(&mut data, 65_536)? {
        take(&mut data, 3)?;
        read_varint(&mut data)?;
        match byte(&mut data)? {
            0 => (),
            10 => nbt(&mut data, 10, 0)?,
            _ => bail!("expected block entity compound"),
        }
    }
    let mut masks = [0; 4];
    for mask in &mut masks {
        let n = count(&mut data, 33)?;
        *mask = take(&mut data, n)?
            .iter()
            .map(|b| b.count_ones() as usize)
            .sum::<usize>();
    }
    for mask in &masks[..2] {
        let layers = count(&mut data, 258)?;
        ensure!(layers == *mask, "light mask mismatch");
        for _ in 0..layers {
            ensure!(count(&mut data, 2048)? == 2048, "wrong light array length");
            take(&mut data, 2048)?;
        }
    }
    ensure!(data.is_empty(), "trailing chunk data");
    Ok(Column { x, z, sections })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn padded_palette_and_unknown_index() {
        let mut b = vec![3, 2, 4, 9];
        b.extend((1u64 << 60).to_be_bytes());
        b.extend(1u64.to_be_bytes());
        let v = palette(&mut b.as_slice(), 22, 1, 3).unwrap();
        assert_eq!(&v[19..], &[4, 9, 9]);
        b[11] = 3;
        assert!(palette(&mut b.as_slice(), 22, 1, 3).is_err());
    }

    #[test]
    fn direct_palette_and_limits() {
        assert_eq!(
            palette(&mut &[9, 0, 0, 0, 0, 0, 0, 1, 1][..], 1, 4, 8).unwrap(),
            [257]
        );
        assert!(palette(&mut &[32][..], 4096, 4, 8).is_err());
        assert!(nbt(&mut &[10; 100][..], 10, 0).is_err());
        assert!(decode(&[0; 30]).is_err());
    }

    #[test]
    fn chunk_with_heightmap_nbt_and_light() {
        let mut bytes = vec![0; 8];
        bytes.extend([1, 4, 1]);
        bytes.extend(7u64.to_be_bytes());
        // One uniform stone section with a biome palette of two entries.
        bytes.extend([18, 16, 0, 0, 0, 0, 1, 1, 2, 4, 6]);
        bytes.extend(1u64.to_be_bytes());
        bytes.extend([1, 0, 0, 64, 1, 10, 3, 0, 1, b'x', 0, 0, 0, 7, 0]);
        bytes.extend([1, 1, 0, 0, 0, 1, 0x80, 16]);
        bytes.extend([0xff; 2048]);
        bytes.push(0);
        let chunk = decode(&bytes).unwrap();
        assert_eq!(chunk.sections[0].blocks[4095], 1);
        assert_eq!(&chunk.sections[0].biomes[..2], &[6, 4]);
        for n in [0, 8, 24, 44, bytes.len() - 2, bytes.len() - 1] {
            assert!(decode(&bytes[..n]).is_err());
        }
        bytes.push(0);
        assert!(decode(&bytes).is_err());
    }
}
