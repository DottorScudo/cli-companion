//! Contratto della chat: la sessione di un tab mostrata come conversazione.
//! L'adattatore traduce la sorgente dell'agente (hook, trascrizione, server
//! locale) in `ChatEvent`; il core li normalizza e li inoltra al frontend.

use super::{Effort, PermissionMode};
use crate::chat::{ChatCommand, ChatEvent, ChatFeatures, ChatItem, OutgoingMessage};
use crate::platform::Target;
use serde_json::Value;
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

/// Il terminale del tab, offerto dal core all'adattatore: l'adattatore decide
/// cosa scrivere, il core sa solo dove. Si puo' chiamare da qualunque thread.
pub trait TerminalInput: Send + Sync {
    /// Scrive `data` nel terminale come se l'utente lo digitasse.
    fn write(&self, data: &[u8]) -> Result<(), String>;

    /// Scrive `data` dopo `delay`, da un altro thread (es. l'Invio dopo un
    /// incolla). Non blocca; un errore di scrittura si logga.
    fn write_after(&self, delay: Duration, data: Vec<u8>);
}

/// Contesto del tab la cui sessione e' mostrata come chat.
#[derive(Clone)]
pub struct ChatContext {
    pub tab_id: String,
    pub target: Target,
    /// Transcript della sessione, come path visto dall'agente, se un hook del
    /// tab l'ha gia' indicato (`NotifyPayload::transcript_path`).
    pub transcript_path: Option<String>,
    /// Il terminale del tab.
    pub terminal: Arc<dyn TerminalInput>,
}

impl fmt::Debug for ChatContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ChatContext")
            .field("tab_id", &self.tab_id)
            .field("target", &self.target)
            .field("transcript_path", &self.transcript_path)
            .finish_non_exhaustive()
    }
}

/// Dove l'adattatore invia gli eventi. Si puo' chiamare da qualunque thread e
/// si puo' clonare.
#[derive(Clone)]
pub struct ChatSink(Arc<dyn Fn(ChatEvent) + Send + Sync>);

impl ChatSink {
    pub fn new(f: impl Fn(ChatEvent) + Send + Sync + 'static) -> Self {
        Self(Arc::new(f))
    }

    pub fn emit(&self, event: ChatEvent) {
        (self.0)(event);
    }
}

impl fmt::Debug for ChatSink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ChatSink")
    }
}

/// fase 4a: chat. Cosa una sessione aperta sa cambiare dal composer: `None` =
/// si cambia dalla chat; `Some(motivo)` = no, e il composer mostra il
/// controllo disattivato con il motivo (vuoto = il core scrive quello generico,
/// "<agente> sceglie ... all'avvio della sessione").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LiveControls {
    pub model: Option<&'static str>,
    pub effort: Option<&'static str>,
    pub mode: Option<&'static str>,
}

impl LiveControls {
    /// Niente si cambia a sessione aperta, con i motivi generici.
    pub const FIXED: Self = Self { model: Some(""), effort: Some(""), mode: Some("") };
}

/// Messaggio di una sessione che non sa applicare un controllo.
pub const CONTROL_UNSUPPORTED: &str = "L'agente non permette di cambiarlo dalla chat";

/// Apertura della chat di un tab.
pub trait ChatBridge: Sync {
    /// Cosa sa fare la chat di questo agente. Stabile e pura.
    fn features(&self) -> ChatFeatures;

    /// Lato `cli-companion --notify chat`: riduce lo stdin grezzo di un hook a
    /// un frame compatto da spedire all'app, con ogni campo gia' limitato
    /// (la riga sul canale ha un tetto). `None` = niente da spedire. Pura e
    /// tollerante: uno stdin malformato da' `None`, mai un errore.
    fn hook_frame(&self, raw: &str) -> Option<Value>;

    /// Apre la sorgente della chat di un tab: gli eventi vanno a `sink`.
    /// Puo' bloccare (processo, rete): il core la chiama fuori dal main thread.
    fn open(&self, ctx: ChatContext, sink: ChatSink) -> Result<Box<dyn ChatSession>, String>;

    /// fase 4a: chat. Cosa la sessione aperta sa cambiare dal composer (modello,
    /// ragionamento, modalita'). Di base nulla.
    fn live_controls(&self) -> LiveControls {
        LiveControls::FIXED
    }

    /// fase 4a: chat. La modalita' di permesso con cui partono i tab interattivi
    /// (non i worker, che hanno quella del workspace), se l'agente la fissa.
    fn interactive_mode(&self) -> Option<PermissionMode> {
        None
    }

    /// Il frame (prodotto da `hook_frame`) annuncia dove la chat del tab trova
    /// la sua sorgente, per esempio il canale che un plugin apre dentro
    /// l'agente. L'hub ricorda l'ultimo annuncio di ogni tab anche a chat
    /// chiusa e lo consegna a `ChatSession::on_frame` subito dopo `open`, prima
    /// di `snapshot`. Pura. Di base nessun frame e' un annuncio.
    fn is_announcement(&self, _frame: &Value) -> bool {
        false
    }
}

/// Una chat aperta. Chi la tiene e' l'hub, che chiama i metodi fuori dal main
/// thread e mai sotto un suo lock.
pub trait ChatSession: Send + Sync {
    /// Lo stato attuale della conversazione.
    fn snapshot(&self) -> Result<Vec<ChatItem>, String>;

    /// Esegue un comando dell'utente.
    fn send(&self, command: ChatCommand) -> Result<(), String>;

    /// fase 4a: chat. Un messaggio dell'utente con i suoi allegati, gia' nella
    /// cartella della sessione. Di base i percorsi (nella forma dell'ambiente
    /// dell'agente) vanno in fondo al testo e l'agente li legge con i suoi
    /// strumenti; un adattatore che passa le immagini all'agente in modo nativo
    /// la sostituisce.
    fn send_message(&self, message: OutgoingMessage) -> Result<(), String> {
        self.send(ChatCommand::Send { text: message.text_with_paths() })
    }

    /// fase 4a: chat. Cambia il modello della sessione (gia' validato con il
    /// `ModelCatalog` dell'agente). Solo se `live_controls().model` e' `None`.
    fn set_model(&self, _model: &str) -> Result<(), String> {
        Err(CONTROL_UNSUPPORTED.to_string())
    }

    /// fase 4a: chat. Cambia il ragionamento della sessione (uno dei livelli
    /// dell'agente). Solo se `live_controls().effort` e' `None`.
    fn set_effort(&self, _effort: Effort) -> Result<(), String> {
        Err(CONTROL_UNSUPPORTED.to_string())
    }

    /// fase 4a: chat. Cambia la modalita' di permesso della sessione. Solo se
    /// `live_controls().mode` e' `None`.
    fn set_mode(&self, _mode: PermissionMode) -> Result<(), String> {
        Err(CONTROL_UNSUPPORTED.to_string())
    }

    /// Un frame arrivato da un hook del tab (prodotto da `hook_frame`, gia'
    /// autenticato dal canale). Puo' arrivare da thread diversi e in ordine
    /// diverso da quello degli hook; non deve bloccare a lungo. Un frame
    /// incomprensibile si ignora.
    fn on_frame(&self, frame: &Value);

    /// Chiude la sorgente. Idempotente.
    fn close(&self);
}
