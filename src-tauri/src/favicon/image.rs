//! Riconoscimento di un'immagine dai suoi primi byte (mai dall'estensione) e tetto
//! di dimensione. Puro.

/// Oltre questa dimensione un file non e' una favicon e non si legge.
pub const MAX_ICON_BYTES: u64 = 256 * 1024;

/// Byte iniziali in cui si cerca il tag `<svg` di un SVG (dopo prologo, commenti e doctype).
const SVG_SNIFF_BYTES: usize = 1024;
/// BOM UTF-8 che puo' precedere il testo di un SVG.
const UTF8_BOM: &[u8] = b"\xEF\xBB\xBF";
/// Il solo doctype ammesso prima del tag: quello di un SVG (un `<!DOCTYPE html>` no).
const DOCTYPE_SVG: &str = "<!doctype svg";

/// Un formato di immagine che si mostra come favicon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageKind {
    Png,
    Ico,
    Jpeg,
    Gif,
    Webp,
    Svg,
}

impl ImageKind {
    pub fn mime(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Ico => "image/x-icon",
            Self::Jpeg => "image/jpeg",
            Self::Gif => "image/gif",
            Self::Webp => "image/webp",
            Self::Svg => "image/svg+xml",
        }
    }
}

/// Firme binarie nei primi byte: `(scostamento, byte, formato)`.
const SIGNATURES: [(usize, &[u8], ImageKind); 6] = [
    (0, b"\x89PNG\r\n\x1a\n", ImageKind::Png),
    (0, b"\xFF\xD8\xFF", ImageKind::Jpeg),
    (0, b"GIF87a", ImageKind::Gif),
    (0, b"GIF89a", ImageKind::Gif),
    (8, b"WEBP", ImageKind::Webp),
    // Intestazione ICONDIR: riservato 0, tipo 1 (icona); il numero di immagini si controlla a parte.
    (0, b"\x00\x00\x01\x00", ImageKind::Ico),
];

/// Il formato di `bytes`, se e' un'immagine riconosciuta e non supera `MAX_ICON_BYTES`.
pub fn sniff(bytes: &[u8]) -> Option<ImageKind> {
    if bytes.is_empty() || bytes.len() as u64 > MAX_ICON_BYTES {
        return None;
    }
    let kind = SIGNATURES
        .iter()
        .find(|(offset, magic, _)| bytes.get(*offset..).is_some_and(|b| b.starts_with(magic)))
        .map(|s| s.2);
    match kind {
        Some(ImageKind::Webp) if !bytes.starts_with(b"RIFF") => None,
        Some(ImageKind::Ico) if ico_images(bytes) == 0 => None,
        Some(kind) => Some(kind),
        None => is_svg(bytes).then_some(ImageKind::Svg),
    }
}

/// Numero di immagini dichiarato da un ICONDIR (0 se l'intestazione e' troncata).
fn ico_images(bytes: &[u8]) -> u16 {
    bytes.get(4..6).map_or(0, |n| u16::from_le_bytes([n[0], n[1]]))
}

/// Un SVG e' testo che, saltati BOM, spazi, prologo XML, commenti e doctype SVG, apre con `<svg`.
/// Un documento HTML con un `<svg>` dentro non lo e'.
fn is_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(SVG_SNIFF_BYTES)];
    let head = head.strip_prefix(UTF8_BOM).unwrap_or(head);
    let Ok(text) = std::str::from_utf8(head).or_else(|e| std::str::from_utf8(&head[..e.valid_up_to()])) else {
        return false;
    };
    let mut rest = text.trim_start();
    loop {
        if starts_with_tag(rest, "<svg") {
            return true;
        }
        let close = if rest.starts_with("<?") {
            "?>"
        } else if rest.starts_with("<!--") {
            "-->"
        } else if rest.get(..DOCTYPE_SVG.len()).is_some_and(|h| h.eq_ignore_ascii_case(DOCTYPE_SVG)) {
            ">"
        } else {
            return false;
        };
        match rest.find(close) {
            Some(end) => rest = rest[end + close.len()..].trim_start(),
            None => return false,
        }
    }
}

/// `text` apre con il tag `tag` (senza maiuscole), seguito da uno spazio, `>` o `/`.
fn starts_with_tag(text: &str, tag: &str) -> bool {
    let Some(head) = text.get(..tag.len()) else { return false };
    head.eq_ignore_ascii_case(tag)
        && text[tag.len()..].chars().next().is_some_and(|c| c.is_ascii_whitespace() || c == '>' || c == '/')
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";
    const ICO: &[u8] = b"\x00\x00\x01\x00\x01\x00\x10\x10";

    #[test]
    fn binary_formats_are_recognized_by_their_signature() {
        assert_eq!(sniff(PNG), Some(ImageKind::Png));
        assert_eq!(sniff(ICO), Some(ImageKind::Ico));
        assert_eq!(sniff(b"\xFF\xD8\xFF\xE0\0\x10JFIF"), Some(ImageKind::Jpeg));
        assert_eq!(sniff(b"GIF89a\x01\0\x01\0"), Some(ImageKind::Gif));
        assert_eq!(sniff(b"GIF87a\x01\0\x01\0"), Some(ImageKind::Gif));
        assert_eq!(sniff(b"RIFF\x10\0\0\0WEBPVP8 "), Some(ImageKind::Webp));
    }

    #[test]
    fn signatures_need_their_whole_header() {
        assert_eq!(sniff(b"\x00\x00\x01\x00\x00\x00"), None, "ICO senza immagini");
        assert_eq!(sniff(b"\x00\x00\x01\x00"), None, "ICO troncato");
        assert_eq!(sniff(b"XXXX\x10\0\0\0WEBPVP8 "), None, "WEBP senza RIFF");
        assert_eq!(sniff(b"\x89PNG"), None, "firma PNG troncata");
    }

    #[test]
    fn svg_is_text_opening_with_the_svg_tag() {
        assert_eq!(sniff(b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>"), Some(ImageKind::Svg));
        let prolog = b"\xEF\xBB\xBF  <?xml version=\"1.0\"?>\n<!-- logo -->\n<!DOCTYPE svg>\n<SVG viewBox=\"0 0 1 1\">";
        assert_eq!(sniff(prolog), Some(ImageKind::Svg));
        assert_eq!(sniff(b"<svg>"), Some(ImageKind::Svg));
    }

    #[test]
    fn text_that_is_not_an_svg_is_refused() {
        for bad in [
            &b"<!DOCTYPE html><html><svg></svg></html>"[..],
            b"<svgx>",
            b"<svg",
            b"<!-- non chiuso <svg>",
            b"<!DOCTYPE html><svg/>",
            b"hello <svg>",
            b"{\"svg\": true}",
            b"MZ\x90\0",
            b"%PDF-1.7",
            b"",
        ] {
            assert_eq!(sniff(bad), None, "{:?}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn the_extension_does_not_matter_only_the_bytes() {
        // Il nome non arriva nemmeno a `sniff`: un .ico che e' un PNG e' un PNG, un .png di testo e' nulla.
        assert_eq!(sniff(PNG), Some(ImageKind::Png));
        assert_eq!(sniff(b"not really a png"), None);
    }

    #[test]
    fn an_image_over_the_cap_is_refused() {
        let cap = usize::try_from(MAX_ICON_BYTES).unwrap();
        let mut at_cap = PNG.to_vec();
        at_cap.resize(cap, 0);
        assert_eq!(sniff(&at_cap), Some(ImageKind::Png));
        at_cap.push(0);
        assert_eq!(sniff(&at_cap), None);
    }

    #[test]
    fn each_kind_has_an_image_mime_type() {
        for kind in [ImageKind::Png, ImageKind::Ico, ImageKind::Jpeg, ImageKind::Gif, ImageKind::Webp, ImageKind::Svg] {
            assert!(kind.mime().starts_with("image/"), "{kind:?}");
        }
    }
}
