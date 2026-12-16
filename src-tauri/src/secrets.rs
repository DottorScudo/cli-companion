//! Segreti dell'app nel portachiavi del sistema operativo (Credential Manager su
//! Windows, Keychain su macOS, Secret Service su Linux, tramite il crate
//! `keyring`). Il resto dell'app vede solo il trait `SecretStore`: i test usano
//! un finto in memoria.
//!
//! Dalla 0.32 nessuna funzione salva segreti: Agents HUB e connettori, gli unici
//! che li usavano, sono stati tolti. Resta solo la cancellazione dei loro conti
//! all'avvio (`legacy_cleanup`); modulo e crate `keyring` si tolgono nella 0.33.
//!
//! Un segreto non finisce mai in un messaggio d'errore ne' nel log: gli errori
//! descrivono solo il tipo di guasto.

/// Servizio sotto cui l'app registra i suoi segreti nel portachiavi.
const SERVICE: &str = "cli-companion";

/// Archivio di segreti, indicizzati per nome del conto.
pub trait SecretStore: Send + Sync {
    /// Toglie il segreto; nessun errore se non c'era.
    fn delete(&self, account: &str) -> Result<(), String>;
}

/// Il portachiavi del sistema operativo.
pub struct OsKeyring;

impl SecretStore for OsKeyring {
    fn delete(&self, account: &str) -> Result<(), String> {
        let entry = keyring::Entry::new(SERVICE, account).map_err(|e| describe(&e))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(describe(&e)),
        }
    }
}

/// Descrizione di un errore del portachiavi senza il suo contenuto: alcune
/// varianti portano i byte letti, cioe' il segreto stesso.
fn describe(e: &keyring::Error) -> String {
    use keyring::Error as E;
    let detail = match e {
        E::PlatformFailure(inner) => format!("errore del sistema ({inner})"),
        E::NoStorageAccess(inner) => format!("accesso negato ({inner})"),
        E::NoDefaultStore => "portachiavi non disponibile su questo sistema".to_string(),
        E::BadEncoding(_) | E::BadDataFormat(..) => "contenuto salvato non leggibile".to_string(),
        E::TooLong(attr, limit) => format!("{attr} oltre il limite di {limit}"),
        _ => "errore inatteso".to_string(),
    };
    format!("portachiavi del sistema: {detail}")
}

/// Archivio in memoria per i test: nessun accesso al portachiavi vero.
#[cfg(test)]
#[derive(Default)]
pub struct MemorySecrets(std::sync::Mutex<std::collections::HashMap<String, String>>);

#[cfg(test)]
impl MemorySecrets {
    pub fn set(&self, account: &str, secret: &str) {
        self.0.lock().unwrap().insert(account.to_string(), secret.to_string());
    }

    pub fn get(&self, account: &str) -> Option<String> {
        self.0.lock().unwrap().get(account).cloned()
    }
}

#[cfg(test)]
impl SecretStore for MemorySecrets {
    fn delete(&self, account: &str) -> Result<(), String> {
        self.0.lock().unwrap().remove(account);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_never_carry_the_secret_bytes() {
        let secret = b"sk-very-secret".to_vec();
        let msg = describe(&keyring::Error::BadEncoding(secret));
        assert!(!msg.contains("sk-very-secret"), "{msg}");
        assert!(!msg.contains("115"), "{msg}");
        assert!(msg.starts_with("portachiavi del sistema"));
    }

    #[test]
    fn the_memory_store_deletes_like_a_keyring() {
        let store = MemorySecrets::default();
        store.set("a", "x");
        store.delete("a").unwrap();
        store.delete("a").unwrap();
        assert_eq!(store.get("a"), None);
    }
}
