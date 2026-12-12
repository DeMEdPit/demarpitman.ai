//! SHA3-512 (FIPS 202), standard library only.
//!
//! The site's second fingerprint, from a different construction than SHA-256
//! (decision 0148): inside, it is a "sponge" over the Keccak-f[1600]
//! permutation, not SHA-2's chain of compressed blocks. Different
//! constructions reduce the risk of a weakness shared by design; they do not
//! remove shared risks in implementation, in the canonical form of what is
//! fingerprinted, in authenticating its source, or in trust (0150, O11).
//! SHA3-512 is not Ethereum's Keccak-256: they differ in padding and size.

/// The round constants of Keccak-f[1600], one per round.
const RC: [u64; 24] = [
    0x0000000000000001,
    0x0000000000008082,
    0x800000000000808a,
    0x8000000080008000,
    0x000000000000808b,
    0x0000000080000001,
    0x8000000080008081,
    0x8000000000008009,
    0x000000000000008a,
    0x0000000000000088,
    0x0000000080008009,
    0x000000008000000a,
    0x000000008000808b,
    0x800000000000008b,
    0x8000000000008089,
    0x8000000000008003,
    0x8000000000008002,
    0x8000000000000080,
    0x000000000000800a,
    0x800000008000000a,
    0x8000000080008081,
    0x8000000000008080,
    0x0000000080000001,
    0x8000000080008008,
];

/// The rho rotations, in the order the pi step visits the lanes.
const ROT: [u32; 24] = [
    1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44,
];

/// The order in which the pi step moves the lanes (lane = x + 5y).
const PI: [usize; 24] = [
    10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1,
];

/// SHA3-512 takes in 72 bytes at a time: 1,600 bits of state, less the
/// 1,024 held back (twice the 512-bit output).
const RATE: usize = 72;

fn keccak_f(st: &mut [u64; 25]) {
    for rc in RC {
        // theta: each column's parity, mixed into its neighbours.
        let mut c = [0u64; 5];
        for (x, cx) in c.iter_mut().enumerate() {
            *cx = st[x] ^ st[x + 5] ^ st[x + 10] ^ st[x + 15] ^ st[x + 20];
        }
        for x in 0..5 {
            let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
            for y in 0..5 {
                st[x + 5 * y] ^= d;
            }
        }
        // rho and pi: each lane rotated and moved to its new place.
        let mut carried = st[1];
        for (&to, &by) in PI.iter().zip(ROT.iter()) {
            let next = st[to];
            st[to] = carried.rotate_left(by);
            carried = next;
        }
        // chi: each row mixed with itself, the only step that is not linear.
        for y in 0..5 {
            let row = [
                st[5 * y],
                st[5 * y + 1],
                st[5 * y + 2],
                st[5 * y + 3],
                st[5 * y + 4],
            ];
            for x in 0..5 {
                st[5 * y + x] = row[x] ^ (!row[(x + 1) % 5] & row[(x + 2) % 5]);
            }
        }
        // iota: the round's constant.
        st[0] ^= rc;
    }
}

fn absorb(st: &mut [u64; 25], block: &[u8]) {
    for (lane, bytes) in st.iter_mut().zip(block.chunks_exact(8)) {
        let mut b = [0u8; 8];
        b.copy_from_slice(bytes);
        *lane ^= u64::from_le_bytes(b);
    }
}

pub fn digest(data: &[u8]) -> [u8; 64] {
    let mut st = [0u64; 25];
    let mut chunks = data.chunks_exact(RATE);
    for block in &mut chunks {
        absorb(&mut st, block);
        keccak_f(&mut st);
    }
    // The last block: what is left, then SHA-3's padding (the bits 01 that
    // mark SHA-3, a 1, zeros, and a final 1).
    let rest = chunks.remainder();
    let mut last = [0u8; RATE];
    last[..rest.len()].copy_from_slice(rest);
    last[rest.len()] ^= 0x06;
    last[RATE - 1] ^= 0x80;
    absorb(&mut st, &last);
    keccak_f(&mut st);
    // 64 bytes fit in one block, so one permutation gives the whole output.
    let mut out = [0u8; 64];
    for (o, lane) in out.chunks_exact_mut(8).zip(st.iter()) {
        o.copy_from_slice(&lane.to_le_bytes());
    }
    out
}

/// The fingerprint as 128 lowercase hex digits, the way Python's hashlib
/// and `openssl dgst -sha3-512` print it.
pub fn hex(data: &[u8]) -> String {
    digest(data).iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Known answers for SHA3-512: the empty message and NIST's "abc" example,
    // and the 448-bit, 896-bit and one-million-"a" messages from the same
    // set of examples SHA-256's tests use. Checked against Python's hashlib.
    #[test]
    fn standard_answers() {
        assert_eq!(
            hex(b""),
            "a69f73cca23a9ac5c8b567dc185a756e97c982164fe25859e0d1dcc1475c80a6\
             15b2123af1f5f94c11e3e9402c3ac558f500199d95b6d3e301758586281dcd26"
        );
        assert_eq!(
            hex(b"abc"),
            "b751850b1a57168a5693cd924b6b096e08f621827444f70d884f5d0240d2712e\
             10e116e9192af3c91a7ec57647e3934057340b4cf408d5a56592f8274eec53f0"
        );
        assert_eq!(
            hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "04a371e84ecfb5b8b77cb48610fca8182dd457ce6f326a0fd3d7ec2f1e91636d\
             ee691fbe0c985302ba1b0d8dc78c086346b533b49c030d99a27daf1139d6e75e"
        );
        assert_eq!(
            hex(b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu"),
            "afebb2ef542e6579c50cad06d2e578f9f8dd6881d7dc824d26360feebf18a4fa\
             73e3261122948efcfd492e74e82e2189ed0fb440d187f382270cb455f21dd185"
        );
        assert_eq!(
            hex(&vec![b'a'; 1_000_000]),
            "3c3a876da14034ab60627c077bb98f7e120a2a5370212dffb3385a18d4f38859\
             ed311d0a9d5141ce9cc5c66ee689b266a8aa18ace8282a0e0db596c90b0a7b87"
        );
    }

    /// Every length from 0 to 300 bytes (covering each padding edge: 71,
    /// 72, 143, 144, 215, 216 ...) must agree with an independent
    /// implementation, Python's hashlib, when Python is installed.
    #[test]
    fn agrees_with_python_hashlib() {
        use std::io::Write;
        use std::process::{Command, Stdio};
        if Command::new("python3").arg("--version").output().is_err() {
            eprintln!("python3 not installed; skipped");
            return;
        }
        let mut all = Vec::new();
        let mut ours = String::new();
        for n in 0..=300usize {
            let data: Vec<u8> = (0..n).map(|i| (i * 7 + n) as u8).collect();
            ours.push_str(&hex(&data));
            ours.push('\n');
            all.extend_from_slice(&(n as u32).to_be_bytes());
            all.extend_from_slice(&data);
        }
        // One Python run reads every message (each after its 4-byte length)
        // and prints each one's SHA3-512.
        let script = "import sys,hashlib\nb=sys.stdin.buffer.read();i=0\nwhile i<len(b):\n n=int.from_bytes(b[i:i+4],'big');i+=4\n print(hashlib.sha3_512(b[i:i+n]).hexdigest());i+=n\n";
        let mut child = Command::new("python3")
            .args(["-I", "-c", script])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child.stdin.take().unwrap().write_all(&all).unwrap();
        let out = child.wait_with_output().unwrap();
        let theirs = String::from_utf8(out.stdout).unwrap();
        for (n, (a, b)) in theirs.lines().zip(ours.lines()).enumerate() {
            assert_eq!(a, b, "length {n}");
        }
        assert_eq!(theirs.lines().count(), 301);
    }
}
