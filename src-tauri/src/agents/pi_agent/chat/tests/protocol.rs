//! Il protocollo: righe separate solo da LF, comandi ricostruiti, `hello` convalidato.

use crate::agents::pi_agent::chat::protocol::{
    checked_command, key_of, new_key, read_line, same_key, Line, LinkFrame, SEND_TEXT_MAX,
};
use crate::agents::pi_agent::PiAgent;
use crate::agents::ChatBridge;
use serde_json::{json, Value};
use std::io::{BufReader, Cursor};

fn lines(input: &str, max: usize) -> Vec<Line> {
    // Buffer minuscolo: le righe attraversano piu' riempimenti.
    let mut reader = BufReader::with_capacity(3, Cursor::new(input.as_bytes().to_vec()));
    std::iter::from_fn(|| read_line(&mut reader, max).unwrap()).collect()
}

fn text(s: &str) -> Line {
    Line::Text(s.to_string())
}

#[test]
fn lines_split_only_on_lf_and_lose_a_trailing_cr() {
    let input = "{\"a\":\"x\u{2028}y\u{2029}z\"}\n{\"b\":1}\r\nultima senza fine";
    assert_eq!(
        lines(input, 1024),
        [text("{\"a\":\"x\u{2028}y\u{2029}z\"}"), text("{\"b\":1}"), text("ultima senza fine")]
    );
    assert!(lines("", 1024).is_empty());
    assert_eq!(lines("\n\n", 1024), [text(""), text("")]);
}

#[test]
fn a_line_over_the_limit_is_dropped_whole_and_the_next_one_survives() {
    let input = format!("{}\ncorta\n{}", "x".repeat(50), "y".repeat(50));
    assert_eq!(lines(&input, 10), [Line::TooLong, text("corta"), Line::TooLong]);
    assert_eq!(lines("0123456789\n", 10), [text("0123456789")]);
}

#[test]
fn invalid_utf8_does_not_break_the_reader() {
    let mut reader = BufReader::new(Cursor::new(vec![b'a', 0xff, b'b', b'\n']));
    assert_eq!(read_line(&mut reader, 100).unwrap(), Some(text("a\u{fffd}b")));
}

#[test]
fn only_known_commands_pass_and_they_are_rewritten() {
    let send = checked_command(r#"{"t":"send","text":"ciao\nmondo","extra":"via"}"#).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&send).unwrap(), json!({"t":"send","text":"ciao\nmondo"}));
    assert!(!send.contains('\n'), "una riga sola: {send}");
    assert_eq!(checked_command(r#"{"t":"abort","x":1}"#).as_deref(), Some(r#"{"t":"abort"}"#));
    let too_long = json!({"t":"send","text":"x".repeat(SEND_TEXT_MAX + 1)}).to_string();
    for bad in [
        "",
        "{}",
        r#"{"t":"attach"}"#,
        r#"{"t":"detach"}"#,
        r#"{"t":"send"}"#,
        r#"{"t":"send","text":"   "}"#,
        r#"{"t":"send","text":5}"#,
        r#"{"t":"eval","code":"x"}"#,
        too_long.as_str(),
    ] {
        assert!(checked_command(bad).is_none(), "{bad}");
    }
}

#[test]
fn keys_are_random_hex_and_compared_whole() {
    let (a, b) = (new_key().unwrap(), new_key().unwrap());
    assert_eq!(a.len(), 64);
    assert!(a.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
    assert!(same_key(&a, &a.clone()));
    assert!(!same_key(&a, &b));
    assert!(!same_key(&a, &a[..63]));
    assert_eq!(key_of(&json!({"key": a}).to_string()), Some(a.clone()));
    assert_eq!(key_of(r#"{"key":1}"#), None);
    assert_eq!(key_of("chiave"), None);
}

#[test]
fn hello_frames_are_validated() {
    let key = "ab".repeat(32);
    let good = json!({"k":"hello","port":4321,"key":key});
    assert_eq!(LinkFrame::parse(&good), Some(LinkFrame::Hello { port: 4321, key: key.clone() }));
    for bad in [
        json!({"k":"hello","port":0,"key":key}),
        json!({"k":"hello","port":70000,"key":key}),
        json!({"k":"hello","port":1,"key":"corta"}),
        json!({"k":"hello","port":1,"key":"zz".repeat(32)}),
        json!({"k":"altro","port":1,"key":key}),
        json!({"port":1,"key":key}),
    ] {
        assert_eq!(LinkFrame::parse(&bad), None, "{bad}");
    }
}

#[test]
fn hook_frame_accepts_only_a_valid_hello() {
    let key = "0f".repeat(32);
    let raw = format!("\u{feff}{}", json!({"k":"hello","port":9,"key":key,"extra":1}));
    assert_eq!(PiAgent.hook_frame(&raw), Some(json!({"k":"hello","port":9,"key":key})));
    assert_eq!(PiAgent.hook_frame(r#"{"hook_event_name":"Stop"}"#), None);
    assert_eq!(PiAgent.hook_frame("non json"), None);
}

#[test]
fn pi_declares_the_chat_without_permission_replies() {
    let features = PiAgent.features();
    assert!(features.interrupt);
    assert!(!features.permission_reply);
}
