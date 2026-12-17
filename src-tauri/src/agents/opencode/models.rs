//! Contratto `ModelCatalog` di OpenCode: i modelli sono `provider/modello`
//! (`openrouter/anthropic/x`, `ollama/llama3:8b`) e li elenca `opencode models`.

use super::{OpenCode, PROGRAM};
use crate::agents::detection::{resolve_wsl_command_cached, PLUGIN_LIST_TIMEOUT};
use crate::agents::{ModelCatalog, ModelOption, SuggestedModel};
use crate::platform::Target;
use crate::validate::valid_model_shape;

/// Separa il provider dal resto dell'id.
const PROVIDER_SEPARATOR: char = '/';
/// Sottocomando che stampa i modelli dei provider configurati, uno per riga.
const LIST_COMMAND: &str = "models";

/// Provider: minuscole, cifre, `.`, `_`, `-`, non inizia con un simbolo.
fn valid_provider(provider: &str) -> bool {
    provider.starts_with(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit())
        && provider.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-'))
}

/// I modelli stampati da `opencode models`: una riga `provider/modello` ciascuno.
/// Le altre righe (log, avvisi) hanno spazi e non sono nomi di modello.
fn parse_models(output: &str) -> Vec<ModelOption> {
    output
        .lines()
        .map(str::trim)
        .filter(|line| !line.contains(char::is_whitespace))
        .filter_map(|id| {
            let (provider, model) = id.split_once(PROVIDER_SEPARATOR)?;
            Some(ModelOption::plain(id, &format!("{model} ({provider})")))
        })
        .collect()
}

impl ModelCatalog for OpenCode {
    /// Nessun consiglio fisso: i modelli e i loro nomi cambiano con le versioni,
    /// l'elenco lo legge `available`. Senza consigli i worker usano il modello
    /// predefinito dell'utente.
    fn suggested(&self) -> &'static [SuggestedModel] {
        &[]
    }

    /// Quelli che stampa `opencode models`; se la CLI manca o non risponde,
    /// nessun elenco (il modello lo decide la configurazione dell'utente).
    fn available(&self, target: &Target) -> Vec<ModelOption> {
        let path = match target {
            Target::Windows => Some(PROGRAM.to_string()),
            Target::Wsl { distro } => resolve_wsl_command_cached(distro, PROGRAM),
        };
        path.and_then(|path| target.run_timeout(&path, &[LIST_COMMAND], PLUGIN_LIST_TIMEOUT).ok())
            .map(|output| parse_models(&output))
            .unwrap_or_default()
    }

    /// Il modello lo decide la configurazione di OpenCode dell'utente: l'app
    /// non ne passa nessuno.
    fn default_model(&self) -> Option<&'static str> {
        None
    }

    /// `provider/modello`: dentro la forma generica sicura, con un provider
    /// valido e segmenti non vuoti; i `:` (es. `llama3:8b`) solo dopo il provider.
    fn is_valid(&self, model: &str) -> bool {
        valid_model_shape(model)
            && model.split_once(PROVIDER_SEPARATOR).is_some_and(|(provider, rest)| {
                valid_provider(provider) && rest.split(PROVIDER_SEPARATOR).all(|s| !s.is_empty())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTPUT: &str = "opencode/big-pickle
anthropic/some-model
openrouter/anthropic/x
ollama/llama3:8b
";

    #[test]
    fn has_no_fixed_suggestions() {
        assert!(OpenCode.suggested().is_empty());
    }

    #[test]
    fn lists_one_model_per_line_with_its_provider() {
        let models = parse_models(OUTPUT);
        let ids: Vec<_> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["opencode/big-pickle", "anthropic/some-model", "openrouter/anthropic/x", "ollama/llama3:8b"]);
        assert_eq!(models[0].label, "big-pickle (opencode)");
        assert_eq!(models[2].label, "anthropic/x (openrouter)");
        assert!(ids.iter().all(|id| OpenCode.is_valid(id)));
    }

    #[test]
    fn ignores_log_lines_and_blank_lines() {
        let noisy = "\nINFO  2026-01-01 service=models fetching\r\n  a/b  \nno-slash\n\nWarning: x/y z\n";
        let ids: Vec<_> = parse_models(noisy).into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["a/b"]);
        assert!(parse_models("").is_empty());
    }

    #[test]
    fn leaves_the_default_to_the_users_config() {
        assert_eq!(OpenCode.default_model(), None);
    }

    #[test]
    fn accepts_provider_slash_model_forms() {
        for ok in [
            "opencode/gpt-5.5",
            "opencode/big-pickle",
            "openrouter/anthropic/x",
            "ollama/llama3:8b",
            "a/b",
            "0x.p_q-1/m",
        ] {
            assert!(OpenCode.is_valid(ok), "{ok}");
        }
    }

    #[test]
    fn rejects_bare_names_bad_providers_and_unsafe_text() {
        for bad in [
            "sonnet", "claude-x", "a:b/c", "/x", "x/", "a//b", "A/b", "-a/b", ".a/b", "a b/c", "a/b c", "a/b;ls",
            "a/b$", "a/b\"", "", "/",
        ] {
            assert!(!OpenCode.is_valid(bad), "{bad:?}");
        }
        assert!(!OpenCode.is_valid(&format!("p/{}", "m".repeat(200))));
    }
}
