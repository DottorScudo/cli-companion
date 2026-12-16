//! La chat di un tab di OpenCode: un client del server del tab, alla pari del
//! TUI nel terminale. Un thread legge il flusso di eventi (`GET /api/event`),
//! li mappa in elementi (`Conversation`) e li invia all'hub; i comandi
//! (messaggio, interruzione, permesso) sono richieste HTTP. Se il flusso cade
//! si riconnette, rilegge la storia e rimanda lo `Snapshot`.

use super::api::Api;
use super::history::items_from_messages;
use super::http::{EventStream, StreamRead};
use super::mapping::{Conversation, PERMISSION_PREFIX};
use super::server::TabServer;
use super::sse::{SseEvent, SseParser};
use super::wire::parse_event;
use crate::agents::{ChatSession, ChatSink};
use crate::chat::{ChatCommand, ChatEvent, ChatItem};
use serde_json::Value;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Se e' impostata, ogni evento del server si accoda (una riga JSON) al file
/// indicato: serve a registrare i flussi veri per le fixture dei test.
const SSE_LOG_ENV: &str = "CLI_COMPANION_OPENCODE_SSE_LOG";
/// Attesa della prima lettura (connessione e storia) prima di dire che la chat non parte.
const FIRST_SYNC_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_MIN: Duration = Duration::from_millis(500);
const RETRY_MAX: Duration = Duration::from_secs(5);
/// Granularita' con cui l'attesa fra due tentativi controlla la chiusura.
const PAUSE_STEP: Duration = Duration::from_millis(100);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

pub(super) struct OpenCodeChat {
    api: Api,
    session: String,
    state: Arc<Mutex<Conversation>>,
    sink: ChatSink,
    closed: Arc<AtomicBool>,
    /// L'esito della prima lettura, finche' `snapshot` non l'ha atteso.
    first: Mutex<Option<Receiver<Result<(), String>>>>,
}

impl OpenCodeChat {
    /// Avvia il thread che segue la sessione `session` del server.
    pub fn start(server: Arc<TabServer>, session: String, sink: ChatSink) -> Self {
        let api = server.api().clone();
        let state = Arc::new(Mutex::new(Conversation::new(&session)));
        let closed = Arc::new(AtomicBool::new(false));
        let (done, first) = channel();
        let worker = Worker {
            api: api.clone(),
            server,
            session: session.clone(),
            state: Arc::clone(&state),
            sink: sink.clone(),
            closed: Arc::clone(&closed),
            record_to: std::env::var_os(SSE_LOG_ENV).map(PathBuf::from),
        };
        std::thread::spawn(move || worker.run(&done));
        Self { api, session, state, sink, closed, first: Mutex::new(Some(first)) }
    }

    /// Gli eventi si inviano col lock della conversazione in mano: e' cio' che ne mantiene l'ordine.
    fn emit_all(&self, events: Vec<ChatEvent>) {
        events.into_iter().for_each(|event| self.sink.emit(event));
    }

    fn send_text(&self, text: &str) -> Result<(), String> {
        // Il messaggio compare subito; l'evento del server lo sostituira'.
        let local = {
            let mut conversation = lock(&self.state);
            let (id, events) = conversation.sent_from_chat(text);
            self.emit_all(events);
            id
        };
        let sent = self.api.prompt(&self.session, text);
        if sent.is_err() {
            let mut conversation = lock(&self.state);
            let events = conversation.unsent(&local);
            self.emit_all(events);
        }
        sent
    }
}

impl ChatSession for OpenCodeChat {
    fn snapshot(&self) -> Result<Vec<ChatItem>, String> {
        let first = lock(&self.first).take();
        if let Some(first) = first {
            match first.recv_timeout(FIRST_SYNC_TIMEOUT) {
                Ok(Ok(())) => {}
                Ok(Err(e)) => return Err(e),
                Err(_) => return Err("il server non risponde".to_string()),
            }
        }
        Ok(lock(&self.state).items())
    }

    fn send(&self, command: ChatCommand) -> Result<(), String> {
        match command {
            ChatCommand::Send { text } => self.send_text(&text),
            ChatCommand::Interrupt => self.api.interrupt(&self.session),
            ChatCommand::ReplyPermission { id, decision } => {
                let request = id
                    .strip_prefix(PERMISSION_PREFIX)
                    .ok_or_else(|| "Questa richiesta di permesso non si puo' rispondere dalla chat".to_string())?;
                self.api.reply_permission(&self.session, request, decision)
            }
        }
    }

    /// OpenCode non manda frame dagli hook: la sorgente e' il server.
    fn on_frame(&self, _frame: &Value) {}

    /// Ferma la lettura; il server resta (e' del terminale, non della chat).
    fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

impl Drop for OpenCodeChat {
    fn drop(&mut self) {
        self.closed.store(true, Ordering::SeqCst);
    }
}

/// Cosa e' successo alla lettura del flusso.
#[derive(Debug, PartialEq, Eq)]
enum Pumped {
    Closed,
    Lost,
}

/// Il thread di lettura.
struct Worker {
    api: Api,
    server: Arc<TabServer>,
    session: String,
    state: Arc<Mutex<Conversation>>,
    sink: ChatSink,
    closed: Arc<AtomicBool>,
    record_to: Option<PathBuf>,
}

impl Worker {
    fn is_closed(&self) -> bool {
        self.closed.load(Ordering::SeqCst)
    }

    /// Connette, legge e riconnette finche' la chat non si chiude o il server
    /// non finisce. L'esito del primo collegamento va a `snapshot`.
    fn run(self, done: &Sender<Result<(), String>>) {
        let mut first = true;
        let mut delay = RETRY_MIN;
        while !self.is_closed() {
            match self.connect(first) {
                Ok(stream) => {
                    if std::mem::take(&mut first) {
                        let _ = done.send(Ok(()));
                    }
                    delay = RETRY_MIN;
                    if self.pump(stream) == Pumped::Closed {
                        return;
                    }
                }
                Err(e) if first => {
                    let _ = done.send(Err(e));
                    return;
                }
                Err(_) => {}
            }
            if let Some(reason) = self.server.exit_reason() {
                self.sink.emit(ChatEvent::Closed { reason: Some(reason) });
                return;
            }
            self.pause(delay);
            delay = (delay * 2).min(RETRY_MAX);
        }
    }

    /// Si abbona agli eventi, poi legge la storia: cio' che accade nel mezzo
    /// resta nel flusso e viene applicato dopo. Dopo la prima volta la storia
    /// rimpiazza quanto l'hub ha, per recuperare gli eventi persi.
    fn connect(&self, first: bool) -> Result<EventStream, String> {
        let stream = self.api.open_events()?;
        let items = items_from_messages(&self.api.messages(&self.session)?);
        let mut conversation = lock(&self.state);
        conversation.reset(items);
        if !first {
            self.sink.emit(ChatEvent::Snapshot { items: conversation.items() });
        }
        Ok(stream)
    }

    fn pump(&self, mut stream: EventStream) -> Pumped {
        let mut parser = SseParser::default();
        let mut chunk = Vec::new();
        loop {
            if self.is_closed() {
                return Pumped::Closed;
            }
            chunk.clear();
            match stream.read(&mut chunk) {
                Ok(StreamRead::Data) => parser.feed(&chunk).iter().for_each(|event| self.handle(event)),
                Ok(StreamRead::Idle) => {}
                Ok(StreamRead::End) | Err(_) => return Pumped::Lost,
            }
        }
    }

    fn handle(&self, sse: &SseEvent) {
        self.record(sse);
        let Some(event) = parse_event(sse) else { return };
        let mut conversation = lock(&self.state);
        for out in conversation.apply(&event) {
            self.sink.emit(out);
        }
    }

    /// Accoda l'evento al file di registrazione, se e' stato chiesto (`SSE_LOG_ENV`).
    fn record(&self, sse: &SseEvent) {
        let Some(path) = &self.record_to else { return };
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(file, "{}", sse.data.replace('\n', " "));
        }
    }

    /// Attende `delay`, uscendo appena la chat si chiude.
    fn pause(&self, delay: Duration) {
        let until = Instant::now() + delay;
        while !self.is_closed() && Instant::now() < until {
            std::thread::sleep(PAUSE_STEP);
        }
    }
}
