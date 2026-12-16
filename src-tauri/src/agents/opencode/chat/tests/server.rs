use super::super::server::{self, serve_command, Slot, TabServer, PASSWORD_ENV};
use super::fake_server::{FakeServer, Reply};
use crate::agents::LaunchContext;
use crate::platform::Target;
use std::ffi::OsStr;
use std::process::Command;
use std::time::{Duration, Instant};

const PASSWORD: &str = "super-secret-password-0123456789";

fn launch_context() -> LaunchContext {
    LaunchContext {
        tab_id: "server-tab".to_string(),
        target: Target::Windows,
        dir: ".".to_string(),
        env: vec![
            ("CLI_COMPANION_SESSION".to_string(), "server-tab".to_string()),
            ("CLI_COMPANION_TOKEN".to_string(), "token-value".to_string()),
        ],
    }
}

fn env_of(command: &Command, name: &str) -> Option<String> {
    command
        .get_envs()
        .find(|(key, _)| *key == OsStr::new(name))
        .and_then(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
}

fn args_of(command: &Command) -> Vec<String> {
    command.get_args().map(|arg| arg.to_string_lossy().into_owned()).collect()
}

#[test]
fn the_server_listens_on_loopback_and_the_password_is_never_on_the_command_line() {
    let args = args_of(&serve_command(&launch_context(), 4711, PASSWORD));
    let line = args.join(" ");
    assert!(line.contains("serve --hostname 127.0.0.1 --port 4711"), "{line}");
    assert!(!line.contains(PASSWORD), "{line}");
    assert!(!line.contains("token-value"), "{line}");
    assert!(!args.iter().any(|arg| arg == "--cors" || arg.contains("0.0.0.0")), "{line}");
}

#[test]
fn the_password_and_the_terminal_environment_reach_the_server_through_the_environment() {
    let command = serve_command(&launch_context(), 4711, PASSWORD);
    assert_eq!(env_of(&command, PASSWORD_ENV).as_deref(), Some(PASSWORD));
    assert_eq!(env_of(&command, "CLI_COMPANION_SESSION").as_deref(), Some("server-tab"));
    assert_eq!(env_of(&command, "CLI_COMPANION_TOKEN").as_deref(), Some("token-value"));
}

#[test]
fn a_server_that_answers_is_ready() {
    let fake = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    let server = TabServer::external(fake.endpoint("pw"));
    assert_eq!(server.wait_ready(Duration::from_secs(5)), Ok(()));
    assert!(server.exit_reason().is_none());
    // Una volta pronto non si interroga piu'.
    let asked = fake.requests().len();
    assert_eq!(server.wait_ready(Duration::from_secs(5)), Ok(()));
    assert_eq!(fake.requests().len(), asked);
}

#[test]
fn a_server_that_refuses_the_credentials_is_never_ready() {
    let fake = FakeServer::start(|_| Reply::Json(401, "{}".to_string()));
    let server = TabServer::external(fake.endpoint("pw"));
    let error = server.wait_ready(Duration::from_millis(300)).unwrap_err();
    assert!(error.contains("credenziali"), "{error}");
}

#[test]
fn the_session_is_the_requested_one_else_the_chosen_one_else_a_new_one() {
    let fake = FakeServer::start(|_| Reply::Json(200, r#"{"id":"ses_created"}"#.to_string()));
    let server = TabServer::external(fake.endpoint("pw"));
    assert_eq!(server.resolve_session(None).as_deref(), Ok("ses_created"));
    assert_eq!(server.resolve_session(None).as_deref(), Ok("ses_created"));
    assert_eq!(fake.requests_to("POST", "/api/session").len(), 1);

    let resumed = TabServer::external(fake.endpoint("pw"));
    assert_eq!(resumed.resolve_session(Some("ses_old")).as_deref(), Ok("ses_old"));
    assert_eq!(resumed.resolve_session(None).as_deref(), Ok("ses_old"));
    assert_eq!(fake.requests_to("POST", "/api/session").len(), 1);
}

#[test]
fn replacing_or_removing_a_server_stops_it() {
    let fake = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    let first = TabServer::external(fake.endpoint("pw"));
    server::register("server-registry", Slot::Ready(first.clone()));
    assert!(matches!(server::slot_of("server-registry"), Some(Slot::Ready(_))));
    assert!(first.exit_reason().is_none());

    server::fail("server-registry", "non parte");
    assert!(first.exit_reason().is_some(), "il server sostituito si ferma");
    assert!(matches!(server::slot_of("server-registry"), Some(Slot::Failed(reason)) if reason == "non parte"));

    let second = TabServer::external(fake.endpoint("pw"));
    server::register("server-registry", Slot::Ready(second.clone()));
    server::remove("server-registry");
    assert!(second.exit_reason().is_some());
    assert!(server::slot_of("server-registry").is_none());
}

#[test]
fn waiting_for_the_session_returns_as_soon_as_the_launch_line_chooses_it() {
    let fake = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    let server = TabServer::external(fake.endpoint("pw"));
    let chooser = {
        let server = server.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            server.resolve_session(Some("ses_resumed")).unwrap();
        })
    };
    assert_eq!(server.wait_for_session(Duration::from_secs(10)).as_deref(), Some("ses_resumed"));
    chooser.join().unwrap();
    assert!(fake.requests().is_empty(), "scegliere una sessione indicata non interroga il server");
}

#[test]
fn waiting_for_the_session_gives_up_on_time_and_when_the_server_stops() {
    let fake = FakeServer::start(|_| Reply::Json(200, "{}".to_string()));
    let server = TabServer::external(fake.endpoint("pw"));
    assert_eq!(server.wait_for_session(Duration::from_millis(100)), None);

    let stopper = {
        let server = server.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            server.stop();
        })
    };
    let started = std::time::Instant::now();
    assert_eq!(server.wait_for_session(Duration::from_secs(20)), None);
    assert!(started.elapsed() < Duration::from_secs(10), "il server fermato non si attende fino alla scadenza");
    stopper.join().unwrap();
}

/// Un server che per creare una sessione ci mette un po'.
fn slow_creator() -> FakeServer {
    FakeServer::start(|_| {
        std::thread::sleep(Duration::from_millis(400));
        Reply::Json(200, r#"{"id":"ses_slow"}"#.to_string())
    })
}

#[test]
fn creating_the_session_does_not_hold_the_lock_that_stop_needs() {
    let fake = slow_creator();
    let server = TabServer::external(fake.endpoint("pw"));
    let creator = {
        let server = server.clone();
        std::thread::spawn(move || server.resolve_session(None))
    };
    std::thread::sleep(Duration::from_millis(100));
    let started = Instant::now();
    server.stop();
    assert!(started.elapsed() < Duration::from_millis(250), "stop ha atteso la creazione: {:?}", started.elapsed());
    let _ = creator.join().unwrap();
}

#[test]
fn a_session_chosen_while_another_is_being_created_wins() {
    let fake = slow_creator();
    let server = TabServer::external(fake.endpoint("pw"));
    let creator = {
        let server = server.clone();
        std::thread::spawn(move || server.resolve_session(None))
    };
    std::thread::sleep(Duration::from_millis(100));
    // La riga di avvio indica una ripresa mentre la chat sta ancora creando.
    assert_eq!(server.resolve_session(Some("ses_resumed")).as_deref(), Ok("ses_resumed"));
    assert_eq!(creator.join().unwrap().as_deref(), Ok("ses_resumed"));
    assert_eq!(server.resolve_session(None).as_deref(), Ok("ses_resumed"));
}

#[test]
fn a_launch_line_without_a_resume_that_arrives_late_uses_the_session_the_chat_chose() {
    let fake = FakeServer::start(|_| Reply::Json(200, r#"{"id":"ses_by_chat"}"#.to_string()));
    let server = TabServer::external(fake.endpoint("pw"));
    assert_eq!(server.resolve_session(None).as_deref(), Ok("ses_by_chat"));
    assert_eq!(server.resolve_session(None).as_deref(), Ok("ses_by_chat"));
    assert_eq!(fake.requests_to("POST", "/api/session").len(), 1);
}
