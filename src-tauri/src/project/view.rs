//! La vista del progetto inviata al frontend: il progetto con il workspace a cui
//! appartiene e lo stato del suo interruttore.

use super::model::Project;
use crate::workspaces::Workspace;
use serde::Serialize;
use ts_rs::TS;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ProjectView {
    pub workspace_id: String,
    /// Interruttore del workspace: spento, il progetto si legge ma non si modifica.
    pub enabled: bool,
    #[serde(flatten)]
    pub project: Project,
}

impl ProjectView {
    pub fn new(ws: &Workspace, project: Project) -> Self {
        Self { workspace_id: ws.id.clone(), enabled: ws.project_enabled, project }
    }
}
