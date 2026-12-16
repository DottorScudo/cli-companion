//! "Apri in": la cartella di un workspace (o un file dentro) in VS Code e nel terminale.
//!
//! La scelta del programma e dei suoi argomenti e' pura (`editor_launch`,
//! `terminal_launch`): riceve il sistema che ospita l'app, una funzione che cerca i
//! programmi nel PATH e la variabile `TERMINAL`, cosi' i test coprono Windows, WSL e
//! Linux su qualunque macchina. Solo `spawn` lancia il processo.
//!
//! - Windows: VS Code con `code` (lo shim `code.cmd` nel PATH o nelle cartelle di
//!   installazione note), terminale con Windows Terminal (`wt.exe -d <cartella>`) o, se
//!   manca, la shell del workspace in una nuova console.
//! - WSL: `code --remote wsl+<distro> <percorso linux>`; terminale `wt.exe wsl.exe -d
//!   <distro> --cd <percorso>` o `wsl.exe` in una nuova console.
//! - Linux: `code <cartella>`; terminale da `$TERMINAL`, poi `x-terminal-emulator`, poi una
//!   lista di terminali noti, con la cartella di lavoro impostata.
//!
//! Gli argomenti sono sempre elementi separati, mai una riga di comando interpolata.

use super::model::Workspace;
use super::store::{WorkspaceStore, WORKSPACE_NOT_FOUND};
use crate::automation::join_path;
use crate::platform::Target;
use crate::validate::{clip, is_absolute_like};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

/// Errore se VS Code non si trova.
pub const CODE_MISSING: &str = "VS Code non è installato o il comando code non è nel PATH";
/// Errore se su Linux non si trova un terminale.
pub const TERMINAL_MISSING: &str = "Nessun terminale trovato: imposta la variabile TERMINAL o installa \
x-terminal-emulator, gnome-terminal, konsole, xfce4-terminal, alacritty o kitty";
/// Errore di un workspace WSL aperto fuori da Windows.
const WSL_NEEDS_WINDOWS: &str = "un workspace WSL si apre solo dall'app su Windows";
/// Shell predefinita della console di ripiego su Windows (come i terminali dell'app).
const DEFAULT_WINDOWS_SHELL: &str = "powershell.exe";
/// Terminali Linux noti, nell'ordine in cui si cercano dopo `$TERMINAL` e `x-terminal-emulator`.
const LINUX_TERMINALS: [&str; 5] = ["gnome-terminal", "konsole", "xfce4-terminal", "alacritty", "kitty"];

/// Il sistema che ospita l'app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Windows,
    Linux,
}

impl Host {
    pub fn current() -> Host {
        if cfg!(windows) {
            Host::Windows
        } else {
            Host::Linux
        }
    }
}

/// Un programma da lanciare, staccato dall'app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    /// Cartella di lavoro del processo (nel formato dell'host).
    pub dir: Option<String>,
    /// Su Windows il processo apre una console propria (la shell di ripiego).
    pub new_console: bool,
}

impl Launch {
    fn new(program: impl Into<String>, args: Vec<String>) -> Launch {
        Launch { program: program.into(), args, dir: None, new_console: false }
    }
}

/// Cio' che serve a scegliere il programma: l'host, la ricerca nel PATH (percorso
/// completo del programma, se c'e') e il valore di `TERMINAL`.
pub struct LaunchEnv<'a> {
    pub host: Host,
    pub find: &'a dyn Fn(&str) -> Option<String>,
    pub terminal_var: Option<String>,
}

/// `rel` (dall'interfaccia, con `/`) e' un percorso relativo dentro la cartella del
/// workspace? Niente assoluti, `..`, `\`, segmenti vuoti o caratteri di controllo.
fn checked_rel(rel: &str) -> Result<&str, String> {
    let invalid = || format!("percorso non valido: {}", clip(rel));
    let rel = rel.trim_end_matches('/');
    let bad_segment = |s: &str| s.is_empty() || s == "." || s == "..";
    if rel.is_empty() || is_absolute_like(rel) || rel.chars().any(|c| c.is_control() || c == '\\') {
        return Err(invalid());
    }
    if rel.split('/').any(bad_segment) {
        return Err(invalid());
    }
    Ok(rel)
}

/// VS Code sulla cartella del workspace e, con `rel`, sul file indicato.
pub fn editor_launch(ws: &Workspace, rel: Option<&str>, env: &LaunchEnv) -> Result<Launch, String> {
    let rel = rel.map(checked_rel).transpose()?;
    let file = rel.map(|r| join_path(ws.kind, &ws.path, r));
    let code = (env.find)("code").ok_or_else(|| CODE_MISSING.to_string())?;
    let mut args = Vec::new();
    match ws.target()? {
        Target::Wsl { distro } => {
            if env.host != Host::Windows {
                return Err(WSL_NEEDS_WINDOWS.to_string());
            }
            args.extend(["--remote".to_string(), format!("wsl+{distro}")]);
        }
        Target::Windows => {}
    }
    args.push(ws.path.clone());
    args.extend(file);
    Ok(Launch::new(code, args))
}

/// Un terminale nella cartella del workspace.
pub fn terminal_launch(ws: &Workspace, env: &LaunchEnv) -> Result<Launch, String> {
    let shell = ws.shell.as_deref().map(str::trim).filter(|s| !s.is_empty());
    match (ws.target()?, env.host) {
        (Target::Wsl { .. }, Host::Linux) => Err(WSL_NEEDS_WINDOWS.to_string()),
        (Target::Wsl { distro }, Host::Windows) => {
            let mut wsl = vec!["-d".to_string(), distro, "--cd".to_string(), ws.path.clone()];
            if let Some(shell) = shell {
                let (program, shell_args) = split_shell(shell);
                wsl.extend(["-e".to_string(), program]);
                wsl.extend(shell_args);
            }
            Ok(match (env.find)("wt") {
                Some(wt) => {
                    let mut args = vec!["wsl.exe".to_string()];
                    args.extend(wsl.iter().map(|a| wt_escape(a.as_str())));
                    Launch::new(wt, args)
                }
                None => Launch { new_console: true, ..Launch::new("wsl.exe", wsl) },
            })
        }
        (Target::Windows, Host::Windows) => Ok(match (env.find)("wt") {
            Some(wt) => {
                let mut args = vec!["-d".to_string(), wt_escape(&ws.path)];
                if let Some(shell) = shell {
                    let (program, shell_args) = split_shell(shell);
                    args.extend(std::iter::once(program).chain(shell_args).map(|a| wt_escape(&a)));
                }
                Launch::new(wt, args)
            }
            None => {
                let (program, args) = match shell {
                    Some(shell) => split_shell(shell),
                    None => (DEFAULT_WINDOWS_SHELL.to_string(), Vec::new()),
                };
                Launch { dir: Some(ws.path.clone()), new_console: true, ..Launch::new(program, args) }
            }
        }),
        (Target::Windows, Host::Linux) => linux_terminal(&ws.path, env),
    }
}

/// Estensioni dei programmi che Windows lancia direttamente (per trovare dove finisce un percorso con spazi).
const EXECUTABLE_EXTENSIONS: [&str; 4] = [".exe", ".cmd", ".bat", ".com"];

/// Separa la shell del workspace in programma e argomenti (`pwsh -NoLogo`): ognuno
/// va al sistema come elemento a se', mai come un'unica stringa. Il programma puo'
/// stare fra virgolette; un percorso Windows con spazi e senza virgolette
/// (`C:\Program Files\PowerShell\7\pwsh.exe -NoLogo`) arriva fino all'estensione eseguibile.
fn split_shell(shell: &str) -> (String, Vec<String>) {
    let shell = shell.trim();
    let bytes = shell.as_bytes();
    let windows_path = bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\';
    if windows_path {
        let lower = shell.to_ascii_lowercase();
        let end = EXECUTABLE_EXTENSIONS
            .iter()
            .flat_map(|ext| lower.match_indices(ext).map(move |(at, _)| at + ext.len()))
            .filter(|end| shell[*end..].chars().next().is_none_or(char::is_whitespace))
            .min();
        return match end {
            Some(end) => (shell[..end].to_string(), split_words(&shell[end..])),
            None => (shell.to_string(), Vec::new()),
        };
    }
    let mut words = split_words(shell).into_iter();
    match words.next() {
        Some(program) => (program, words.collect()),
        None => (shell.to_string(), Vec::new()),
    }
}

/// Le parole di `text` separate da spazi; fra virgolette doppie gli spazi restano nella parola.
fn split_words(text: &str) -> Vec<String> {
    let (mut words, mut word, mut quoted, mut started) = (Vec::new(), String::new(), false, false);
    for c in text.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            c if c.is_whitespace() && !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    if started {
        words.push(word);
    }
    words
}

/// Windows Terminal separa i comandi con `;` anche dentro un argomento: si scrive `\;`.
fn wt_escape(arg: &str) -> String {
    arg.replace(';', "\\;")
}

/// Il primo terminale disponibile su Linux, con la cartella di lavoro impostata sia
/// come cartella del processo sia, per i terminali noti, con la loro opzione (alcuni,
/// come gnome-terminal, aprono la finestra da un server che non eredita la cartella).
fn linux_terminal(dir: &str, env: &LaunchEnv) -> Result<Launch, String> {
    let from_var = env.terminal_var.as_deref().map(str::trim).filter(|t| !t.is_empty());
    let mut candidates = from_var.into_iter().chain(std::iter::once("x-terminal-emulator")).chain(LINUX_TERMINALS);
    let program = candidates.find_map(|name| (env.find)(name)).ok_or_else(|| TERMINAL_MISSING.to_string())?;
    let name = Path::new(&program).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let args = match name.as_str() {
        "gnome-terminal" | "xfce4-terminal" => vec![format!("--working-directory={dir}")],
        "konsole" => vec!["--workdir".to_string(), dir.to_string()],
        "alacritty" => vec!["--working-directory".to_string(), dir.to_string()],
        "kitty" => vec!["--directory".to_string(), dir.to_string()],
        _ => Vec::new(),
    };
    Ok(Launch { dir: Some(dir.to_string()), ..Launch::new(program, args) })
}

// --- ricerca nel PATH ---

/// Nomi da cercare per `name` sull'host: su Windows le estensioni eseguibili (lo shim di
/// VS Code e' `code.cmd`), su Linux il nome com'e'.
fn file_names(host: Host, name: &str) -> Vec<String> {
    match host {
        Host::Windows => [".exe", ".cmd", ".bat"].iter().map(|ext| format!("{name}{ext}")).collect(),
        Host::Linux => vec![name.to_string()],
    }
}

/// Cartelle di installazione note di VS Code su Windows, quando il PATH dell'app non
/// e' stato aggiornato dopo l'installazione.
fn known_code_dirs(local_app_data: Option<&str>, program_files: Option<&str>) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(base) = local_app_data {
        dirs.push(Path::new(base).join("Programs").join("Microsoft VS Code").join("bin"));
    }
    if let Some(base) = program_files {
        dirs.push(Path::new(base).join("Microsoft VS Code").join("bin"));
    }
    dirs
}

/// Primo `name` trovato nelle cartelle `dirs`, nell'ordine. Un nome con un separatore
/// (`$TERMINAL=/usr/bin/kitty`) si prende com'e', se esiste. `exists` non segue i link:
/// gli alias di Windows (`wt.exe` in `WindowsApps`) sono punti di reparse.
pub fn find_program(host: Host, name: &str, dirs: &[PathBuf], exists: impl Fn(&Path) -> bool) -> Option<String> {
    if name.contains(['/', '\\']) {
        return exists(Path::new(name)).then(|| name.to_string());
    }
    let names = file_names(host, name);
    dirs.iter()
        .flat_map(|d| names.iter().map(move |n| d.join(n)))
        .find(|p| exists(p))
        .map(|p| p.to_string_lossy().into_owned())
}

/// Cerca `name` nel PATH dell'app (e, per `code` su Windows, nelle cartelle di installazione note).
fn find_on_this_host(name: &str) -> Option<String> {
    let host = Host::current();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let mut dirs: Vec<PathBuf> = std::env::split_paths(&path).collect();
    if host == Host::Windows && name == "code" {
        let var = |k: &str| std::env::var(k).ok();
        dirs.extend(known_code_dirs(var("LOCALAPPDATA").as_deref(), var("ProgramFiles").as_deref()));
    }
    find_program(host, name, &dirs, |p| std::fs::symlink_metadata(p).is_ok())
}

fn this_host_env(find: &dyn Fn(&str) -> Option<String>) -> LaunchEnv<'_> {
    LaunchEnv { host: Host::current(), find, terminal_var: std::env::var("TERMINAL").ok() }
}

/// Lancia il programma staccato dall'app: non si aspetta la sua uscita.
fn spawn(launch: &Launch) -> Result<(), String> {
    use std::process::{Command, Stdio};
    let mut cmd = Command::new(&launch.program);
    cmd.args(&launch.args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(dir) = &launch.dir {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// La shell di ripiego ha una finestra sua; gli altri (shim `.cmd`) nessuna.
        const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;
        if launch.new_console {
            cmd.creation_flags(CREATE_NEW_CONSOLE);
        } else {
            crate::platform::hide_window(&mut cmd);
        }
    }
    #[cfg(not(windows))]
    let _ = launch.new_console; // una console propria esiste solo su Windows
    let child = cmd.spawn().map_err(|e| format!("impossibile avviare {}: {e}", launch.program))?;
    reap(child);
    Ok(())
}

/// Su Linux un figlio mai atteso resta "zombie" finche' l'app non esce: lo si raccoglie
/// a parte, come fa `explorer`. Su Windows basta lasciar cadere l'handle.
#[cfg(not(windows))]
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || {
        if let Err(e) = child.wait() {
            log::warn!("attesa del programma lanciato fallita: {e}");
        }
    });
}

#[cfg(windows)]
fn reap(_child: std::process::Child) {}

fn workspace(app: &AppHandle, id: &str) -> Result<Workspace, String> {
    app.state::<WorkspaceStore>().find(id).ok_or_else(|| WORKSPACE_NOT_FOUND.to_string())
}

/// Apre la cartella del workspace in VS Code; con `path` (relativo alla cartella, con
/// `/`) apre anche quel file.
#[tauri::command]
pub async fn open_in_editor(app: AppHandle, workspace_id: String, path: Option<String>) -> Result<(), String> {
    crate::blocking(move || {
        let ws = workspace(&app, &workspace_id)?;
        let launch = editor_launch(&ws, path.as_deref(), &this_host_env(&find_on_this_host))?;
        spawn(&launch)
    })
    .await
}

/// Apre un terminale nella cartella del workspace.
#[tauri::command]
pub async fn open_in_terminal(app: AppHandle, workspace_id: String) -> Result<(), String> {
    crate::blocking(move || {
        let ws = workspace(&app, &workspace_id)?;
        let launch = terminal_launch(&ws, &this_host_env(&find_on_this_host))?;
        spawn(&launch)
    })
    .await
}

#[cfg(test)]
mod tests;
