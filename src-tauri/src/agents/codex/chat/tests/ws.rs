use super::super::ws::{
    accept_key, check_response, encode_frame, is_refused, is_too_big, open, Endpoint, FrameDecoder, Message,
    MAX_MESSAGE,
};
use super::fake_server::{server_frame, FakeCodex};
use serde_json::json;
use std::net::{Ipv4Addr, Shutdown, TcpListener};
use std::time::Duration;

fn decoder() -> FrameDecoder {
    FrameDecoder::new(MAX_MESSAGE)
}

fn text(message: &str) -> Message {
    Message::Text(message.to_string())
}

#[test]
fn the_accept_key_is_the_one_of_the_rfc() {
    assert_eq!(accept_key("dGhlIHNhbXBsZSBub25jZQ=="), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
}

#[test]
fn a_frame_split_at_any_byte_is_reassembled() {
    let frame = server_frame(0x1, "ciao è".as_bytes());
    for cut in 1..frame.len() {
        let mut decoder = decoder();
        assert!(decoder.feed(&frame[..cut]).unwrap().is_empty(), "taglio a {cut}");
        assert_eq!(decoder.feed(&frame[cut..]).unwrap(), [text("ciao è")], "taglio a {cut}");
    }
}

#[test]
fn two_frames_in_one_read_are_two_messages() {
    let mut bytes = server_frame(0x1, b"uno");
    bytes.extend(server_frame(0x1, b"due"));
    assert_eq!(decoder().feed(&bytes).unwrap(), [text("uno"), text("due")]);
}

#[test]
fn lengths_in_one_two_and_eight_bytes_are_read() {
    for len in [0, 125, 126, 127, 65535, 65536, 70000] {
        let payload = "a".repeat(len);
        let frame = server_frame(0x1, payload.as_bytes());
        assert_eq!(decoder().feed(&frame).unwrap(), [Message::Text(payload)], "lunghezza {len}");
    }
}

#[test]
fn fragments_are_joined_and_a_control_frame_can_come_between() {
    // Testo senza FIN, un ping, la continuazione con FIN.
    let mut bytes = vec![0x01, 2, b'a', b'b'];
    bytes.extend(server_frame(0x9, b"p"));
    bytes.extend([0x80, 2, b'c', b'd']);
    assert_eq!(decoder().feed(&bytes).unwrap(), [Message::Ping(b"p".to_vec()), text("abcd")]);
}

#[test]
fn control_frames_and_ignored_binary_messages() {
    let mut bytes = server_frame(0xA, b"");
    bytes.extend(server_frame(0x2, b"binario"));
    bytes.extend(server_frame(0x8, &[]));
    assert_eq!(decoder().feed(&bytes).unwrap(), [Message::Pong, Message::Close]);
}

#[test]
fn what_the_client_sends_is_masked_and_decodes_back() {
    let frame = encode_frame(0x1, b"abc", [0xAA; 4]);
    assert_eq!(&frame[..2], &[0x81, 0x80 | 3]);
    assert_eq!(&frame[2..6], &[0xAA; 4]);
    assert_eq!(&frame[6..], &[b'a' ^ 0xAA, b'b' ^ 0xAA, b'c' ^ 0xAA]);
    for len in [0, 125, 126, 70000] {
        let payload = "x".repeat(len);
        let frame = encode_frame(0x1, payload.as_bytes(), [1, 2, 3, 4]);
        assert_eq!(decoder().feed(&frame).unwrap(), [Message::Text(payload)], "lunghezza {len}");
    }
}

#[test]
fn a_broken_stream_is_an_error() {
    let cases: [(&str, Vec<u8>); 6] = [
        ("bit riservati", vec![0xC1, 0]),
        ("continuazione senza inizio", vec![0x80, 1, b'x']),
        ("opcode sconosciuto", vec![0x83, 0]),
        ("ping troppo lungo", server_frame(0x9, &[0u8; 126])),
        ("testo non UTF-8", server_frame(0x1, &[0xFF, 0xFE])),
        ("ping frammentato", vec![0x09, 0]),
    ];
    for (what, bytes) in cases {
        assert!(decoder().feed(&bytes).is_err(), "{what}");
    }
    // Un messaggio nuovo mentre un altro e' a meta'.
    let mut bytes = vec![0x01, 1, b'a'];
    bytes.extend(server_frame(0x1, b"b"));
    assert!(decoder().feed(&bytes).is_err());
}

#[test]
fn a_message_over_the_limit_is_refused_before_it_arrives() {
    let mut small = FrameDecoder::new(10);
    // Basta l'intestazione: il resto non serve.
    let too_big = small.feed(&server_frame(0x1, &[b'a'; 11])[..4]).unwrap_err();
    // Il motivo si riconosce: la chat ne ricava di chiedere meno storia.
    assert!(is_too_big(&too_big) && !is_too_big("il server ha chiuso la connessione"), "{too_big}");
    assert_eq!(FrameDecoder::new(10).feed(&server_frame(0x1, &[b'a'; 10])).unwrap().len(), 1);
    // Anche a pezzi: la somma dei frammenti conta.
    let mut pieces = vec![0x01, 6, b'a', b'a', b'a', b'a', b'a', b'a'];
    pieces.extend([0x80, 6, b'b', b'b', b'b', b'b', b'b', b'b']);
    assert!(FrameDecoder::new(10).feed(&pieces).is_err());
}

#[test]
fn the_handshake_response_is_checked() {
    let key = "dGhlIHNhbXBsZSBub25jZQ==";
    let head = |status: &str, accept: &str| {
        format!("HTTP/1.1 {status}\r\nUpgrade: websocket\r\nSEC-WebSocket-Accept: {accept}\r\nDate: x")
    };
    assert_eq!(check_response(&head("101 Switching Protocols", &accept_key(key)), key), Ok(()));
    let wrong = check_response(&head("101 Switching Protocols", "AAAA"), key).unwrap_err();
    assert!(wrong.contains("chiave"), "{wrong}");
    let refused = check_response("HTTP/1.1 401 Unauthorized\r\ncontent-length: 0", key).unwrap_err();
    assert!(refused.contains("token") && is_refused(&refused), "{refused}");
    assert!(!is_refused("il server non risponde"));
    let other = check_response(&head("200 OK", &accept_key(key)), key).unwrap_err();
    assert!(other.contains("200"), "{other}");
    assert!(check_response("rumore", key).is_err());
}

#[test]
fn the_token_is_never_in_the_debug_output() {
    let endpoint = Endpoint::new(4321, "super-segreto");
    let shown = format!("{endpoint:?}");
    assert!(shown.contains("4321") && !shown.contains("super-segreto"), "{shown}");
    assert_eq!(endpoint.url(), "ws://127.0.0.1:4321");
}

#[test]
fn it_opens_with_the_token_and_exchanges_messages() {
    let fake = FakeCodex::start("tok", |message, peer| {
        if message["method"] == "ask" {
            peer.reply(message, json!("risposta"));
        }
    });
    let mut connection = open(&fake.endpoint()).expect("connessione");
    connection.writer.send_text(r#"{"id":1,"method":"ask"}"#).expect("invio");
    assert_eq!(connection.reader.read_message(), Ok(text(r#"{"id":1,"result":"risposta"}"#)));
    assert_eq!(fake.connections(), 1);
}

#[test]
fn a_frame_that_arrives_in_pieces_is_one_message() {
    let fake = FakeCodex::start("tok", |message, peer| {
        if message["method"] == "split" {
            let frame = server_frame(0x1, br#"{"method":"intero"}"#);
            let (first, second) = frame.split_at(5);
            peer.send_raw(first);
            std::thread::sleep(Duration::from_millis(50));
            peer.send_raw(second);
        }
    });
    let mut connection = open(&fake.endpoint()).expect("connessione");
    connection.writer.send_text(r#"{"method":"split"}"#).expect("invio");
    assert_eq!(connection.reader.read_message(), Ok(text(r#"{"method":"intero"}"#)));
    // E un messaggio mandato a tutti arriva intero.
    fake.push(&json!({ "method": "a-tutti" }));
    assert_eq!(connection.reader.read_message(), Ok(text(r#"{"method":"a-tutti"}"#)));
}

#[test]
fn a_wrong_token_or_a_missing_server_is_an_error() {
    let fake = FakeCodex::start("giusto", |_, _| {});
    let refused = open(&Endpoint::new(fake.port, "sbagliato")).err().expect("token rifiutato");
    assert!(refused.contains("token"), "{refused}");
    assert_eq!(fake.connections(), 0);
    let free = {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("porta");
        listener.local_addr().expect("indirizzo").port()
    };
    assert!(open(&Endpoint::new(free, "x")).is_err());
}

#[test]
fn shutting_the_connection_down_ends_the_reader() {
    let fake = FakeCodex::start("tok", |_, _| {});
    let mut connection = open(&fake.endpoint()).expect("connessione");
    connection.killer.shutdown(Shutdown::Both).expect("chiusura");
    assert!(connection.reader.read_message().is_err());
}
