//! Errore delle operazioni sul progetto: un valore rifiutato (bilingue, per
//! l'interfaccia e per i tool letti dal modello) o un guasto di sistema (file,
//! cartella dati), riportato com'e' in entrambi i casi.

use crate::validate::ValidationError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectError {
    Invalid(ValidationError),
    Failed(String),
}

impl ProjectError {
    /// Messaggio per l'interfaccia.
    pub fn message_it(&self) -> String {
        match self {
            ProjectError::Invalid(e) => e.message_it(),
            ProjectError::Failed(e) => e.clone(),
        }
    }

    /// Messaggio per i tool MCP (letto dal modello).
    pub fn message_en(&self) -> String {
        match self {
            ProjectError::Invalid(e) => e.message_en(),
            ProjectError::Failed(e) => e.clone(),
        }
    }
}

impl From<ValidationError> for ProjectError {
    fn from(e: ValidationError) -> Self {
        ProjectError::Invalid(e)
    }
}

impl From<String> for ProjectError {
    fn from(e: String) -> Self {
        ProjectError::Failed(e)
    }
}

/// I comandi dell'interfaccia riportano gli errori come testo italiano.
impl From<ProjectError> for String {
    fn from(e: ProjectError) -> String {
        e.message_it()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::validate::ErrorCode;

    #[test]
    fn a_rejected_value_speaks_both_languages_and_a_failure_is_reported_as_is() {
        let invalid = ProjectError::from(ValidationError::new(ErrorCode::ProjectOpsEmpty));
        assert_eq!(invalid.message_it(), "la proposta non contiene operazioni");
        assert_eq!(invalid.message_en(), "operations is empty");
        assert_eq!(String::from(invalid), "la proposta non contiene operazioni");
        let failed = ProjectError::from("disco pieno".to_string());
        assert_eq!((failed.message_it(), failed.message_en()), ("disco pieno".into(), "disco pieno".into()));
    }
}
