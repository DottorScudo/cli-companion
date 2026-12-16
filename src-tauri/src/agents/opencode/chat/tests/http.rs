use super::super::http::{open_stream, parse_response, request, ChunkedDecoder, HttpError, Response, StreamRead};
use super::fake_server::{FakeServer, Reply};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::io::{Error, ErrorKind};

fn decode_in_pieces(input: &[u8], piece: usize) -> Result<(Vec<u8>, bool), String> {
    let mut decoder = ChunkedDecoder::default();
    let mut out = Vec::new();
    let mut finished = false;
    for part in input.chunks(piece) {
        finished = decoder.feed(part, &mut out)?;
    }
    Ok((out, finished))
}

const CHUNKED: &[u8] = b"5\r\nhello\r\n6;ext=1\r\n world\r\n0\r\nTrailer: x\r\n\r\n";

#[test]
fn a_chunked_body_decodes_however_the_bytes_are_split() {
    for piece in [1, 2, 3, 7, CHUNKED.len()] {
        assert_eq!(decode_in_pieces(CHUNKED, piece), Ok((b"hello world".to_vec(), true)), "piece {piece}");
    }
}

#[test]
fn a_chunked_body_is_not_finished_before_the_last_chunk() {
    assert_eq!(decode_in_pieces(b"5\r\nhel", 4), Ok((b"hel".to_vec(), false)));
}

#[test]
fn a_bad_chunk_size_is_an_error() {
    assert!(decode_in_pieces(b"zz\r\nabc\r\n", 3).is_err());
}

#[test]
fn a_response_with_content_length_stops_at_the_length() {
    let raw = b"HTTP/1.1 201 Created\r\nContent-Length: 4\r\n\r\n{\"a\"}extra";
    assert_eq!(parse_response(raw), Ok(Response { status: 201, body: b"{\"a\"".to_vec() }));
}

#[test]
fn a_chunked_response_is_decoded() {
    let mut raw = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
    raw.extend_from_slice(CHUNKED);
    assert_eq!(parse_response(&raw), Ok(Response { status: 200, body: b"hello world".to_vec() }));
}

#[test]
fn a_response_without_length_takes_everything() {
    assert_eq!(
        parse_response(b"HTTP/1.1 404 Not Found\r\n\r\nnope"),
        Ok(Response { status: 404, body: b"nope".to_vec() })
    );
}

#[test]
fn garbage_is_not_a_response() {
    assert!(parse_response(b"not http").is_err());
    assert!(parse_response(b"HTTP/1.1 abc\r\n\r\n").is_err());
}

#[test]
fn a_request_carries_the_method_path_credentials_and_body() {
    let server = FakeServer::start(|_| Reply::Json(201, r#"{"id":"ses_1"}"#.to_string()));
    let endpoint = server.endpoint("secret-pw");
    let response = request(&endpoint, "POST", "/api/session", Some(r#"{"x":1}"#)).unwrap();
    assert_eq!((response.status, response.body.as_slice()), (201, br#"{"id":"ses_1"}"#.as_slice()));
    let seen = server.requests();
    assert_eq!(seen.len(), 1);
    assert_eq!(
        (seen[0].method.as_str(), seen[0].path.as_str(), seen[0].body.as_str()),
        ("POST", "/api/session", r#"{"x":1}"#)
    );
    assert_eq!(seen[0].authorization, format!("Basic {}", STANDARD.encode("opencode:secret-pw")));
}

#[test]
fn a_chunked_json_response_is_read_to_the_end() {
    let server = FakeServer::start(|_| Reply::ChunkedJson(vec!["[1,".to_string(), "2]".to_string()]));
    let response = request(&server.endpoint("pw"), "GET", "/x", None).unwrap();
    assert_eq!(response.body, b"[1,2]");
}

#[test]
fn error_statuses_are_responses_not_errors() {
    let server = FakeServer::start(|_| Reply::Json(401, "{}".to_string()));
    assert_eq!(request(&server.endpoint("pw"), "GET", "/x", None).unwrap().status, 401);
}

#[test]
fn a_closed_port_is_an_error_and_never_shows_the_password() {
    let port = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        listener.local_addr().unwrap().port()
    };
    let endpoint = super::super::http::Endpoint::new(port, "hunter2-password");
    let error = request(&endpoint, "GET", "/x", None).unwrap_err();
    assert!(matches!(error, HttpError::Other(_) | HttpError::Timeout));
    assert!(!error.to_string().contains("hunter2"));
    assert!(!format!("{endpoint:?}").contains("hunter2"));
    assert!(!format!("{endpoint:?}").contains(&STANDARD.encode("opencode:hunter2-password")));
}

#[test]
fn an_event_stream_is_read_until_the_server_closes() {
    let pieces = ["data: a\n\n", "data: b\n", "\n"].map(String::from).to_vec();
    let server = FakeServer::start(move |_| Reply::Events(pieces.clone()));
    let mut stream = open_stream(&server.endpoint("pw"), "/api/event").unwrap();
    let mut body = Vec::new();
    while stream.read(&mut body).unwrap() != StreamRead::End {}
    assert_eq!(String::from_utf8(body).unwrap(), "data: a\n\ndata: b\n\n");
    assert_eq!(server.requests()[0].path, "/api/event");
}

#[test]
fn a_stream_that_is_not_ok_does_not_open() {
    let server = FakeServer::start(|_| Reply::Json(401, "{}".to_string()));
    assert!(open_stream(&server.endpoint("pw"), "/api/event").is_err());
}

#[test]
fn a_response_shorter_than_its_content_length_is_an_error() {
    let raw = b"HTTP/1.1 200 OK
Content-Length: 10

[1,2";
    assert!(parse_response(raw).is_err());
}

#[test]
fn a_chunked_response_that_never_ends_is_an_error() {
    let raw = b"HTTP/1.1 200 OK
Transfer-Encoding: chunked

5
hello
";
    assert!(parse_response(raw).is_err());
}

#[test]
fn a_connection_closed_in_the_middle_of_the_body_is_not_a_complete_response() {
    let server = FakeServer::start(|_| {
        Reply::Raw(
            "HTTP/1.1 200 OK
Content-Length: 50

[1,2"
                .to_string(),
        )
    });
    let error = request(&server.endpoint("pw"), "GET", "/x", None).unwrap_err();
    assert!(matches!(error, HttpError::Other(_)), "{error:?}");
    let server = FakeServer::start(|_| {
        Reply::Raw(
            "HTTP/1.1 200 OK
Transfer-Encoding: chunked

3
[1,
"
            .to_string(),
        )
    });
    assert!(matches!(request(&server.endpoint("pw"), "GET", "/x", None), Err(HttpError::Other(_))));
}

#[test]
fn a_server_that_never_answers_is_a_read_timeout_because_the_request_was_sent() {
    let server = FakeServer::start(|_| Reply::Silent);
    let error = request(&server.endpoint("pw"), "POST", "/x", Some("{}")).unwrap_err();
    assert_eq!(error, HttpError::Timeout);
    assert_eq!(server.requests().len(), 1, "la richiesta e' arrivata");
}

#[test]
fn a_timeout_while_connecting_or_writing_is_an_error_not_a_sent_request() {
    for kind in [ErrorKind::TimedOut, ErrorKind::WouldBlock] {
        assert!(matches!(HttpError::unsent(Error::from(kind)), HttpError::Other(_)), "{kind:?}");
    }
    assert!(matches!(HttpError::unsent(Error::from(ErrorKind::ConnectionRefused)), HttpError::Other(_)));
}
