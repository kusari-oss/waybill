//! Spec 1961 (research R3): the public crypto packages a Go binary links,
//! from Go's function table (`pclntab`).
//!
//! Function names survive stripping (`-s -w`) on ELF, Mach-O and PE. The
//! table starts with a header (`runtime/symtab.go`, `pcHeader`):
//!
//! ```text
//! magic u32 | pad u8 = 0 | pad u8 = 0 | minLC u8 | ptrSize u8
//! nfunc, nfiles, [textStart], funcnameOffset, cuOffset, filetabOffset,
//! pctabOffset, pclnOffset        (each ptrSize bytes)
//! ```
//!
//! Go 1.16–1.17 (`0xFFFFFFFA`) have no `textStart`; 1.18–1.19 (`0xFFFFFFF0`)
//! and 1.20+ (`0xFFFFFFF1`) do. The function names are the NUL-separated
//! strings from `funcnameOffset` to `cuOffset`. Go 1.2–1.15 (`0xFFFFFFFB`)
//! keep no separate name table, and are reported unread, not guessed. The
//! header is found by its magic, in either byte order, and accepted only if
//! its fields are consistent.

use std::collections::BTreeSet;

use super::table;

/// Why a Go binary's linked packages were not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unread {
    /// No consistent function-table header.
    NoTable,
    /// A Go 1.2–1.15 table, which has no separate name table.
    GoBefore116,
}

impl Unread {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Unread::NoTable => "no-table",
            Unread::GoBefore116 => "go-before-1.16",
        }
    }
}

/// A header layout: its magic, and whether it has `textStart`.
const LAYOUTS: [(u32, bool); 3] = [(0xFFFF_FFF1, true), (0xFFFF_FFF0, true), (0xFFFF_FFFA, false)];
const GO_1_2: u32 = 0xFFFF_FFFB;

#[derive(Clone, Copy)]
enum Order {
    Little,
    Big,
}

fn magic_bytes(magic: u32, order: Order) -> [u8; 6] {
    let m = match order {
        Order::Little => magic.to_le_bytes(),
        Order::Big => magic.to_be_bytes(),
    };
    [m[0], m[1], m[2], m[3], 0, 0]
}

fn word(data: &[u8], at: usize, size: usize, order: Order) -> Option<u64> {
    let b = data.get(at..at.checked_add(size)?)?;
    Some(match (size, order) {
        (4, Order::Little) => u64::from(u32::from_le_bytes(b.try_into().ok()?)),
        (4, Order::Big) => u64::from(u32::from_be_bytes(b.try_into().ok()?)),
        (8, Order::Little) => u64::from_le_bytes(b.try_into().ok()?),
        (8, Order::Big) => u64::from_be_bytes(b.try_into().ok()?),
        _ => return None,
    })
}

/// The 4 bytes after the magic's two zero pads: a plausible minLC and ptrSize.
fn plausible_sizes(data: &[u8], at: usize) -> Option<usize> {
    let min_lc = *data.get(at + 6)?;
    let ptr = *data.get(at + 7)?;
    (matches!(min_lc, 1 | 2 | 4) && matches!(ptr, 4 | 8)).then_some(usize::from(ptr))
}

/// The function-name table of a header at `at`, if its fields are consistent.
fn names_at(data: &[u8], at: usize, has_text: bool, order: Order) -> Option<&[u8]> {
    let ptr = plausible_sizes(data, at)?;
    let n = if has_text { 8 } else { 7 };
    let fields: Vec<u64> = (0..n).map(|k| word(data, at + 8 + k * ptr, ptr, order)).collect::<Option<_>>()?;
    let (nfunc, nfiles) = (fields[0], fields[1]);
    let [fname, cu, ftab, pctab, pcln] = fields[n - 5..] else { return None };
    let len = data.len() as u64;
    let end = (at as u64).checked_add(pcln)?;
    let consistent = nfunc > 0
        && nfunc <= len
        && nfiles <= len
        && 0 < fname
        && fname < cu
        && cu < ftab
        && ftab < pctab
        && pctab <= pcln
        && end < len;
    if !consistent {
        return None;
    }
    data.get(at + usize::try_from(fname).ok()?..at + usize::try_from(cu).ok()?)
}

/// The function-name table of `data`, or why there is none.
fn function_names(data: &[u8]) -> Result<&[u8], Unread> {
    for (magic, has_text) in LAYOUTS {
        for order in [Order::Little, Order::Big] {
            let needle = magic_bytes(magic, order);
            for at in memchr::memmem::find_iter(data, &needle) {
                if let Some(names) = names_at(data, at, has_text, order) {
                    return Ok(names);
                }
            }
        }
    }
    for order in [Order::Little, Order::Big] {
        let needle = magic_bytes(GO_1_2, order);
        if memchr::memmem::find_iter(data, &needle).any(|at| plausible_sizes(data, at).is_some()) {
            return Err(Unread::GoBefore116);
        }
    }
    Err(Unread::NoTable)
}

/// The package of a function name, as Go's `debug/gosym` derives it: drop a
/// generic instantiation (`[`…`]`), then take everything up to the first
/// `.` after the last `/`. `crypto/tls.(*Conn).Read` is `crypto/tls`.
pub(crate) fn package_of(name: &str) -> Option<String> {
    let bare = match (name.find('['), name.rfind(']')) {
        (Some(start), Some(end)) if end > start => format!("{}{}", &name[..start], &name[end + 1..]),
        _ => name.to_string(),
    };
    let from = bare.rfind('/').unwrap_or(0);
    let dot = bare[from..].find('.')?;
    Some(bare[..from + dot].to_string())
}

const PREFIXES: [&str; 3] = ["crypto/", "golang.org/x/crypto/", "vendor/golang.org/x/crypto/"];

/// The public crypto packages `data` (a whole Go binary) links, or why its
/// function table was not read.
pub(crate) fn linked_crypto(data: &[u8]) -> Result<BTreeSet<String>, Unread> {
    let names = function_names(data)?;
    Ok(names
        .split(|b| *b == 0)
        .filter(|n| PREFIXES.iter().any(|p| n.starts_with(p.as_bytes())))
        .filter_map(|n| std::str::from_utf8(n).ok())
        .filter_map(package_of)
        .filter(|p| table::is_public_crypto(p))
        .collect())
}

#[cfg(test)]
#[cfg_attr(test, allow(clippy::unwrap_used))]
mod tests {
    use super::*;

    /// A synthetic binary: `prefix` bytes, then a header of `magic` in
    /// `order` with `names` as its function-name table, then padding.
    fn binary(magic: u32, has_text: bool, ptr: usize, order: Order, names: &[&str]) -> Vec<u8> {
        let mut table: Vec<u8> = names.join("\0").into_bytes();
        table.push(0);
        let n = if has_text { 8 } else { 7 };
        let header = 8 + n * ptr;
        let fname = header as u64;
        let cu = fname + table.len() as u64;
        let (ftab, pctab, pcln) = (cu + 8, cu + 16, cu + 24);
        let mut fields = vec![3u64, 1];
        if has_text {
            fields.push(0x1000);
        }
        fields.extend([fname, cu, ftab, pctab, pcln]);
        let mut out = vec![0x7fu8; 64];
        let m = match order {
            Order::Little => magic.to_le_bytes(),
            Order::Big => magic.to_be_bytes(),
        };
        out.extend(m);
        out.extend([0, 0, 1, ptr as u8]);
        for f in fields {
            let b = match (ptr, order) {
                (8, Order::Little) => f.to_le_bytes().to_vec(),
                (8, Order::Big) => f.to_be_bytes().to_vec(),
                (4, Order::Little) => (f as u32).to_le_bytes().to_vec(),
                _ => (f as u32).to_be_bytes().to_vec(),
            };
            out.extend(b);
        }
        out.extend(&table);
        out.extend(vec![0u8; 64]);
        out
    }

    const NAMES: [&str; 8] = [
        "main.main",
        "crypto/sha256.(*digest).Write",
        "crypto/sha256.Sum256",
        "crypto/internal/fips140/sha256.(*Digest).Write",
        "crypto/ecdh.newNistCurve[go.shape.*crypto/internal/fips140/nistec.P256Point]",
        "vendor/golang.org/x/crypto/chacha20poly1305.New",
        "golang.org/x/crypto/argon2.IDKey.func1",
        "runtime.main",
    ];

    fn expected() -> BTreeSet<String> {
        ["crypto/ecdh", "crypto/sha256", "golang.org/x/crypto/argon2", "vendor/golang.org/x/crypto/chacha20poly1305"]
            .into_iter()
            .map(String::from)
            .collect()
    }

    #[test]
    fn s1961_the_three_layouts_in_both_byte_orders() {
        // Written out, not LAYOUTS: the test must not share the code's table.
        for (magic, has_text) in [(0xFFFF_FFF1u32, true), (0xFFFF_FFF0, true), (0xFFFF_FFFA, false)] {
            for ptr in [4, 8] {
                for order in [Order::Little, Order::Big] {
                    let data = binary(magic, has_text, ptr, order, &NAMES);
                    assert_eq!(linked_crypto(&data), Ok(expected()), "{magic:#x} ptr {ptr}");
                }
            }
        }
    }

    #[test]
    fn s1961_inconsistent_headers_are_rejected() {
        let good = binary(0xFFFF_FFF1, true, 8, Order::Little, &NAMES);
        let at = 64;
        // funcnameOffset after cuOffset.
        let mut swapped = good.clone();
        let (f, c) = (at + 8 + 3 * 8, at + 8 + 4 * 8);
        let fv: [u8; 8] = swapped[f..f + 8].try_into().unwrap();
        let cv: [u8; 8] = swapped[c..c + 8].try_into().unwrap();
        swapped[f..f + 8].copy_from_slice(&cv);
        swapped[c..c + 8].copy_from_slice(&fv);
        assert_eq!(linked_crypto(&swapped), Err(Unread::NoTable));
        // pclnOffset beyond the file.
        let mut beyond = good.clone();
        let p = at + 8 + 7 * 8;
        beyond[p..p + 8].copy_from_slice(&(1u64 << 40).to_le_bytes());
        assert_eq!(linked_crypto(&beyond), Err(Unread::NoTable));
        // A bad pointer size.
        let mut ptr = good.clone();
        ptr[at + 7] = 5;
        assert_eq!(linked_crypto(&ptr), Err(Unread::NoTable));
        // Mutation p3: an empty name table (cuOffset = funcnameOffset).
        let mut empty = good.clone();
        let fv: [u8; 8] = empty[f..f + 8].try_into().unwrap();
        empty[c..c + 8].copy_from_slice(&fv);
        assert_eq!(linked_crypto(&empty), Err(Unread::NoTable));
        // The magic alone.
        let mut bare = vec![0u8; 32];
        bare.extend(magic_bytes(0xFFFF_FFF1, Order::Little));
        bare.extend([0u8; 8]);
        assert_eq!(linked_crypto(&bare), Err(Unread::NoTable));
        assert_eq!(linked_crypto(b"no go here"), Err(Unread::NoTable));
    }

    #[test]
    fn s1961_a_go_1_2_table_is_unread() {
        let mut old = vec![0u8; 32];
        old.extend(magic_bytes(GO_1_2, Order::Little));
        old.extend([1, 8]);
        old.extend([0u8; 32]);
        assert_eq!(linked_crypto(&old), Err(Unread::GoBefore116));
        // Mutation p8: a Go 1.2 magic with an impossible pointer size is not
        // a table.
        let mut bad = vec![0u8; 32];
        bad.extend(magic_bytes(GO_1_2, Order::Little));
        bad.extend([1, 5]);
        bad.extend([0u8; 32]);
        assert_eq!(linked_crypto(&bad), Err(Unread::NoTable));
        assert_eq!(Unread::GoBefore116.as_str(), "go-before-1.16");
        assert_eq!(Unread::NoTable.as_str(), "no-table");
    }

    #[test]
    fn s1961_package_of() {
        assert_eq!(package_of("crypto/tls.(*Conn).Read").as_deref(), Some("crypto/tls"));
        assert_eq!(package_of("crypto/sha256.Sum256").as_deref(), Some("crypto/sha256"));
        assert_eq!(package_of("golang.org/x/crypto/ssh.(*Client).NewSession.func2").as_deref(), Some("golang.org/x/crypto/ssh"));
        assert_eq!(
            package_of("crypto/ecdh.(*nistCurve[go.shape.*crypto/internal/fips140/nistec.P384Point]).NewPrivateKey").as_deref(),
            Some("crypto/ecdh")
        );
        assert_eq!(package_of("main.main").as_deref(), Some("main"));
        assert_eq!(package_of("nodot"), None);
    }
}
