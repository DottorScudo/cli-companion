//! Il testo di un file per l'editor: impronta del contenuto, fine riga e BOM
//! rilevati in lettura e riapplicati in scrittura. Funzioni pure.
//!
//! L'impronta e' lo SHA-256 dei byte su disco, non `mtime` + dimensione: un agente che
//! riscrive un file nello stesso secondo con la stessa lunghezza (un carattere cambiato)
//! non cambia ne' l'una ne' l'altra, e su WSL `mtime` passerebbe da `stat` con la sua
//! precisione. Il contenuto (al piu' `MAX_READ_BYTES`) si legge comunque per mostrarlo,
//! quindi l'impronta costa solo il calcolo. La stessa impronta la calcola `sha256sum`
//! nella distro per il controllo finale del salvataggio su WSL.

use super::dto::FilesEol;
use sha2::{Digest, Sha256};

/// BOM UTF-8.
pub const BOM: &[u8] = b"\xEF\xBB\xBF";
/// Lunghezza di un'impronta esadecimale (SHA-256).
const HASH_HEX_LEN: usize = 64;

/// SHA-256 di `bytes` in esadecimale minuscolo.
pub fn content_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// `hash` ha la forma di un'impronta (64 cifre esadecimali minuscole)?
pub fn is_content_hash(hash: &str) -> bool {
    hash.len() == HASH_HEX_LEN && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Il contenuto senza BOM e se il BOM c'era.
pub fn split_bom(bytes: &[u8]) -> (&[u8], bool) {
    match bytes.strip_prefix(BOM) {
        Some(rest) => (rest, true),
        None => (bytes, false),
    }
}

/// Fine riga di `bytes`. Un `\r` isolato (vecchio Mac) non conta.
pub fn detect_eol(bytes: &[u8]) -> FilesEol {
    let (crlf, lf) = count_eol(bytes);
    match (crlf, lf) {
        (0, 0) => FilesEol::None,
        (_, 0) => FilesEol::Crlf,
        (0, _) => FilesEol::Lf,
        _ => FilesEol::Mixed,
    }
}

/// Quanti `\r\n` e quanti `\n` senza `\r` prima.
fn count_eol(bytes: &[u8]) -> (usize, usize) {
    let mut crlf = 0;
    let mut lf = 0;
    for (i, b) in bytes.iter().enumerate() {
        if *b == b'\n' {
            if i > 0 && bytes[i - 1] == b'\r' {
                crlf += 1;
            } else {
                lf += 1;
            }
        }
    }
    (crlf, lf)
}

/// La fine riga con cui si salva un file letto con `bytes`: la sua, oppure la piu'
/// frequente se e' mista (LF a parita'), LF se non ha a capo o se il file e' nuovo.
pub fn eol_for_save(bytes: Option<&[u8]>) -> &'static str {
    let (crlf, lf) = bytes.map(count_eol).unwrap_or_default();
    if crlf > lf {
        "\r\n"
    } else {
        "\n"
    }
}

/// I byte da scrivere per `text` (dall'editor, con `\n`): le fini riga diventano
/// `eol`, il BOM si mette se `bom`. Un BOM o dei `\r\n` gia' nel testo non si raddoppiano.
pub fn encode(text: &str, eol: &str, bom: bool) -> Vec<u8> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let normalized = text.replace("\r\n", "\n");
    let body = if eol == "\n" { normalized } else { normalized.replace('\n', eol) };
    let mut out = Vec::with_capacity(body.len() + BOM.len());
    if bom {
        out.extend_from_slice(BOM);
    }
    out.extend_from_slice(body.as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hash_is_the_sha256_of_the_bytes() {
        assert_eq!(content_hash(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(content_hash(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_ne!(content_hash(b"a\n"), content_hash(b"a\r\n"), "la fine riga cambia l'impronta");
    }

    #[test]
    fn only_lowercase_hex_of_the_right_length_is_a_hash() {
        assert!(is_content_hash(&content_hash(b"x")));
        for bad in ["", "abc", &"A".repeat(64), &"g".repeat(64), &"a".repeat(65)] {
            assert!(!is_content_hash(bad), "{bad}");
        }
    }

    #[test]
    fn the_bom_is_detected_and_split() {
        assert_eq!(split_bom(b"\xEF\xBB\xBFhi"), (&b"hi"[..], true));
        assert_eq!(split_bom(b"hi"), (&b"hi"[..], false));
        assert_eq!(split_bom(b"\xEF\xBB"), (&b"\xEF\xBB"[..], false), "BOM incompleto");
    }

    #[test]
    fn line_endings_are_detected() {
        assert_eq!(detect_eol(b"one line"), FilesEol::None);
        assert_eq!(detect_eol(b"a\nb\n"), FilesEol::Lf);
        assert_eq!(detect_eol(b"a\r\nb\r\n"), FilesEol::Crlf);
        assert_eq!(detect_eol(b"a\r\nb\n"), FilesEol::Mixed);
        assert_eq!(detect_eol(b"\n"), FilesEol::Lf);
        assert_eq!(detect_eol(b"old\rmac"), FilesEol::None, "un \\r isolato non e' una fine riga");
    }

    #[test]
    fn the_save_keeps_the_file_line_ending_or_the_most_frequent_one() {
        assert_eq!(eol_for_save(Some(b"a\r\nb\r\n")), "\r\n");
        assert_eq!(eol_for_save(Some(b"a\nb\n")), "\n");
        assert_eq!(eol_for_save(Some(b"a\r\nb\r\nc\n")), "\r\n");
        assert_eq!(eol_for_save(Some(b"a\r\nb\n")), "\n", "a parita' LF");
        assert_eq!(eol_for_save(Some(b"none")), "\n");
        assert_eq!(eol_for_save(None), "\n", "file nuovo");
    }

    #[test]
    fn encoding_applies_line_endings_and_bom_without_doubling_them() {
        assert_eq!(encode("a\nb\n", "\r\n", false), b"a\r\nb\r\n");
        assert_eq!(encode("a\r\nb\n", "\r\n", false), b"a\r\nb\r\n", "\\r\\n gia' presenti");
        assert_eq!(encode("a\r\nb", "\n", false), b"a\nb");
        assert_eq!(encode("x", "\n", true), b"\xEF\xBB\xBFx");
        assert_eq!(encode("\u{feff}x", "\n", true), b"\xEF\xBB\xBFx", "il BOM nel testo non si raddoppia");
        assert_eq!(encode("\u{feff}x", "\n", false), b"x");
        assert_eq!(encode("", "\r\n", true), BOM);
    }
}
