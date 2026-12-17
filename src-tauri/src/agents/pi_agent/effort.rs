//! Contratto `EffortLevels` di Pi: il livello di ragionamento e' `--thinking`.

use super::PiAgent;
use crate::agents::{Effort, EffortLevels, EffortOption};
use crate::platform::Target;

/// Flag di Pi per il livello di ragionamento.
const THINKING_FLAG: &str = "--thinking";
/// Senza ragionamento: l'unico livello dei modelli che non ragionano.
pub(super) const THINKING_OFF: &str = "off";
/// I livelli di `--thinking` (`pi --help`), dichiarati una volta, dal piu' basso.
const THINKING_LEVELS: [&str; 7] = [THINKING_OFF, "minimal", "low", "medium", "high", "xhigh", "max"];

impl EffortLevels for PiAgent {
    /// Pi conosce anche `off` e `minimal`, che il vocabolario del core non ha.
    fn levels(&self) -> &'static [Effort] {
        &Effort::ALL
    }

    /// Quelli di `--thinking`, compresi `off` e `minimal`.
    fn choices(&self, _target: &Target) -> Vec<EffortOption> {
        THINKING_LEVELS.iter().map(|level| EffortOption::plain(level)).collect()
    }

    fn command_args(&self, effort: Effort) -> Option<String> {
        Some(format!("{THINKING_FLAG} {}", effort.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declares_every_level_from_the_lowest() {
        assert_eq!(PiAgent.levels(), [Effort::Low, Effort::Medium, Effort::High, Effort::XHigh, Effort::Max]);
    }

    #[test]
    fn offers_every_thinking_level_of_the_cli() {
        let ids: Vec<_> = PiAgent.choices(&Target::Windows).into_iter().map(|l| l.id).collect();
        assert_eq!(ids, ["off", "minimal", "low", "medium", "high", "xhigh", "max"]);
        // Quelli del core sono tutti nell'elenco.
        assert!(Effort::ALL.iter().all(|level| ids.iter().any(|id| id == level.as_str())));
    }

    #[test]
    fn each_level_maps_to_the_thinking_flag() {
        let expected = [
            (Effort::Low, "--thinking low"),
            (Effort::Medium, "--thinking medium"),
            (Effort::High, "--thinking high"),
            (Effort::XHigh, "--thinking xhigh"),
            (Effort::Max, "--thinking max"),
        ];
        for (effort, args) in expected {
            assert_eq!(PiAgent.command_args(effort).as_deref(), Some(args));
        }
    }
}
