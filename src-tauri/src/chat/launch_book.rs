//! Il lancio dei terminali che hanno una chat: quali tab hanno chiesto un
//! lancio con la chat e quale agente li ha preparati. Serve a chiedere
//! all'agente giusto di riscrivere la riga di avvio (`launch_command`) e di
//! fermare cio' che ha avviato (`release_launch`). Logica pura: i comandi
//! Tauri e il contratto stanno in `launch`.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

/// Tab ricordati per elenco: oltre, si espelle il piu' vecchio (i tab si
/// dimenticano comunque alla chiusura del loro terminale).
const MAX_TABS: usize = 512;

/// Una mappa per tab con un tetto: all'inserimento oltre `MAX_TABS` esce solo
/// la voce piu' vecchia, le altre restano.
struct Entries<V> {
    map: HashMap<String, V>,
    /// I tab dal piu' vecchio al piu' recente.
    order: VecDeque<String>,
}

impl<V> Default for Entries<V> {
    fn default() -> Self {
        Self { map: HashMap::new(), order: VecDeque::new() }
    }
}

impl<V> Entries<V> {
    fn insert(&mut self, tab_id: &str, value: V) {
        if self.map.insert(tab_id.to_string(), value).is_some() {
            self.order.retain(|tab| tab != tab_id);
        } else if self.map.len() > MAX_TABS {
            if let Some(oldest) = self.order.pop_front() {
                self.map.remove(&oldest);
            }
        }
        self.order.push_back(tab_id.to_string());
    }

    fn remove(&mut self, tab_id: &str) -> Option<V> {
        let value = self.map.remove(tab_id)?;
        self.order.retain(|tab| tab != tab_id);
        Some(value)
    }

    fn drain(&mut self) -> Vec<(String, V)> {
        self.order.clear();
        self.map.drain().collect()
    }
}

/// Chi ha preparato il terminale di un tab: l'agente e la sessione del
/// terminale (`owner`) per cui l'ha fatto.
struct Prepared {
    agent_id: String,
    owner: u32,
}

#[derive(Default)]
pub struct LaunchBook {
    /// Tab che il frontend sta per aprire con il lancio di un agente (tab -> agente).
    staged: Mutex<Entries<String>>,
    /// Tab il cui terminale e' gia' stato preparato dall'agente.
    prepared: Mutex<Entries<Prepared>>,
}

fn lock<V>(m: &Mutex<Entries<V>>) -> MutexGuard<'_, Entries<V>> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl LaunchBook {
    /// Il tab `tab_id` si aprira' con il lancio di `agent_id` (sostituisce la richiesta precedente).
    pub fn stage(&self, tab_id: &str, agent_id: &str) {
        lock(&self.staged).insert(tab_id, agent_id.to_string());
    }

    /// Toglie e restituisce l'agente che il tab ha chiesto, se ce n'e' uno: una richiesta vale per una sola apertura.
    pub fn take_staged(&self, tab_id: &str) -> Option<String> {
        lock(&self.staged).remove(tab_id)
    }

    /// Il terminale del tab e' stato preparato da `agent_id` per la sessione `owner`
    /// (sostituisce la preparazione precedente: un tab riaperto riparte da capo).
    pub fn record_prepared(&self, tab_id: &str, agent_id: &str, owner: u32) {
        lock(&self.prepared).insert(tab_id, Prepared { agent_id: agent_id.to_string(), owner });
    }

    /// L'agente che ha preparato il terminale del tab.
    pub fn prepared_by(&self, tab_id: &str) -> Option<String> {
        lock(&self.prepared).map.get(tab_id).map(|prepared| prepared.agent_id.clone())
    }

    /// Dimentica la richiesta di lancio del tab, se non e' ancora stata usata.
    pub fn unstage(&self, tab_id: &str) {
        lock(&self.staged).remove(tab_id);
    }

    /// Dimentica il tab (richiesta e preparazione); restituisce l'agente che l'aveva preparato.
    #[cfg(test)]
    pub fn forget(&self, tab_id: &str) -> Option<String> {
        lock(&self.staged).remove(tab_id);
        lock(&self.prepared).remove(tab_id).map(|prepared| prepared.agent_id)
    }

    /// Come `forget`, ma solo se il tab e' ancora preparato per la sessione `owner`: se
    /// nel frattempo il tab e' stato riaperto (un'altra sessione, un'altra preparazione),
    /// non si tocca nulla e si restituisce `None`.
    pub fn forget_owned_by(&self, tab_id: &str, owner: u32) -> Option<String> {
        let mut prepared = lock(&self.prepared);
        if prepared.map.get(tab_id).is_none_or(|current| current.owner != owner) {
            return None;
        }
        prepared.remove(tab_id).map(|prepared| prepared.agent_id)
    }

    /// Dimentica tutto; restituisce i tab preparati con il loro agente.
    pub fn drain(&self) -> Vec<(String, String)> {
        lock(&self.staged).drain();
        lock(&self.prepared).drain().into_iter().map(|(tab, prepared)| (tab, prepared.agent_id)).collect()
    }
}
