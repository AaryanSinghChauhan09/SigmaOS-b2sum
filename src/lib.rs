//! b2sum — BLAKE2b checksum tool for SigmaOS (coreutils parity).
//!
//! Pure-Rust BLAKE2b-512 implementation (unkeyed, 64-byte digest) with
//! streaming file hashing and `hash  filename` output compatible with
//! `b2sum(1)` — including `--check` verification.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::Path;

/// IV constants for BLAKE2b.
const IV: [u64; 8] = [
    0x6a09e667f3bcc908,
    0xbb67ae8584caa73b,
    0x3c6ef372fe94f82b,
    0xa54ff53a5f1d36f1,
    0x510e527fade682d1,
    0x9b05688c2b3e6c1f,
    0x1f83d9abfb41bd6b,
    0x5be0cd19137e2179,
];

/// Message permutation sigma table.
const SIGMA: [[usize; 16]; 12] = [
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
    [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
    [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
    [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
    [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
    [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
    [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
    [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
    [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
];

#[inline]
fn rotr(x: u64, n: u32) -> u64 {
    x.rotate_right(n)
}

#[inline]
fn g(v: &mut [u64; 16], a: usize, b: usize, c: usize, d: usize, x: u64, y: u64) {
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
    v[d] = rotr(v[d] ^ v[a], 32);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = rotr(v[b] ^ v[c], 24);
    v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
    v[d] = rotr(v[d] ^ v[a], 16);
    v[c] = v[c].wrapping_add(v[d]);
    v[b] = rotr(v[b] ^ v[c], 63);
}

/// BLAKE2b-512 hasher (unkeyed).
pub struct Blake2b512 {
    h: [u64; 8],
    buf: [u8; 128],
    buflen: usize,
    t: u128, // bytes compressed so far (128-bit counter)
    last: bool,
}

impl Default for Blake2b512 {
    fn default() -> Self {
        Self::new()
    }
}

impl Blake2b512 {
    /// Create a fresh hasher (digest length 64, unkeyed).
    pub fn new() -> Self {
        // Parameter block for BLAKE2b-512 unkeyed: digest_length=64,
        // key_length=0, fanout=1, depth=1, rest zero.
        let mut p = [0u64; 8];
        p[0] = 0x01010040; // digest_length=64 | key_length=0<<8 | fanout=1<<16 | depth=1<<24
        let mut h = [0u64; 8];
        for i in 0..8 {
            h[i] = IV[i] ^ p[i];
        }
        Self {
            h,
            buf: [0u8; 128],
            buflen: 0,
            t: 0,
            last: false,
        }
    }

    /// Feed bytes into the hasher.
    pub fn update(&mut self, mut data: &[u8]) {
        // Absorb any pending partial block first is unnecessary: we only
        // compress full 128-byte blocks as they arrive; `buf` holds the
        // remainder. Simplest correct streaming: keep a carry buffer.
        if self.buflen > 0 {
            let need = 128 - self.buflen;
            let take = need.min(data.len());
            self.buf[self.buflen..self.buflen + take].copy_from_slice(&data[..take]);
            self.buflen += take;
            data = &data[take..];
            if self.buflen == 128 {
                let block = self.buf;
                // Counter counts bytes through end of THIS block.
                self.t = self.t.wrapping_add(128);
                self.compress(&block, false);
                self.buflen = 0;
            }
        }
        while data.len() >= 128 {
            let mut block = [0u8; 128];
            block.copy_from_slice(&data[..128]);
            self.t = self.t.wrapping_add(128);
            self.compress(&block, false);
            data = &data[128..];
        }
        if !data.is_empty() {
            self.buf[..data.len()].copy_from_slice(data);
            self.buflen = data.len();
        }
    }

    /// Produce the 64-byte digest. Consumes the hasher.
    pub fn finalize(mut self) -> [u8; 64] {
        self.last = true;
        // Pad remaining buffer with zeros; counter already tracks full blocks.
        let mut block = [0u8; 128];
        block[..self.buflen].copy_from_slice(&self.buf[..self.buflen]);
        // t counts bytes compressed; final partial block adds buflen.
        self.t = self.t.wrapping_add(self.buflen as u128);
        self.compress(&block, true);

        let mut out = [0u8; 64];
        for (i, word) in self.h.iter().enumerate() {
            out[i * 8..i * 8 + 8].copy_from_slice(&word.to_le_bytes());
        }
        out
    }

    /// One-shot hash of `data`.
    pub fn hash(data: &[u8]) -> [u8; 64] {
        let mut h = Self::new();
        h.update(data);
        h.finalize()
    }

    fn compress(&mut self, block: &[u8; 128], last: bool) {
        let mut m = [0u64; 16];
        for i in 0..16 {
            m[i] = u64::from_le_bytes(block[i * 8..i * 8 + 8].try_into().unwrap());
        }
        let mut v = [0u64; 16];
        v[..8].copy_from_slice(&self.h);
        v[8..].copy_from_slice(&IV);
        v[12] ^= self.t as u64;
        v[13] ^= (self.t >> 64) as u64;
        if last {
            // Spec: v[14] = ~v[14] (bitwise NOT of the IV word).
            v[14] = !v[14];
        }
        for s in &SIGMA {
            g(&mut v, 0, 4, 8, 12, m[s[0]], m[s[1]]);
            g(&mut v, 1, 5, 9, 13, m[s[2]], m[s[3]]);
            g(&mut v, 2, 6, 10, 14, m[s[4]], m[s[5]]);
            g(&mut v, 3, 7, 11, 15, m[s[6]], m[s[7]]);
            g(&mut v, 0, 5, 10, 15, m[s[8]], m[s[9]]);
            g(&mut v, 1, 6, 11, 12, m[s[10]], m[s[11]]);
            g(&mut v, 2, 7, 8, 13, m[s[12]], m[s[13]]);
            g(&mut v, 3, 4, 9, 14, m[s[14]], m[s[15]]);
        }
        for i in 0..8 {
            self.h[i] ^= v[i] ^ v[i + 8];
        }
    }
}

/// Lowercase hex digest of BLAKE2b-512.
pub fn hex_digest(data: &[u8]) -> String {
    to_hex(&Blake2b512::hash(data))
}

/// Hex-encode bytes.
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xf) as usize] as char);
    }
    s
}

/// Stream-hash a file without loading it whole.
pub fn hash_file(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Blake2b512::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(to_hex(&h.finalize()))
}

/// Hash stdin, returning hex.
pub fn hash_stdin() -> io::Result<String> {
    let stdin = io::stdin();
    let mut lock = stdin.lock();
    let mut h = Blake2b512::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = lock.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(to_hex(&h.finalize()))
}

/// Result of a `--check` verification pass.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct CheckReport {
    /// Lines that verified OK.
    pub ok: usize,
    /// Lines that failed verification.
    pub failed: usize,
    /// Lines that could not be read.
    pub unreadable: usize,
}

/// Verify `hash  filename` lines (coreutils `--check` format).
/// `hash` is 128 lowercase hex chars; filename may be preceded by ` *`
/// (binary) or `  ` (text) — both accepted, prefix stripped.
pub fn check_lines(text: &str) -> CheckReport {
    let mut rep = CheckReport::default();
    for line in text.lines() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        // Format: <128 hex><space><space-or-*><filename>
        let Some(rest) = line.get(128..) else {
            rep.unreadable += 1;
            continue;
        };
        let expected = &line[..128];
        if !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
            rep.unreadable += 1;
            continue;
        }
        let fname = rest
            .strip_prefix("  ")
            .or_else(|| rest.strip_prefix(" *"))
            .unwrap_or(rest.trim_start());
        if fname.is_empty() {
            rep.unreadable += 1;
            continue;
        }
        match hash_file(Path::new(fname)) {
            Ok(actual) => {
                if actual.eq_ignore_ascii_case(expected) {
                    rep.ok += 1;
                } else {
                    rep.failed += 1;
                    eprintln!("sigmaos-b2sum: {fname}: FAILED");
                }
            }
            Err(_) => {
                rep.unreadable += 1;
                eprintln!("sigmaos-b2sum: {fname}: FAILED open or read");
            }
        }
    }
    rep
}

/// Read all of `reader` into memory (for tests/small inputs).
pub fn hash_reader<R: Read>(mut r: R) -> io::Result<String> {
    let mut h = Blake2b512::new();
    let mut buf = [0u8; 8192];
    loop {
        let n = r.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(to_hex(&h.finalize()))
}

/// Write `hash  filename` line to stdout (coreutils format, text mode).
pub fn print_hash(hash: &str, name: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{hash}  {name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_vector() {
        // BLAKE2b-512("") official test vector.
        assert_eq!(
            hex_digest(b""),
            "786a02f742015903c6c6fd852552d272912f4740e15847618a86e217f71f5419d25e1031afee585313896444934eb04b903a685b1448b755d56f701afe9be2ce"
        );
    }

    #[test]
    fn abc_vector() {
        // BLAKE2b-512("abc") official test vector.
        assert_eq!(
            hex_digest(b"abc"),
            "ba80a53f981c4d0d6a2797b69f12f6e94c212f14685ac4b74b12bb6fdbffa2d17d87c5392aab792dc252d5de4533cc9518d38aa8dbf1925ab92386edd4009923"
        );
    }

    #[test]
    fn streaming_equals_oneshot() {
        let data: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        let mut h = Blake2b512::new();
        for chunk in data.chunks(777) {
            h.update(chunk);
        }
        assert_eq!(to_hex(&h.finalize()), hex_digest(&data));
    }

    #[test]
    fn block_boundary() {
        // Exactly 128 and 129 bytes exercise full-block vs partial paths.
        for n in [127usize, 128, 129, 255, 256, 1024] {
            let data = vec![0xABu8; n];
            let mut h = Blake2b512::new();
            h.update(&data[..n / 2]);
            h.update(&data[n / 2..]);
            assert_eq!(to_hex(&h.finalize()), hex_digest(&data), "n={n}");
        }
    }
}
