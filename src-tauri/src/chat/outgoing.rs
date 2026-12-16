//! fase 4a: chat. Un messaggio dell'utente con i suoi allegati, come arriva
//! alla sessione dell'agente (`ChatSession::send_message`). Di base i percorsi
//! vanno in fondo al testo, sotto `ATTACHMENTS_HEADER`: una riga per file con
//! il percorso come lo vede l'agente, il nome, il tipo e la dimensione
//! (`attachments::listing`). L'intestazione e' anche il segno con cui il
//! frontend riconosce gli allegati nel messaggio e li mostra sopra il fumetto
//! (`src/lib/chatAttachments.ts`, stessa costante). In inglese: la legge il
//! modello. Puro.

use std::path::PathBuf;

/// Intestazione dell'elenco degli allegati nel testo del messaggio.
pub const ATTACHMENTS_HEADER: &str = "[Attached files: open them with your file tools; images can be viewed directly]";

/// Un allegato gia' nella cartella della sessione. Nome, tipo e file sull'host
/// servono agli adattatori che passano le immagini all'agente in modo nativo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutgoingAttachment {
    pub name: String,
    pub mime: String,
    /// Il file sull'host.
    pub host_path: PathBuf,
    /// La riga per il modello: percorso nell'ambiente dell'agente, nome, tipo e dimensione.
    pub line: String,
}

/// Il messaggio scritto nel composer e i suoi allegati.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutgoingMessage {
    pub text: String,
    pub attachments: Vec<OutgoingAttachment>,
}

impl OutgoingMessage {
    /// Un messaggio senza allegati.
    pub fn text(text: &str) -> Self {
        Self { text: text.to_string(), attachments: Vec::new() }
    }

    /// Il testo per un agente che legge gli allegati dal disco.
    pub fn text_with_paths(&self) -> String {
        let lines: Vec<&str> = self.attachments.iter().map(|a| a.line.as_str()).collect();
        compose(&self.text, &lines)
    }
}

/// Il testo con l'elenco degli allegati in fondo. Ogni riga finisce con la
/// parentesi del tipo e della dimensione, mai con l'estensione del file: un
/// terminale che trasforma in immagine un percorso incollato non la tocca.
pub fn compose(text: &str, lines: &[&str]) -> String {
    let text = text.trim_end();
    if lines.is_empty() {
        return text.to_string();
    }
    let list: Vec<String> = lines.iter().map(|line| format!("- {line}")).collect();
    let block = format!("{ATTACHMENTS_HEADER}\n{}", list.join("\n"));
    if text.trim().is_empty() {
        block
    } else {
        format!("{text}\n\n{block}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attachment(name: &str, mime: &str) -> OutgoingAttachment {
        OutgoingAttachment {
            name: name.to_string(),
            mime: mime.to_string(),
            host_path: PathBuf::from(name),
            line: format!("/tmp/{name} — {name} ({mime}, 3 bytes)"),
        }
    }

    #[test]
    fn without_attachments_the_text_is_unchanged() {
        assert_eq!(compose("ciao  \n", &[]), "ciao");
        assert_eq!(OutgoingMessage::text("ciao").text_with_paths(), "ciao");
    }

    #[test]
    fn attachments_follow_the_text_under_the_header() {
        let message = OutgoingMessage {
            text: "Guarda lo screenshot".to_string(),
            attachments: vec![attachment("shot.png", "image/png"), attachment("log.txt", "text/plain")],
        };
        assert_eq!(
            message.text_with_paths(),
            format!(
                "Guarda lo screenshot\n\n{ATTACHMENTS_HEADER}\n- /tmp/shot.png — shot.png (image/png, 3 bytes)\n\
                 - /tmp/log.txt — log.txt (text/plain, 3 bytes)"
            )
        );
    }

    #[test]
    fn a_message_with_only_attachments_is_just_the_list() {
        let attachments = vec![attachment("a.pdf", "application/pdf")];
        let message = OutgoingMessage { text: "  ".to_string(), attachments };
        let expected = format!("{ATTACHMENTS_HEADER}\n- /tmp/a.pdf — a.pdf (application/pdf, 3 bytes)");
        assert_eq!(message.text_with_paths(), expected);
    }

    #[test]
    fn lines_never_end_with_the_file_extension() {
        let text = OutgoingMessage { text: "x".to_string(), attachments: vec![attachment("a.png", "image/png")] }
            .text_with_paths();
        assert!(text.lines().all(|line| !line.ends_with(".png")), "{text}");
    }
}
