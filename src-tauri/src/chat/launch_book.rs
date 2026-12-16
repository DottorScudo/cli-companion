//! Il lancio dei terminali che hanno una chat: quali tab hanno chiesto un
//! lancio con la chat e quale agente li ha preparati. Serve a chiedere
//! all'agente giusto di riscrivere la riga di avvio (`launch_command`) e di
//! fermare cio' che ha avviato (`release_launch`). Logica pura: i comandi
//! Tauri e il contratto stanno in `launch`.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard};

/// Tab ricordati per elenco: oltre, la memoria si svuota (i tab si
/// dimenticano comunque alla chiusura del loro terminale).
const MAX_TABS: usize = 512;

/// tab -> agente.
type Agents = Mutex<HashMap<String, String>>;

#[derive(Default)]
pub struct LaunchBook {
    /// Tab che il frontend sta per aprire con il lancio di un agente.
    staged: Agents,
    /// Tab il cui terminale e' gia' stato preparato dall'agente.
    prepared: Agents,
}

fn lock(m: &Agents) -> MutexGuard<'_, HashMap<String, String>> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn insert(map: &Agents, tab_id: &str, agent_id: &str) {
    let mut map = lock(map);
    if map.len() >= MAX_TABS && !map.contains_key(tab_id) {
        map.clear();
    }
    map.insert(tab_id.to_string(), agent_id.to_string());
}

impl LaunchBook {
    /// Il tab `tab_id` si aprira' con il lancio di `agent_id` (sostituisce la richiesta precedente).
    pub fn stage(&self, tab_id: &str, agent_id: &str) {
        insert(&self.staged, tab_id, agent_id);
    }

    /// Toglie e restituisce l'agente che il tab ha chiesto, se ce n'e' uno: una richiesta vale per una sola apertura.
    pub fn take_staged(&self, tab_id: &str) -> Option<String> {
        lock(&self.staged).remove(tab_id)
    }

    /// Il terminale del tab e' stato preparato da `agent_id`.
    pub fn record_prepared(&self, tab_id: &str, agent_id: &str) {
        insert(&self.prepared, tab_id, agent_id);
    }

    /// L'agente che ha preparato il terminale del tab.
    pub fn prepared_by(&self, tab_id: &str) -> Option<String> {
        lock(&self.prepared).get(tab_id).cloned()
    }

    /// Dimentica il tab (richiesta e preparazione); restituisce l'agente che l'aveva preparato.
    pub fn forget(&self, tab_id: &str) -> Option<String> {
        lock(&self.staged).remove(tab_id);
        lock(&self.prepared).remove(tab_id)
    }

    /// Dimentica tutto; restituisce i tab preparati con il loro agente.
    pub fn drain(&self) -> Vec<(String, String)> {
        lock(&self.staged).clear();
        lock(&self.prepared).drain().collect()
    }
}
