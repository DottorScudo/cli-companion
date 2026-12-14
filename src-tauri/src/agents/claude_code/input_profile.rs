//! Contratto `InputProfileSource` di Claude Code.

use super::ClaudeCode;
use crate::agents::{InputEvent, InputProfile, InputProfileSource, InputRule};
use crate::platform::TargetKind;

/// Regole per incollare un'immagine. Alt+V (xterm lo invia come ESC v) vale
/// su Windows nativo e su WSL ("Ctrl+V (Alt+V su Windows e WSL)"); altrove
/// Claude Code usa Ctrl+V, che e' gia' il comportamento di default del terminale.
/// Il target locale si chiama `Windows` anche su Linux/macOS: li' non va
/// dichiarata nessuna regola, altrimenti Alt+V non farebbe nulla.
fn image_paste_rules(local_is_windows: bool) -> Vec<InputRule> {
    let rule =
        |env_kind| InputRule { event: InputEvent::ImagePaste, env_kind: Some(env_kind), send: "\x1bv".to_string() };
    let mut rules = Vec::new();
    if local_is_windows {
        rules.push(rule(TargetKind::Windows));
    }
    rules.push(rule(TargetKind::Wsl));
    rules
}

impl InputProfileSource for ClaudeCode {
    fn input_profile(&self) -> InputProfile {
        InputProfile { rules: image_paste_rules(cfg!(windows)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(rules: &[InputRule]) -> Vec<TargetKind> {
        rules.iter().filter_map(|r| r.env_kind).collect()
    }

    #[test]
    fn windows_host_uses_alt_v_for_local_and_wsl() {
        assert_eq!(kinds(&image_paste_rules(true)), vec![TargetKind::Windows, TargetKind::Wsl]);
    }

    #[test]
    fn non_windows_host_keeps_alt_v_only_for_wsl() {
        let rules = image_paste_rules(false);
        assert_eq!(kinds(&rules), vec![TargetKind::Wsl]);
        assert!(rules.iter().all(|r| r.send == "\x1bv"));
    }
}
