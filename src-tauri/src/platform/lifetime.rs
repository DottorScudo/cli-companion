//! Processi figli che non devono sopravvivere all'app.
//!
//! I server di chat (`opencode serve`, `codex app-server`) si fermano quando
//! l'app esce in modo ordinato (`RunEvent::Exit`), ma restano orfani se l'app
//! va in crash, viene uccisa o esce senza passare dall'evento (l'installer
//! dell'aggiornamento su Windows). Qui ogni figlio e' legato al processo
//! dell'app dal sistema operativo:
//!
//! - Windows: un unico Job Object con `KILL_ON_JOB_CLOSE`, tenuto aperto per
//!   tutta la vita del processo. Alla sua morte il sistema chiude l'handle e
//!   termina tutti i processi del job, compresi i discendenti.
//! - Linux: `PR_SET_PDEATHSIG(SIGKILL)` nel `pre_exec`. Il segnale parte quando
//!   muore il *thread* che ha lanciato il figlio, non il processo: il lancio
//!   passa quindi da un thread dedicato che vive quanto l'app.
//! - Altrove: lancio normale.

use std::io;
use std::process::{Child, Command};

/// Lancia `command` legando il figlio alla vita dell'app. Se il legame non e'
/// possibile (job non creabile, processo gia' in un job non annidabile) il
/// figlio parte comunque: la pulizia ordinaria resta valida.
pub(crate) fn spawn_tied_to_app(command: Command) -> io::Result<Child> {
    imp::spawn(command)
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::{Child, Command};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };

    /// L'handle del job come intero (`HANDLE` non e' `Send`/`Sync`); `None` se non si e' potuto creare.
    static JOB: OnceLock<Option<usize>> = OnceLock::new();

    pub(super) fn spawn(mut command: Command) -> std::io::Result<Child> {
        let child = command.spawn()?;
        match JOB.get_or_init(create_job) {
            Some(job) => {
                // SAFETY: `job` e' un handle di job valido e mai chiuso; l'handle del figlio vive quanto `child`.
                let assigned = unsafe { AssignProcessToJobObject(*job as HANDLE, child.as_raw_handle()) };
                if assigned == 0 {
                    log::warn!("figlio non assegnato al job dell'app: {}", std::io::Error::last_os_error());
                }
            }
            None => log::warn!("job dell'app non disponibile: il figlio puo' sopravvivere a un crash"),
        }
        Ok(child)
    }

    /// Crea il job che termina i suoi processi quando l'ultimo handle si chiude
    /// (l'handle resta aperto fino alla morte dell'app, che e' il punto).
    fn create_job() -> Option<usize> {
        // SAFETY: chiamate Win32 con puntatori a variabili locali valide per la durata della chiamata.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            let size = std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32;
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                std::ptr::addr_of!(info).cast::<c_void>(),
                size,
            );
            if set == 0 {
                CloseHandle(job);
                return None;
            }
            Some(job as usize)
        }
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use std::ffi::c_int;
    use std::io;
    use std::os::unix::process::CommandExt;
    use std::process::{Child, Command};
    use std::sync::mpsc::{channel, Sender};
    use std::sync::{Mutex, OnceLock};

    const PR_SET_PDEATHSIG: c_int = 1;
    const SIGKILL: c_int = 9;

    extern "C" {
        fn prctl(option: c_int, ...) -> c_int;
        fn getppid() -> c_int;
    }

    type Request = (Command, Sender<io::Result<Child>>);

    /// Il thread che lancia i figli: vive quanto l'app, cosi' `PDEATHSIG` scatta solo con lei.
    static SPAWNER: OnceLock<Mutex<Sender<Request>>> = OnceLock::new();

    pub(super) fn spawn(command: Command) -> io::Result<Child> {
        let spawner = SPAWNER.get_or_init(|| {
            let (tx, rx) = channel::<Request>();
            std::thread::spawn(move || {
                for (mut command, reply) in rx {
                    let _ = reply.send(spawn_here(&mut command));
                }
            });
            Mutex::new(tx)
        });
        let (reply, answer) = channel();
        spawner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send((command, reply))
            .map_err(|_| io::Error::other("thread di avvio dei processi non disponibile"))?;
        answer.recv().map_err(|_| io::Error::other("thread di avvio dei processi interrotto"))?
    }

    /// Lancia dal thread corrente (quello dello spawner) con `PDEATHSIG`.
    fn spawn_here(command: &mut Command) -> io::Result<Child> {
        let parent = std::process::id() as c_int;
        // SAFETY: nel figlio, fra fork ed exec, si chiamano solo `prctl` e `getppid` (async-signal-safe).
        unsafe {
            command.pre_exec(move || {
                if prctl(PR_SET_PDEATHSIG, SIGKILL as std::ffi::c_ulong) != 0 {
                    return Err(io::Error::last_os_error());
                }
                // Se l'app e' gia' morta fra fork e prctl, il segnale non arrivera' mai.
                if getppid() != parent {
                    return Err(io::Error::other("il processo padre e' gia' terminato"));
                }
                Ok(())
            });
        }
        command.spawn()
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod imp {
    use std::process::{Child, Command};

    pub(super) fn spawn(mut command: Command) -> std::io::Result<Child> {
        command.spawn()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tied_child_runs_and_can_be_waited() {
        #[cfg(windows)]
        let command = {
            let mut command = Command::new("cmd");
            command.args(["/C", "exit", "0"]);
            command
        };
        #[cfg(not(windows))]
        let command = Command::new("true");
        let mut child = spawn_tied_to_app(command).expect("il figlio parte");
        assert!(child.wait().expect("il figlio termina").success());
    }

    #[test]
    fn a_missing_program_is_an_error() {
        assert!(spawn_tied_to_app(Command::new("programma-che-non-esiste-cli-companion")).is_err());
    }
}
