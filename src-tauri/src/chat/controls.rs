//! fase 4a: chat. I controlli del composer di un agente (modello, ragionamento,
//! modalita'): cosa offre e se li cambia a sessione aperta. Tutto viene dai
//! contratti dell'integrazione (`ModelCatalog`, `EffortLevels`, `ChatBridge`):
//! cio' che l'agente non sa fare si mostra disattivato con il motivo.

use crate::agents::{
    choices_of, AgentChoices, AgentIntegration, EffortOption, LiveControls, ModelOption, PermissionMode,
};
use crate::platform::Target;
use serde::Serialize;
use ts_rs::TS;

/// Un controllo del composer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ChatControl {
    /// Si cambia dalla chat a sessione aperta.
    pub live: bool,
    /// Perche' non si cambia (per il tooltip); `None` se `live`.
    pub reason: Option<String>,
}

/// I controlli del composer per un agente.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ChatControls {
    /// Modelli che l'agente offre adesso, ognuno con i suoi livelli di
    /// ragionamento; vuoti se l'agente non li dichiara o non li sa elencare
    /// (vale il suo modello predefinito).
    pub models: Vec<ModelOption>,
    /// Livelli di ragionamento dell'agente, per quando non e' scelto un modello
    /// dell'elenco; vuoti se l'agente non li dichiara.
    pub effort_levels: Vec<EffortOption>,
    pub model: ChatControl,
    pub effort: ChatControl,
    pub mode: ChatControl,
    /// Modalita' dei tab interattivi, se l'agente la fissa all'avvio.
    #[ts(as = "Option<PermissionMode>")]
    pub interactive_mode: Option<String>,
}

fn control(live: Option<&'static str>, declared: bool, missing: String, fixed: String) -> ChatControl {
    match (declared, live) {
        (false, _) => ChatControl { live: false, reason: Some(missing) },
        (true, None) => ChatControl { live: true, reason: None },
        (true, Some("")) => ChatControl { live: false, reason: Some(fixed) },
        (true, Some(reason)) => ChatControl { live: false, reason: Some(reason.to_string()) },
    }
}

/// I controlli di `integration` con quello che l'agente dichiara di fisso
/// (consigliati e livelli): senza ambiente in cui chiedere all'agente.
pub fn controls_of(integration: &dyn AgentIntegration) -> ChatControls {
    let caps = integration.capabilities();
    let choices = AgentChoices {
        models: caps.models.map(|m| m.suggested().iter().map(ModelOption::from).collect()).unwrap_or_default(),
        efforts: caps
            .effort
            .map(|e| e.levels().iter().map(|level| EffortOption::plain(level.as_str())).collect())
            .unwrap_or_default(),
    };
    controls_with(integration, choices)
}

/// I controlli di `integration` con i modelli e i livelli che l'agente offre
/// adesso in `target` (letti dall'agente stesso, in memoria per un'ora).
/// Bloccante la prima volta: fuori dal main thread.
pub fn controls_for(integration: &dyn AgentIntegration, target: &Target) -> ChatControls {
    controls_with(integration, choices_of(integration, target))
}

fn controls_with(integration: &dyn AgentIntegration, choices: AgentChoices) -> ChatControls {
    let caps = integration.capabilities();
    let name = integration.display_name();
    let live = caps.chat_bridge.map_or(LiveControls::FIXED, |bridge| bridge.live_controls());
    let AgentChoices { mut models, efforts: effort_levels } = choices;
    // Un modello senza livelli propri supporta quelli dell'agente.
    for model in models.iter_mut().filter(|m| m.efforts.is_empty()) {
        model.efforts = effort_levels.clone();
    }
    ChatControls {
        model: control(
            live.model,
            caps.models.is_some(),
            format!("{name} non dichiara i suoi modelli"),
            format!("{name} sceglie il modello all'avvio della sessione"),
        ),
        effort: control(
            live.effort,
            !effort_levels.is_empty(),
            format!("{name} non ha livelli di ragionamento"),
            format!("{name} sceglie il ragionamento all'avvio della sessione"),
        ),
        mode: control(live.mode, true, String::new(), format!("{name} sceglie la modalità all'avvio della sessione")),
        models,
        effort_levels,
        interactive_mode: caps
            .chat_bridge
            .and_then(|bridge| bridge.interactive_mode())
            .map(|mode: PermissionMode| mode.as_str().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::testing::{FakeIntegration, FAKE_EFFORT_LEVELS, FAKE_MODEL_LARGE, FAKE_MODEL_SMALL};

    #[test]
    fn an_agent_without_contracts_explains_every_disabled_control() {
        let bare = FakeIntegration::bare("bare", "bare");
        let c = controls_of(&bare);
        assert!(c.models.is_empty() && c.effort_levels.is_empty());
        assert!(!c.model.live && !c.effort.live && !c.mode.live);
        assert!(c.model.reason.unwrap().contains("non dichiara i suoi modelli"));
        assert!(c.effort.reason.unwrap().contains("non ha livelli"));
        assert!(c.mode.reason.unwrap().contains("sceglie la modalità all'avvio"));
        assert_eq!(c.interactive_mode, None);
    }

    #[test]
    fn declared_catalogs_without_live_changes_are_fixed_at_launch() {
        let full = FakeIntegration::full("full");
        let c = controls_of(&full);
        let levels: Vec<_> = c.effort_levels.iter().map(|l| l.id.as_str()).collect();
        assert_eq!(levels, FAKE_EFFORT_LEVELS.map(|l| l.as_str()));
        assert!(!c.models.is_empty());
        assert!(c.model.reason.unwrap().contains("sceglie il modello all'avvio"));
        assert!(c.effort.reason.unwrap().contains("sceglie il ragionamento all'avvio"));
    }

    #[test]
    fn every_model_lists_its_own_levels_or_the_ones_of_the_agent() {
        let own = EffortOption::plain("ultra");
        let choices = AgentChoices {
            models: vec![
                ModelOption { efforts: vec![own.clone()], ..ModelOption::plain(FAKE_MODEL_SMALL, "Small") },
                ModelOption::plain(FAKE_MODEL_LARGE, "Large"),
            ],
            efforts: vec![EffortOption::plain("low"), EffortOption::plain("high")],
        };
        let c = controls_with(&FakeIntegration::full("full"), choices);
        assert_eq!(c.models[0].efforts, [own]);
        assert_eq!(c.models[1].efforts, c.effort_levels);
        assert_eq!(c.effort_levels.len(), 2);
    }

    #[test]
    fn live_controls_and_custom_reasons_come_from_the_bridge() {
        assert_eq!(control(None, true, "m".into(), "f".into()), ChatControl { live: true, reason: None });
        assert_eq!(control(Some(""), true, "m".into(), "f".into()).reason.as_deref(), Some("f"));
        let custom = control(Some("solo nel terminale"), true, "m".into(), "f".into());
        assert_eq!(custom.reason.as_deref(), Some("solo nel terminale"));
        // Senza il contratto il controllo resta spento anche se la sessione lo saprebbe cambiare.
        assert_eq!(control(None, false, "m".into(), "f".into()).reason.as_deref(), Some("m"));
    }

    #[test]
    fn the_interactive_mode_travels_in_the_wire_vocabulary() {
        let c = ChatControls {
            models: Vec::new(),
            effort_levels: Vec::new(),
            model: ChatControl { live: true, reason: None },
            effort: ChatControl { live: true, reason: None },
            mode: ChatControl { live: false, reason: Some("x".into()) },
            interactive_mode: Some(PermissionMode::Bypass.as_str().to_string()),
        };
        assert_eq!(serde_json::to_value(&c).unwrap()["interactive_mode"], "bypass");
    }
}
