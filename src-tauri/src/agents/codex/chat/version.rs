//! Versione di Codex per la chat. `app-server` si dichiara `[experimental]` e
//! il suo protocollo cambia fra una versione minore e l'altra (siamo alla 0.x):
//! la chat si apre solo con le minor di cui il protocollo e' stato provato.
//! Con un'altra il tab funziona come sempre, solo con il terminale, e dice perche'.

use crate::agents::AgentIntegration;
use crate::platform::Target;
use crate::ttl_cache::TtlCache;
use std::sync::OnceLock;
use std::time::Duration;

/// Le versioni (maggiore, minore) provate: l'elenco cresce quando si prova una nuova minor.
const SUPPORTED: [(u32, u32); 1] = [(0, 178)];
/// Per quanto si ricorda la versione rilevata (`codex --version` e' lento).
const VERSION_TTL: Duration = Duration::from_secs(60);

/// (maggiore, minore) di `0.178.0`, anche con un suffisso (`0.178.0-alpha.3`).
fn parse(version: &str) -> Option<(u32, u32)> {
    let numbers = version.split(['-', '+']).next()?;
    let mut parts = numbers.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// `true` se la versione rilevata e' una delle provate.
pub(super) fn is_supported(version: Option<&str>) -> bool {
    version.and_then(parse).is_some_and(|found| SUPPORTED.contains(&found))
}

/// Il motivo per cui la versione non va bene; `None` se e' supportata.
pub(super) fn error_for(version: Option<&str>) -> Option<String> {
    if is_supported(version) {
        return None;
    }
    let supported: Vec<String> = SUPPORTED.iter().map(|(major, minor)| format!("{major}.{minor}.x")).collect();
    Some(format!(
        "La chat funziona solo con Codex {} (versione trovata: {})",
        supported.join(", "),
        version.unwrap_or("sconosciuta")
    ))
}

/// La versione di Codex installata (in memoria per un minuto). Nei test `None`:
/// il server e' finto e la versione del PC non conta.
pub(super) fn detected() -> Option<String> {
    if cfg!(test) {
        return None;
    }
    static CACHE: OnceLock<TtlCache<(), Option<String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| TtlCache::new(VERSION_TTL));
    cache.get(&()).unwrap_or_else(|| {
        let found = super::super::Codex.detect(&Target::Windows).version;
        cache.put((), found.clone());
        found
    })
}

/// La versione installata e' supportata?
pub(super) fn check() -> Result<(), String> {
    // Nei test il server e' finto (`error_for` ha i suoi test).
    if cfg!(test) {
        return Ok(());
    }
    error_for(detected().as_deref()).map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_tested_minor_is_supported() {
        for good in ["0.178.0", "0.178.12", "0.178.0-alpha.3"] {
            assert!(is_supported(Some(good)), "{good}");
        }
        // Bastano le due componenti.
        assert!(is_supported(Some("0.178")));
        for bad in ["0.177.9", "0.179.0", "1.178.0", "0", "x.y.z", ""] {
            assert!(!is_supported(Some(bad)), "{bad}");
        }
        assert!(!is_supported(None));
    }

    #[test]
    fn the_reason_names_the_supported_minors_and_the_version_found() {
        assert_eq!(error_for(Some("0.178.0")), None);
        let message = error_for(Some("0.179.1")).expect("versione non supportata");
        assert!(message.contains("0.178.x") && message.contains("0.179.1"), "{message}");
        assert!(error_for(None).is_some_and(|m| m.contains("sconosciuta")));
    }
}
