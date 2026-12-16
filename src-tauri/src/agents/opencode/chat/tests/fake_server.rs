//! Un server HTTP finto su `127.0.0.1`: risponde con risposte preparate dal
//! test e registra le richieste ricevute.

use super::super::http::Endpoint;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// Una richiesta ricevuta.
#[derive(Debug, Clone)]
pub struct Recorded {
    pub method: String,
    pub path: String,
    pub authorization: String,
    pub body: String,
}

/// Cosa risponde il server finto.
pub enum Reply {
    /// Una risposta JSON con `Content-Length`.
    Json(u16, String),
    /// Un flusso di eventi: ogni pezzo e' un blocco, poi il server chiude.
    Events(Vec<String>),
    /// Come `Events`, ma la connessione resta aperta finche' il client non chiude.
    EventsThenHold(Vec<String>),
    /// Una risposta JSON a blocchi (`Transfer-Encoding: chunked`).
    ChunkedJson(Vec<String>),
    /// Byte scritti cosi' come sono, poi il server chiude (per risposte troncate o malformate).
    Raw(String),
    /// Nessuna risposta: il server legge la richiesta e tace finche' il client non chiude.
    Silent,
}

pub struct FakeServer {
    pub port: u16,
    requests: Arc<Mutex<Vec<Recorded>>>,
}

type Handler = dyn Fn(&Recorded) -> Reply + Send + Sync;

impl FakeServer {
    pub fn start(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("porta libera");
        let port = listener.local_addr().expect("indirizzo").port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let handler: Arc<Handler> = Arc::new(handler);
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let handler = Arc::clone(&handler);
                let seen = Arc::clone(&seen);
                thread::spawn(move || serve(stream, handler.as_ref(), &seen));
            }
        });
        Self { port, requests }
    }

    pub fn endpoint(&self, password: &str) -> Endpoint {
        Endpoint::new(self.port, password)
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().expect("lock").clone()
    }

    /// Le richieste con il metodo e il percorso dati.
    pub fn requests_to(&self, method: &str, path: &str) -> Vec<Recorded> {
        self.requests().into_iter().filter(|r| r.method == method && r.path == path).collect()
    }
}

fn serve(mut stream: TcpStream, handler: &Handler, seen: &Mutex<Vec<Recorded>>) {
    let Some(request) = read_request(&mut stream) else { return };
    seen.lock().expect("lock").push(request.clone());
    match handler(&request) {
        Reply::Json(status, body) => {
            let head = format!(
                "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body.as_bytes());
        }
        Reply::ChunkedJson(pieces) => {
            write_chunked(&mut stream, "application/json", &pieces);
        }
        Reply::Events(pieces) => {
            write_chunked(&mut stream, "text/event-stream", &pieces);
        }
        Reply::Raw(text) => {
            let _ = stream.write_all(text.as_bytes());
        }
        Reply::Silent => {
            let mut buf = [0u8; 64];
            while stream.read(&mut buf).is_ok_and(|n| n > 0) {}
        }
        Reply::EventsThenHold(pieces) => {
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
            let _ = stream.write_all(head.as_bytes());
            for piece in &pieces {
                let _ = stream.write_all(format!("{:x}\r\n{piece}\r\n", piece.len()).as_bytes());
            }
            let mut buf = [0u8; 64];
            while stream.read(&mut buf).is_ok_and(|n| n > 0) {}
        }
    }
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Both);
}

fn write_chunked(stream: &mut TcpStream, content_type: &str, pieces: &[String]) {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nTransfer-Encoding: chunked\r\n\r\n");
    let _ = stream.write_all(head.as_bytes());
    for piece in pieces {
        let _ = stream.write_all(format!("{:x}\r\n{piece}\r\n", piece.len()).as_bytes());
    }
    let _ = stream.write_all(b"0\r\n\r\n");
}

fn read_request(stream: &mut TcpStream) -> Option<Recorded> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    let head_end = loop {
        if let Some(at) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
            break at;
        }
        let n = stream.read(&mut buf).ok().filter(|n| *n > 0)?;
        raw.extend_from_slice(&buf[..n]);
    };
    let head = String::from_utf8_lossy(&raw[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next()?.split_whitespace();
    let (method, path) = (request_line.next()?.to_string(), request_line.next()?.to_string());
    let mut authorization = String::new();
    let mut length = 0usize;
    for line in lines {
        let Some((name, value)) = line.split_once(':') else { continue };
        match name.trim().to_ascii_lowercase().as_str() {
            "authorization" => authorization = value.trim().to_string(),
            "content-length" => length = value.trim().parse().unwrap_or(0),
            _ => {}
        }
    }
    let mut body = raw[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut buf).ok().filter(|n| *n > 0)?;
        body.extend_from_slice(&buf[..n]);
    }
    Some(Recorded { method, path, authorization, body: String::from_utf8_lossy(&body).into_owned() })
}
