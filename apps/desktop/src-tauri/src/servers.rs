use std::{fs, io, path::Path};

const HEADER: &[u8] = b"\x0a\0\0\x09\0\x07servers";
const ADDRESS: &[u8] = b"1.msk.game.apexnodes.xyz:22654";
const NAME: &[u8] = b"AuraCraft";

fn take<'a>(input: &mut &'a [u8], n: usize) -> Option<&'a [u8]> {
    let (a, b) = input.split_at_checked(n)?;
    *input = b;
    Some(a)
}
fn string<'a>(input: &mut &'a [u8]) -> Option<&'a [u8]> {
    let size = u16::from_be_bytes(take(input, 2)?.try_into().ok()?);
    take(input, size.into())
}
fn put(out: &mut Vec<u8>, value: &[u8]) {
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value);
}
fn tag(out: &mut Vec<u8>, key: &[u8], value: &[u8]) {
    out.push(8);
    put(out, key);
    put(out, value);
}

// Standard uncompressed Java Edition servers.dat. Copy unrelated entries verbatim,
// including modified UTF-8 and icons. Leave unfamiliar formats untouched.
fn update(data: &[u8]) -> Option<Vec<u8>> {
    let mut input = data.strip_prefix(HEADER)?;
    let kind = take(&mut input, 1)?[0];
    let count = u32::from_be_bytes(take(&mut input, 4)?.try_into().ok()?);
    if kind != 10 && !(kind == 0 && count == 0) {
        return None;
    }
    let mut rows = Vec::new();
    let mut found = false;
    for _ in 0..count {
        let start = input;
        let mut row = Vec::new();
        let mut target = false;
        let mut named = false;
        let mut hidden = false;
        let mut has_hidden = false;
        loop {
            let field = input;
            let ty = take(&mut input, 1)?[0];
            if ty == 0 {
                break;
            }
            let key = string(&mut input)?;
            let value = match ty {
                1 => take(&mut input, 1)?,
                2 => take(&mut input, 2)?,
                3 | 5 => take(&mut input, 4)?,
                4 | 6 => take(&mut input, 8)?,
                7 => {
                    let len = u32::from_be_bytes(take(&mut input, 4)?.try_into().ok()?);
                    take(&mut input, len as usize)?
                }
                8 => string(&mut input)?,
                _ => return None,
            };
            match (ty, key) {
                (8, b"ip") => target = value.eq_ignore_ascii_case(ADDRESS),
                (8, b"name") => {
                    named = true;
                    if value == b"Minecraft Server" || value.is_empty() {
                        tag(&mut row, b"name", NAME);
                        continue;
                    }
                }
                (1, b"hidden") => {
                    hidden = value[0] != 0;
                    has_hidden = true;
                    row.extend_from_slice(b"\x01\0\x06hidden\0");
                    continue;
                }
                _ => {}
            }
            row.extend_from_slice(&field[..field.len() - input.len()]);
        }
        if target {
            found = true;
            if !named {
                tag(&mut row, b"name", NAME)
            }
            if !has_hidden {
                row.extend_from_slice(b"\x01\0\x06hidden\0")
            }
            if !hidden && named {
                row = start[..start.len() - input.len() - 1].to_vec();
            }
            row.push(0);
            rows.extend(row);
        } else {
            rows.extend_from_slice(&start[..start.len() - input.len()]);
        }
    }
    if input != [0] {
        return None;
    }
    let mut out = HEADER.to_vec();
    out.push(10);
    out.extend_from_slice(&count.checked_add(u32::from(!found))?.to_be_bytes());
    if !found {
        tag(&mut out, b"name", NAME);
        tag(&mut out, b"ip", ADDRESS);
        out.extend_from_slice(b"\x01\0\x06hidden\0\0");
    }
    out.extend(rows);
    out.push(0);
    Some(out)
}

pub fn ensure(dir: &Path) -> io::Result<()> {
    let path = dir.join("servers.dat");
    let original = match fs::read(&path) {
        Ok(data) => Some(data),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    let data = original
        .as_deref()
        .unwrap_or(b"\x0a\0\0\x09\0\x07servers\0\0\0\0\0\0");
    let next = update(data).ok_or(io::ErrorKind::InvalidData)?;
    if data == next {
        return Ok(());
    }
    let backup = dir.join("servers.dat.aura-backup");
    if original.is_some() && !backup.exists() {
        fs::copy(&path, backup)?;
    }
    let tmp = dir.join("servers.dat.aura-tmp");
    fs::write(&tmp, next)?;
    fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_and_existing() {
        let first = update(b"\x0a\0\0\x09\0\x07servers\0\0\0\0\0\0").unwrap();
        assert_eq!(update(&first).unwrap(), first);
        let mut old = first.clone();
        let pos = old.len() - 3;
        old[pos] = 1;
        old[17] = 2;
        let other = b"\x08\0\x02ip\0\x03abc\0";
        old.splice(18..18, other.iter().copied());
        let visible = update(&old).unwrap();
        assert_eq!(&visible[18..18 + other.len()], other);
        assert_eq!(visible[17], 2);
        assert_eq!(visible[visible.len() - 3], 0);
        assert!(update(&visible[..visible.len() - 1]).is_none());
    }
}
