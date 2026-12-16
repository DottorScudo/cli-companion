use super::*;
use crate::secrets::MemorySecrets;
use chrono::TimeZone;
use std::path::PathBuf;
use std::sync::Mutex;

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cc-legacy-cleanup-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).unwrap();
    d
}

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 12, 16, 9, 30, 0).unwrap()
}

/// I nomi dei file della cartella, ordinati.
fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = match fs::read_dir(dir) {
        Ok(entries) => entries.map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect(),
        Err(_) => Vec::new(),
    };
    names.sort();
    names
}

fn write(path: &Path, content: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

const CONNECTORS_FILE: &str = r#"{"schema_version":1,"data":{"instances":[
{"id":"con-1700000000000-1","connector":"gmail"},
{"id":"con-1700000000000-2","connector":"telegram"},
{"id":"../escape","connector":"gmail"}
],"routes":[],"links":[]}}"#;

/// Una cartella dati di un utente 0.31 con HUB e connettori usati.
fn user_031(dir: &Path) {
    write(&dir.join(HUB_SETTINGS), r#"{"schema_version":1,"data":{"enabled":true}}"#);
    write(&dir.join(THREADS_DIR).join("general.json"), "general");
    write(&dir.join(THREADS_DIR).join("ws-1.json"), "ws-1");
    write(&dir.join(HUB_ATTACHMENTS_DIR).join("channels/ws-1/thr-1/att-1/a.txt"), "a");
    write(&dir.join(CONNECTORS), CONNECTORS_FILE);
    write(&dir.join(CONNECTOR_STATE_DIR).join("con-1700000000000-1.json"), "state");
    // Dati che non c'entrano: restano come sono.
    write(&dir.join("bots.json"), "bots");
    write(&dir.join("workspaces.json"), "workspaces");
}

#[test]
fn the_files_are_backed_up_and_removed_and_the_secrets_are_listed() {
    let dir = temp_dir("full");
    user_031(&dir);
    let accounts = retire(&dir, now());

    let stamp = "bak-20261216-093000000";
    assert_eq!(
        files(&dir),
        [
            "bots.json".to_string(),
            CONNECTOR_STATE_DIR.into(),
            format!("connectors.json.{stamp}"),
            format!("hub_settings.json.{stamp}"),
            THREADS_DIR.into(),
            "workspaces.json".into(),
        ]
    );
    assert_eq!(fs::read_to_string(dir.join(format!("connectors.json.{stamp}"))).unwrap(), CONNECTORS_FILE);
    assert_eq!(files(&dir.join(THREADS_DIR)), [format!("general.json.{stamp}"), format!("ws-1.json.{stamp}")]);
    assert_eq!(fs::read_to_string(dir.join(THREADS_DIR).join(format!("ws-1.json.{stamp}"))).unwrap(), "ws-1");
    assert_eq!(files(&dir.join(CONNECTOR_STATE_DIR)), [format!("con-1700000000000-1.json.{stamp}")]);
    assert!(!dir.join(HUB_ATTACHMENTS_DIR).exists());
    assert_eq!(fs::read_to_string(dir.join("bots.json")).unwrap(), "bots");

    let mut expected = vec![HUB_API_KEY_ACCOUNT.to_string()];
    for id in ["con-1700000000000-1", "con-1700000000000-2"] {
        for slot in ["client_secret", "refresh_token", "bot_token"] {
            expected.push(format!("connector-{id}-{slot}"));
        }
    }
    assert_eq!(accounts, expected, "the instance with an invalid id is skipped");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_second_start_finds_nothing_to_do() {
    let dir = temp_dir("twice");
    user_031(&dir);
    retire(&dir, now());
    let before = (files(&dir), files(&dir.join(THREADS_DIR)), files(&dir.join(CONNECTOR_STATE_DIR)));
    assert!(retire(&dir, now()).is_empty(), "no secret to remove twice");
    let after = (files(&dir), files(&dir.join(THREADS_DIR)), files(&dir.join(CONNECTOR_STATE_DIR)));
    assert_eq!(after, before);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_user_who_never_used_hub_or_connectors_is_left_alone() {
    let dir = temp_dir("never");
    write(&dir.join("bots.json"), "bots");
    assert!(retire(&dir, now()).is_empty());
    assert_eq!(files(&dir), ["bots.json"]);
    let missing = dir.join("not-yet-created");
    assert!(retire(&missing, now()).is_empty());
    assert!(!missing.exists(), "nothing is created");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn only_the_attachments_left_are_enough_to_remove_the_hub_key() {
    let dir = temp_dir("attachments");
    write(&dir.join(HUB_ATTACHMENTS_DIR).join("staging/att-1/a.txt"), "a");
    assert_eq!(retire(&dir, now()), [HUB_API_KEY_ACCOUNT]);
    assert!(files(&dir).is_empty());
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn connectors_without_the_envelope_or_unreadable_are_still_retired() {
    let dir = temp_dir("connectors");
    write(&dir.join(CONNECTORS), r#"{"instances":[{"id":"con-1-1"}]}"#);
    let accounts = retire(&dir, now());
    assert_eq!(accounts.len(), CONNECTOR_SLOTS.len());
    assert!(accounts.iter().all(|a| a.starts_with("connector-con-1-1-")));

    let corrupt = temp_dir("connectors-corrupt");
    write(&corrupt.join(CONNECTORS), "{ non json");
    assert!(retire(&corrupt, now()).is_empty(), "no instance to read");
    assert_eq!(files(&corrupt), ["connectors.json.bak-20261216-093000000"], "the file is backed up anyway");
    fs::remove_dir_all(&dir).unwrap();
    fs::remove_dir_all(&corrupt).unwrap();
}

#[test]
fn the_secrets_are_removed_and_the_others_kept() {
    let store = MemorySecrets::default();
    store.set(HUB_API_KEY_ACCOUNT, "sk-1");
    store.set("connector-con-1-1-bot_token", "tok");
    store.set("unrelated", "keep");
    let accounts =
        [HUB_API_KEY_ACCOUNT, "connector-con-1-1-bot_token", "connector-con-1-1-client_secret"].map(String::from);
    forget_secrets(&store, &accounts);
    assert_eq!(store.get(HUB_API_KEY_ACCOUNT), None);
    assert_eq!(store.get("connector-con-1-1-bot_token"), None);
    assert_eq!(store.get("unrelated").as_deref(), Some("keep"));
}

/// Un portachiavi che manca (Linux senza Secret Service): ogni chiamata fallisce.
#[derive(Default)]
struct MissingKeyring(Mutex<usize>);

impl SecretStore for MissingKeyring {
    fn delete(&self, _account: &str) -> Result<(), String> {
        *self.0.lock().unwrap() += 1;
        Err("portachiavi del sistema: portachiavi non disponibile su questo sistema".to_string())
    }
}

#[test]
fn a_missing_keyring_stops_at_the_first_error_without_failing() {
    let store = MissingKeyring::default();
    forget_secrets(&store, &[HUB_API_KEY_ACCOUNT.to_string(), "connector-con-1-1-bot_token".to_string()]);
    assert_eq!(*store.0.lock().unwrap(), 1);
}
