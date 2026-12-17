//! `FileSystem` di una distro WSL: script `sh` costanti lanciati con
//! `wsl.exe -e sh -c <script> sh <argomenti...>`. I percorsi sono argomenti
//! separati, mai interpolati nello script (come `WSL_KILL_SCRIPT` dell'automazione).
//! Costruzione dei comandi e lettura delle risposte sono funzioni pure.

use super::dto::FilesEntryKind;
use super::fs::{FileSystem, RawBody, RawEntry, RawFile, RawListing, WriteDone, WriteMode};
use crate::automation::{run_program_with, OutputCap};
use crate::git::runner::failure;
use crate::platform::output_with_input;
use crate::workspaces::Workspace;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::time::Duration;

/// Tetto di ogni script: l'interfaccia non deve restare appesa su una distro lenta.
const SCRIPT_TIMEOUT: Duration = Duration::from_secs(30);
/// Cartella di lavoro degli script: tutti i percorsi sono assoluti.
const SCRIPT_CWD: &str = "/";
/// Tetto dell'output di un elenco (poche decine di migliaia di voci).
const LIST_OUTPUT_BYTES: usize = 8 * 1024 * 1024;
/// Margine dell'output di una lettura per la riga con la dimensione.
const SIZE_LINE_BYTES: usize = 32;
/// Byte di dati per ogni gruppo base64 e caratteri che lo rappresentano.
const BASE64_GROUP: (u64, u64) = (3, 4);

/// `realpath -e`: stampa i due percorsi reali, uno per riga; fallisce se non esistono.
const CANONICAL_SCRIPT: &str = "realpath -e -- \"$1\" \"$2\"";
/// `dir` o `file`.
const KIND_SCRIPT: &str = "if [ -d \"$1\" ]; then echo dir; else echo file; fi";
/// Una voce per record, terminata da NUL (un nome puo' contenere qualsiasi carattere
/// tranne NUL e `/`): `<tipo find>\t<byte>\t<nome>`.
const LIST_SCRIPT: &str = "[ -d \"$1\" ] || { echo \"not a directory: $1\" >&2; exit 3; }; \
find \"$1\" -mindepth 1 -maxdepth 1 -printf '%y\\t%s\\t%f\\0'";
/// Prima riga: la dimensione. Poi, solo se non supera `$2`, il contenuto in base64
/// (l'output di un processo passa come testo: i byte binari andrebbero persi).
const READ_SCRIPT: &str = "[ -f \"$1\" ] && [ -r \"$1\" ] || { echo \"not a readable file: $1\" >&2; exit 3; }; \
size=$(stat -c %s -- \"$1\") || exit 4; printf '%s\\n' \"$size\"; \
if [ \"$size\" -le \"$2\" ]; then head -c \"$2\" < \"$1\" | base64 -w0; fi";

/// `yes` se al percorso c'e' qualcosa, anche un link rotto (`-L`), altrimenti `no`.
const EXISTS_SCRIPT: &str = "if [ -e \"$1\" ] || [ -L \"$1\" ]; then echo yes; else echo no; fi";
/// Salvataggio dell'editor: il contenuto arriva su stdin (mai attraverso il percorso di
/// rete `\\wsl.localhost\<distro>`). `$1` il file, `$2` `create` o `replace`, `$3` l'impronta
/// attesa. Ultimo controllo (`changed` se il file non e' piu' quello atteso: esiste gia',
/// e' sparito o ha un'altra impronta), poi temporaneo nella stessa cartella con i permessi
/// del file (`chmod --reference`, GNU; altrove restano quelli predefiniti) e `mv` atomico.
/// `sha256sum` legge da stdin, cosi' il nome del file non compare nella sua risposta.
const WRITE_SCRIPT: &str = "p=$1; \
if [ \"$2\" = create ]; then if [ -e \"$p\" ] || [ -L \"$p\" ]; then echo changed; exit 0; fi; \
else [ -f \"$p\" ] || { echo changed; exit 0; }; \
have=$(sha256sum < \"$p\") || exit 4; [ \"${have%% *}\" = \"$3\" ] || { echo changed; exit 0; }; fi; \
tmp=$(dirname -- \"$p\")/.$(basename -- \"$p\").$$.tmp; \
cat > \"$tmp\" || { rm -f -- \"$tmp\"; exit 5; }; \
if [ \"$2\" != create ]; then chmod --reference=\"$p\" -- \"$tmp\" 2>/dev/null; fi; \
mv -f -- \"$tmp\" \"$p\" || { rm -f -- \"$tmp\"; exit 6; }; echo written";

pub struct WslFileSystem<'a> {
    ws: &'a Workspace,
}

impl<'a> WslFileSystem<'a> {
    pub fn new(ws: &'a Workspace) -> Self {
        Self { ws }
    }

    fn run(&self, script: &str, args: &[&str], cap: OutputCap) -> Result<String, String> {
        run_script(self.ws, script, args, cap)
    }
}

/// Esegue lo script costante `script` nella distro del workspace con `args` come
/// argomenti posizionali (un solo `wsl.exe`, tetto di `SCRIPT_TIMEOUT`); lo stdout se riesce.
pub fn run_script(ws: &Workspace, script: &str, args: &[&str], cap: OutputCap) -> Result<String, String> {
    let argv = sh_argv(script, args);
    let out = run_program_with(ws, SCRIPT_CWD, "sh", &argv, SCRIPT_TIMEOUT, cap)?;
    if out.ok {
        Ok(out.stdout)
    } else {
        Err(failure("wsl", &out))
    }
}

/// Argomenti di `sh` per uno script costante: `$0` e' `sh`, `$1...` sono `args`.
fn sh_argv<'a>(script: &'a str, args: &[&'a str]) -> Vec<&'a str> {
    let mut argv = vec!["-c", script, "sh"];
    argv.extend_from_slice(args);
    argv
}

/// Output massimo di una lettura di `max_bytes` byte: dimensione piu' il base64 del contenuto.
fn read_output_bytes(max_bytes: u64) -> usize {
    let (data, text) = BASE64_GROUP;
    let encoded = max_bytes.div_ceil(data) * text;
    usize::try_from(encoded).unwrap_or(usize::MAX - SIZE_LINE_BYTES) + SIZE_LINE_BYTES
}

impl FileSystem for WslFileSystem<'_> {
    fn canonicalize(&self, root: &str, target: &str) -> Result<(String, String), String> {
        let out = self.run(CANONICAL_SCRIPT, &[root, target], OutputCap::DEFAULT)?;
        parse_canonical(&out)
    }

    fn is_dir(&self, path: &str) -> Result<bool, String> {
        Ok(self.run(KIND_SCRIPT, &[path], OutputCap::DEFAULT)?.trim() == "dir")
    }

    fn list_dir(&self, dir: &str) -> Result<RawListing, String> {
        let out = self.run(LIST_SCRIPT, &[dir], OutputCap::head(LIST_OUTPUT_BYTES))?;
        parse_listing(&out, LIST_OUTPUT_BYTES)
    }

    fn read(&self, path: &str, max_bytes: u64) -> Result<RawFile, String> {
        let limit = max_bytes.to_string();
        let out = self.run(READ_SCRIPT, &[path, &limit], OutputCap::head(read_output_bytes(max_bytes)))?;
        parse_read(&out, max_bytes)
    }

    fn exists(&self, path: &str) -> Result<bool, String> {
        Ok(self.run(EXISTS_SCRIPT, &[path], OutputCap::DEFAULT)?.trim() == "yes")
    }

    fn write(&self, path: &str, bytes: &[u8], mode: WriteMode) -> Result<WriteDone, String> {
        let argv = write_argv(path, mode);
        let mut cmd = self.ws.target()?.program_command(SCRIPT_CWD, "sh", &argv);
        let out = output_with_input(&mut cmd, bytes.to_vec(), SCRIPT_TIMEOUT).map_err(|e| format!("wsl: {e}"))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr);
            return Err(format!("salvataggio non riuscito in WSL: {}", crate::validate::clip(stderr.trim())));
        }
        parse_write(&stdout)
    }
}

/// Argomenti di `sh` per il salvataggio: file, modo e impronta attesa (vuota per `create`).
fn write_argv<'a>(path: &'a str, mode: WriteMode<'a>) -> Vec<&'a str> {
    let (kind, hash) = match mode {
        WriteMode::Create => ("create", ""),
        WriteMode::Replace { expected_hash } => ("replace", expected_hash),
    };
    sh_argv(WRITE_SCRIPT, &[path, kind, hash])
}

/// Ultima riga dello script di salvataggio.
fn parse_write(out: &str) -> Result<WriteDone, String> {
    match out.lines().last().map(str::trim) {
        Some("written") => Ok(WriteDone::Written),
        Some("changed") => Ok(WriteDone::Changed),
        _ => Err(format!("salvataggio: risposta inattesa da WSL: {}", crate::validate::clip(out))),
    }
}

/// Le due righe di `realpath`: radice e destinazione.
fn parse_canonical(out: &str) -> Result<(String, String), String> {
    let mut lines = out.lines();
    match (lines.next(), lines.next(), lines.next()) {
        (Some(root), Some(target), None) if !root.is_empty() && !target.is_empty() => {
            Ok((root.to_string(), target.to_string()))
        }
        _ => Err("realpath: risposta inattesa (un percorso con un a capo?)".to_string()),
    }
}

/// Record `<tipo>\t<byte>\t<nome>\0` di `find -printf`. L'ultimo record, se l'output e'
/// stato tagliato dal tetto (`cap`), e' incompleto: si scarta e l'elenco e' `truncated`.
fn parse_listing(out: &str, cap: usize) -> Result<RawListing, String> {
    let complete = out.rfind('\0').map_or("", |end| &out[..end]);
    let mut entries = Vec::new();
    for record in complete.split('\0').filter(|r| !r.is_empty()) {
        let mut parts = record.splitn(3, '\t');
        let (Some(kind), Some(size), Some(name)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("find: record inatteso: {}", crate::validate::clip(record)));
        };
        let Some(kind) = entry_kind(kind) else { continue };
        let size = if kind == FilesEntryKind::File {
            size.parse().map_err(|_| format!("find: dimensione non valida: {size}"))?
        } else {
            0
        };
        entries.push(RawEntry { name: name.to_string(), kind, size });
    }
    Ok(RawListing { entries, truncated: out.len() > cap })
}

/// Tipo di `find %y`; socket, pipe e file di dispositivo non sono sfogliabili.
fn entry_kind(find_type: &str) -> Option<FilesEntryKind> {
    match find_type {
        "f" => Some(FilesEntryKind::File),
        "d" => Some(FilesEntryKind::Dir),
        "l" => Some(FilesEntryKind::Symlink),
        _ => None,
    }
}

/// Riga con la dimensione, poi (se il file non supera `max_bytes`) il contenuto in base64.
fn parse_read(out: &str, max_bytes: u64) -> Result<RawFile, String> {
    let (size, encoded) = out.split_once('\n').ok_or("lettura: risposta inattesa")?;
    let size: u64 = size.trim().parse().map_err(|_| format!("lettura: dimensione non valida: {size}"))?;
    if size > max_bytes {
        return Ok(RawFile { size, body: RawBody::TooLarge });
    }
    let bytes = STANDARD.decode(encoded.trim()).map_err(|e| format!("lettura: contenuto non valido: {e}"))?;
    Ok(RawFile { size, body: RawBody::Bytes(bytes) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_get_the_paths_as_separate_arguments() {
        let evil = "/home/me/a b; rm -rf ~ $(x) \"q\"";
        let argv = sh_argv(LIST_SCRIPT, &[evil]);
        assert_eq!(argv, ["-c", LIST_SCRIPT, "sh", evil]);
        for script in [CANONICAL_SCRIPT, KIND_SCRIPT, LIST_SCRIPT, READ_SCRIPT, EXISTS_SCRIPT, WRITE_SCRIPT] {
            assert!(!script.contains(evil), "lo script e' costante");
        }
    }

    #[test]
    fn saving_passes_path_mode_and_hash_as_arguments_and_the_content_on_stdin() {
        let evil = "/home/me/a b; rm -rf ~ $(x)";
        let hash = "ab".repeat(32);
        let replace = write_argv(evil, WriteMode::Replace { expected_hash: &hash });
        assert_eq!(replace, ["-c", WRITE_SCRIPT, "sh", evil, "replace", hash.as_str()]);
        assert_eq!(write_argv("/r/new.rs", WriteMode::Create), ["-c", WRITE_SCRIPT, "sh", "/r/new.rs", "create", ""]);
        assert!(!WRITE_SCRIPT.contains("wsl.localhost"), "mai attraverso il percorso di rete");
        let target = crate::platform::Target::Wsl { distro: "Ubuntu".into() };
        let cmd = target.program_command(SCRIPT_CWD, "sh", &replace);
        assert_eq!(cmd.get_program(), "wsl.exe");
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args[..6], ["-d", "Ubuntu", "--cd", "/", "-e", "sh"]);
        assert_eq!(args.last().map(String::as_str), Some(hash.as_str()));
    }

    #[test]
    fn the_save_script_answers_written_or_changed() {
        assert_eq!(parse_write("written\n").unwrap(), WriteDone::Written);
        assert_eq!(parse_write("noise from a profile\nchanged\n").unwrap(), WriteDone::Changed);
        for bad in ["", "ok\n", "writtenx"] {
            assert!(parse_write(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn the_workspace_command_is_wsl_exe_running_sh_in_the_distro() {
        // `run_program_with` passa da `Target::program_command`: `wsl.exe -d <distro> --cd / -e sh -c ...`.
        let target = crate::platform::Target::Wsl { distro: "Ubuntu".into() };
        let cmd = target.program_command(SCRIPT_CWD, "sh", &sh_argv(CANONICAL_SCRIPT, &["/r", "/r/a b"]));
        let args: Vec<String> = cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect();
        assert_eq!(args, ["-d", "Ubuntu", "--cd", "/", "-e", "sh", "-c", CANONICAL_SCRIPT, "sh", "/r", "/r/a b"]);
    }

    #[test]
    fn read_output_budget_covers_the_base64_of_the_largest_file() {
        assert_eq!(read_output_bytes(3), 4 + SIZE_LINE_BYTES);
        assert_eq!(read_output_bytes(4), 8 + SIZE_LINE_BYTES);
        assert!(read_output_bytes(1024 * 1024) >= 1024 * 1024 / 3 * 4 + 4);
    }

    #[test]
    fn realpath_answers_with_exactly_two_lines() {
        assert_eq!(parse_canonical("/r\n/r/a\n").unwrap(), ("/r".to_string(), "/r/a".to_string()));
        for bad in ["", "/r\n", "/r\n/r/a\n/extra\n", "/r\n\n"] {
            assert!(parse_canonical(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn listing_reads_nul_terminated_records() {
        let out = "f\t12\ta.txt\0d\t4096\tsrc\0l\t7\tlink\0p\t0\tfifo\0f\t0\tweird\tname\n\0";
        let listing = parse_listing(out, out.len()).unwrap();
        let expected = [
            ("a.txt", FilesEntryKind::File, 12),
            ("src", FilesEntryKind::Dir, 0),
            ("link", FilesEntryKind::Symlink, 0),
            ("weird\tname\n", FilesEntryKind::File, 0),
        ];
        let got: Vec<_> = listing.entries.iter().map(|e| (e.name.as_str(), e.kind, e.size)).collect();
        assert_eq!(got, expected, "i tipi speciali sono omessi, tab e a capo nei nomi no");
        assert!(!listing.truncated);
    }

    #[test]
    fn a_cut_listing_drops_the_partial_record_and_says_so() {
        let out = "f\t1\ta\0f\t1\tb\0f\t1\tpartia";
        let listing = parse_listing(out, out.len() - 1).unwrap();
        assert_eq!(listing.entries.len(), 2);
        assert!(listing.truncated);
        assert_eq!(parse_listing("", 10).unwrap(), RawListing::default());
    }

    #[test]
    fn a_malformed_record_is_an_error() {
        assert!(parse_listing("f\t1\0", 100).is_err());
        assert!(parse_listing("f\tNaN\tx\0", 100).is_err());
    }

    #[test]
    fn reading_decodes_the_base64_after_the_size_line() {
        let encoded = STANDARD.encode(b"\x00ab\xff");
        let file = parse_read(&format!("4\n{encoded}"), 10).unwrap();
        assert_eq!(file, RawFile { size: 4, body: RawBody::Bytes(b"\x00ab\xff".to_vec()) });
        assert_eq!(parse_read("0\n", 10).unwrap(), RawFile { size: 0, body: RawBody::Bytes(Vec::new()) });
    }

    #[test]
    fn a_file_over_the_cap_comes_back_without_content() {
        assert_eq!(parse_read("11\n", 10).unwrap(), RawFile { size: 11, body: RawBody::TooLarge });
    }

    #[test]
    fn a_garbled_read_is_an_error() {
        for bad in ["", "abc\n", "3\n!!!"] {
            assert!(parse_read(bad, 10).is_err(), "{bad:?}");
        }
    }
}
