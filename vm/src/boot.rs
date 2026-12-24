//! Linux x86 boot protocol, protected-mode entry at 1 MiB.
use crate::Result;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
pub const PARAMS: usize = 0x7000;
pub const START: usize = 0x100000;
const CMD: usize = 0x20000;
fn put(buf: &mut [u8], at: usize, n: u32) {
    buf[at..at + 4].copy_from_slice(&n.to_le_bytes());
}
fn range(p: &mut [u8], i: usize, base: u64, len: u64, kind: u32) {
    let o = 0x2d0 + 20 * i;
    p[o..o + 8].copy_from_slice(&base.to_le_bytes());
    p[o + 8..o + 16].copy_from_slice(&len.to_le_bytes());
    put(p, o + 16, kind);
}
pub fn load(mem: &mut [u8], kernel: &str, initrd: &str, cmd: &str, overlay: &[u8]) -> Result<()> {
    let size = mem.len();
    let mut file = File::open(kernel)?;
    let mut header = [0u8; 4096];
    file.read_exact(&mut header)?;
    if &header[0x202..0x206] != b"HdrS" || header[0x211] & 1 == 0 || header[0x234] == 0 {
        return Err("expected relocatable bzImage".into());
    }
    let off = (match header[0x1f1] {
        0 => 4,
        n => n as usize,
    } + 1)
        * 512;
    let bytes = (file.metadata()?.len() as usize)
        .checked_sub(off)
        .ok_or("short kernel")?;
    let mut image = File::open(initrd)?;
    let base = image.metadata()?.len() as usize;
    let aligned = base.next_multiple_of(4);
    let len = aligned + overlay.len();
    let addr = size.checked_sub(len + 4096).ok_or("initrd too large")? & !4095;
    let workspace = u32::from_le_bytes(header[0x260..0x264].try_into()?) as usize;
    if addr < START + bytes.max(workspace) + 0x200000 || cmd.len() > 2047 {
        return Err("insufficient kernel workspace or oversized command line".into());
    }
    file.seek(SeekFrom::Start(off as u64))?;
    file.read_exact(&mut mem[START..START + bytes])?;
    image.read_exact(&mut mem[addr..addr + base])?;
    mem[addr + aligned..addr + len].copy_from_slice(overlay);
    mem[CMD..CMD + cmd.len()].copy_from_slice(cmd.as_bytes());
    let p = &mut mem[PARAMS..PARAMS + 4096];
    let end = 0x202 + header[0x201] as usize;
    p[0x1f1..end].copy_from_slice(&header[0x1f1..end]);
    p[0x210] = 0xff;
    p[0x211] |= 0x80;
    put(p, 0x214, START as u32);
    put(p, 0x218, addr as u32);
    put(p, 0x21c, len as u32);
    put(p, 0x228, CMD as u32);
    p[0x1e8] = 3;
    range(p, 0, 0, 0x9fc00, 1);
    range(p, 1, 0x9fc00, 0x60400, 2);
    range(p, 2, START as u64, (size - START) as u64, 1);
    // Flat 32-bit descriptors at selectors 0x10 and 0x18.
    mem[0x510..0x518].copy_from_slice(&0x00cf9b000000ffffu64.to_le_bytes());
    mem[0x518..0x520].copy_from_slice(&0x00cf93000000ffffu64.to_le_bytes());
    Ok(())
}
#[test]
fn e820_layout() {
    let mut p = [0u8; 4096];
    range(&mut p, 1, 0x100000, 0x200000, 1);
    assert_eq!(p[0x2d0 + 22], 16);
    assert_eq!(p[0x2d0 + 30], 32);
    assert_eq!(p[0x2d0 + 36], 1);
}
