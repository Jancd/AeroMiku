use tokio::io::{AsyncReadExt, AsyncWriteExt};

const VERSION: u8 = 3;
const C0C1_LEN: usize = 1537;
const S0S1_LEN: usize = 1537;
const S0S1S2_LEN: usize = 3073;
const S1_LEN: usize = 1536;
const S2_LEN: usize = 1536;
const C2_LEN: usize = 1536;

const CLIENT_PART_KEY_LEN: usize = 30;
const CLIENT_FULL_KEY_LEN: usize = 62;
const SERVER_PART_KEY_LEN: usize = 36;
const SERVER_FULL_KEY_LEN: usize = 68;
const KEY_LEN: usize = 32;

static CLIENT_KEY: &[u8] = &[
    b'G', b'e', b'n', b'u', b'i', b'n', b'e', b' ', b'A', b'd', b'o', b'b', b'e', b' ',
    b'F', b'l', b'a', b's', b'h', b' ', b'P', b'l', b'a', b'y', b'e', b'r', b' ',
    b'0', b'0', b'1',
    0xF0, 0xEE, 0xC2, 0x4A, 0x80, 0x68, 0xBE, 0xE8, 0x2E, 0x00, 0xD0, 0xD1,
    0x02, 0x9E, 0x7E, 0x57, 0x6E, 0xEC, 0x5D, 0x2D, 0x29, 0x80, 0x6F, 0xAB,
    0x93, 0xB8, 0xE6, 0x36, 0xCF, 0xEB, 0x31, 0xAE,
];

static SERVER_KEY: &[u8] = &[
    b'G', b'e', b'n', b'u', b'i', b'n', b'e', b' ', b'A', b'd', b'o', b'b', b'e', b' ',
    b'F', b'l', b'a', b's', b'h', b' ', b'M', b'e', b'd', b'i', b'a', b' ',
    b'S', b'e', b'r', b'v', b'e', b'r', b' ',
    b'0', b'0', b'1',
    0xF0, 0xEE, 0xC2, 0x4A, 0x80, 0x68, 0xBE, 0xE8, 0x2E, 0x00, 0xD0, 0xD1,
    0x02, 0x9E, 0x7E, 0x57, 0x6E, 0xEC, 0x5D, 0x2D, 0x29, 0x80, 0x6F, 0xAB,
    0x93, 0xB8, 0xE6, 0x36, 0xCF, 0xEB, 0x31, 0xAE,
];

static SERVER_VERSION: [u8; 4] = [0x0D, 0x0E, 0x0A, 0x0D];

/// Fill buffer with deterministic pseudo-random bytes.
fn fill_random(out: &mut [u8]) {
    for (i, b) in out.iter_mut().enumerate() {
        *b = (i % 256) as u8;
    }
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut mac = hmac_sha256_ctx(key);
    mac.update(data);
    mac.finalize()
}

struct HmacSha256 {
    inner: Vec<u8>,
    key: Vec<u8>,
}

impl HmacSha256 {
    fn update(&mut self, data: &[u8]) {
        self.inner.extend_from_slice(data);
    }

    fn finalize(self) -> [u8; 32] {
        hmac_sha256_raw(&self.key, &self.inner)
    }
}

fn hmac_sha256_ctx(_key: &[u8]) -> HmacSha256 {
    HmacSha256 {
        inner: Vec::new(),
        key: _key.to_vec(),
    }
}

/// Manual HMAC-SHA256 using SHA-256.
fn hmac_sha256_raw(key: &[u8], message: &[u8]) -> [u8; 32] {
    // SHA-256 block size
    const BLOCK_SIZE: usize = 64;

    let mut padded_key = [0u8; BLOCK_SIZE];
    if key.len() > BLOCK_SIZE {
        padded_key[..32].copy_from_slice(&sha256(key));
    } else {
        padded_key[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK_SIZE];
    let mut opad = [0x5Cu8; BLOCK_SIZE];
    for i in 0..BLOCK_SIZE {
        ipad[i] ^= padded_key[i];
        opad[i] ^= padded_key[i];
    }

    // inner = SHA256(ipad || message)
    let mut inner_data = Vec::with_capacity(BLOCK_SIZE + message.len());
    inner_data.extend_from_slice(&ipad);
    inner_data.extend_from_slice(message);
    let inner_hash = sha256(&inner_data);

    // outer = SHA256(opad || inner)
    let mut outer_data = Vec::with_capacity(BLOCK_SIZE + 32);
    outer_data.extend_from_slice(&opad);
    outer_data.extend_from_slice(&inner_hash);
    sha256(&outer_data)
}

/// Pure Rust SHA-256 implementation.
fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    static K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5,
        0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
        0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
        0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
        0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3,
        0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5,
        0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
        0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];

    // Padding
    let bit_len = (data.len() as u64) * 8;
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);

        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut result = [0u8; 32];
    for (i, val) in h.iter().enumerate() {
        result[i * 4..i * 4 + 4].copy_from_slice(&val.to_be_bytes());
    }
    result
}

/// Compute HMAC-SHA256 digest excluding a center part of the buffer.
fn make_digest_without_center(b: &[u8], offs: usize, key: &[u8]) -> [u8; KEY_LEN] {
    let mut data = Vec::with_capacity(b.len() - KEY_LEN);
    if offs > 0 {
        data.extend_from_slice(&b[..offs]);
    }
    if offs + KEY_LEN < b.len() {
        data.extend_from_slice(&b[offs + KEY_LEN..]);
    }
    hmac_sha256_raw(key, &data)
}

fn make_digest(b: &[u8], key: &[u8]) -> [u8; KEY_LEN] {
    hmac_sha256_raw(key, b)
}

/// Find the digest offset in c1/s1, returns None if not found (simple mode).
fn find_digest(b: &[u8], base: usize, key: &[u8]) -> Option<usize> {
    let offs_raw = b[base] as usize + b[base + 1] as usize + b[base + 2] as usize + b[base + 3] as usize;
    let offs = (offs_raw % 728) + base + 4;
    let digest = make_digest_without_center(b, offs, key);
    if digest == b[offs..offs + KEY_LEN] {
        Some(offs)
    } else {
        None
    }
}

/// Parse challenge from c0c1 or s0s1. Returns s2/c2 key for complex mode, or None for simple.
fn parse_challenge(buf: &[u8], peer_key: &[u8], full_key: &[u8]) -> Option<[u8; KEY_LEN]> {
    let ver = u32::from_be_bytes([buf[5], buf[6], buf[7], buf[8]]);
    if ver == 0 {
        return None; // simple mode
    }

    // Try two offsets for the digest
    let b = &buf[1..]; // skip version byte (c0/s0)
    let offs = find_digest(b, 764 + 8, peer_key).or_else(|| find_digest(b, 8, peer_key));

    match offs {
        Some(o) => {
            let digest = make_digest(&b[o..o + KEY_LEN], full_key);
            Some(digest)
        }
        None => None, // fallback to simple
    }
}

// Server handshake

pub struct HandshakeServer {
    s0s1s2: Vec<u8>,
}

impl HandshakeServer {
    pub fn new() -> Self {
        Self {
            s0s1s2: Vec::new(),
        }
    }

    /// Read C0+C1 from client and prepare S0+S1+S2.
    pub async fn read_c0c1<R: AsyncReadExt + Unpin>(&mut self, reader: &mut R) -> std::io::Result<()> {
        let mut c0c1 = vec![0u8; C0C1_LEN];
        reader.read_exact(&mut c0c1).await?;

        self.s0s1s2 = vec![0u8; S0S1S2_LEN];

        let s2key = parse_challenge(&c0c1, &CLIENT_KEY[..CLIENT_PART_KEY_LEN], &SERVER_KEY[..SERVER_FULL_KEY_LEN]);
        let is_simple = s2key.is_none();

        // S0
        self.s0s1s2[0] = VERSION;

        let s1 = &mut self.s0s1s2[1..S0S1_LEN];
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u32;
        s1[0..4].copy_from_slice(&now.to_be_bytes());
        fill_random(&mut s1[8..]);

        if is_simple {
            // Simple mode: version bytes = 0
            s1[4..8].copy_from_slice(&[0, 0, 0, 0]);
            // S2 = copy of C1
            self.s0s1s2[S0S1_LEN..].copy_from_slice(&c0c1[1..]);
        } else {
            // Complex mode
            s1[4..8].copy_from_slice(&SERVER_VERSION);

            let offs_raw = s1[8] as usize + s1[9] as usize + s1[10] as usize + s1[11] as usize;
            let offs = (offs_raw % 728) + 12;
            let digest = make_digest_without_center(&self.s0s1s2[1..S0S1_LEN], offs, &SERVER_KEY[..SERVER_PART_KEY_LEN]);
            self.s0s1s2[1 + offs..1 + offs + KEY_LEN].copy_from_slice(&digest);

            // S2
            let s2_start = S0S1_LEN;
            fill_random(&mut self.s0s1s2[s2_start..]);
            let s2key = s2key.unwrap();
            let reply_offs = S2_LEN - KEY_LEN;
            let s2_slice = self.s0s1s2[s2_start..].to_vec();
            let digest = make_digest_without_center(&s2_slice, reply_offs, &s2key);
            self.s0s1s2[s2_start + reply_offs..s2_start + reply_offs + KEY_LEN].copy_from_slice(&digest);
        }

        Ok(())
    }

    /// Write S0+S1+S2 to client.
    pub async fn write_s0s1s2<W: AsyncWriteExt + Unpin>(&self, writer: &mut W) -> std::io::Result<()> {
        writer.write_all(&self.s0s1s2).await
    }

    /// Read C2 from client (and discard).
    pub async fn read_c2<R: AsyncReadExt + Unpin>(&self, reader: &mut R) -> std::io::Result<()> {
        let mut c2 = vec![0u8; C2_LEN];
        reader.read_exact(&mut c2).await?;
        Ok(())
    }
}

// Client handshake (simple mode)

pub struct HandshakeClientSimple {
    buf: Vec<u8>,
}

impl HandshakeClientSimple {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub async fn write_c0c1<W: AsyncWriteExt + Unpin>(&mut self, writer: &mut W) -> std::io::Result<()> {
        self.buf = vec![0u8; C0C1_LEN];
        self.buf[0] = VERSION;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u32;
        self.buf[1..5].copy_from_slice(&now.to_be_bytes());
        self.buf[5..9].copy_from_slice(&[0, 0, 0, 0]); // simple mode
        fill_random(&mut self.buf[9..]);
        writer.write_all(&self.buf).await
    }

    pub async fn read_s0s1<R: AsyncReadExt + Unpin>(&mut self, reader: &mut R) -> std::io::Result<()> {
        reader.read_exact(&mut self.buf[..S0S1_LEN]).await?;
        Ok(())
    }

    pub async fn write_c2<W: AsyncWriteExt + Unpin>(&self, writer: &mut W) -> std::io::Result<()> {
        // Use S1 as C2
        writer.write_all(&self.buf[1..]).await
    }

    pub async fn read_s2<R: AsyncReadExt + Unpin>(&mut self, reader: &mut R) -> std::io::Result<()> {
        reader.read_exact(&mut self.buf[..S2_LEN]).await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_empty() {
        let hash = sha256(b"");
        assert_eq!(
            hex::encode(hash),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn sha256_hello() {
        let hash = sha256(b"hello");
        assert_eq!(
            hex::encode(hash),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }

    mod hex {
        pub fn encode(bytes: [u8; 32]) -> String {
            bytes.iter().map(|b| format!("{b:02x}")).collect()
        }
    }
}
