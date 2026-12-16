//! Costruzione dei comandi di "Apri in" per Windows, WSL e Linux, senza lanciare processi.

use super::*;
use crate::platform::TargetKind;
use std::collections::HashMap;

fn ws(kind: TargetKind, path: &str, distro: Option<&str>, shell: Option<&str>) -> Workspace {
    let mut w = Workspace::new("w".into(), "w".into(), kind, path.into());
    w.distro = distro.map(str::to_string);
    w.shell = shell.map(str::to_string);
    w
}

fn windows_ws(shell: Option<&str>) -> Workspace {
    ws(TargetKind::Windows, "C:\\proj", None, shell)
}

fn wsl_ws(shell: Option<&str>) -> Workspace {
    ws(TargetKind::Wsl, "/home/me/proj", Some("Ubuntu"), shell)
}

/// Esegue `f` con un ambiente in cui il PATH contiene solo `programs` (nome -> percorso).
fn with_env<T>(host: Host, programs: &[(&str, &str)], terminal: Option<&str>, f: impl FnOnce(&LaunchEnv) -> T) -> T {
    let map: HashMap<String, String> = programs.iter().map(|(n, p)| (n.to_string(), p.to_string())).collect();
    let find = move |name: &str| map.get(name).cloned();
    f(&LaunchEnv { host, find: &find, terminal_var: terminal.map(str::to_string) })
}

fn args(launch: &Launch) -> Vec<&str> {
    launch.args.iter().map(String::as_str).collect()
}

const CODE_WIN: &str = "C:\\Users\\me\\AppData\\Local\\Programs\\Microsoft VS Code\\bin\\code.cmd";
const WT: &str = "C:\\Users\\me\\AppData\\Local\\Microsoft\\WindowsApps\\wt.exe";

// --- VS Code ---

#[test]
fn vs_code_opens_a_windows_folder_and_optionally_a_file() {
    with_env(Host::Windows, &[("code", CODE_WIN)], None, |env| {
        let folder = editor_launch(&windows_ws(None), None, env).unwrap();
        assert_eq!((folder.program.as_str(), args(&folder)), (CODE_WIN, vec!["C:\\proj"]));
        assert!(!folder.new_console);
        let file = editor_launch(&windows_ws(None), Some("src/main.rs"), env).unwrap();
        assert_eq!(args(&file), ["C:\\proj", "C:\\proj\\src\\main.rs"]);
    });
}

#[test]
fn vs_code_opens_a_wsl_folder_through_the_remote_extension() {
    with_env(Host::Windows, &[("code", CODE_WIN)], None, |env| {
        let folder = editor_launch(&wsl_ws(None), None, env).unwrap();
        assert_eq!(args(&folder), ["--remote", "wsl+Ubuntu", "/home/me/proj"]);
        let file = editor_launch(&wsl_ws(None), Some("a b/c.md"), env).unwrap();
        assert_eq!(args(&file), ["--remote", "wsl+Ubuntu", "/home/me/proj", "/home/me/proj/a b/c.md"]);
    });
}

#[test]
fn vs_code_opens_a_linux_folder() {
    let linux = ws(TargetKind::Windows, "/home/me/proj", None, None);
    with_env(Host::Linux, &[("code", "/usr/bin/code")], None, |env| {
        let launch = editor_launch(&linux, None, env).unwrap();
        assert_eq!((launch.program.as_str(), args(&launch)), ("/usr/bin/code", vec!["/home/me/proj"]));
        assert_eq!(editor_launch(&wsl_ws(None), None, env).unwrap_err(), WSL_NEEDS_WINDOWS);
    });
}

#[test]
fn a_missing_vs_code_is_a_clear_error() {
    with_env(Host::Windows, &[], None, |env| {
        assert_eq!(editor_launch(&windows_ws(None), None, env).unwrap_err(), CODE_MISSING);
    });
}

#[test]
fn the_file_must_stay_inside_the_workspace_folder() {
    with_env(Host::Windows, &[("code", CODE_WIN)], None, |env| {
        for bad in ["", "../x", "a/../../x", "/etc/passwd", "C:\\x", "C:/x", "a\\b", "a//b", "./a", "a\nb"] {
            assert!(editor_launch(&windows_ws(None), Some(bad), env).is_err(), "{bad:?}");
        }
        let dir = editor_launch(&wsl_ws(None), Some("src/"), env).unwrap();
        assert_eq!(dir.args.last().map(String::as_str), Some("/home/me/proj/src"));
    });
}

// --- terminale ---

#[test]
fn windows_terminal_opens_in_the_folder_with_the_workspace_shell() {
    with_env(Host::Windows, &[("wt", WT)], None, |env| {
        let plain = terminal_launch(&windows_ws(None), env).unwrap();
        assert_eq!((plain.program.as_str(), args(&plain)), (WT, vec!["-d", "C:\\proj"]));
        let pwsh = terminal_launch(&windows_ws(Some("pwsh")), env).unwrap();
        assert_eq!(args(&pwsh), ["-d", "C:\\proj", "pwsh"]);
        let odd = terminal_launch(&ws(TargetKind::Windows, "C:\\a;b", None, None), env).unwrap();
        assert_eq!(args(&odd), ["-d", "C:\\a\\;b"], "wt separa i comandi con ;");
    });
}

#[test]
fn without_windows_terminal_the_shell_opens_in_a_new_console() {
    with_env(Host::Windows, &[], None, |env| {
        let default = terminal_launch(&windows_ws(None), env).unwrap();
        assert_eq!(
            default,
            Launch {
                program: "powershell.exe".into(),
                args: Vec::new(),
                dir: Some("C:\\proj".into()),
                new_console: true
            }
        );
        assert_eq!(terminal_launch(&windows_ws(Some("cmd.exe")), env).unwrap().program, "cmd.exe");
    });
}

#[test]
fn a_shell_with_arguments_is_split_into_program_and_arguments() {
    let split = |program: &str, args: &[&str]| {
        (program.to_string(), args.iter().map(|arg| arg.to_string()).collect::<Vec<String>>())
    };
    assert_eq!(split_shell("pwsh"), split("pwsh", &[]));
    assert_eq!(split_shell("  pwsh -NoLogo  -NoProfile "), split("pwsh", &["-NoLogo", "-NoProfile"]));
    let pwsh = r"C:\Program Files\PowerShell\7\pwsh.exe";
    assert_eq!(split_shell(&format!("\"{pwsh}\" -NoLogo")), split(pwsh, &["-NoLogo"]));
    assert_eq!(split_shell(r#"pwsh -Command "echo a b""#), split("pwsh", &["-Command", "echo a b"]));
    // Un percorso Windows con spazi, senza virgolette, arriva fino all'estensione eseguibile.
    assert_eq!(split_shell(&format!("{pwsh} -NoLogo")), split(pwsh, &["-NoLogo"]));
    let bash = r"C:\Program Files\Git\bin\bash";
    assert_eq!(split_shell(bash), split(bash, &[]));
    assert_eq!(split_shell("/bin/zsh -l"), split("/bin/zsh", &["-l"]));
}

#[test]
fn the_shell_arguments_reach_every_terminal_as_separate_elements() {
    with_env(Host::Windows, &[], None, |env| {
        let launch = terminal_launch(&windows_ws(Some("pwsh -NoLogo")), env).unwrap();
        assert_eq!((launch.program.as_str(), args(&launch)), ("pwsh", vec!["-NoLogo"]));
        assert!(launch.new_console);
    });
    with_env(Host::Windows, &[("wt", WT)], None, |env| {
        let launch = terminal_launch(&windows_ws(Some("pwsh -NoLogo")), env).unwrap();
        assert_eq!(args(&launch), ["-d", r"C:\proj", "pwsh", "-NoLogo"]);
        let wsl = terminal_launch(&wsl_ws(Some("zsh -l")), env).unwrap();
        assert_eq!(args(&wsl)[5..], ["-e", "zsh", "-l"]);
    });
}

#[test]
fn a_wsl_terminal_runs_wsl_exe_in_the_distro_folder() {
    with_env(Host::Windows, &[("wt", WT)], None, |env| {
        let launch = terminal_launch(&wsl_ws(None), env).unwrap();
        assert_eq!(launch.program, WT);
        assert_eq!(args(&launch), ["wsl.exe", "-d", "Ubuntu", "--cd", "/home/me/proj"]);
        let zsh = terminal_launch(&wsl_ws(Some("zsh")), env).unwrap();
        assert_eq!(args(&zsh)[5..], ["-e", "zsh"]);
    });
    with_env(Host::Windows, &[], None, |env| {
        let fallback = terminal_launch(&wsl_ws(None), env).unwrap();
        assert_eq!((fallback.program.as_str(), fallback.new_console), ("wsl.exe", true));
        assert_eq!(args(&fallback), ["-d", "Ubuntu", "--cd", "/home/me/proj"]);
    });
    with_env(Host::Linux, &[("kitty", "/usr/bin/kitty")], None, |env| {
        assert_eq!(terminal_launch(&wsl_ws(None), env).unwrap_err(), WSL_NEEDS_WINDOWS);
    });
}

#[test]
fn on_linux_terminal_wins_then_x_terminal_emulator_then_the_known_list() {
    let linux = ws(TargetKind::Windows, "/home/me/proj", None, None);
    let all = [
        ("my-term", "/opt/my-term"),
        ("x-terminal-emulator", "/usr/bin/x-terminal-emulator"),
        ("konsole", "/usr/bin/konsole"),
        ("kitty", "/usr/bin/kitty"),
    ];
    let pick = |programs: &[(&str, &str)], terminal: Option<&str>| {
        with_env(Host::Linux, programs, terminal, |env| terminal_launch(&linux, env))
    };
    let from_var = pick(&all, Some("my-term")).unwrap();
    assert_eq!((from_var.program.as_str(), from_var.dir.as_deref()), ("/opt/my-term", Some("/home/me/proj")));
    assert!(from_var.args.is_empty(), "un terminale sconosciuto riceve solo la cartella di lavoro");
    assert_eq!(pick(&all, Some("missing")).unwrap().program, "/usr/bin/x-terminal-emulator");
    assert_eq!(pick(&all, Some("  ")).unwrap().program, "/usr/bin/x-terminal-emulator");
    let konsole = pick(&all[2..], None).unwrap();
    assert_eq!(args(&konsole), ["--workdir", "/home/me/proj"]);
    assert_eq!(pick(&[], None).unwrap_err(), TERMINAL_MISSING);
}

#[test]
fn known_linux_terminals_get_their_working_directory_option() {
    let linux = ws(TargetKind::Windows, "/p q", None, None);
    for (name, expected) in [
        ("gnome-terminal", vec!["--working-directory=/p q"]),
        ("xfce4-terminal", vec!["--working-directory=/p q"]),
        ("konsole", vec!["--workdir", "/p q"]),
        ("alacritty", vec!["--working-directory", "/p q"]),
        ("kitty", vec!["--directory", "/p q"]),
    ] {
        let path = format!("/usr/bin/{name}");
        let launch = with_env(Host::Linux, &[(name, path.as_str())], None, |env| terminal_launch(&linux, env)).unwrap();
        assert_eq!(args(&launch), expected, "{name}");
        assert_eq!(launch.dir.as_deref(), Some("/p q"));
    }
}

// --- ricerca dei programmi ---

#[test]
fn programs_are_found_in_path_order_with_the_host_extensions() {
    let dirs = [PathBuf::from("/a"), PathBuf::from("/b")];
    let present = |p: &Path| ["/b/code.cmd", "/a/code.exe", "/b/kitty"].iter().any(|x| Path::new(x) == p);
    let code = find_program(Host::Windows, "code", &dirs, present).unwrap();
    assert_eq!(PathBuf::from(code), Path::new("/a").join("code.exe"), "la prima cartella del PATH vince");
    assert!(find_program(Host::Windows, "kitty", &dirs, present).is_none(), "su Windows serve un'estensione");
    let kitty = find_program(Host::Linux, "kitty", &dirs, present).unwrap();
    assert_eq!(PathBuf::from(kitty), Path::new("/b").join("kitty"));
    assert!(find_program(Host::Linux, "code", &dirs, present).is_none());
}

#[test]
fn a_program_given_with_a_path_is_taken_as_is_if_it_exists() {
    let present = |p: &Path| p == Path::new("/opt/term");
    assert_eq!(find_program(Host::Linux, "/opt/term", &[], present).as_deref(), Some("/opt/term"));
    assert!(find_program(Host::Linux, "/opt/none", &[], present).is_none());
}

#[test]
fn vs_code_is_also_looked_for_in_its_install_folders() {
    let dirs = known_code_dirs(Some("C:\\Users\\me\\AppData\\Local"), Some("C:\\Program Files"));
    let ends: Vec<_> = dirs.iter().map(|d| d.ends_with(Path::new("Microsoft VS Code").join("bin"))).collect();
    assert_eq!(ends, [true, true]);
    assert!(known_code_dirs(None, None).is_empty());
}
