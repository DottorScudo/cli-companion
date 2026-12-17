use super::super::super::package::{profile, HOOKS};
use super::super::overrides::{
    base_overrides, exe_problem, hook_overrides, mcp_override, parse_hooks_list, trust_override, HookTrust,
};
use serde_json::Value;
use toml_edit::{DocumentMut, Item};

const HOOKS_LIST: &str = include_str!("fixtures/hooks_list.json");
const EXE: &str = "C:/Program Files/cli-companion/cli-companion.exe";

fn document(text: &str) -> DocumentMut {
    text.parse().unwrap_or_else(|e| panic!("TOML non valido: {e}\n{text}"))
}

fn strings(item: &Item) -> Option<Vec<String>> {
    item.as_array().map(|list| list.iter().filter_map(|value| value.as_str().map(str::to_string)).collect())
}

/// Tutti gli override messi in un solo documento TOML (come `-c` li somma).
fn merged(overrides: &[String]) -> DocumentMut {
    document(&overrides.iter().map(|value| format!("{value}\n")).collect::<String>())
}

#[test]
fn the_exe_must_have_nothing_that_the_shells_would_read() {
    for good in [
        EXE,
        "C:/Users/Mario Rossi/App (x86)/cc.exe",
        "//server/share/cc.exe",
        "D:/cc, v2/cc.exe",
        "C:/Users/O'Brien/cc.exe",
    ] {
        assert_eq!(exe_problem(good), None, "{good}");
    }
    for bad in [
        "",
        r"C:\Program Files\cc.exe",
        "C:/100%/cc.exe",
        "C:/a\"b/cc.exe",
        "C:/a`b/cc.exe",
        "C:/a$b/cc.exe",
        "C:/hi!/cc.exe",
        "C:/a\nb/cc.exe",
        "C:/a'''b/cc.exe",
        "C:/a/cc'",
    ] {
        assert!(exe_problem(bad).is_some(), "{bad:?}");
    }
    assert!(base_overrides("C:/100%/cc.exe").is_err());
}

#[test]
fn the_characters_that_cmd_reads_are_refused_on_windows_only() {
    for bad in ["C:/a&b/cc.exe", "C:/a|b/cc.exe", "C:/a<b>/cc.exe", "C:/a^b/cc.exe"] {
        assert_eq!(exe_problem(bad).is_some(), cfg!(windows), "{bad}");
    }
}

#[test]
fn the_refusal_names_the_character_and_the_path() {
    let message = exe_problem("C:/100%/cc.exe").expect("rifiutato");
    assert!(message.contains("«%»") && message.contains("C:/100%/cc.exe"), "{message}");
    let control = exe_problem("C:/a\tb/cc.exe").expect("rifiutato");
    assert!(control.contains("controllo"), "{control}");
    assert!(base_overrides("C:/hi!/cc.exe").is_err_and(|e| e.contains("«!»")));
}

#[test]
fn an_apostrophe_in_the_path_is_encoded_and_read_back_unchanged() {
    let exe = "C:/Users/O'Brien/My App/cc.exe";
    let overrides = base_overrides(exe).expect("override");
    assert!(overrides.iter().all(|value| value.contains(' ')), "{overrides:?}");
    let doc = merged(&overrides);
    assert_eq!(doc["mcp_servers"]["cli-companion"]["command"].as_str(), Some(exe));
    for (event, kind) in HOOKS {
        let line = format!("\"{exe}\" --notify {kind} codex");
        let hook = &doc["hooks"][event][0]["hooks"][0];
        assert_eq!(hook["command"].as_str(), Some(line.as_str()), "{event}");
        assert_eq!(hook["commandWindows"].as_str(), Some(format!("cmd.exe /d /c call {line}").as_str()), "{event}");
    }
}

#[test]
fn the_server_gets_the_same_mcp_server_and_hooks_as_the_profile() {
    let profile = document(&profile(EXE).expect("profilo"));
    let overrides = merged(&base_overrides(EXE).expect("override"));
    let server = |doc: &DocumentMut| {
        let server = &doc["mcp_servers"]["cli-companion"];
        (
            server["command"].as_str().map(str::to_string),
            strings(&server["args"]),
            strings(&server["env_vars"]),
            server["required"].as_bool(),
        )
    };
    assert_eq!(server(&overrides), server(&profile));
    assert_eq!(server(&overrides).0.as_deref(), Some(EXE));
    for (event, _) in HOOKS {
        for field in ["command", "commandWindows", "type"] {
            let hook = |doc: &DocumentMut| doc["hooks"][event][0]["hooks"][0][field].as_str().map(str::to_string);
            assert!(hook(&overrides).is_some(), "{event}.{field} manca negli override");
            assert_eq!(hook(&overrides), hook(&profile), "{event}.{field}");
        }
    }
}

#[test]
fn every_override_has_a_space_so_that_it_is_always_quoted_for_cmd() {
    let overrides = base_overrides(EXE).expect("override");
    assert_eq!(overrides.len(), 1 + HOOKS.len());
    assert!(overrides.iter().all(|value| value.contains(' ')), "{overrides:?}");
    assert!(overrides.iter().all(|value| !value.contains(['<', '>', '&', '|', '^', '%'])), "{overrides:?}");
    assert_eq!(hook_overrides(EXE).len(), HOOKS.len());
    assert!(mcp_override(EXE).contains("required = true"));
}

#[test]
fn the_hook_state_trusts_each_hook_by_its_key_and_hash() {
    let trusted = [
        HookTrust { key: r"C:\<session-flags>\config.toml:stop:0:0".to_string(), hash: "sha256:aa".to_string() },
        HookTrust {
            key: r"C:\<session-flags>\config.toml:session_start:0:0".to_string(),
            hash: "sha256:bb".to_string(),
        },
    ];
    let state = trust_override(&trusted).expect("override");
    assert!(state.contains(' '), "con almeno uno spazio, per le virgolette di cmd: {state}");
    let doc = document(&state);
    for hook in &trusted {
        assert_eq!(doc["hooks"]["state"][hook.key.as_str()]["trusted_hash"].as_str(), Some(hook.hash.as_str()));
    }
}

#[test]
fn nothing_is_trusted_when_there_is_nothing_or_a_value_is_unsafe() {
    assert_eq!(trust_override(&[]), None);
    let quote = HookTrust { key: "k".to_string(), hash: "it's".to_string() };
    assert_eq!(trust_override(&[quote]), None);
    let control = HookTrust { key: "k\nx".to_string(), hash: "h".to_string() };
    assert_eq!(trust_override(&[control]), None);
}

#[test]
fn the_probe_reads_key_and_hash_of_the_session_hooks_only() {
    let reply: Value = serde_json::from_str(HOOKS_LIST).expect("JSON");
    let hooks = parse_hooks_list(&reply);
    assert_eq!(hooks.len(), HOOKS.len());
    assert!(hooks
        .iter()
        .all(|hook| hook.key.starts_with(r"C:\<session-flags>\config.toml:") && hook.hash.starts_with("sha256:")));
    let keys: Vec<&str> = hooks.iter().map(|hook| hook.key.as_str()).collect();
    assert!(
        keys.iter().any(|key| key.ends_with(":stop:0:0")) && keys.iter().any(|key| key.ends_with(":session_start:0:0"))
    );
    // Gli hook dell'utente (altra origine) e le voci incomplete non contano.
    let mixed = serde_json::json!({ "data": [{ "hooks": [
        { "source": "user", "key": "k", "currentHash": "h" },
        { "source": "sessionFlags", "key": "senza-hash" },
        { "source": "sessionFlags", "key": "ok", "currentHash": "sha256:1" } ] }] });
    assert_eq!(parse_hooks_list(&mixed), [HookTrust { key: "ok".to_string(), hash: "sha256:1".to_string() }]);
    assert!(parse_hooks_list(&Value::Null).is_empty());
}
