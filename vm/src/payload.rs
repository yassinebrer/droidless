//! Append a second uncompressed newc archive to a Linux initramfs.
//! The guest sees a fresh DEX and entry point without changing the base image.
use crate::Result;
use std::{fs::File, io::Read};

fn record(out: &mut Vec<u8>, ino: u32, name: &str, data: &[u8]) {
    out.extend_from_slice(b"070701");
    for n in [
        ino,
        0o100600,
        0,
        0,
        1,
        0,
        data.len() as u32,
        0,
        0,
        0,
        0,
        name.len() as u32 + 1,
        0,
    ] {
        out.extend_from_slice(format!("{n:08x}").as_bytes());
    }
    out.extend_from_slice(name.as_bytes());
    out.push(0);
    out.resize(out.len().next_multiple_of(4), 0);
    out.extend_from_slice(data);
    out.resize(out.len().next_multiple_of(4), 0);
}
pub fn archive(path: &str, class: &str) -> Result<Vec<u8>> {
    const MAX: usize = 16 * 1024 * 1024;
    if class.len() > 255
        || !class.split('.').all(|s| {
            !s.is_empty()
                && s.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_$".contains(&c))
        })
    {
        return Err("invalid Java class name".into());
    }
    let mut code = Vec::new();
    File::open(path)?
        .take(MAX as u64 + 1)
        .read_to_end(&mut code)?;
    if code.len() > MAX || !code.starts_with(b"dex\n") {
        return Err("expected a DEX file up to 16 MiB".into());
    }
    let mut out = Vec::new();
    record(&mut out, 1, "data/input.dex", &code);
    record(&mut out, 2, "entry", class.as_bytes());
    record(&mut out, 3, "TRAILER!!!", &[]);
    Ok(out)
}
#[test]
fn record_offsets() {
    let mut b = vec![];
    record(&mut b, 1, "entry", b"Main");
    assert_eq!(&b[..6], b"070701");
    assert_eq!(&b[54..62], b"00000004");
    assert_eq!(&b[110..116], b"entry\0");
    assert_eq!(&b[116..], b"Main");
}

pub fn apk(path: &str) -> Result<Vec<u8>> {
    const MAX: usize = 16 * 1024 * 1024;
    let mut file = File::open(path)?;
    if file.metadata()?.len() > MAX as u64 {
        return Err("APK exceeds 16 MiB".into());
    }
    let mut data = Vec::new();
    file.read_to_end(&mut data)?;
    let zip = zip::ZipArchive::new(std::io::Cursor::new(&data))?;
    if !zip.file_names().any(|name| name == "AndroidManifest.xml")
        || !zip.file_names().any(|name| name == "classes.dex")
    {
        return Err("expected AndroidManifest.xml and classes.dex".into());
    }
    let mut out = Vec::new();
    record(&mut out, 1, "data/app.apk", &data);
    record(&mut out, 2, "TRAILER!!!", &[]);
    Ok(out)
}
