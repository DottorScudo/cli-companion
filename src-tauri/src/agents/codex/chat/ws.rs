//! Client WebSocket minimo (RFC 6455) verso il server locale del tab
//! (`127.0.0.1`, solo `std`). Nel grafo delle dipendenze non c'e' nessun client
//! WebSocket e il server di Codex parla un sottoinsieme semplice del
//! protocollo: handshake con `Authorization: Bearer`, messaggi di testo,
//! ping/pong, chiusura, nessuna estensione (niente compressione), frame del
//! server non mascherati. Scritto a mano e provato (`tests/ws.rs`) invece di
//! aggiungere `tungstenite` e il suo albero di dipendenze (`sha1`, `rand`,
//! `bytes`...) per poche funzioni: nessuna dipendenza nuova, `Cargo.lock` invariato.
//!
//! Il token vive solo in `Endpoint` (intestazione `Authorization`): non
//! compare in `Debug`, nei log ne' negli errori.

use super::sha1::sha1;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use std::collections::VecDeque;
use std::fmt;
use std::io::{ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpStream};
use std::time::{Duration, Instant};

/// GUID dell'handshake (RFC 6455, 1.3).
const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);
/// Attesa della risposta all'handshake.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);
/// Attesa massima della scrittura di un frame.
const WRITE_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_HEAD: usize = 16 * 1024;
/// Messaggio massimo (la storia di una conversazione lunga e' grande).
pub(super) const MAX_MESSAGE: usize = 32 * 1024 * 1024;
const TOO_BIG: &str = "messaggio del server troppo grande";

/// Il server non accetta il token: ritentare non serve.
const REFUSED: &str = "il server ha rifiutato il token della sessione";

/// Il motivo e' il rifiuto del token (`open`): permanente, non si ritenta.
pub(super) fn is_refused(reason: &str) -> bool {
    reason == REFUSED
}

/// Il motivo di chiusura e' un messaggio piu' grande del limite (`MAX_MESSAGE`).
pub(super) fn is_too_big(reason: &str) -> bool {
    reason == TOO_BIG
}

const OP_CONTINUATION: u8 = 0x0;
const OP_TEXT: u8 = 0x1;
const OP_BINARY: u8 = 0x2;
const OP_CLOSE: u8 = 0x8;
const OP_PING: u8 = 0x9;
const OP_PONG: u8 = 0xA;

fn io_error(e: std::io::Error) -> String {
    e.to_string()
}

/// Dove e come parlare col server di un tab.
#[derive(Clone)]
pub(super) struct Endpoint {
    port: u16,
    /// Il token del tab: viaggia solo nell'intestazione `Authorization`.
    token: String,
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Endpoint").field("port", &self.port).finish_non_exhaustive()
    }
}

impl Endpoint {
    pub fn new(port: u16, token: &str) -> Self {
        Self { port, token: token.to_string() }
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// Indirizzo da dare al TUI (`--remote`).
    pub fn url(&self) -> String {
        format!("ws://127.0.0.1:{}", self.port)
    }
}

/// Un messaggio ricevuto. I messaggi binari non servono e si scartano.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Message {
    Text(String),
    Ping(Vec<u8>),
    Pong,
    Close,
}

/// Un messaggio in via di ricomposizione (frame frammentati).
struct Partial {
    text: bool,
    data: Vec<u8>,
}

/// L'intestazione di un frame.
struct Head {
    fin: bool,
    opcode: u8,
    len: usize,
    mask: Option<[u8; 4]>,
    /// Byte dell'intestazione (fino al payload escluso).
    size: usize,
}

/// L'intestazione in testa a `buf`; `None` finche' non e' arrivata per intero.
/// Una lunghezza oltre `max` e' un errore subito, senza attendere i dati.
fn parse_head(buf: &[u8], max: usize) -> Result<Option<Head>, String> {
    if buf.len() < 2 {
        return Ok(None);
    }
    let (first, second) = (buf[0], buf[1]);
    if first & 0x70 != 0 {
        return Err("frame con bit riservati: nessuna estensione e' stata negoziata".to_string());
    }
    let mut size = 2;
    let declared = match second & 0x7F {
        126 => {
            if buf.len() < 4 {
                return Ok(None);
            }
            size = 4;
            u64::from(u16::from_be_bytes([buf[2], buf[3]]))
        }
        127 => {
            if buf.len() < 10 {
                return Ok(None);
            }
            size = 10;
            u64::from_be_bytes([buf[2], buf[3], buf[4], buf[5], buf[6], buf[7], buf[8], buf[9]])
        }
        short => u64::from(short),
    };
    let len = usize::try_from(declared).ok().filter(|len| *len <= max).ok_or_else(|| TOO_BIG.to_string())?;
    let mask = if second & 0x80 != 0 {
        if buf.len() < size + 4 {
            return Ok(None);
        }
        let mask = [buf[size], buf[size + 1], buf[size + 2], buf[size + 3]];
        size += 4;
        Some(mask)
    } else {
        None
    };
    Ok(Some(Head { fin: first & 0x80 != 0, opcode: first & 0x0F, len, mask, size }))
}

fn unmask(payload: &mut [u8], mask: [u8; 4]) {
    for (at, byte) in payload.iter_mut().enumerate() {
        *byte ^= mask[at % 4];
    }
}

/// Un messaggio completo: solo il testo interessa.
fn finish(partial: Partial) -> Result<Option<Message>, String> {
    if !partial.text {
        return Ok(None);
    }
    String::from_utf8(partial.data)
        .map(|text| Some(Message::Text(text)))
        .map_err(|_| "messaggio di testo non UTF-8".to_string())
}

/// Ricompone i messaggi dai byte del flusso. Logica pura: i byte possono
/// arrivare divisi in qualunque punto. I frame del server non sono mascherati,
/// ma se lo sono si smascherano (tolleranza).
pub(super) struct FrameDecoder {
    buf: Vec<u8>,
    partial: Option<Partial>,
    max: usize,
}

impl FrameDecoder {
    pub fn new(max_message: usize) -> Self {
        Self { buf: Vec::new(), partial: None, max: max_message }
    }

    /// Aggiunge byte al flusso e restituisce i messaggi completati. Un errore
    /// chiude la connessione: il flusso non e' piu' affidabile.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Message>, String> {
        self.buf.extend_from_slice(bytes);
        let mut out = Vec::new();
        while let Some(head) = parse_head(&self.buf, self.max)? {
            let total = head.size + head.len;
            if self.buf.len() < total {
                break;
            }
            let mut payload = self.buf[head.size..total].to_vec();
            self.buf.drain(..total);
            if let Some(mask) = head.mask {
                unmask(&mut payload, mask);
            }
            if let Some(message) = self.accept(&head, payload)? {
                out.push(message);
            }
        }
        Ok(out)
    }

    fn accept(&mut self, head: &Head, payload: Vec<u8>) -> Result<Option<Message>, String> {
        match head.opcode {
            OP_CONTINUATION => {
                let Some(partial) = self.partial.as_mut() else {
                    return Err("frame di continuazione senza un messaggio in corso".to_string());
                };
                if partial.data.len() + payload.len() > self.max {
                    return Err(TOO_BIG.to_string());
                }
                partial.data.extend_from_slice(&payload);
                if !head.fin {
                    return Ok(None);
                }
                let done = Partial { text: partial.text, data: std::mem::take(&mut partial.data) };
                self.partial = None;
                finish(done)
            }
            OP_TEXT | OP_BINARY => {
                if self.partial.is_some() {
                    return Err("nuovo messaggio prima della fine del precedente".to_string());
                }
                let partial = Partial { text: head.opcode == OP_TEXT, data: payload };
                if head.fin {
                    finish(partial)
                } else {
                    self.partial = Some(partial);
                    Ok(None)
                }
            }
            OP_CLOSE | OP_PING | OP_PONG => {
                if !head.fin || head.len > 125 {
                    return Err("frame di controllo non valido".to_string());
                }
                Ok(Some(match head.opcode {
                    OP_CLOSE => Message::Close,
                    OP_PING => Message::Ping(payload),
                    _ => Message::Pong,
                }))
            }
            other => Err(format!("opcode sconosciuto: {other}")),
        }
    }
}

/// Un frame del client: sempre intero (FIN) e mascherato con `mask` (RFC 6455, 5.3).
pub(super) fn encode_frame(opcode: u8, payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(payload.len() + 14);
    frame.push(0x80 | opcode);
    match payload.len() {
        len if len < 126 => frame.push(0x80 | len as u8),
        len if len <= usize::from(u16::MAX) => {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(len as u16).to_be_bytes());
        }
        len => {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(len as u64).to_be_bytes());
        }
    }
    frame.extend_from_slice(&mask);
    frame.extend(payload.iter().enumerate().map(|(at, byte)| byte ^ mask[at % 4]));
    frame
}

/// La chiave che il server deve restituire per una `Sec-WebSocket-Key`.
pub(super) fn accept_key(key: &str) -> String {
    STANDARD.encode(sha1(format!("{key}{GUID}").as_bytes()))
}

/// La richiesta di apertura. Contiene il token: mai nei log.
fn request_head(port: u16, token: &str, key: &str) -> String {
    [
        "GET / HTTP/1.1".to_string(),
        format!("Host: 127.0.0.1:{port}"),
        "Upgrade: websocket".to_string(),
        "Connection: Upgrade".to_string(),
        format!("Sec-WebSocket-Key: {key}"),
        "Sec-WebSocket-Version: 13".to_string(),
        format!("Authorization: Bearer {token}"),
        String::new(),
        String::new(),
    ]
    .join("\r\n")
}

/// La risposta all'handshake (intestazione, senza la riga vuota finale): deve
/// essere `101` con la chiave di accettazione giusta.
pub(super) fn check_response(head: &str, key: &str) -> Result<(), String> {
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse().ok())
        .ok_or_else(|| "risposta del server non valida".to_string())?;
    if status == 401 || status == 403 {
        return Err(REFUSED.to_string());
    }
    if status != 101 {
        return Err(format!("il server ha risposto {status} invece di aprire la connessione"));
    }
    let accept = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim().eq_ignore_ascii_case("sec-websocket-accept").then(|| value.trim().to_string())
    });
    if accept.as_deref() != Some(accept_key(key).as_str()) {
        return Err("risposta del server non valida (chiave di accettazione)".to_string());
    }
    Ok(())
}

fn new_key() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|e| format!("generatore casuale non disponibile: {e}"))?;
    Ok(STANDARD.encode(bytes))
}

/// Legge l'intestazione della risposta; restituisce il testo (senza la riga
/// vuota) e i byte dello stream gia' arrivati dopo di essa.
fn read_head(stream: &mut TcpStream) -> Result<(String, Vec<u8>), String> {
    let deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    let mut raw = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        if let Some(end) = raw.windows(4).position(|window| window == b"\r\n\r\n") {
            let head = String::from_utf8_lossy(&raw[..end]).into_owned();
            return Ok((head, raw[end + 4..].to_vec()));
        }
        if raw.len() > MAX_HEAD {
            return Err("intestazione del server troppo lunga".to_string());
        }
        let left = deadline
            .checked_duration_since(Instant::now())
            .filter(|left| !left.is_zero())
            .ok_or_else(|| "il server non risponde".to_string())?;
        stream.set_read_timeout(Some(left)).map_err(io_error)?;
        match stream.read(&mut buf) {
            Ok(0) => return Err("il server ha chiuso la connessione".to_string()),
            Ok(n) => raw.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {
                return Err("il server non risponde".to_string());
            }
            Err(e) => return Err(io_error(e)),
        }
    }
}

/// La metà di lettura della connessione.
pub(super) struct WsReader {
    stream: TcpStream,
    decoder: FrameDecoder,
    ready: VecDeque<Message>,
}

impl WsReader {
    /// Il prossimo messaggio; blocca. `Err` quando la connessione finisce o il
    /// flusso non e' valido.
    pub fn read_message(&mut self) -> Result<Message, String> {
        let mut buf = [0u8; 16 * 1024];
        loop {
            if let Some(message) = self.ready.pop_front() {
                return Ok(message);
            }
            match self.stream.read(&mut buf) {
                Ok(0) => return Err("il server ha chiuso la connessione".to_string()),
                Ok(n) => self.ready.extend(self.decoder.feed(&buf[..n])?),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(format!("connessione interrotta: {e}")),
            }
        }
    }
}

/// La metà di scrittura della connessione (da proteggere con un lock).
pub(super) struct WsWriter {
    stream: TcpStream,
}

impl WsWriter {
    pub fn send_text(&mut self, text: &str) -> Result<(), String> {
        self.send(OP_TEXT, text.as_bytes())
    }

    pub fn send_pong(&mut self, payload: &[u8]) -> Result<(), String> {
        self.send(OP_PONG, payload)
    }

    fn send(&mut self, opcode: u8, payload: &[u8]) -> Result<(), String> {
        let mut mask = [0u8; 4];
        getrandom::fill(&mut mask).map_err(|e| format!("generatore casuale non disponibile: {e}"))?;
        let written = self.stream.write_all(&encode_frame(opcode, payload, mask));
        if let Err(e) = written {
            // Un frame scritto a meta' (timeout o errore) lascia il flusso fuori sincrono:
            // il server leggerebbe i byte seguenti come l'inizio di un altro frame.
            // Si chiude la connessione (anche la lettura finisce) e si riconnette.
            let _ = self.stream.shutdown(Shutdown::Both);
            return Err(io_error(e));
        }
        Ok(())
    }
}

/// Una connessione aperta: le due metà e un manico per chiuderla da un altro thread.
pub(super) struct Connection {
    pub reader: WsReader,
    pub writer: WsWriter,
    /// `shutdown` su questo stream fa fallire la lettura e la scrittura delle altre metà.
    pub killer: TcpStream,
}

/// Apre la connessione: TCP su `127.0.0.1`, handshake con il token, verifica
/// della risposta.
pub(super) fn open(endpoint: &Endpoint) -> Result<Connection, String> {
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, endpoint.port));
    let mut stream = TcpStream::connect_timeout(&addr, CONNECT_TIMEOUT)
        .map_err(|e| format!("connessione al server non riuscita: {e}"))?;
    // Un errore qui toglie solo l'ottimizzazione della latenza.
    let _ = stream.set_nodelay(true);
    stream.set_write_timeout(Some(WRITE_TIMEOUT)).map_err(io_error)?;
    let key = new_key()?;
    stream.write_all(request_head(endpoint.port, &endpoint.token, &key).as_bytes()).map_err(io_error)?;
    let (head, rest) = read_head(&mut stream)?;
    check_response(&head, &key)?;
    // Dopo l'handshake si legge senza scadenza: si esce con `shutdown`.
    stream.set_read_timeout(None).map_err(io_error)?;
    let writer = stream.try_clone().map_err(io_error)?;
    let killer = stream.try_clone().map_err(io_error)?;
    let mut decoder = FrameDecoder::new(MAX_MESSAGE);
    let ready = decoder.feed(&rest)?.into();
    Ok(Connection { reader: WsReader { stream, decoder, ready }, writer: WsWriter { stream: writer }, killer })
}
