//! Lettore di Server-Sent Events: trasforma i byte del flusso in eventi. Logica
//! pura; i byte possono arrivare divisi in qualunque punto (anche dentro un
//! carattere UTF-8) e le righe finiscono con LF o CRLF.

/// Una riga senza fine oltre questo tetto si scarta: un flusso difettoso non
/// deve far crescere la memoria.
const MAX_LINE_BYTES: usize = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SseEvent {
    /// Il campo `event:`, se c'e'.
    pub name: Option<String>,
    /// I campi `data:` uniti da a capo.
    pub data: String,
}

#[derive(Debug, Default)]
pub(super) struct SseParser {
    /// Byte dell'ultima riga non ancora terminata.
    line: Vec<u8>,
    /// La riga in corso e' gia' oltre il tetto: si scarta fino al suo a capo.
    skipping: bool,
    name: Option<String>,
    data: Vec<String>,
}

impl SseParser {
    /// Aggiunge byte al flusso e restituisce gli eventi completati.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<SseEvent> {
        let mut events = Vec::new();
        for &byte in bytes {
            if byte == b'\n' {
                if !std::mem::take(&mut self.skipping) {
                    let line = String::from_utf8_lossy(&self.line).into_owned();
                    events.extend(self.handle_line(line.strip_suffix('\r').unwrap_or(&line)));
                }
                self.line.clear();
            } else if !self.skipping {
                if self.line.len() >= MAX_LINE_BYTES {
                    self.line.clear();
                    self.skipping = true;
                } else {
                    self.line.push(byte);
                }
            }
        }
        events
    }

    /// Una riga completa: la riga vuota chiude l'evento.
    fn handle_line(&mut self, line: &str) -> Option<SseEvent> {
        if line.is_empty() {
            let name = self.name.take();
            let data = std::mem::take(&mut self.data);
            return (!data.is_empty()).then(|| SseEvent { name, data: data.join("\n") });
        }
        // I commenti (`: ping`) tengono viva la connessione.
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = line.split_once(':').unwrap_or((line, ""));
        let value = value.strip_prefix(' ').unwrap_or(value);
        match field {
            "data" => self.data.push(value.to_string()),
            "event" => self.name = Some(value.to_string()),
            // `id` e `retry` non servono: la riconnessione riparte dalla storia.
            _ => {}
        }
        None
    }
}
