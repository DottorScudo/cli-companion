//! I frame che l'estensione manda alla chat (una riga JSON ciascuno), gia'
//! ridotti e limitati dall'estensione: versioni compatte degli eventi di Pi
//! (`message_*`, `tool_execution_*`, `agent_settled`...). Lettura tollerante:
//! campi sconosciuti ignorati, un frame che non si legge si scarta.

use serde::Deserialize;
use serde_json::Value;

/// Token di un messaggio dell'assistente.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub(super) struct Usage {
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub output: u64,
}

/// Tipo di un blocco che cresce a flusso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum BlockKind {
    Text,
    Thinking,
}

/// Un blocco di un messaggio dell'assistente.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub(super) enum Block {
    Text {
        #[serde(default)]
        text: String,
    },
    Thinking {
        #[serde(default)]
        text: String,
    },
    /// Chiamata a uno strumento (`toolCall`).
    Tool {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        args: Value,
    },
    #[serde(other)]
    Other,
}

/// Un messaggio della sessione (`AgentMessage` ridotto), per ruolo.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "role", rename_all = "camelCase")]
pub(super) enum Msg {
    User {
        ts: u64,
        #[serde(default)]
        text: String,
        /// `chat` o `automation` se l'ha inviato l'estensione; altrimenti il terminale.
        #[serde(default)]
        origin: Option<String>,
    },
    Assistant {
        ts: u64,
        #[serde(default)]
        blocks: Vec<Block>,
        /// `stopReason`: `stop`, `length`, `toolUse`, `error`, `aborted`...
        #[serde(default)]
        stop: Option<String>,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        usage: Option<Usage>,
    },
    ToolResult {
        ts: u64,
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        error: bool,
        /// Diff unificato dei dettagli del risultato (strumento `edit`).
        #[serde(default)]
        patch: Option<String>,
    },
    /// Comando `!` dell'utente nel TUI.
    BashExecution {
        ts: u64,
        #[serde(default)]
        command: String,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        exit: Option<i64>,
        #[serde(default)]
        cancelled: bool,
    },
    /// Messaggio di un'estensione mostrato nel TUI.
    Custom {
        ts: u64,
        #[serde(default)]
        text: String,
    },
    /// Riassunto del contesto (compattazione o ramo abbandonato), solo nella storia.
    Summary {
        ts: u64,
        #[serde(default)]
        text: String,
    },
    #[serde(other)]
    Other,
}

/// Un frame dell'estensione.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub(super) enum PiFrame {
    /// Inizio della storia (dopo ogni collegamento o cambio di sessione).
    HistBegin,
    /// Un messaggio della storia.
    Hist {
        m: Msg,
    },
    /// Fine della storia; `busy` = Pi sta lavorando.
    HistEnd {
        #[serde(default)]
        busy: bool,
    },
    /// `message_start` (per l'assistente: il messaggio parziale, alla ripresa).
    MsgStart {
        m: Msg,
    },
    /// Testo da aggiungere al blocco `i` del messaggio dell'assistente `ts`.
    Delta {
        ts: u64,
        i: u32,
        k: BlockKind,
        d: String,
    },
    /// `message_end`: il messaggio definitivo.
    MsgEnd {
        m: Msg,
    },
    ToolStart {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        args: Value,
    },
    ToolUpdate {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        output: Option<String>,
    },
    ToolEnd {
        id: String,
        #[serde(default)]
        name: String,
        #[serde(default)]
        output: Option<String>,
        #[serde(default)]
        error: bool,
        #[serde(default)]
        patch: Option<String>,
    },
    /// `agent_settled`: Pi non continua piu' da solo.
    Settled {
        #[serde(default)]
        aborted: bool,
    },
    /// `session_compact` / `session_compact_failed`.
    Compaction {
        #[serde(default)]
        ok: bool,
        #[serde(default)]
        reason: Option<String>,
        #[serde(default)]
        error: Option<String>,
        #[serde(default)]
        aborted: bool,
    },
    /// Un dialogo di un'estensione aspetta l'utente nel terminale.
    Prompt {
        #[serde(default)]
        title: Option<String>,
    },
    PromptEnd,
    /// Errore dell'estensione (es. un messaggio della chat non consegnato).
    Error {
        text: String,
    },
}

impl PiFrame {
    /// Il frame di una riga, se si legge.
    pub fn parse(line: &str) -> Option<Self> {
        serde_json::from_str(line).ok()
    }
}
