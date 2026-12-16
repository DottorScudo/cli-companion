use super::models::{current_models, union_of_efforts};
use super::Codex;
use crate::agents::*;
use crate::platform::{Target, TargetKind};

impl ModelCatalog for Codex {
    // Il catalogo dipende dall'account e dal provider configurato.
    fn suggested(&self) -> &'static [SuggestedModel] {
        &[]
    }
    /// Quelli della cache di Codex; senza, il modello lo decide Codex.
    fn available(&self, target: &Target) -> Vec<ModelOption> {
        current_models(target)
    }
    fn default_model(&self) -> Option<&'static str> {
        None
    }
    fn is_valid(&self, model: &str) -> bool {
        is_safe_launch_token(model) && !model.starts_with('-')
    }
}

impl EffortLevels for Codex {
    fn levels(&self) -> &'static [Effort] {
        &[Effort::Low, Effort::Medium, Effort::High, Effort::XHigh]
    }
    /// Quelli dei modelli della cache (ognuno ha i suoi); senza, i livelli noti.
    fn choices(&self, target: &Target) -> Vec<EffortOption> {
        let union = union_of_efforts(&current_models(target));
        if union.is_empty() {
            self.levels().iter().map(|level| EffortOption::plain(level.as_str())).collect()
        } else {
            union
        }
    }
    fn command_args(&self, effort: Effort) -> Option<String> {
        self.levels().contains(&effort).then(|| format!("-c model_reasoning_effort={}", effort.as_str()))
    }
}

impl Codex {
    fn base(&self, model: Option<&str>, effort: Option<Effort>) -> Option<String> {
        let mut line = self.interactive_command().to_string();
        if let Some(model) = model {
            if !self.is_valid(model) {
                return None;
            }
            line.push_str(&format!(" --model {model}"));
        }
        if let Some(level) = effort {
            line.push(' ');
            line.push_str(&self.command_args(level)?);
        }
        Some(line)
    }
}

impl WorkerAutomation for Codex {
    fn command(&self, _: TargetKind, req: &AutomationRequest) -> Option<AutomationLaunch> {
        let prompt = req.bootstrap_prompt;
        if !is_shell_safe_path(prompt) || prompt.contains('\\') || req.permissions_file.is_some() {
            return None;
        }
        let base = self.base(req.model, req.effort)?;
        let policy = match req.permission_mode {
            PermissionMode::Plan => "--sandbox read-only --ask-for-approval never",
            PermissionMode::Default => "--sandbox read-only --ask-for-approval on-request",
            PermissionMode::AcceptEdits => "--sandbox workspace-write --ask-for-approval on-request",
            PermissionMode::Bypass => "--dangerously-bypass-approvals-and-sandbox",
        };
        Some(AutomationLaunch { command: format!(r#"{base} {policy} "{prompt}""#), env: vec![] })
    }
}

impl InteractiveLauncher for Codex {
    fn launch(&self, req: &InteractiveRequest) -> Option<InteractiveLaunch> {
        if req.instructions_file.is_some() {
            return None;
        }
        let restore_command = self.base(req.model, req.effort)?;
        let command = match req.skill {
            Some(LaunchSkill::Plugin(id) | LaunchSkill::User(id)) if is_safe_launch_token(id) => {
                format!(r#"{restore_command} "Load and follow the {id} skill.""#)
            }
            Some(_) => return None,
            None => restore_command.clone(),
        };
        Some(InteractiveLaunch { command, restore_command, env: vec![], restore_env: vec![] })
    }

    // model_instructions_file sostituirebbe le istruzioni di base di Codex.
    fn applies_instructions(&self) -> bool {
        false
    }
}
