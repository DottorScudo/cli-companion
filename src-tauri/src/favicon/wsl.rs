//! I candidati di un workspace WSL letti con **un solo** `wsl.exe`: uno script `sh`
//! costante riceve la radice e i candidati come argomenti (mai interpolati) e
//! restituisce in una volta i file che esistono, dentro la radice e entro il tetto,
//! fino al primo file `favicon.*` o icona trovato. Lo script estrae anche gli `href` dei
//! `<link>` con `icon` delle pagine e ne legge i file: e' solo un'anticipazione, la
//! scelta e le verifiche le rifa' il Rust (`html::resolve_href`, `segments_within`,
//! `search`). Costruzione degli argomenti e lettura della risposta sono funzioni pure.

use super::candidates::Candidate;
use super::html::resolve_href;
use super::image::MAX_ICON_BYTES;
use super::search::IconSource;
use crate::automation::OutputCap;
use crate::files::{rel_path, run_script, segments_within};
use crate::platform::TargetKind;
use crate::workspaces::Workspace;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::collections::HashMap;
use std::path::Path;

/// `$1` radice, `$2` tetto in byte, poi i candidati: `h:<rel>` (pagina) o `f:<rel>` (icona).
/// Stampa la radice reale, poi un record per file letto: `<tipo>`, `<rel>`, `<href>`,
/// `<percorso reale>`, `<base64>`, ciascuno terminato da NUL. Si ferma alla prima icona.
const PROBE_SCRIPT: &str = r#"set -f
root=$(realpath -e -- "$1") || { echo "root not found: $1" >&2; exit 3; }
cap=$2
shift 2
printf '%s\000' "$root"
emit() {
  [ -f "$4" ] && [ -r "$4" ] || return 1
  real=$(realpath -e -- "$4") || return 1
  case "$real" in "$root"/*) ;; *) return 1 ;; esac
  size=$(stat -c %s -- "$real") || return 1
  [ "$size" -le "$cap" ] || return 1
  data=$(head -c "$cap" < "$real" | base64 -w0) || return 1
  printf '%s\000%s\000%s\000%s\000%s\000' "$1" "$2" "$3" "$real" "$data"
}
for arg; do
  rel=${arg#?:}
  case "$arg" in
    h:*)
      emit h "$rel" "" "$root/$rel" || continue
      case "$rel" in */*) dir=${rel%/*}/ ;; *) dir= ;; esac
      head -c "$cap" < "$root/$rel" | tr '\r\n\t' '   ' | grep -o -i '<link[^>]*>' | grep -i 'icon' \
        | grep -o -i "href *= *[\"'][^\"']*" | sed "s/^[^\"']*[\"']//" \
        | while IFS= read -r href; do emit l "$rel" "$href" "$root/$dir${href%%[?#]*}" || true; done
      ;;
    f:*) emit f "$rel" "" "$root/$rel" && break ;;
  esac
done
exit 0"#;

/// Tetto dell'output: poche pagine e icone, ciascuna entro `MAX_ICON_BYTES` (in base64).
const PROBE_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Campi di un record della risposta.
const RECORD_FIELDS: usize = 5;

/// I file letti dallo script, per percorso relativo alla radice.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    files: HashMap<String, Vec<u8>>,
}

impl IconSource for Snapshot {
    fn read(&self, rel: &str) -> Option<Vec<u8>> {
        self.files.get(rel).cloned()
    }
}

/// Legge i candidati di `plan` nella distro del workspace, con un solo `wsl.exe`.
pub fn snapshot(ws: &Workspace, plan: &[Candidate]) -> Result<Snapshot, String> {
    let cap = MAX_ICON_BYTES.to_string();
    let candidates = probe_args(plan);
    let mut args = vec![ws.path.as_str(), cap.as_str()];
    args.extend(candidates.iter().map(String::as_str));
    let out = run_script(ws, PROBE_SCRIPT, &args, OutputCap::head(PROBE_OUTPUT_BYTES))?;
    parse_probe(&out)
}

/// I candidati come argomenti dello script, nell'ordine di priorita'.
fn probe_args(plan: &[Candidate]) -> Vec<String> {
    plan.iter()
        .map(|c| match c {
            Candidate::Page(rel) => format!("h:{rel}"),
            Candidate::Icon(rel) => format!("f:{rel}"),
        })
        .collect()
}

/// La risposta dello script: radice reale, poi i record. Un record troncato (tetto
/// dell'output) si scarta; un file fuori dalla radice reale, con un percorso non valido
/// o un `href` che il Rust non accetta non entra nell'istantanea.
fn parse_probe(out: &str) -> Result<Snapshot, String> {
    let mut fields = out.split('\0');
    let root = fields.next().filter(|r| r.starts_with('/')).ok_or("favicon: risposta inattesa dalla distro")?;
    let fields: Vec<&str> = fields.collect();
    let mut snapshot = Snapshot::default();
    // L'ultimo elemento e' cio' che segue l'ultimo NUL: vuoto se l'output e' completo.
    let complete = &fields[..fields.len().saturating_sub(1)];
    // Un record incompleto in coda (output tagliato) resta fuori dai blocchi interi.
    for &[kind, rel, href, real, data] in complete.as_chunks::<RECORD_FIELDS>().0 {
        let key = match kind {
            "h" | "f" => Some(rel.to_string()),
            "l" => resolve_href(rel, href),
            _ => None,
        };
        let Some(key) = key.filter(|k| rel_path(k, TargetKind::Wsl).is_ok()) else { continue };
        if segments_within(Path::new(root), Path::new(real)).is_err() {
            continue;
        }
        let Ok(bytes) = STANDARD.decode(data) else { continue };
        snapshot.files.entry(key).or_insert(bytes);
    }
    Ok(snapshot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::favicon::candidates::plan;
    use crate::favicon::search::search;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn record(kind: &str, rel: &str, href: &str, real: &str, content: &[u8]) -> String {
        format!("{kind}\0{rel}\0{href}\0{real}\0{}\0", STANDARD.encode(content))
    }

    #[test]
    fn candidates_are_passed_as_arguments_in_priority_order() {
        let plan = vec![Candidate::Page("index.html".into()), Candidate::Icon("a b/$(x);.png".into())];
        assert_eq!(probe_args(&plan), ["h:index.html", "f:a b/$(x);.png"]);
        assert!(!PROBE_SCRIPT.contains("index.html"), "lo script e' costante");
    }

    #[test]
    fn records_become_files_keyed_by_their_relative_path() {
        let out = format!(
            "/p\0{}{}{}",
            record("h", "public/index.html", "", "/p/public/index.html", b"<link rel=icon href='./i.png?v=1'>"),
            record("l", "public/index.html", "./i.png?v=1", "/p/public/i.png", PNG),
            record("f", "favicon.ico", "", "/p/favicon.ico", b"ico"),
        );
        let snapshot = parse_probe(&out).unwrap();
        assert_eq!(snapshot.read("public/i.png").as_deref(), Some(PNG));
        assert_eq!(snapshot.read("favicon.ico").as_deref(), Some(&b"ico"[..]));
        let found = search(&snapshot, &plan(&[String::new()])).unwrap();
        assert_eq!(found.source, "public/i.png");
    }

    #[test]
    fn files_outside_the_root_or_in_git_are_dropped() {
        let out = format!(
            "/p\0{}{}{}",
            record("f", "favicon.ico", "", "/etc/passwd", b"x"),
            record("f", "favicon.png", "", "/p/.git/x.png", PNG),
            record("f", "public/favicon.png", "", "/p2/favicon.png", PNG),
        );
        assert_eq!(parse_probe(&out).unwrap(), Snapshot::default());
    }

    #[test]
    fn link_records_with_hrefs_the_rust_refuses_are_dropped() {
        let out = format!(
            "/p\0{}{}{}",
            record("l", "index.html", "../p/x.png", "/p/x.png", PNG),
            record("l", "index.html", "/x.png", "/p/x.png", PNG),
            record("l", "index.html", "https://e/x.png", "/p/x.png", PNG),
        );
        assert_eq!(parse_probe(&out).unwrap(), Snapshot::default());
    }

    #[test]
    fn a_cut_answer_keeps_only_complete_records() {
        let full = record("f", "favicon.png", "", "/p/favicon.png", PNG);
        let out = format!("/p\0{full}{}", &full[..full.len() - 3]);
        let snapshot = parse_probe(&out).unwrap();
        assert_eq!(snapshot.files.len(), 1);
        assert_eq!(parse_probe("/p\0").unwrap(), Snapshot::default());
    }

    #[test]
    fn garbage_is_an_error_or_ignored() {
        assert!(parse_probe("").is_err());
        assert!(parse_probe("not a path\0").is_err());
        let bad_base64 = "/p\0f\0favicon.png\0\0/p/favicon.png\0!!!\0";
        assert_eq!(parse_probe(bad_base64).unwrap(), Snapshot::default());
        let unknown_kind = format!("/p\0{}", record("x", "favicon.png", "", "/p/favicon.png", PNG));
        assert_eq!(parse_probe(&unknown_kind).unwrap(), Snapshot::default());
    }
}
