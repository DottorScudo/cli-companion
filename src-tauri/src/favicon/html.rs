//! Le icone dichiarate da una pagina HTML del progetto (`<link rel="icon" href="...">`)
//! e la risoluzione del loro `href` in un percorso relativo alla radice. Puro: un `href`
//! che potrebbe uscire dal progetto o andare in rete si scarta.

/// Massimo di icone considerate per pagina: oltre si ignora il resto.
const MAX_ICON_LINKS: usize = 8;
const LINK_TAG: &str = "<link";
/// Valori di `rel` che dichiarano un'icona, in ordine di preferenza (`shortcut icon` contiene `icon`).
const ICON_RELS: [&str; 2] = ["icon", "apple-touch-icon"];

/// Gli `href` delle icone della pagina, nell'ordine in cui si provano: prima le
/// `icon` (anche `shortcut icon`), poi le `apple-touch-icon`, ciascuna nell'ordine del documento.
pub fn icon_hrefs(html: &str) -> Vec<String> {
    let links = link_tags(html);
    let mut hrefs = Vec::new();
    for wanted in ICON_RELS {
        for attrs in &links {
            let is_wanted = attrs.rel.as_deref().is_some_and(|rel| rel.split_ascii_whitespace().any(|t| t == wanted));
            if let (true, Some(href)) = (is_wanted, &attrs.href) {
                if !hrefs.contains(href) {
                    hrefs.push(href.clone());
                }
            }
        }
    }
    hrefs.truncate(MAX_ICON_LINKS);
    hrefs
}

/// `rel` (in minuscolo) e `href` di un tag `<link>`.
#[derive(Default)]
struct LinkAttrs {
    rel: Option<String>,
    href: Option<String>,
}

/// I tag `<link ...>` del documento, letti come attributi. Il confronto dei nomi
/// ignora le maiuscole; il minuscolo ASCII non cambia le posizioni dei byte.
fn link_tags(html: &str) -> Vec<LinkAttrs> {
    let lower = html.to_ascii_lowercase();
    let mut tags = Vec::new();
    let mut from = 0;
    while let Some(at) = lower[from..].find(LINK_TAG).map(|i| from + i) {
        let body_start = at + LINK_TAG.len();
        let opens_tag = html[body_start..].chars().next().is_some_and(|c| c.is_ascii_whitespace());
        let (attrs, end) = parse_attributes(&html[body_start..]);
        if opens_tag {
            tags.push(attrs);
        }
        from = body_start + end;
    }
    tags
}

/// Attributi fino alla `>` che chiude il tag (fuori dalle virgolette) e byte consumati.
fn parse_attributes(tag: &str) -> (LinkAttrs, usize) {
    let bytes = tag.as_bytes();
    let mut attrs = LinkAttrs::default();
    let mut i = 0;
    let skip_spaces = |mut i: usize| {
        while i < bytes.len() && (bytes[i].is_ascii_whitespace() || bytes[i] == b'/') {
            i += 1;
        }
        i
    };
    loop {
        i = skip_spaces(i);
        if i >= bytes.len() || bytes[i] == b'>' {
            return (attrs, (i + 1).min(bytes.len()));
        }
        let name_start = i;
        while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'=' | b'>' | b'/') {
            i += 1;
        }
        let name = tag[name_start..i].to_ascii_lowercase();
        let mut j = i;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'=' {
            continue;
        }
        j += 1;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let (value, next) = attribute_value(tag, j);
        i = next;
        let slot = match name.as_str() {
            "rel" => &mut attrs.rel,
            "href" => &mut attrs.href,
            _ => continue,
        };
        // Come nei browser vale il primo attributo con quel nome.
        if slot.is_none() {
            *slot = Some(if name == "rel" { value.to_ascii_lowercase() } else { value.to_string() });
        }
    }
}

/// Valore di un attributo che inizia in `at`: fra virgolette (doppie o singole) o senza.
fn attribute_value(tag: &str, at: usize) -> (&str, usize) {
    let bytes = tag.as_bytes();
    match bytes.get(at) {
        Some(&quote @ (b'"' | b'\'')) => {
            let start = at + 1;
            match tag[start..].find(quote as char) {
                Some(len) => (&tag[start..start + len], start + len + 1),
                None => (&tag[start..], tag.len()),
            }
        }
        _ => {
            let len = tag[at..].find(|c: char| c.is_ascii_whitespace() || c == '>').unwrap_or(tag.len() - at);
            (&tag[at..at + len], at + len)
        }
    }
}

/// Il percorso (relativo alla radice, con `/`) a cui punta `href` della pagina `page_rel`,
/// risolto rispetto alla cartella della pagina. Si accetta solo un percorso relativo: niente
/// schema (`http:`, `data:`, `file:`), niente `//`, `/` iniziale, `\`, `..` o `%` (che il
/// browser decodificherebbe in un `..`). Query e frammento si tolgono.
pub fn resolve_href(page_rel: &str, href: &str) -> Option<String> {
    let href = href.trim();
    let path = href.split(['?', '#']).next().unwrap_or_default();
    let refused = |c: char| c == ':' || c == '\\' || c == '%' || c.is_control();
    if path.is_empty() || path.starts_with('/') || path.contains("//") || path.chars().any(refused) {
        return None;
    }
    let mut segments: Vec<&str> = match page_rel.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').collect(),
        None => Vec::new(),
    };
    for segment in path.split('/') {
        match segment {
            "." => {}
            ".." | "" => return None,
            name => segments.push(name),
        }
    }
    Some(segments.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_come_before_touch_icons_each_in_document_order() {
        let html = r#"<html><head>
            <link rel="apple-touch-icon" href="touch.png">
            <link rel="stylesheet" href="style.css">
            <LINK REL="Shortcut Icon" HREF="old.ico">
            <link
              href='new.svg'
              rel=icon type="image/svg+xml" />
        </head></html>"#;
        assert_eq!(icon_hrefs(html), ["old.ico", "new.svg", "touch.png"]);
    }

    #[test]
    fn links_without_an_icon_rel_or_an_href_are_ignored() {
        let html = r#"<link rel="iconic" href="a.png"><link rel="icon"><link href="b.png"><linkx rel="icon" href="c.png">
            <link rel="preload icon-like" href="d.png"><meta rel="icon" href="e.png">"#;
        assert!(icon_hrefs(html).is_empty(), "{:?}", icon_hrefs(html));
    }

    #[test]
    fn the_first_attribute_wins_and_quotes_hide_the_end_of_the_tag() {
        let html = r#"<link rel="icon" data-x="a>b" href="one.png" href="two.png">"#;
        assert_eq!(icon_hrefs(html), ["one.png"]);
        assert_eq!(icon_hrefs(r#"<link rel="icon" href="unterminated"#), ["unterminated"]);
        assert!(icon_hrefs("<link").is_empty());
    }

    #[test]
    fn duplicates_are_dropped_and_the_list_is_bounded() {
        let many: String =
            (0..20).map(|i| format!("<link rel=icon href=i{i}.png><link rel=icon href=i0.png>")).collect();
        let hrefs = icon_hrefs(&many);
        assert_eq!(hrefs.len(), MAX_ICON_LINKS);
        assert_eq!(hrefs[..2], ["i0.png", "i1.png"]);
    }

    #[test]
    fn a_relative_href_is_resolved_against_the_folder_of_the_page() {
        assert_eq!(resolve_href("index.html", "favicon.ico").as_deref(), Some("favicon.ico"));
        assert_eq!(resolve_href("public/index.html", "./img/logo.svg").as_deref(), Some("public/img/logo.svg"));
        assert_eq!(resolve_href("web/public/index.html", " icon.png?v=3#x ").as_deref(), Some("web/public/icon.png"));
        assert_eq!(resolve_href("index.html", "a..b/c.png").as_deref(), Some("a..b/c.png"));
    }

    #[test]
    fn malicious_or_remote_hrefs_are_refused() {
        for bad in [
            "",
            "?v=1",
            "#",
            "/favicon.ico",
            "//evil.example/x.png",
            "https://evil.example/x.png",
            "http:x.png",
            "data:image/png;base64,AAAA",
            "javascript:alert(1)",
            "file:///etc/passwd",
            "C:/Windows/win.ini",
            "../secret.png",
            "img/../../secret.png",
            "img/..",
            "%2e%2e/secret.png",
            "img\\..\\x.png",
            "img//x.png",
            "img/",
            "a\u{0}b.png",
            "a\nb.png",
        ] {
            assert_eq!(resolve_href("public/index.html", bad), None, "{bad:?}");
        }
    }
}
