use super::*;

fn sched(ws: &[(&str, &str)]) -> Schedule {
    Schedule {
        enabled: true,
        windows: ws.iter().map(|(a, b)| Window { start: a.to_string(), end: b.to_string() }).collect(),
        ..Schedule::default()
    }
}

fn m(s: &str) -> u16 {
    parse_hhmm(s).unwrap()
}

#[test]
fn hhmm_is_strict() {
    assert_eq!(parse_hhmm("00:00"), Some(0));
    assert_eq!(parse_hhmm("23:59"), Some(1439));
    assert_eq!(parse_hhmm("20:05"), Some(1205));
    for bad in ["", "9:00", "09:0", "24:00", "12:60", "12-30", "ab:cd", "12:300", " 12:30", "+1:30"] {
        assert_eq!(parse_hhmm(bad), None, "{bad}");
    }
}

#[test]
fn validation_rules() {
    assert!(validate(&sched(&[("20:00", "13:00"), ("14:00", "15:00")])).is_ok());
    assert!(validate(&sched(&[])).is_ok());
    assert!(validate(&sched(&[("10:00", "10:00")])).is_err());
    assert!(validate(&sched(&[("10:00", "25:00")])).is_err());
    assert!(validate(&sched(&[("1:00", "05:00")])).is_err());
    let many: Vec<(&str, &str)> = (0..12).map(|_| ("01:00", "02:00")).collect();
    assert!(validate(&sched(&many)).is_ok());
    let too_many: Vec<(&str, &str)> = (0..13).map(|_| ("01:00", "02:00")).collect();
    assert!(validate(&sched(&too_many)).is_err());
}

#[test]
fn the_global_limit_is_validated_and_counts_only_with_the_global_queue() {
    let global = |n: u8| Schedule { queue_mode: QueueMode::Global, global_max_parallel: n, ..Schedule::default() };
    assert!(validate(&global(MIN_PARALLEL_LIMIT)).is_ok());
    assert!(validate(&global(MAX_PARALLEL_LIMIT)).is_ok());
    assert!(validate(&global(0)).unwrap_err().contains("tra 1 e 16"));
    assert!(validate(&global(MAX_PARALLEL_LIMIT + 1)).is_err());
    assert_eq!(global(3).global_limit(), Some(3));
    assert_eq!(Schedule { global_max_parallel: 3, ..Schedule::default() }.global_limit(), None);
}

#[test]
fn same_day_window_is_half_open() {
    let s = sched(&[("09:00", "17:00")]);
    assert!(!window_open(&s, m("08:59")));
    assert!(window_open(&s, m("09:00")));
    assert!(window_open(&s, m("16:59")));
    assert!(!window_open(&s, m("17:00")));
    assert!(!window_open(&s, m("00:00")));
}

#[test]
fn midnight_crossing_window() {
    let s = sched(&[("20:00", "13:00")]);
    assert!(window_open(&s, m("20:00")));
    assert!(window_open(&s, m("23:59")));
    assert!(window_open(&s, m("00:00")));
    assert!(window_open(&s, m("12:59")));
    assert!(!window_open(&s, m("13:00")));
    assert!(!window_open(&s, m("19:59")));
    // Fine esattamente a mezzanotte.
    let s = sched(&[("22:00", "00:00")]);
    assert!(window_open(&s, m("23:59")));
    assert!(!window_open(&s, m("00:00")));
    assert!(!window_open(&s, m("21:59")));
    // Inizio a mezzanotte.
    let s = sched(&[("00:00", "06:00")]);
    assert!(window_open(&s, 0) && window_open(&s, m("05:59")) && !window_open(&s, m("06:00")));
}

#[test]
fn overlapping_windows_are_a_union() {
    let s = sched(&[("08:00", "12:00"), ("10:00", "14:00"), ("23:00", "02:00"), ("01:00", "03:00")]);
    for t in ["08:00", "11:59", "13:59", "23:30", "01:30", "02:59"] {
        assert!(window_open(&s, m(t)), "{t}");
    }
    for t in ["14:00", "07:59", "03:00", "22:59"] {
        assert!(!window_open(&s, m(t)), "{t}");
    }
    // Cambi: l'unione 08-14 si chiude alle 14, non alle 12.
    assert_eq!(next_change(&s, m("09:00")), Some(5 * 60));
}

#[test]
fn disabled_or_empty_never_opens() {
    let mut s = sched(&[("00:00", "23:59")]);
    s.enabled = false;
    assert!(!window_open(&s, m("12:00")));
    assert_eq!(next_change(&s, m("12:00")), None);
    assert!(!window_open(&sched(&[]), m("12:00")));
    assert_eq!(next_change(&sched(&[]), m("12:00")), None);
}

#[test]
fn next_change_boundaries() {
    let s = sched(&[("20:00", "13:00")]);
    // Chiusa alle 15:00: apre fra 5 ore.
    assert_eq!(next_change(&s, m("15:00")), Some(300));
    // Un minuto prima dell'apertura.
    assert_eq!(next_change(&s, m("19:59")), Some(1));
    // Aperta alle 20:00: chiude alle 13:00 del giorno dopo = 17 ore.
    assert_eq!(next_change(&s, m("20:00")), Some(17 * 60));
    // Alle 12:59 chiude fra un minuto.
    assert_eq!(next_change(&s, m("12:59")), Some(1));
    // Alla chiusura il prossimo cambio e' l'apertura delle 20:00.
    assert_eq!(next_change(&s, m("13:00")), Some(7 * 60));
    // Tutto il giorno coperto da due finestre adiacenti: mai.
    let all = sched(&[("00:00", "12:00"), ("12:00", "00:00")]);
    assert!(window_open(&all, m("12:00")) && window_open(&all, m("23:59")));
    assert_eq!(next_change(&all, m("05:00")), None);
    // Finestra di un solo minuto.
    let one = sched(&[("10:00", "10:01")]);
    assert_eq!(next_change(&one, m("10:00")), Some(1));
    assert_eq!(next_change(&one, m("10:01")), Some(1439));
}

#[test]
fn next_change_at_uses_the_minute_start() {
    let s = sched(&[("20:00", "13:00")]);
    // 15:00:42.500 locale (ms arbitrari multipli di minuto + 42 500).
    let base = 1_700_000_000_000 - 1_700_000_000_000 % 60_000;
    let now = base + 42_500;
    assert_eq!(next_change_at(&s, m("15:00"), now), Some(base + 300 * 60_000));
    assert_eq!(next_change_at(&sched(&[]), m("15:00"), now), None);
    let st = state(&s, m("21:00"), now);
    assert!(st.window_open);
    assert_eq!(st.next_change_at, Some(base + 16 * 60 * 60_000));
}

#[test]
fn minute_wraps_modulo_a_day() {
    let s = sched(&[("20:00", "13:00")]);
    assert_eq!(window_open(&s, 1440 + 60), window_open(&s, 60));
}

#[test]
fn schedule_json_roundtrip_and_defaults() {
    let s: Schedule = serde_json::from_str("{}").unwrap();
    assert_eq!(s, Schedule::default());
    assert!(s.keep_awake && !s.enabled);
    assert_eq!((s.queue_mode, s.global_max_parallel), (QueueMode::PerProject, 1));
    let raw = r#"{"enabled":true,"windows":[{"start":"20:00","end":"13:00"}],"keep_awake":false,"queue_mode":"global","global_max_parallel":4}"#;
    let s: Schedule = serde_json::from_str(raw).unwrap();
    assert_eq!(serde_json::to_string(&s).unwrap(), raw);
    assert_eq!(s.global_limit(), Some(4));
    let v = serde_json::to_value(state(&s, 0, 0)).unwrap();
    assert_eq!(v["window_open"], true);
    assert!(v["next_change_at"].is_i64());
    assert_eq!(v["schedule"]["windows"][0]["end"], "13:00");
    assert_eq!(v["global_max_parallel_limits"], serde_json::json!({"min": 1, "max": 16}));
}

// --- Persistenza: file reali delle versioni precedenti, caricati con la static vera ---

const FILE_NAME: &str = "schedule.json";

fn temp_dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("cc-sched-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn backups(dir: &Path) -> Vec<std::path::PathBuf> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("schedule.json.bak-"))
        .collect()
}

#[test]
fn missing_file_gives_the_default_and_creates_nothing() {
    let dir = temp_dir("missing");
    assert_eq!(load_schedule(&dir), Schedule::default());
    assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v0_valid_file_loads() {
    let dir = temp_dir("v0");
    let raw = r#"{"enabled":true,"windows":[{"start":"20:00","end":"13:00"}],"keep_awake":false}"#;
    std::fs::write(dir.join(FILE_NAME), raw).unwrap();
    let s = load_schedule(&dir);
    // Un file di prima della coda globale: coda per progetto, limite predefinito.
    assert_eq!(s, Schedule { keep_awake: false, ..sched(&[("20:00", "13:00")]) });
    assert_eq!((s.queue_mode, s.global_max_parallel), (QueueMode::PerProject, DEFAULT_GLOBAL_MAX_PARALLEL));
    assert!(backups(&dir).is_empty());
    assert_eq!(std::fs::read_to_string(dir.join(FILE_NAME)).unwrap(), raw);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn v0_invalid_windows_are_backed_up_with_a_date() {
    let dir = temp_dir("invalid");
    let raw = r#"{"enabled":true,"windows":[{"start":"1:00","end":"2:00"}]}"#;
    std::fs::write(dir.join(FILE_NAME), raw).unwrap();
    assert_eq!(load_schedule(&dir), Schedule::default());
    let found = backups(&dir);
    assert_eq!(found.len(), 1);
    assert_eq!(std::fs::read_to_string(&found[0]).unwrap(), raw);
    assert!(!dir.join(FILE_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_file_is_backed_up() {
    let dir = temp_dir("corrupt");
    std::fs::write(dir.join(FILE_NAME), "non json").unwrap();
    assert_eq!(load_schedule(&dir), Schedule::default());
    assert_eq!(backups(&dir).len(), 1);
    assert!(!dir.join(FILE_NAME).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_writes_the_envelope_and_roundtrips() {
    let dir = temp_dir("roundtrip");
    let s = sched(&[("20:00", "13:00")]);
    save_schedule(&dir, &s).unwrap();
    let raw: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join(FILE_NAME)).unwrap()).unwrap();
    assert_eq!(raw["schema_version"], 1);
    assert_eq!(raw["data"]["windows"][0]["start"], "20:00");
    assert_eq!(load_schedule(&dir), s);
    let _ = std::fs::remove_dir_all(&dir);
}
