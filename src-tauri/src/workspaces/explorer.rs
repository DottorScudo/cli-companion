//! Apre la cartella di un workspace (o un file) nel file manager del sistema: Esplora risorse su
//! Windows, quello predefinito del desktop (`xdg-open`) su Linux.
//!
//! Il comando da lanciare si decide in funzioni pure (`open_plan`, `reveal_plan`) che ricevono il
//! sistema come argomento: i test verificano entrambe le piattaforme senza lanciare processi.

use std::ffi::{OsStr, OsString};
use std::path::Path;

use super::model::Workspace;
use super::store::{WorkspaceStore, WORKSPACE_NOT_FOUND};
use crate::platform::{hide_window, Target};
use tauri::{AppHandle, Manager};

/// Percorso UNC di una cartella WSL visibile da Windows:
/// (`Ubuntu`, `/home/me/proj`) -> `\\wsl.localhost\Ubuntu\home\me\proj`.
pub(crate) fn wsl_unc_path(distro: &str, path: &str) -> String {
    let rest = path.trim_matches('/').replace('/', "\\");
    if rest.is_empty() {
        format!("\\\\wsl.localhost\\{distro}")
    } else {
        format!("\\\\wsl.localhost\\{distro}\\{rest}")
    }
}

/// Percorso da passare al file manager per il workspace.
fn explorer_target(ws: &Workspace) -> Result<String, String> {
    Ok(match ws.target()? {
        Target::Windows => ws.path.clone(),
        Target::Wsl { distro } => wsl_unc_path(&distro, &ws.path),
    })
}

/// Sistema per cui si prepara il comando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(
    all(not(windows), not(test)),
    expect(dead_code, reason = "fuori da Windows `Windows` lo costruiscono solo i test")
)]
enum Desktop {
    Windows,
    Linux,
}

/// Il sistema su cui gira l'app.
#[cfg(windows)]
const HOST: Desktop = Desktop::Windows;
#[cfg(not(windows))]
const HOST: Desktop = Desktop::Linux;

/// Programma e argomento da lanciare. Su Windows l'argomento di `/select` va passato così com'è
/// (`raw`): explorer.exe non riconosce l'opzione se è racchiusa tra virgolette per intero.
#[derive(Debug, PartialEq, Eq)]
struct LaunchPlan {
    program: &'static str,
    arg: OsString,
    raw: bool,
}

/// Apre `target` (cartella o file: un file si apre con l'applicazione predefinita).
fn open_plan(desktop: Desktop, target: &OsStr) -> LaunchPlan {
    match desktop {
        Desktop::Windows => LaunchPlan { program: "explorer.exe", arg: target.to_os_string(), raw: false },
        Desktop::Linux => LaunchPlan { program: "xdg-open", arg: target.to_os_string(), raw: false },
    }
}

/// Mostra `target` nella sua cartella: su Windows lo seleziona (`/select`), su Linux apre la cartella che
/// lo contiene (il file manager non ha un'opzione comune per selezionarlo).
fn reveal_plan(desktop: Desktop, target: &Path) -> LaunchPlan {
    match desktop {
        Desktop::Windows => {
            // Un percorso Windows non può contenere virgolette: racchiuderlo basta a gestire gli spazi.
            let mut arg = OsString::from("/select,\"");
            arg.push(target.as_os_str());
            arg.push("\"");
            LaunchPlan { program: "explorer.exe", arg, raw: true }
        }
        Desktop::Linux => {
            let folder = target.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(target);
            LaunchPlan { program: "xdg-open", arg: folder.as_os_str().to_os_string(), raw: false }
        }
    }
}

/// Testo dell'errore di avvio, con il nome del file manager del sistema.
fn launch_error(desktop: Desktop, e: &std::io::Error) -> String {
    match desktop {
        Desktop::Windows => format!("impossibile aprire Esplora risorse: {e}"),
        Desktop::Linux => format!("impossibile aprire il file manager (xdg-open): {e}"),
    }
}

#[cfg(windows)]
fn push_arg(cmd: &mut std::process::Command, arg: &OsStr, raw: bool) {
    use std::os::windows::process::CommandExt;
    if raw {
        cmd.raw_arg(arg);
    } else {
        cmd.arg(arg);
    }
}

#[cfg(not(windows))]
fn push_arg(cmd: &mut std::process::Command, arg: &OsStr, _raw: bool) {
    cmd.arg(arg);
}

/// Lancia il comando. Conta solo che parta: explorer.exe esce spesso con codice 1 anche se la cartella
/// si apre, e `xdg-open` può restare attivo finché l'applicazione aperta non si chiude.
fn launch(plan: LaunchPlan) -> Result<(), String> {
    let mut cmd = std::process::Command::new(plan.program);
    push_arg(&mut cmd, &plan.arg, plan.raw);
    hide_window(&mut cmd);
    let mut child = cmd.spawn().map_err(|e| launch_error(HOST, &e))?;
    // Su Linux un figlio mai atteso resta "zombie" finché l'app non esce: lo si raccoglie a parte.
    if HOST == Desktop::Linux {
        std::thread::spawn(move || {
            if let Err(e) = child.wait() {
                log::warn!("attesa di xdg-open fallita: {e}");
            }
        });
    }
    Ok(())
}

/// Apre una cartella o un file con il file manager del sistema (un file si apre con l'applicazione
/// predefinita).
pub(crate) fn open_in_explorer(target: &OsStr) -> Result<(), String> {
    launch(open_plan(HOST, target))
}

/// Mostra un file nella cartella che lo contiene (selezionato, su Windows).
pub(crate) fn reveal_in_explorer(target: &Path) -> Result<(), String> {
    launch(reveal_plan(HOST, target))
}

/// Async per coerenza con gli altri comandi che lanciano processi.
#[tauri::command]
pub async fn open_workspace_folder(app: AppHandle, id: String) -> Result<(), String> {
    crate::blocking(move || {
        let ws = app.state::<WorkspaceStore>().find(&id).ok_or_else(|| WORKSPACE_NOT_FOUND.to_string())?;
        open_in_explorer(explorer_target(&ws)?.as_ref())
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::TargetKind;

    #[test]
    fn wsl_unc_path_uses_backslashes() {
        assert_eq!(wsl_unc_path("Ubuntu", "/home/me/proj"), "\\\\wsl.localhost\\Ubuntu\\home\\me\\proj");
        assert_eq!(wsl_unc_path("Ubuntu", "/"), "\\\\wsl.localhost\\Ubuntu");
        assert_eq!(wsl_unc_path("Ubuntu-24.04", "/home/me/proj/"), "\\\\wsl.localhost\\Ubuntu-24.04\\home\\me\\proj");
    }

    #[test]
    fn the_target_depends_on_the_workspace_kind() {
        let windows = Workspace::new("a".into(), "a".into(), TargetKind::Windows, "C:\\proj".into());
        assert_eq!(explorer_target(&windows).unwrap(), "C:\\proj");
        let mut wsl = Workspace::new("b".into(), "b".into(), TargetKind::Wsl, "/home/me".into());
        wsl.distro = Some("Ubuntu".into());
        assert_eq!(explorer_target(&wsl).unwrap(), "\\\\wsl.localhost\\Ubuntu\\home\\me");
        wsl.distro = None;
        assert!(explorer_target(&wsl).is_err(), "WSL senza distro non ha un percorso");
    }

    #[test]
    fn the_host_matches_the_build_target() {
        assert_eq!(HOST == Desktop::Windows, cfg!(windows));
    }

    #[test]
    fn windows_opens_with_explorer() {
        let plan = open_plan(Desktop::Windows, OsStr::new(r"C:\Projects\a b"));
        assert_eq!(plan, LaunchPlan { program: "explorer.exe", arg: r"C:\Projects\a b".into(), raw: false });
    }

    #[test]
    fn linux_opens_with_xdg_open() {
        let plan = open_plan(Desktop::Linux, OsStr::new("/home/me/a b"));
        assert_eq!(plan, LaunchPlan { program: "xdg-open", arg: "/home/me/a b".into(), raw: false });
    }

    #[test]
    fn windows_reveals_a_file_with_select() {
        let plan = reveal_plan(Desktop::Windows, Path::new(r"C:\Projects\a b\report.xml"));
        assert_eq!(
            plan,
            LaunchPlan { program: "explorer.exe", arg: r#"/select,"C:\Projects\a b\report.xml""#.into(), raw: true }
        );
        let unc = reveal_plan(Desktop::Windows, Path::new(r"\\wsl.localhost\Ubuntu\home\me\x.txt"));
        assert_eq!(unc.arg, OsString::from(r#"/select,"\\wsl.localhost\Ubuntu\home\me\x.txt""#));
    }

    #[test]
    fn linux_reveals_a_file_by_opening_its_folder() {
        let plan = reveal_plan(Desktop::Linux, Path::new("/home/me/proj/report.xml"));
        assert_eq!(plan, LaunchPlan { program: "xdg-open", arg: "/home/me/proj".into(), raw: false });
        // Senza una cartella che lo contiene si apre il percorso stesso.
        assert_eq!(reveal_plan(Desktop::Linux, Path::new("/")).arg, OsString::from("/"));
        assert_eq!(reveal_plan(Desktop::Linux, Path::new("report.xml")).arg, OsString::from("report.xml"));
    }

    #[test]
    fn the_error_names_the_file_manager_of_the_platform() {
        let e = std::io::Error::new(std::io::ErrorKind::NotFound, "manca");
        assert!(launch_error(Desktop::Windows, &e).contains("Esplora risorse"));
        assert!(launch_error(Desktop::Linux, &e).contains("xdg-open"));
    }
}
