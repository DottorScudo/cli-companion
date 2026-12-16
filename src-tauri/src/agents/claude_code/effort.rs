//! Contratto `EffortLevels` di Claude Code: `--effort <livello>`.

use super::ClaudeCode;
use crate::agents::detection::{resolve_wsl_command_cached, DETECT_TIMEOUT};
use crate::agents::{Effort, EffortLevels, EffortOption};
use crate::platform::Target;

/// Flag della CLI che fissa il livello di ragionamento.
const EFFORT_FLAG: &str = "--effort";

/// I livelli di `--effort` nel testo di `claude --help`: l'elenco tra parentesi
/// che segue il flag (`--effort <level>  ... (low, medium, high, xhigh, max)`).
/// Solo quelli che il core sa applicare (`Effort`): il cambio a sessione aperta
/// passa dall'enum.
fn parse_effort_levels(help: &str) -> Vec<EffortOption> {
    let Some((_, after)) = help.split_once(EFFORT_FLAG) else { return Vec::new() };
    let Some((before_list, list)) = after.split_once('(') else { return Vec::new() };
    // La parentesi deve essere nella descrizione del flag, non di un altro.
    if before_list.contains("--") {
        return Vec::new();
    }
    let Some((list, _)) = list.split_once(')') else { return Vec::new() };
    list.split(',')
        .map(str::trim)
        .filter(|id| Effort::ALL.iter().any(|level| level.as_str() == *id))
        .map(EffortOption::plain)
        .collect()
}

impl EffortLevels for ClaudeCode {
    fn levels(&self) -> &'static [Effort] {
        &Effort::ALL
    }

    /// Li dichiara la CLI nella sua guida; se non si legge valgono quelli noti.
    fn choices(&self, target: &Target) -> Vec<EffortOption> {
        let path = match target {
            Target::Windows => Some("claude".to_string()),
            Target::Wsl { distro } => resolve_wsl_command_cached(distro, "claude"),
        };
        let read = path
            .and_then(|path| target.run_timeout(&path, &["--help"], DETECT_TIMEOUT).ok())
            .map(|help| parse_effort_levels(&help))
            .unwrap_or_default();
        if read.is_empty() {
            self.levels().iter().map(|level| EffortOption::plain(level.as_str())).collect()
        } else {
            read
        }
    }

    /// Il testo viene dall'enum, mai da una stringa libera.
    fn command_args(&self, effort: Effort) -> Option<String> {
        Some(format!("{EFFORT_FLAG} {}", effort.as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(levels: Vec<EffortOption>) -> Vec<String> {
        levels.into_iter().map(|l| l.id).collect()
    }

    #[test]
    fn the_levels_come_from_the_help_of_the_cli() {
        let help = "  --effort <level>      Effort level for the current session\n\
                        (low, medium, high, xhigh, max)\n  --environment <id>  x\n";
        assert_eq!(ids(parse_effort_levels(help)), ["low", "medium", "high", "xhigh", "max"]);
        // Un livello che il core non sa applicare non si offre.
        assert_eq!(ids(parse_effort_levels("--effort <level>  Effort (low, high, turbo)")), ["low", "high"]);
    }

    #[test]
    fn a_help_without_the_list_gives_nothing() {
        assert!(parse_effort_levels("").is_empty());
        assert!(parse_effort_levels("--effort <level>  Effort level\n  --other <x>  (a, b)").is_empty());
        assert!(parse_effort_levels("--effort <level>  (low, high").is_empty());
    }

    #[test]
    fn every_level_is_declared_and_maps_to_its_flag() {
        assert_eq!(ClaudeCode.levels(), Effort::ALL);
        for effort in Effort::ALL {
            assert_eq!(ClaudeCode.command_args(effort), Some(format!("--effort {}", effort.as_str())));
        }
    }
}
