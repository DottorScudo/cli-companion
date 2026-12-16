//! JSON-RPC sul WebSocket del server del tab. Un thread legge i messaggi e li
//! smista: le risposte a chi le aspetta (`Rpc::call`), il resto (notifiche e
//! richieste del server) sul canale `Incoming`, che consuma il thread della
//! sessione. Cosi' chi manda una richiesta puo' aspettare la risposta da
//! qualunque thread, compreso quello che consuma le notifiche, senza bloccare
//! la lettura.
//!
//! Il protocollo di Codex omette `"jsonrpc": "2.0"`: una riga JSON per
//! messaggio, con `id` per richieste e risposte, `method` per richieste e
//! notifiche. Un messaggio che non si capisce si ignora.

use super::ws::{self, Endpoint, Message, WsReader, WsWriter};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::fmt;
use std::fs::OpenOptions;
use std::io::Write;
use std::net::{Shutdown, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Cio' che il server manda senza che il client l'abbia chiesto.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Incoming {
    Notification {
        method: String,
        params: Value,
    },
    /// Una richiesta del server (un'approvazione): aspetta una risposta con lo stesso `id`.
    Request {
        id: Value,
        method: String,
        params: Value,
    },
    /// La connessione e' finita (con il motivo): non arriva altro.
    Closed(String),
}

/// Perche' una richiesta non ha avuto una risposta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RpcError {
    /// Il server ha risposto con un errore.
    Remote { code: i64, message: String },
    /// Nessuna risposta entro il tempo: la richiesta era partita.
    Timeout,
    /// La connessione e' finita.
    Closed(String),
}

impl fmt::Display for RpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Remote { message, .. } => f.write_str(message),
            Self::Timeout => f.write_str("il server non risponde"),
            Self::Closed(reason) => f.write_str(reason),
        }
    }
}

impl RpcError {
    /// L'errore del server contiene `needle` (nel messaggio).
    pub fn is_remote_with(&self, needle: &str) -> bool {
        matches!(self, Self::Remote { message, .. } if message.contains(needle))
    }
}

type Pending = HashMap<u64, Sender<Result<Value, RpcError>>>;

/// Cio' che il thread di lettura e i chiamanti condividono.
struct Shared {
    writer: Mutex<WsWriter>,
    /// Chiude la connessione da qualunque thread, senza prendere il lock di `writer`.
    killer: TcpStream,
    pending: Mutex<Pending>,
    /// Il motivo per cui la connessione e' finita, se e' finita. Si imposta
    /// solo col lock di `pending` in mano (vedi `fail_all`).
    closed: Mutex<Option<String>>,
}

impl Shared {
    /// La connessione e' finita: chi aspetta una risposta la riceve come errore.
    fn fail_all(&self, reason: &str) {
        let mut pending = lock(&self.pending);
        *lock(&self.closed) = Some(reason.to_string());
        for (_, waiter) in pending.drain() {
            let _ = waiter.send(Err(RpcError::Closed(reason.to_string())));
        }
    }

    /// Consegna la risposta con `id` a chi la aspetta.
    fn complete(&self, id: &Value, message: &mut Map<String, Value>) {
        let Some(waiter) = id.as_u64().and_then(|id| lock(&self.pending).remove(&id)) else { return };
        let outcome = match message.get("error") {
            Some(error) => Err(RpcError::Remote {
                code: error.get("code").and_then(Value::as_i64).unwrap_or_default(),
                message: error.get("message").and_then(Value::as_str).unwrap_or("errore del server").to_string(),
            }),
            None => Ok(message.remove("result").unwrap_or(Value::Null)),
        };
        let _ = waiter.send(outcome);
    }
}

/// Il client JSON-RPC di una connessione.
pub(super) struct Rpc {
    shared: Arc<Shared>,
    next_id: AtomicU64,
}

impl Rpc {
    /// Apre la connessione e avvia il thread di lettura. Non fa l'`initialize`.
    /// Con `record_to` ogni messaggio ricevuto si accoda (una riga) al file:
    /// serve a registrare i flussi veri per le fixture dei test.
    pub fn connect(endpoint: &Endpoint, record_to: Option<PathBuf>) -> Result<(Arc<Self>, Receiver<Incoming>), String> {
        let ws::Connection { reader, writer, killer } = ws::open(endpoint)?;
        let shared = Arc::new(Shared {
            writer: Mutex::new(writer),
            killer,
            pending: Mutex::new(HashMap::new()),
            closed: Mutex::new(None),
        });
        let (incoming, receiver) = channel();
        let for_reader = Arc::clone(&shared);
        std::thread::spawn(move || read_loop(reader, &for_reader, &incoming, record_to.as_deref()));
        Ok((Arc::new(Self { shared, next_id: AtomicU64::new(0) }), receiver))
    }

    /// Perche' la connessione e' finita, se e' finita.
    pub fn closed_reason(&self) -> Option<String> {
        lock(&self.shared.closed).clone()
    }

    /// Una richiesta con la sua risposta. `params` nullo = nessun parametro.
    pub fn call(&self, method: &str, params: Value, timeout: Duration) -> Result<Value, RpcError> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst) + 1;
        let (reply, answer) = channel();
        {
            let mut pending = lock(&self.shared.pending);
            if let Some(reason) = lock(&self.shared.closed).clone() {
                return Err(RpcError::Closed(reason));
            }
            pending.insert(id, reply);
        }
        let mut message = Map::new();
        message.insert("id".to_string(), json!(id));
        message.insert("method".to_string(), json!(method));
        if !params.is_null() {
            message.insert("params".to_string(), params);
        }
        if let Err(e) = self.write(&Value::Object(message)) {
            lock(&self.shared.pending).remove(&id);
            return Err(RpcError::Closed(e));
        }
        match answer.recv_timeout(timeout) {
            Ok(outcome) => outcome,
            Err(RecvTimeoutError::Timeout) => {
                lock(&self.shared.pending).remove(&id);
                Err(RpcError::Timeout)
            }
            Err(RecvTimeoutError::Disconnected) => {
                Err(RpcError::Closed(self.closed_reason().unwrap_or_else(|| "connessione chiusa".to_string())))
            }
        }
    }

    /// Una notifica del client (nessuna risposta).
    pub fn notify(&self, method: &str) -> Result<(), String> {
        self.write(&json!({ "method": method }))
    }

    /// La risposta a una richiesta del server.
    pub fn respond(&self, id: &Value, result: Value) -> Result<(), String> {
        self.write(&json!({ "id": id, "result": result }))
    }

    /// Chiude la connessione (idempotente): la lettura finisce e chi aspetta riceve un errore.
    pub fn close(&self) {
        let _ = self.shared.killer.shutdown(Shutdown::Both);
    }

    fn write(&self, message: &Value) -> Result<(), String> {
        lock(&self.shared.writer).send_text(&message.to_string())
    }
}

impl Drop for Rpc {
    fn drop(&mut self) {
        self.close();
    }
}

/// Il thread di lettura: smista i messaggi finche' la connessione dura.
fn read_loop(mut reader: WsReader, shared: &Shared, incoming: &Sender<Incoming>, record_to: Option<&Path>) {
    let reason = loop {
        match reader.read_message() {
            Ok(Message::Text(text)) => {
                record(record_to, &text);
                dispatch(&text, shared, incoming);
            }
            Ok(Message::Ping(payload)) => {
                let _ = lock(&shared.writer).send_pong(&payload);
            }
            Ok(Message::Pong) => {}
            Ok(Message::Close) => break "il server ha chiuso la connessione".to_string(),
            Err(e) => break e,
        }
    };
    shared.fail_all(&reason);
    let _ = incoming.send(Incoming::Closed(reason));
}

/// Un messaggio del server: risposta, richiesta o notifica.
fn dispatch(text: &str, shared: &Shared, incoming: &Sender<Incoming>) {
    let Ok(Value::Object(mut message)) = serde_json::from_str::<Value>(text) else { return };
    let method = message.get("method").and_then(Value::as_str).map(str::to_string);
    let id = message.get("id").filter(|id| !id.is_null()).cloned();
    match (method, id) {
        (Some(method), Some(id)) => {
            let params = message.remove("params").unwrap_or(Value::Null);
            let _ = incoming.send(Incoming::Request { id, method, params });
        }
        (Some(method), None) => {
            let params = message.remove("params").unwrap_or(Value::Null);
            let _ = incoming.send(Incoming::Notification { method, params });
        }
        (None, Some(id)) => shared.complete(&id, &mut message),
        (None, None) => {}
    }
}

/// Accoda il messaggio al file di registrazione, se e' stato chiesto.
fn record(path: Option<&Path>, text: &str) {
    let Some(path) = path else { return };
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{}", text.replace('\n', " "));
    }
}
