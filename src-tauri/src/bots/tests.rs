use super::presets::{self, default_bots, GENERAL_ID};
use super::validate::normalize_name;
use super::*;
use crate::board::TaskKind;

#[test]
fn the_session_names_are_the_fixed_builtin_list() {
    let s = BotSettings::of(BotsFile::default());
    assert_eq!(s.names.len(), DEFAULT_NAMES.len());
    assert_eq!(s.names[0], "Bolt");
    assert_eq!(s.names.last().map(String::as_str), Some("Zed"));
    assert_eq!(s.agents, default_bots());
    assert_eq!(new_store().get(), BotsFile::default());
}

#[test]
fn the_builtin_names_are_valid_and_unique_ignoring_case() {
    let mut seen = std::collections::HashSet::new();
    for name in DEFAULT_NAMES {
        assert_eq!(normalize_name(name).unwrap(), name);
        assert!(seen.insert(name.to_lowercase()), "{name}");
    }
}

#[test]
fn old_and_partial_files_fall_back_to_the_preset_bots() {
    let empty: BotsFile = serde_json::from_str("{}").unwrap();
    assert_eq!(empty, BotsFile::default());
    // I campi della pool di una volta si ignorano: li toglie comunque il passo v9.
    let legacy: BotsFile = serde_json::from_str(r#"{"enabled":false,"names":["Ada"],"images":{}}"#).unwrap();
    assert_eq!(legacy, BotsFile::default());
    assert!(serde_json::from_str::<BotsFile>("non json").is_err());
}

// --- File reali delle versioni precedenti, caricati con la static vera ---

const FILE_NAME: &str = "bots.json";

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cc-bots-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn load_fixture(name: &str, raw: &str) -> (std::path::PathBuf, BotSettingsStore) {
    let dir = temp_dir(name);
    std::fs::write(dir.join(FILE_NAME), raw).unwrap();
    let store = new_store();
    store.load(&dir);
    (dir, store)
}

fn backups(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("bots.json.bak-"))
        .collect()
}

#[test]
fn v0_empty_object_loads_defaults() {
    let (dir, store) = load_fixture("v0-empty", "{}");
    assert_eq!(store.get(), BotsFile::default());
    assert!(backups(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v0_with_a_custom_pool_and_images_loses_them_and_keeps_working() {
    let raw = r##"{"enabled":false,"names":["Ada","Bob"],"images":{"Ada":{"png":"AAAA","color":"#112233"}}}"##;
    let (dir, store) = load_fixture("v0-images", raw);
    assert_eq!(store.get(), BotsFile::default());
    assert_eq!(BotSettings::of(store.get()).names, default_names(), "the names are the fixed ones");
    assert!(backups(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_file_is_backed_up_and_not_overwritten() {
    let garbage = "{\"names\": [\"Ada\"";
    let (dir, store) = load_fixture("corrupt", garbage);
    assert_eq!(store.get(), BotsFile::default());
    let found = backups(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(std::fs::read(&found[0]).unwrap(), garbage.as_bytes());
    assert!(!dir.join(FILE_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn update_writes_the_envelope_and_roundtrips() {
    let dir = temp_dir("roundtrip");
    let store = new_store();
    let next = store.update(&dir, |s| agent_bots::delete(&mut s.agents, "setup")).unwrap();
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(FILE_NAME)).unwrap()).unwrap();
    assert_eq!(raw["schema_version"], 9);
    assert_eq!(raw["data"]["agents"][0]["id"], "general");
    assert_eq!(keys(&raw["data"]), ["agents"], "no name pool, images or office switch");
    assert!(raw["data"]["agents"].as_array().unwrap().iter().all(|b| b.get("image").is_none()));
    let reloaded = new_store();
    reloaded.load(&dir);
    assert_eq!(reloaded.get(), next);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unreadable_file_keeps_defaults_and_refuses_updates() {
    // Istanza locale: il blocco delle scritture e' appiccicoso per istanza.
    static LOCAL_FILE: JsonFile<BotsFile> = JsonFile::new("bots.json", &MIGRATIONS).decoded_with(decode_settings);
    let dir = temp_dir("unreadable");
    std::fs::create_dir_all(dir.join(FILE_NAME)).unwrap();
    let store = JsonStore::new(&LOCAL_FILE);
    store.load(&dir);
    assert_eq!(store.get(), BotsFile::default());
    let r = store.update(&dir, |s| {
        s.agents.pop();
        Ok(())
    });
    assert!(r.is_err());
    assert_eq!(store.get(), BotsFile::default());
    assert!(dir.join(FILE_NAME).is_dir());
    assert!(backups(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

// --- v1 -> v2 -> v3 -> v4: i Bot-agente predefiniti e i loro tipi di task ---

/// Le chiavi di un oggetto JSON, in ordine.
fn keys(v: &serde_json::Value) -> Vec<&str> {
    let mut k: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    k.sort_unstable();
    k
}

fn agent_ids(s: &BotsFile) -> Vec<&str> {
    s.agents.iter().map(|b| b.id.as_str()).collect()
}

fn agent<'a>(s: &'a BotsFile, id: &str) -> &'a AgentBot {
    s.agents.iter().find(|b| b.id == id).unwrap()
}

const ALL_PRESET_IDS: [&str; 15] = [
    "general",
    "intake",
    "setup",
    "skill-wizard",
    "reviewer",
    "planner",
    "quick-answer",
    "bug-fixer",
    "researcher",
    "test-writer",
    "docs-writer",
    "refactorer",
    "git-operator",
    "release",
    "project-manager",
];

/// I Bot che il passo v6 aggiunge in fondo all'elenco.
const V6_PRESET_IDS: [&str; 4] = ["researcher", "test-writer", "docs-writer", "refactorer"];

/// I Bot, spenti, che il passo v7 aggiunge in fondo all'elenco.
const V7_PRESET_IDS: [&str; 2] = ["git-operator", "release"];

/// Gli id `before`, seguiti da quelli aggiunti dai passi v6 e v7.
fn with_v6<'a>(before: &[&'a str]) -> Vec<&'a str> {
    with_v7(&[before, &V6_PRESET_IDS[..]].concat())
}

/// Il Bot che il passo v8 aggiunge in fondo all'elenco.
const V8_PRESET_IDS: [&str; 1] = ["project-manager"];

/// Gli id `before`, seguiti da quelli aggiunti dai passi v7 e v8.
fn with_v7<'a>(before: &[&'a str]) -> Vec<&'a str> {
    with_v8(&[before, &V7_PRESET_IDS[..]].concat())
}

/// Gli id `before`, seguiti da quello aggiunto dal passo v8.
fn with_v8<'a>(before: &[&'a str]) -> Vec<&'a str> {
    [before, &V8_PRESET_IDS[..]].concat()
}

#[test]
fn v1_file_gets_the_preset_bots_and_loses_names_and_images() {
    let raw = r##"{"schema_version":1,"data":{"enabled":false,"names":["Ada","Bob"],"images":{"Ada":{"png":"AAAA","color":"#112233"}}}}"##;
    let (dir, store) = load_fixture("v1-agents", raw);
    let s = store.get();
    assert_eq!(s.agents, default_bots());
    assert_eq!(agent_ids(&s), ALL_PRESET_IDS);
    assert!(backups(&dir).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un file v2 com'era su disco: Bot senza `kinds`, un preset cancellato, uno
/// rinominato, un derivato e un Bot dell'utente che ha gia' il nome "Planner".
const V2_FILE: &str = r#"{"schema_version":2,"data":{"enabled":true,"names":["Ada"],"agents":[
{"id":"general","name":"Generic","task":"General-purpose coding agent.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"enabled":true,"image":null,"preset":"general"},
{"id":"setup","name":"Setup","task":"Configures the workspace and the worker rules.","agent":null,"model":{"kind":"tier","value":"standard"},"effort":"medium","skill":{"kind":"plugin","id":"project-setup"},"enabled":false,"image":null,"preset":"setup"},
{"id":"intake-other","name":"Intake (Other)","task":"Turns requests into queue tasks.","agent":"other","model":{"kind":"tier","value":"strong"},"effort":"high","skill":{"kind":"plugin","id":"task-intake"},"enabled":true,"image":null,"preset":"intake"},
{"id":"custom-planner","name":"Planner","task":"My planner.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"enabled":true,"image":null,"preset":null}
]}}"#;

#[test]
fn v2_file_gets_task_kinds_and_the_new_presets_once() {
    let (dir, store) = load_fixture("v2-kinds", V2_FILE);
    let s = store.get();
    assert!(backups(&dir).is_empty());
    assert_eq!(
        agent_ids(&s),
        with_v6(&[
            "general",
            "setup",
            "intake-other",
            "custom-planner",
            "reviewer",
            "planner",
            "quick-answer",
            "bug-fixer"
        ])
    );
    assert_eq!(
        (agent(&s, "general").name.as_str(), agent(&s, "general").kinds.as_slice()),
        ("Generic", &[TaskKind::Work][..])
    );
    assert!(agent(&s, "setup").kinds.is_empty() && !agent(&s, "setup").enabled);
    for id in ["intake-other", "custom-planner"] {
        assert_eq!(agent(&s, id).kinds, [TaskKind::Work, TaskKind::Review, TaskKind::Plan], "{id}");
    }
    let reviewer = presets::find("reviewer").unwrap().bot();
    assert_eq!(agent(&s, "reviewer"), &reviewer);
    let planner = agent(&s, "planner");
    assert_eq!((planner.name.as_str(), planner.kinds.as_slice()), ("Planner 2", &[TaskKind::Plan][..]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un file v3 com'era su disco: il Reviewer cancellato e un Bot dell'utente
/// che ha gia' il nome "Quick Answer".
const V3_FILE: &str = r#"{"schema_version":3,"data":{"enabled":true,"names":["Ada"],"agents":[
{"id":"general","name":"General","task":"General-purpose coding agent.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":true,"image":null,"preset":"general"},
{"id":"planner","name":"Planner","task":"Explores the repository read-only and proposes queue tasks.","agent":null,"model":{"kind":"tier","value":"strong"},"effort":"high","skill":null,"kinds":["plan"],"enabled":false,"image":null,"preset":"planner"},
{"id":"custom-quick-answer","name":"Quick Answer","task":"Mine.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":true,"image":null,"preset":null}
]}}"#;

#[test]
fn v3_file_gets_quick_answer_and_bug_fixer_once() {
    let (dir, store) = load_fixture("v3-answer-fix", V3_FILE);
    let s = store.get();
    assert!(backups(&dir).is_empty());
    assert_eq!(agent_ids(&s), with_v6(&["general", "planner", "custom-quick-answer", "quick-answer", "bug-fixer"]));
    assert!(!agent(&s, "planner").enabled, "the existing bots are untouched");
    assert_eq!(agent(&s, "custom-quick-answer").name, "Quick Answer");
    let quick_answer = presets::find("quick-answer").unwrap().bot();
    assert_eq!(agent(&s, "quick-answer"), &AgentBot { name: "Quick Answer 2".into(), ..quick_answer });
    assert_eq!(agent(&s, "bug-fixer"), &presets::find("bug-fixer").unwrap().bot());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un file v4 com'era su disco: `general` col vecchio `task` del preset,
/// `planner` con un `task` personalizzato.
const V4_FILE: &str = r#"{"schema_version":4,"data":{"enabled":true,"names":["Ada"],"agents":[
{"id":"general","name":"Generic","task":"General-purpose coding agent.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":true,"image":null,"preset":"general"},
{"id":"planner","name":"Planner","task":"Plans my way.","agent":"other","model":{"kind":"tier","value":"standard"},"effort":"low","skill":null,"kinds":["plan","work"],"enabled":false,"image":null,"preset":"planner"}
]}}"#;

#[test]
fn v4_file_gets_the_new_task_only_where_it_was_the_old_preset_text() {
    let (dir, store) = load_fixture("v4-tasks", V4_FILE);
    let s = store.get();
    assert!(backups(&dir).is_empty());
    assert_eq!(agent_ids(&s), with_v6(&["general", "planner"]));
    let preset = presets::find(GENERAL_ID).unwrap().bot();
    assert_eq!(agent(&s, "general"), &AgentBot { name: "Generic".into(), ..preset });
    let planner = agent(&s, "planner");
    assert_eq!(planner.task, "Plans my way.", "a customized task is kept");
    assert_eq!(
        (planner.agent.as_deref(), planner.effort, planner.enabled),
        (Some("other"), Some(crate::agents::Effort::Low), false)
    );
    assert_eq!(planner.kinds, [TaskKind::Plan, TaskKind::Work]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un file v5 com'era su disco: il Refactorer non c'e' mai stato, un Bot
/// dell'utente ha gia' il nome "Test Writer" e `general` e' personalizzato.
const V5_FILE: &str = r#"{"schema_version":5,"data":{"enabled":true,"names":["Ada"],"agents":[
{"id":"general","name":"Generic","task":"Mine.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work","plan"],"enabled":true,"image":null,"preset":"general"},
{"id":"custom-tests","name":"Test Writer","task":"My tests.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":false,"image":null,"preset":null},
{"id":"refactorer","name":"Cleaner","task":"Cleans up.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":false,"image":null,"preset":"refactorer"}
]}}"#;

#[test]
fn v5_file_gets_the_four_new_bots_once() {
    let (dir, store) = load_fixture("v5-domain-bots", V5_FILE);
    let s = store.get();
    assert!(backups(&dir).is_empty());
    assert_eq!(
        agent_ids(&s),
        with_v7(&["general", "custom-tests", "refactorer", "researcher", "test-writer", "docs-writer"])
    );
    assert_eq!((agent(&s, "general").task.as_str(), agent(&s, "general").kinds.len()), ("Mine.", 2));
    assert_eq!((agent(&s, "custom-tests").name.as_str(), agent(&s, "custom-tests").enabled), ("Test Writer", false));
    assert_eq!(agent(&s, "refactorer").name, "Cleaner", "a present id is untouched");
    let test_writer = presets::find("test-writer").unwrap().bot();
    assert_eq!(agent(&s, "test-writer"), &AgentBot { name: "Test Writer 2".into(), ..test_writer });
    for id in ["researcher", "docs-writer"] {
        assert_eq!(agent(&s, id), &presets::find(id).unwrap().bot(), "{id}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un file v6 com'era su disco: un Bot dell'utente acceso ha gia' il nome "Git
/// Operator", il Release non c'e' mai stato e il Refactorer e' spento.
const V6_FILE: &str = r#"{"schema_version":6,"data":{"enabled":true,"names":["Ada"],"agents":[
{"id":"general","name":"General","task":"Mine.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":true,"image":null,"preset":"general"},
{"id":"custom-git","name":"Git Operator","task":"My git chores.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":true,"image":null,"preset":null},
{"id":"refactorer","name":"Refactorer","task":"Cleans up.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":false,"image":null,"preset":"refactorer"}
]}}"#;

#[test]
fn v6_file_gets_git_operator_and_release_once_and_disabled() {
    let (dir, store) = load_fixture("v6-risky-bots", V6_FILE);
    let s = store.get();
    assert!(backups(&dir).is_empty());
    assert_eq!(agent_ids(&s), with_v7(&["general", "custom-git", "refactorer"]));
    assert_eq!((agent(&s, "custom-git").name.as_str(), agent(&s, "custom-git").enabled), ("Git Operator", true));
    assert!(!agent(&s, "refactorer").enabled && agent(&s, GENERAL_ID).enabled, "the existing bots are untouched");
    let git_operator = presets::find("git-operator").unwrap().bot();
    assert_eq!(agent(&s, "git-operator"), &AgentBot { name: "Git Operator 2".into(), ..git_operator });
    assert_eq!(agent(&s, "release"), &presets::find("release").unwrap().bot());
    for id in V7_PRESET_IDS {
        assert!(!agent(&s, id).enabled, "{id} starts disabled");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Un file v7 com'era su disco: un Bot dell'utente ha gia' il nome "Project
/// Manager" e l'Intake e' spento.
const V7_FILE: &str = r#"{"schema_version":7,"data":{"enabled":true,"names":["Ada"],"agents":[
{"id":"general","name":"General","task":"Mine.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":["work"],"enabled":true,"image":null,"preset":"general"},
{"id":"intake","name":"Intake","task":"Turns requests into queue tasks.","agent":null,"model":{"kind":"tier","value":"strong"},"effort":"high","skill":{"kind":"plugin","id":"task-intake"},"kinds":[],"enabled":false,"image":null,"preset":"intake"},
{"id":"custom-pm","name":"Project Manager","task":"My planning.","agent":null,"model":{"kind":"default"},"effort":null,"skill":null,"kinds":[],"enabled":true,"image":null,"preset":null}
]}}"#;

#[test]
fn v7_file_gets_the_project_manager_once_and_enabled() {
    let (dir, store) = load_fixture("v7-project-manager", V7_FILE);
    let s = store.get();
    assert!(backups(&dir).is_empty());
    assert_eq!(agent_ids(&s), with_v8(&["general", "intake", "custom-pm"]));
    assert!(!agent(&s, "intake").enabled, "the existing bots are untouched");
    assert_eq!(agent(&s, "custom-pm").name, "Project Manager");
    let project_manager = presets::find("project-manager").unwrap().bot();
    assert_eq!(agent(&s, "project-manager"), &AgentBot { name: "Project Manager 2".into(), ..project_manager });
    assert!(agent(&s, "project-manager").enabled && agent(&s, "project-manager").kinds.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_file_has_the_risky_bots_disabled_and_the_others_enabled() {
    let (dir, store) = load_fixture("v0-risky-bots", "{}");
    let s = store.get();
    let off: Vec<&str> = s.agents.iter().filter(|b| !b.enabled).map(|b| b.id.as_str()).collect();
    assert_eq!(off, V7_PRESET_IDS);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_file_has_the_exclusive_tasks_of_general_and_planner() {
    let (dir, store) = load_fixture("v0-tasks", "{}");
    let s = store.get();
    for id in [GENERAL_ID, "planner"] {
        assert_eq!(agent(&s, id).task, presets::find(id).unwrap().task, "{id}");
    }
    assert!(agent(&s, GENERAL_ID).task.contains("no specialized bot covers"));
    assert!(agent(&s, "planner").task.starts_with("Plans changes to the project"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_missing_file_starts_with_the_preset_bots() {
    let dir = temp_dir("absent");
    let store = new_store();
    store.load(&dir);
    assert_eq!(store.get().agents, default_bots());
    assert!(!dir.join(FILE_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_migrations_run_once_so_a_deleted_preset_stays_deleted() {
    for deleted in [
        "intake",
        "reviewer",
        "quick-answer",
        "bug-fixer",
        "researcher",
        "refactorer",
        "git-operator",
        "project-manager",
    ] {
        let dir = temp_dir(&format!("deleted-preset-{deleted}"));
        std::fs::write(dir.join(FILE_NAME), r#"{"schema_version":1,"data":{}}"#).unwrap();
        let store = new_store();
        store.load(&dir);
        store.update(&dir, |s| agent_bots::delete(&mut s.agents, deleted)).unwrap();
        let reloaded = new_store();
        reloaded.load(&dir);
        let expected: Vec<&str> = ALL_PRESET_IDS.into_iter().filter(|id| *id != deleted).collect();
        assert_eq!(agent_ids(&reloaded.get()), expected, "{deleted}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_v4_file_without_general_gets_it_back_enabled() {
    let mut bots = default_bots();
    bots.retain(|b| b.id != GENERAL_ID);
    bots[0].enabled = false;
    let data = serde_json::json!({"enabled": true, "names": [], "agents": bots});
    let raw = serde_json::json!({"schema_version": 4, "data": data}).to_string();
    let (dir, store) = load_fixture("no-general", &raw);
    let s = store.get();
    assert_eq!(agent_ids(&s), ALL_PRESET_IDS);
    assert!(s.agents[0].enabled);
    assert_eq!(s.agents[0].kinds, [TaskKind::Work]);
    assert!(!s.agents[1].enabled, "the other bots keep their state");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_newer_schema_is_set_aside() {
    let (dir, store) = load_fixture("newer", r#"{"schema_version":10,"data":{}}"#);
    assert_eq!(store.get(), BotsFile::default());
    assert_eq!(backups(&dir).len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}
