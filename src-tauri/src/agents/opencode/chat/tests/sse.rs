use super::super::sse::{SseEvent, SseParser};

fn event(name: Option<&str>, data: &str) -> SseEvent {
    SseEvent { name: name.map(String::from), data: data.to_string() }
}

#[test]
fn an_event_ends_at_the_blank_line() {
    let mut parser = SseParser::default();
    assert_eq!(parser.feed(b"data: {\"a\":1}\n"), vec![]);
    assert_eq!(parser.feed(b"\n"), vec![event(None, "{\"a\":1}")]);
}

#[test]
fn crlf_comments_names_and_multiline_data() {
    let mut parser = SseParser::default();
    let events = parser.feed(b": ping\r\n\r\nevent: tick\r\ndata: one\r\ndata: two\r\n\r\ndata:three\n\n");
    assert_eq!(events, vec![event(Some("tick"), "one\ntwo"), event(None, "three")]);
}

#[test]
fn bytes_can_arrive_split_anywhere_even_inside_a_character() {
    let stream = "data: caff\u{e8} \u{1f600}\n\ndata: due\n\n".as_bytes();
    for size in [1, 2, 5] {
        let mut parser = SseParser::default();
        let events: Vec<_> = stream.chunks(size).flat_map(|part| parser.feed(part)).collect();
        assert_eq!(events, vec![event(None, "caff\u{e8} \u{1f600}"), event(None, "due")], "size {size}");
    }
}

#[test]
fn blank_lines_without_data_make_no_event() {
    let mut parser = SseParser::default();
    assert_eq!(parser.feed(b"\n\nevent: x\n\n"), vec![]);
}

#[test]
fn an_endless_line_is_dropped_and_the_stream_recovers() {
    let mut parser = SseParser::default();
    let huge = vec![b'x'; 1024 * 1024 + 10];
    assert_eq!(parser.feed(&huge), vec![]);
    assert_eq!(parser.feed(b"\ndata: ok\n\n"), vec![event(None, "ok")]);
}
