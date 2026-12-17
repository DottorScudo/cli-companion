//! Un server finto di Codex su `127.0.0.1`: parla WebSocket come
//! `codex app-server` (handshake con il token, frame di testo non mascherati),
//! risponde a `initialize` e a `GET /readyz`, e lascia il resto a uno script
//! del test. Registra ogni messaggio ricevuto.

use super::super::ws::{accept_key, Endpoint, FrameDecoder, Message, MAX_MESSAGE};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const OP_TEXT: u8 = 0x1;

/// Un frame del server: sempre intero e non mascherato.
pub fn server_frame(opcode: u8, payload: &[u8]) -> Vec<u8> {
    let mut frame = vec![0x80 | opcode];
    match payload.len() {
        len if len < 126 => frame.push(len as u8),
        len if len <= usize::from(u16::MAX) => {
            frame.push(126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        }
        len => {
            frame.push(127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(payload);
    frame
}

/// La connessione di un client, da cui lo script risponde.
#[derive(Clone)]
pub struct Peer {
    stream: Arc<Mutex<TcpStream>>,
}

impl Peer {
    pub fn send(&self, message: &Value) {
        self.send_raw(&server_frame(OP_TEXT, message.to_string().as_bytes()));
    }

    pub fn send_raw(&self, bytes: &[u8]) {
        let _ = self.stream.lock().unwrap_or_else(std::sync::PoisonError::into_inner).write_all(bytes);
    }

    /// La risposta a una richiesta del client.
    pub fn reply(&self, request: &Value, result: Value) {
        self.send(&json!({ "id": request["id"], "result": result }));
    }

    /// Una risposta di errore a una richiesta del client.
    pub fn fail(&self, request: &Value, message: &str) {
        self.send(&json!({ "id": request["id"], "error": { "code": -32600, "message": message } }));
    }

    pub fn notify(&self, method: &str, params: Value) {
        self.send(&json!({ "method": method, "params": params }));
    }

    /// Una richiesta del server al client (un'approvazione).
    pub fn ask(&self, id: u64, method: &str, params: Value) {
        self.send(&json!({ "id": id, "method": method, "params": params }));
    }

    fn hang_up(&self) {
        let _ = self.stream.lock().unwrap_or_else(std::sync::PoisonError::into_inner).shutdown(Shutdown::Both);
    }
}

#[derive(Default)]
struct Shared {
    received: Mutex<Vec<Value>>,
    peers: Mutex<Vec<Peer>>,
    connections: AtomicUsize,
}

type Script = dyn Fn(&Value, &Peer) + Send + Sync;

pub struct FakeCodex {
    pub port: u16,
    token: String,
    shared: Arc<Shared>,
}

impl FakeCodex {
    /// Avvia il server: `script` riceve ogni messaggio del client (tranne `initialize`, a cui risponde da solo).
    pub fn start(token: &str, script: impl Fn(&Value, &Peer) + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).expect("porta libera");
        let port = listener.local_addr().expect("indirizzo").port();
        let shared = Arc::new(Shared::default());
        let script: Arc<Script> = Arc::new(script);
        let accepting = Arc::clone(&shared);
        let expected = format!("Bearer {token}");
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (shared, script, expected) = (Arc::clone(&accepting), Arc::clone(&script), expected.clone());
                thread::spawn(move || serve(stream, &expected, &shared, script.as_ref()));
            }
        });
        Self { port, token: token.to_string(), shared }
    }

    pub fn endpoint(&self) -> Endpoint {
        Endpoint::new(self.port, &self.token)
    }

    /// Tutti i messaggi ricevuti dai client, nell'ordine.
    pub fn received(&self) -> Vec<Value> {
        self.shared.received.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    /// Le richieste e notifiche ricevute con il metodo dato.
    pub fn requests_to(&self, method: &str) -> Vec<Value> {
        self.received().into_iter().filter(|message| message["method"] == method).collect()
    }

    /// Le risposte del client a richieste del server (hanno `result` e nessun `method`).
    pub fn responses(&self) -> Vec<Value> {
        self.received().into_iter().filter(|message| message.get("method").is_none()).collect()
    }

    /// Le connessioni (con token valido) aperte finora.
    pub fn connections(&self) -> usize {
        self.shared.connections.load(Ordering::SeqCst)
    }

    /// Manda un messaggio a tutti i client collegati.
    pub fn push(&self, message: &Value) {
        let peers = self.shared.peers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone();
        peers.iter().for_each(|peer| peer.send(message));
    }

    /// Chiude di colpo le connessioni dei client (il server resta in ascolto).
    pub fn drop_connections(&self) {
        let peers: Vec<Peer> =
            self.shared.peers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).drain(..).collect();
        peers.iter().for_each(Peer::hang_up);
    }
}

/// Aspetta (al massimo 5 secondi) che `condition` diventi vera.
pub fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !condition() {
        assert!(Instant::now() < deadline, "tempo scaduto: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn read_head(stream: &mut TcpStream) -> Option<(String, Vec<u8>)> {
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(end) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            return Some((String::from_utf8_lossy(&raw[..end]).into_owned(), raw[end + 4..].to_vec()));
        }
        let n = stream.read(&mut buf).ok().filter(|n| *n > 0)?;
        raw.extend_from_slice(&buf[..n]);
    }
}

fn serve(mut stream: TcpStream, expected: &str, shared: &Shared, script: &Script) {
    let Some((head, rest)) = read_head(&mut stream) else { return };
    let path = head.lines().next().and_then(|line| line.split_whitespace().nth(1)).unwrap_or_default().to_string();
    let header = |name: &str| {
        head.split("\r\n").skip(1).find_map(|line| {
            let (key, value) = line.split_once(':')?;
            key.trim().eq_ignore_ascii_case(name).then(|| value.trim().to_string())
        })
    };
    if path == "/readyz" {
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        return;
    }
    let (Some(key), true) = (header("sec-websocket-key"), header("authorization").as_deref() == Some(expected)) else {
        let _ = stream.write_all(b"HTTP/1.1 401 Unauthorized\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
        return;
    };
    let accepted = format!(
        "HTTP/1.1 101 Switching Protocols\r\nconnection: upgrade\r\nupgrade: websocket\r\nsec-websocket-accept: {}\r\n\r\n",
        accept_key(&key)
    );
    if stream.write_all(accepted.as_bytes()).is_err() {
        return;
    }
    let Ok(writer) = stream.try_clone() else { return };
    let peer = Peer { stream: Arc::new(Mutex::new(writer)) };
    shared.peers.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(peer.clone());
    shared.connections.fetch_add(1, Ordering::SeqCst);
    let mut decoder = FrameDecoder::new(MAX_MESSAGE);
    let mut pending = rest;
    let mut buf = [0u8; 8192];
    loop {
        let Ok(messages) = decoder.feed(&pending) else { return };
        for message in messages {
            let Message::Text(text) = message else { continue };
            let Ok(value) = serde_json::from_str::<Value>(&text) else { continue };
            shared.received.lock().unwrap_or_else(std::sync::PoisonError::into_inner).push(value.clone());
            if value["method"] == "initialize" {
                let hello = json!({ "userAgent": "fake", "codexHome": "C:/fake", "platformFamily": "windows" });
                peer.reply(&value, hello);
            } else {
                script(&value, &peer);
            }
        }
        match stream.read(&mut buf) {
            Ok(n) if n > 0 => pending = buf[..n].to_vec(),
            _ => return,
        }
    }
}
