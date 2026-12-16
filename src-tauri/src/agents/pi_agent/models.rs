//! Contratto `ModelCatalog` di Pi: i modelli sono `provider/id` (o un pattern)
//! di uno dei tanti provider configurati dall'utente.

use super::effort::THINKING_OFF;
use super::{PiAgent, PROGRAM};
use crate::agents::detection::{resolve_wsl_command_cached, PLUGIN_LIST_TIMEOUT};
use crate::agents::{EffortOption, ModelCatalog, ModelOption, SuggestedModel};
use crate::platform::Target;
use crate::validate::{valid_model_shape, MODEL_MAX};

/// Separa il suffisso di ragionamento dal modello (`modello:high`).
const THINKING_SEPARATOR: char = ':';

/// Opzione della CLI che stampa i modelli dei provider configurati.
const LIST_FLAG: &str = "--list-models";
/// Colonne della tabella di `pi --list-models` che servono (le altre si ignorano).
const PROVIDER_COLUMN: &str = "provider";
const MODEL_COLUMN: &str = "model";
const THINKING_COLUMN: &str = "thinking";

/// I modelli nella tabella di `pi --list-models`: una riga di intestazione
/// (`provider model context max-out thinking images`) e una riga per modello.
/// L'id e' `provider/modello`; un modello senza ragionamento (`thinking` = `no`)
/// offre solo `off`. Le colonne si cercano per nome: un ordine diverso o una
/// colonna in piu' non cambia il risultato.
fn parse_models(table: &str) -> Vec<ModelOption> {
    let mut lines = table.lines().map(str::trim).filter(|line| !line.is_empty());
    let Some(header) = lines.next() else { return Vec::new() };
    let columns: Vec<String> = header.split_whitespace().map(str::to_lowercase).collect();
    let column = |name: &str| columns.iter().position(|c| c == name);
    let (Some(provider), Some(model)) = (column(PROVIDER_COLUMN), column(MODEL_COLUMN)) else { return Vec::new() };
    let thinking = column(THINKING_COLUMN);
    lines
        .filter_map(|line| {
            let cells: Vec<&str> = line.split_whitespace().collect();
            let id = format!("{}/{}", cells.get(provider)?, cells.get(model)?);
            let mut option = ModelOption::plain(&id, &id);
            if thinking.and_then(|i| cells.get(i)).is_some_and(|cell| cell.eq_ignore_ascii_case("no")) {
                option.efforts = vec![EffortOption::plain(THINKING_OFF)];
            }
            Some(option)
        })
        .collect()
}

/// Il programma da lanciare nel target, se c'e'.
fn program(target: &Target) -> Option<String> {
    match target {
        Target::Windows => Some(PROGRAM.to_string()),
        Target::Wsl { distro } => resolve_wsl_command_cached(distro, PROGRAM),
    }
}

impl ModelCatalog for PiAgent {
    /// Pi e' multi-provider: i modelli disponibili dipendono dalle chiavi e dai
    /// provider dell'utente, quindi non esiste un catalogo fisso da proporre.
    fn suggested(&self) -> &'static [SuggestedModel] {
        &[]
    }

    /// Quelli che stampa `pi --list-models`; se la CLI manca o non risponde,
    /// nessun elenco (il modello lo decide Pi).
    fn available(&self, target: &Target) -> Vec<ModelOption> {
        program(target)
            .and_then(|path| target.run_timeout(&path, &[LIST_FLAG], PLUGIN_LIST_TIMEOUT).ok())
            .map(|table| parse_models(&table))
            .unwrap_or_default()
    }

    /// Il modello lo decide la configurazione di Pi dell'utente.
    fn default_model(&self) -> Option<&'static str> {
        None
    }

    /// Forma generica sicura, al massimo `MODEL_MAX` byte (come gli altri
    /// nomi di modello dell'app) e senza `:`: il suffisso di ragionamento e' la
    /// impostazione separata dell'effort (`--thinking`) e qui andrebbe in conflitto.
    fn is_valid(&self, model: &str) -> bool {
        valid_model_shape(model) && model.len() <= MODEL_MAX && !model.contains(THINKING_SEPARATOR)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_no_fixed_catalog_and_leaves_the_default_to_pi() {
        assert!(PiAgent.suggested().is_empty());
        assert_eq!(PiAgent.default_model(), None);
    }

    const TABLE: &str = "provider  model              context  max-out  thinking  images
deepseek  deepseek-flash     1M       384K     yes       yes
deepseek  deepseek-v4-flash  1M       384K     yes       no
local     tiny-model         32K      4K       no        no
";

    #[test]
    fn lists_provider_slash_model_from_the_table() {
        let models = parse_models(TABLE);
        let ids: Vec<_> = models.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["deepseek/deepseek-flash", "deepseek/deepseek-v4-flash", "local/tiny-model"]);
        assert!(ids.iter().all(|id| PiAgent.is_valid(id)));
        assert_eq!(models[0].label, "deepseek/deepseek-flash");
    }

    #[test]
    fn a_model_without_thinking_only_offers_off() {
        let models = parse_models(TABLE);
        assert!(models[0].efforts.is_empty(), "the levels of the agent apply");
        assert_eq!(models[2].efforts, [EffortOption::plain("off")]);
    }

    #[test]
    fn columns_are_found_by_name_and_noise_gives_nothing() {
        let swapped = "model provider thinking\nm-1 p-1 yes\n";
        assert_eq!(parse_models(swapped)[0].id, "p-1/m-1");
        for noise in ["", "\n\n", "No models available.", "provider\nx", "model\nx"] {
            assert!(parse_models(noise).is_empty(), "{noise:?}");
        }
        // Una riga corta non fa perdere le altre.
        assert_eq!(parse_models("provider model\nonly\na b\n").len(), 1);
    }

    #[test]
    fn accepts_provider_slash_model_forms() {
        for ok in ["deepseek/deepseek-v4-flash", "openrouter/vendor/x", "a/b", "model-1.0", "gpt_5.1"] {
            assert!(PiAgent.is_valid(ok), "{ok}");
        }
    }

    #[test]
    fn rejects_the_thinking_suffix() {
        for bad in ["x:high", "p/m:low", "a:b/c", ":"] {
            assert!(!PiAgent.is_valid(bad), "{bad:?}");
        }
    }

    #[test]
    fn rejects_unsafe_names() {
        for bad in ["", "-a", "/x", "x/", "a//b", "a b", "a;ls", "a$b", "a\"b", "a`b", "a%b", "a!b", "a\nb", "a\\b"] {
            assert!(!PiAgent.is_valid(bad), "{bad:?}");
        }
        assert!(!PiAgent.is_valid(&"m".repeat(MODEL_MAX + 1)));
        assert!(PiAgent.is_valid(&"m".repeat(MODEL_MAX)));
    }
}
