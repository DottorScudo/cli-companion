# Integrare un nuovo coding agent

> **cli-companion non sa come funziona un coding agent. Offre dei contratti;
> l'integrazione implementa quelli che le servono, ed è il contratto
> implementato a far funzionare l'agente.**

Questa guida spiega come aggiungere un agente (Claude Code è la prima integrazione
di riferimento, OpenCode la seconda, Pi la terza e Codex la quarta, descritte in fondo con ciò che è stato provato).
Vale una regola sola:
**il core non nomina mai un agente specifico**. Tutto ciò che è proprio di un
agente (comandi, flag, formato degli hook, cartelle di configurazione, sintassi
dei permessi) vive in `src-tauri/src/agents/<id>/`. Un test architetturale
(`src-tauri/src/agents/architecture.rs` e `tests/architecture.test.mjs`) fallisce se fuori da quella cartella compare un
riferimento a un agente.

Indice: [Il modello](#il-modello) · [I contratti](#i-contratti) ·
[Procedura](#procedura-passo-passo) · [Checklist](#checklist-finale) ·
[Integrazione di riferimento n. 2: OpenCode](#integrazione-di-riferimento-n-2-opencode) ·
[Integrazione di riferimento n. 3: Pi](#integrazione-di-riferimento-n-3-pi) ·
[Integrazione di riferimento n. 4: Codex](#integrazione-di-riferimento-n-4-codex)

## Il modello

Un'integrazione è una struct che implementa il trait `AgentIntegration`
(`agents/contracts/integration.rs`).

**Nucleo obbligatorio** (senza non esiste l'agente):

| Metodo | Scopo |
| --- | --- |
| `id()` | Id stabile, `[a-z0-9-]` senza trattini ai bordi. Compare in `--notify`, nelle cartelle del pacchetto, nell'API e nel campo `agent` dei task. Non si cambia più. |
| `display_name()` | Nome mostrato nell'interfaccia. |
| `detect(&Target)` | Rileva l'agente in un target (Windows o una distro WSL) e ritorna `Detection { found, version, path }`. Può lanciare processi: il core lo chiama fuori dal main thread, con timeout (`detection::DETECT_TIMEOUT`). |
| `interactive_command()` | Riga digitata nella shell del tab per avviare l'agente. Deve valere in PowerShell, cmd e bash (niente `$`, backtick, `%`, `!`). È anche la base dell'avvio integrato `builtin:<id>`. |

**Capabilities** (tutto il resto): `capabilities()` ritorna una struct
`Capabilities` con un campo `Option<&dyn Trait>` per ogni contratto
(`agents/contracts/capabilities.rs`). `Capabilities` **non ha `Default`**: ogni
integrazione elenca tutti i campi, `Some(self)` o `None`. Quando si aggiunge un
contratto al core, ogni integrazione smette di compilare finché non decide, ed è
voluto: non esistono implementazioni di default "non supportato" che nascondano
una lacuna. Il test di conformità controlla che `declared()` coincida con i campi
presenti.

Regola per chi integra: **dichiara solo ciò che sai fare davvero**. Un contratto
`None` è una scelta legittima e il core la gestisce (vedi la tabella di ogni
contratto); un contratto dichiarato ma fatto male è un difetto.

| Contratto | Campo | Trait | File del contratto |
| --- | --- | --- | --- |
| Pacchetto | `package` | `IntegrationPackage` | `contracts/package.rs` |
| Eventi degli hook | `hook_events` | `HookEvents` | `contracts/hook_events.rs` |
| Ripresa della sessione | `session_resume` | `SessionResume` | `contracts/session_resume.rs` |
| Automazione dei worker | `automation` | `WorkerAutomation` | `contracts/automation.rs` |
| Permessi dei worker | `worker_permissions` | `WorkerPermissions` | `contracts/worker_permissions.rs` |
| Skill del plugin | `plugin_skills` | `PluginSkills` | `contracts/plugin_skills.rs` |
| Skill utente | `user_skills` | `UserSkills` | `contracts/user_skills.rs` |
| Limiti di utilizzo | `usage_limits` | `UsageLimits` | `contracts/usage_limits.rs` |
| Consumi della sessione | `session_usage` | `SessionUsageReader` | `contracts/session_usage.rs` |
| Profilo di input | `input_profile` | `InputProfileSource` | `contracts/input_profile.rs` |
| Modelli | `models` | `ModelCatalog` | `contracts/models.rs` |
| Effort | `effort` | `EffortLevels` | `contracts/effort.rs` |
| Avvio interattivo dei Bot | `interactive_launch` | `InteractiveLauncher` | `contracts/interactive_launch.rs` |
| Instradamento su un proxy | `proxy_routing` | `ProxyRouting` | `contracts/proxy_routing.rs` |
| Delega dell'esplorazione | `exploration_delegation` | `ExplorationDelegation` | `contracts/exploration_delegation.rs` |
| Chat | `chat_bridge` | `ChatBridge` | `contracts/chat_bridge.rs` |

Il frontend non conosce i contratti per nome di agente: riceve i dati
dichiarativi (`agent_profiles`: contratti dichiarati, regole di input, dati di
ripresa, avviso sui limiti, testi dei permessi) e agisce su quelli.

### Registrata, abilitata, scelta, pronta

Aggiungere l'integrazione al registro (`INTEGRATIONS`) dice solo che **esiste**. Quello che l'utente
vede e usa dipende da quattro passi, tutti nel core: nessuno è codice dell'integrazione.

1. **Abilitata.** L'utente abilita le integrazioni da Impostazioni → Generale → Integrazioni
   (`integrations.json`, vedi `agents/enablement.rs`). Una integrazione appena registrata **non** si
   abilita da sola per chi ha già il file; al primo avvio (file assente) sono abilitate quelle con un
   pacchetto già installato, e se non ce n'è nessuna la prima del registro. Il predefinito è sempre fra
   le abilitate. Una disabilitata non compare in avvii, form dei task, scelte dei worker né in
   `get_workspace_settings.agents`.
2. **Scelta.** `registry::resolve_agent(explicit, workspace_agent, uso)` sceglie l'agente di ogni
   uso: prima la scelta esplicita (l'agente di un task o di un Bot), poi `Workspace.agent`, poi
   il predefinito globale. L'uso decide il contratto che l'integrazione deve dichiarare
   (`AgentUse::required`): oggi esiste solo `Worker` → `automation`. Una scelta sconosciuta,
   disabilitata o senza il contratto è un errore (`AgentUnavailable`: `unknown agent: <id>`,
   `<nome> is disabled: enable it in the integrations settings`, `<nome> does not support automated
   sessions`), **mai un ripiego** su un altro agente. Nel core non scrivere mai un
   `if agent == ...` per scegliere: passa dal risolutore.
3. **Pronta.** Per sapere se si può avviare qualcosa in un ambiente il core usa `Readiness`
   (`agents/readiness.rs`), nell'ordine: disabilitata, agente non trovato (`detect`), pacchetto non
   installato (`package.is_installed`), pacchetto di un'altra versione (`package.version` diverso da quello
   installato), pronta. Senza il contratto `package` conta solo il rilevamento. Il sondaggio lancia
   processi: è cache di 30 s e si azzera a ogni installazione o rimozione. Conseguenze per chi
   integra: `detect` deve essere affidabile e a tempo limitato, e `version` deve essere stabile e deve
   cambiare **solo** quando cambia ciò che si genera; una `version` instabile lascia l'integrazione
   per sempre “Da aggiornare” e i suoi task in attesa.
4. **Contratti dichiarati.** Cosa compare dipende da `capabilities()`:

| Cosa vede l'utente | Contratto che serve | Senza il contratto |
| --- | --- | --- |
| Scheda nelle Integrazioni, avvio `builtin:<id>` (“+ Terminale”) | solo il nucleo | — |
| Installa / Aggiorna / Rimuovi, stato “Pronto” | `package` | nessuna azione; pronta appena rilevata |
| Notifiche di fine lavoro, ripresa dei tab | `hook_events`, `session_resume` (con `package` per gli hook) | niente notifiche / ripresa |
| Skill del plugin nei Bot (un Bot con una skill del plugin) | `plugin_skills` (richiede `package`) | il Bot non può usare quell'agente: `does not ship the plugin skills` |
| Agente dei worker e dei task, campo **Agente** dei form | `automation` | non selezionabile; come agente del workspace o del task: `does not support automated sessions` |
| Elenco `agents` di `get_workspace_settings` (modelli, `rule_format`, prontezza) per l'Intake e Project Setup | nessuno: ci sono tutte le abilitate | — |
| Regole allow/deny dei worker per l'agente | `worker_permissions` | le regole sono rifiutate; `rule_format` è `null` |
| Suggerimenti di modello (form dei task, impostazioni dei worker, tool MCP), validazione del nome | `models` | nessun suggerimento; il nome vale solo come forma sicura |
| Voci “Bot” del menu di avvio (`bot:<id>`) e relativo avvio | `interactive_launch` | la voce c'è ma è bloccata: `<nome> non supporta l'avvio dei Bot.` |
| Sessioni dell'agente instradate dal proxy Headroom (Windows) | `proxy_routing` | l'agente parte sempre diretto, senza avvisi |
| Paragrafo di delega dell'esplorazione in `get_task` (revisione, ricerca, correzione di bug, refactoring, lavoro generico) | `exploration_delegation` | nessun paragrafo: il worker esplora da solo |
| Limiti di utilizzo, token per sessione, tasti propri | `usage_limits`, `session_usage`, `input_profile` | assenti |

L'ordine delle voci nel registro è l'ordine in cui si mostrano le integrazioni e quello da cui si parte la
prima volta; non decide più l'agente predefinito, che sceglie l'utente.

### I due canali tra agente e app

Due meccanismi dell'app, indipendenti dall'agente, sono ciò che l'integrazione
deve collegare all'agente:

- **Canale degli hook** (`src-tauri/src/ipc/`). L'agente esegue
  `<exe> --notify <evento> <agent_id>` ogni volta che succede qualcosa. Eventi
  ammessi: `session-start`, `finished`, `session-end`, `needs-input`,
  `permission-request` (`HookEventKind`); a parte c'è `chat`, che porta i frame della chat (capitolo 16)
  e non passa da `HookEvents`. L'exe legge le variabili
  `CLI_COMPANION_SESSION` (tab di appartenenza; senza, l'evento è ignorato con
  exit 0), `CLI_COMPANION_TOKEN` (il segreto di quella sessione, non un token globale dell'app) e `CLI_COMPANION_PORT`, che l'app imposta nel
  terminale (su WSL anche in `WSLENV`). Lo stdin dell'hook, se presente, passa da
  `HookEvents::normalize`. L'unico output ammesso su stdout è la decisione di
  blocco del fine turno. Dettagli in `docs/DESIGN.MD`, sezione `ipc/`.
- **Server MCP** (`src-tauri/src/mcp/`). L'agente avvia `<exe> --mcp` come server
  MCP stdio chiamato `cli-companion`. Eredita le stesse variabili d'ambiente del
  terminale: fuori da cli-companion espone zero tool. I tool (`get_task`,
  `complete_task`, `propose_tasks`, ...) dipendono dal ruolo della sessione
  (worker, revisore, sessione normale): vedi `docs/BOARD.MD`.

Un agente che non sa eseguire un comando a un evento, o non sa caricare un server
MCP, non può dichiarare `package` in modo utile: la maggior parte dei contratti
sotto dipende dal pacchetto.

## I contratti

Per ognuno: scopo, firma, cosa fa il core quando c'è e quando manca, quali test
di conformità (`agents/conformance.rs`) lo riguardano. I test girano su ogni
integrazione registrata e su una `FakeIntegration` (`agents/testing.rs`), e la
suite stessa è provata contro integrazioni volutamente rotte (`Flaw`).

### 1. Pacchetto: `IntegrationPackage`

**Scopo.** I file che l'app genera e installa *dentro* l'agente perché
l'agente parli con l'app: gli hook che chiamano `--notify`, la dichiarazione del
server MCP `cli-companion` (`<exe> --mcp`) e le skill dei preset.

**Firma** (`contracts/package.rs`).

```rust
fn version(&self, ctx: &InstallCtx, target: &Target) -> Option<String>;
fn files(&self, ctx: &InstallCtx, target: &Target) -> Result<Vec<PackageFile>, String>;
fn is_installed(&self, target: &Target, det: &Detection) -> bool;
fn install(&self, ctx: &InstallCtx, target: &Target, det: &Detection) -> Result<String, String>;
fn uninstall(&self, ctx: &InstallCtx, target: &Target, det: &Detection) -> Result<String, String>;
```

- `InstallCtx { exe, data_dir }` porta l'exe corrente (il comando degli hook) e la
  cartella dati; `exe_for(target)` lo traduce per WSL (`/mnt/c/...`),
  `plugin_root(agent_id, target)` dà la cartella del pacchetto generato:
  `<dati app>/agent-plugins/<id>/<target>/`.
- `version` e `files` sono **pure**: nessun processo, nessun disco. `version`
  deve cambiare quando cambiano gli hook, la dichiarazione MCP o le skill (per
  Claude Code è `<release>-h<hash>`): il core la confronta con quella installata
  per segnalare i pacchetti da aggiornare. `None` = non calcolabile, mai da
  aggiornare. L'hash si calcola con `fnv32` (`contracts/package.rs`, esportata da
  `agents`), la stessa funzione per tutte le integrazioni: non scriverne un'altra.
- `files` ritorna path relativi, con slash dritti, senza `..`, senza duplicati e
  senza BOM.
- `install`/`uninstall` ritornano il log dei passi. Il core li serializza per
  coppia (agente, target) con `with_target_lock`.

**Core con il contratto.** Interfaccia di installazione/rimozione/aggiornamento
(comandi `install_agent_plugin`, `remove_agent_plugin`, `agent_plugins_update`),
stato "installato" per ogni ambiente, avviso "da aggiornare".

**Core senza il contratto.** L'agente compare nell'elenco, ma `installed` è sempre
`false` e l'installazione risponde "non ha un pacchetto da installare". Senza
pacchetto non arrivano hook né MCP: niente notifiche di fine lavoro, niente
worker, niente preset.

**Conformità** (`package`): `version` non vuota, senza spazi e stabile su due
target; `files` riuscito per Windows e WSL; path relativi, con slash dritti, senza
`..`, senza duplicati, senza BOM.

### 2. Eventi degli hook: `HookEvents`

**Scopo.** Normalizzare lo stdin grezzo che l'agente passa all'hook in un
`HookEvent` neutro, e dire come si fa proseguire un turno che l'app ha bloccato.

**Firma** (`contracts/hook_events.rs`).

```rust
fn normalize(&self, kind: HookEventKind, raw: &str) -> HookEvent;
fn stop_block_output(&self, reason: &str) -> String;
```

- `HookEvent` ha solo campi opzionali: `agent_session_id`, `wait`,
  `message`, `already_continuing`, `background_work`, `start_source`, `end_reason`,
  `transcript_path`, `tool_name`, `tool_summary`. Si riempie ciò che l'agente
  fornisce. I nomi dei campi dell'agente (`session_id`, ...) restano nel file
  dell'integrazione.
- `wait` dice cosa aspetta l'agente in un `needs-input`, con un tipo neutro
  `WaitKind`: `Permission` (un dialogo di permesso), `Idle` (turno finito, la
  sessione aspetta da tempo un messaggio: non è ferma su un dialogo), `Question`
  (una domanda all'utente), `Other` (attesa non classificata). È l'integrazione a
  tradurre i propri tipi di notifica: Claude Code mappa `permission_prompt`,
  `idle_prompt` ed `elicitation_dialog`, e un tipo sconosciuto in `Other`. Il core
  non vede mai il valore grezzo: un worker in attesa `Idle` resta `running`, ogni
  altra attesa lo porta a `needs_input`, e un `needs-input` di attesa
  `Permission` che segue di poco un `permission-request` dello stesso tab è un
  duplicato e si scarta. Sul filo `notification_type` porta il nome del tipo
  neutro (`permission`, `idle`, `question`, `other`), scelto dal protocollo.
- `normalize` è tollerante: input vuoto o malformato dà un evento senza dettagli,
  mai un errore.
- `stop_block_output` è la riga scritta su stdout dall'hook di fine turno quando
  l'app risponde `{"block": "<motivo>"}` (un worker che chiude il turno senza
  aver chiamato `complete_task`): deve far proseguire l'agente. È l'unico
  output che `--notify` produce. Il formato lo decide l'integrazione: per
  Claude Code lo legge l'agente stesso, per OpenCode un plugin nostro (vedi
  l'ultima sezione).
- `permission_output` (facoltativo, default `None`) e' la riga scritta su stdout
  dall'hook di richiesta di permesso quando l'utente decide dalla card della chat:
  riceve un `PermissionVerdict` neutro (`Allow` o `Deny { message }`) e lo
  traduce nel formato dell'agente. `None` = l'hook non sa ricevere una decisione
  e l'agente chiede nel suo terminale. Claude Code scrive
  `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":..}}}`
  (mai `updatedPermissions`: niente "consenti sempre").

**Core con il contratto.** `--notify` legge lo stdin (tetto 1 MB) e lo passa a
`normalize`; l'app usa i dettagli per l'id della sessione dell'agente (ripresa),
il transcript (consumi), il testo dei permessi richiesti e per distinguere un
fine turno vero da uno bloccato o con lavoro in background.

**Core senza il contratto.** L'evento parte lo stesso, senza dettagli, e non c'è
mai output di blocco: le notifiche funzionano, ma niente id di sessione (la
ripresa non ha cosa riprendere), niente consumi e un worker che chiude il turno
senza consegnare non viene fatto proseguire.

**Conformità** (`hook_events`): per ogni `HookEventKind` gli input `""`,
`"not json"`, `"[]"`, `"{}"` danno `HookEvent::default()`; `stop_block_output("x")`
non è vuoto e contiene il motivo.

### 3. Ripresa della sessione: `SessionResume`

**Scopo.** Dire al frontend come riprendere la conversazione di un tab dopo il
riavvio dell'app. È solo dati: il frontend non sa nulla del modo in cui un agente
riprende una sessione.

**Firma** (`contracts/session_resume.rs`).

```rust
fn resume_spec(&self) -> ResumeSpec;
// ResumeSpec { command_names, strip_flags: Vec<ResumeFlag>, resume_template }
```

- `command_names`: nomi del programma (minuscolo, senza spazi); il primo è il
  canonico, usato quando il tab non sta eseguendo l'agente. Servono al frontend
  per riconoscere di quale agente è un tab dal comando di avvio.
- `strip_flags`: flag di ripresa/continuazione da togliere dal comando originale
  (`names` con il trattino, `takes_value`).
- `resume_template`: modello con i segnaposto `{command}` e `{id}`, ciascuno
  **una volta**.

L'id che sostituisce `{id}` è quello riportato dall'hook `session-start`
(`HookEvent::agent_session_id`): senza `hook_events` non c'è.

**Core con il contratto.** Il frontend salva l'id di sessione dell'agente e alla
riapertura rilancia il comando di ripresa.

**Core senza il contratto.** Il tab si riapre con il comando originale (o una
shell vuota): nessuna ripresa.

**Conformità** (`session_resume`): `command_names` non vuoto e minuscolo; il
programma del comando interattivo è tra i `command_names`; nomi dei flag che
iniziano con `-`; ogni segnaposto esattamente una volta; il comando risultante è
sicuro per la shell.

### 4. Automazione dei worker: `WorkerAutomation`

**Scopo.** Costruire il comando che avvia una sessione automatica (un worker del
Tasks Manager) senza utente.

**Firma** (`contracts/automation.rs`).

```rust
fn command(&self, env_kind: TargetKind, req: &AutomationRequest) -> Option<AutomationLaunch>;
// AutomationRequest { bootstrap_prompt, permission_mode, model, permissions_file, effort }
// AutomationLaunch  { command: String, env: Vec<(String, String)> }
```

- `bootstrap_prompt`: ASCII sicuro, garantito dal chiamante; chiede all'agente di
  chiamare `get_task`.
- `permission_mode`: `Plan` | `Default` | `AcceptEdits` | `Bypass`
  (`PermissionMode::ALL`, dal più restrittivo). L'integrazione mappa ciascun
  livello su ciò che l'agente offre.
- `model`: già validato (forma generica `validate::valid_model_shape` e `ModelCatalog::is_valid` dell'agente), ma l'integrazione **rivalida**.
- `effort`: `Option<Effort>`, vedi il contratto 12. L'integrazione lo riceve solo se lo dichiara e lo ammette; con `None` il comando resta identico.
- `permissions_file`: file di regole preparato dal contratto `WorkerPermissions`
  *della stessa integrazione*, già nel formato di path del target.
- Il risultato è un `AutomationLaunch` con due parti. `command` è digitato nella
  shell del tab: valido in PowerShell, cmd e bash. `None` = richiesta non
  rappresentabile in modo sicuro. Tutto ciò che non si può mettere letterale tra
  doppi apici si rifiuta (`is_shell_safe_path` per i path).
- `env` sono le variabili d'ambiente che il **core** imposta sul processo del tab
  *prima* che la shell parta (le prepara il backend per quel tab, `pty/staged_env.rs`,
  e `pty_spawn` le consuma una volta sola; il frontend non può impostarne). Per un
  agente che si configura con l'ambiente (modello, regole di permesso, file di
  configurazione) è il canale giusto: **niente sintassi di shell**, quindi vale
  uguale in PowerShell, cmd e bash, e i valori sono letterali (JSON compreso, senza
  escape). Su WSL attraversano il confine con `WSLENV`, con il flag `/u` (da
  Windows a WSL, valore invariato): il valore deve quindi essere **già nel formato
  di path del target** (un path del file di regole su WSL è `/mnt/c/...`, come per
  `permissions_file`). Le variabili arrivano a tutti i processi del tab, non solo
  all'agente.
- Validatori (`contracts/automation.rs`): il **nome** è `[A-Z_][A-Z0-9_]{0,63}` e
  non può essere riservato (`CLI_COMPANION_*`, `WSLENV`, `PATH`, `TERM`,
  `COLORTERM`); il **valore** è al massimo 32 KiB e senza caratteri di controllo
  (NUL, a capo, tab); nessun nome ripetuto. Il registro (`automation_command`) rifiuta
  un'integrazione che ne produce di non valide con l'errore inglese
  `<nome> returned an invalid environment variable for automated sessions: <NOME>`,
  senza ripiegare su altro. `first_invalid_env_name` applica le tre regole insieme.
- Il comando deve far partire l'agente **con il server MCP `cli-companion`
  utilizzabile senza conferme** (per Claude Code una regola di permesso sul
  server): un worker che non può chiamare `get_task` non fa nulla.

**Core con il contratto.** `automation_command(agent_id, env_kind, req)` è usato
dallo scheduler per avviare i worker con l'agente **del task**, e l'agente compare
come scelta per il workspace (Impostazioni → Worker) e per un task (campo **Agente**
dei form, tool MCP `propose_tasks`/`update_task`). Un task il cui agente non è
`Ready` nell'ambiente del workspace resta in coda finché lo diventa (vedi
“Registrata, abilitata, scelta, pronta”).

**Core senza il contratto.** `"<nome> does not support automated sessions"`: non si può
scegliere come agente di un task né del workspace, e i task non partono con quell'agente.
`registry::default_agent()` (il predefinito: la prima del registro finché l'utente non
sceglie) **deve** dichiarare `automation`: lo verifica la conformità. Se l'utente sceglie
come predefinito un agente senza `automation`, creare un task senza un agente esplicito (e
senza un agente del workspace) fallisce con quell'errore invece di ripiegare su un altro agente.

**Conformità** (`automation`): per ogni target e ogni `PermissionMode` esiste un
avvio il cui `command` contiene il prompt ed è sicuro per la shell, e le cui `env`
hanno nomi e valori validi e nessun nome duplicato (il messaggio dice target e
modalità); prompt con `" $ \` % ! \\` o a capo, o vuoto, rifiutati; modello valido
(il primo consigliato dal catalogo) accettato, modelli non validi (vuoto, spazi,
`;`, `"`, 65 caratteri) rifiutati; `permissions_file` con caratteri pericolosi
rifiutato, uno sicuro usato nel comando **oppure in una variabile d'ambiente**.

### 5. Permessi dei worker: `WorkerPermissions`

**Scopo.** Le regole allow/deny del workspace, nel formato che l'agente sa
leggere. Il core non conosce la sintassi delle regole: le valida, le scrive e le
descrive solo tramite questo contratto.

**Firma** (`contracts/worker_permissions.rs`).

```rust
fn rule_format(&self) -> RuleFormat;        // max_rules, max_rule_chars, example (inglese)
fn guide(&self) -> PermissionsGuide;        // testi dell'interfaccia (italiano)
fn validate_rules(&self, rules: &[String]) -> Result<Vec<String>, ValidationError>;
fn prepare(&self, data_dir: &Path, workspace_id: &str, env_kind: TargetKind,
           allow: &[String], deny: &[String]) -> Result<Option<String>, String>;
```

- `validate_rules`: trim, righe vuote e doppioni scartati, `Err` tipizzato
  (`ValidationError`) per l'interfaccia e per il modello.
- `prepare`: scrive (solo se cambia) un file nella cartella dati e ritorna il path
  per `AutomationRequest::permissions_file`; `None` se non ci sono regole; `Err`
  se il risultato non è usabile in modo sicuro in una riga di comando.
- `guide`: sintassi, avvertenza del bypass, segnaposto dei campi. Sono testi
  per l'utente, quindi in italiano; `RuleFormat::example` lo legge il modello
  (schema MCP): inglese.

**Core con il contratto.** `validate_worker_rules`, `worker_rule_format`,
`worker_permissions_file` (modulo `worker_rules.rs`) lavorano con l'integrazione
predefinita dei worker e con quella indicata dal task; la pagina Worker delle
impostazioni mostra la guida.

**Core senza il contratto.** Una lista vuota resta vuota; una lista con regole è
rifiutata con `ErrorCode::PermissionRulesUnsupported` (non verrebbero mai
applicate); `prepare` dà `None`; la guida è `null` e l'interfaccia non mostra i
campi delle regole.

**Conformità** (`worker_permissions`): forma delle regole completa; guida non
vuota; righe vuote scartate; l'esempio è una regola valida e invariata da
`validate_rules`; senza regole `prepare` dà `Ok(None)`.

### 6. Skill del plugin: `PluginSkills`

**Scopo.** Sessioni interattive guidate da una skill (Task Intake, Skill Wizard,
Project Setup), che partono solo come Bot (`bot:<id>`, `bots/launches.rs`). Il
catalogo è del core (`agents/presets.rs`, `PRESETS`, testi in
`agents/presets/<id>.md`, **in inglese**: li legge il modello).

**Firma** (`contracts/plugin_skills.rs`).

```rust
fn skill_path(&self, skill: &Preset) -> String;  // dove il pacchetto spedisce la skill
```

Il comando di avvio non è più qui: lo costruisce `InteractiveLauncher` (punto 13).

**Chi dichiara `plugin-skills` (campo `plugin_skills`) deve spedire nel proprio
pacchetto la skill di *ogni* voce di `PRESETS`**, al path `skill_path`, con
contenuto identico a `preset.skill_text()`. L'integrazione adatta solo il
*contenitore* (cartella, nome file, frontmatter che l'agente richiede), mai il
testo della skill, e deve poter invocare la skill dal primo prompt. Richiede
quindi `package`.

**Core con il contratto.** Un Bot con una skill del plugin può usare l'agente.
Gli avvii integrati (`launches.rs`) sono solo `builtin:<agent_id>`, nessuna voce
per le skill: nessun avvio per skill né sottomenu “Avvia con…”. Il comando
di ripristino del tab è quello interattivo (riprende la conversazione invece di
rieseguire la skill).

**Core senza il contratto.** Un Bot con una skill del plugin e questo agente
dà l'avviso `does not ship the plugin skills` (`bots/resolve.rs`) e la skill non
viene applicata.

**Conformità** (`plugin_skills`): richiede `package`; ogni skill di `PRESETS` è
spedita a `skill_path` con contenuto identico al catalogo; nessun controllo sul
comando (non esiste più).

### 7. Skill utente: `UserSkills`

**Scopo.** Dire dove l'agente legge le skill personali. L'app archivia le skill
dell'utente (`<dati app>/user-skills`, gestite dal preset Skill Wizard e dai tool
MCP `save_skill`/`list_skills`/`delete_skill`) e le sincronizza in queste cartelle.

**Firma** (`contracts/user_skills.rs`).

```rust
fn windows_dir(&self) -> Result<PathBuf, String>;       // cartella su Windows
fn wsl_home_subpath(&self) -> &'static str;             // relativa alla home Linux, slash dritti
```

**Core con il contratto.** `user_skills/targets.rs` aggiunge un target per
l'agente su Windows e in ogni distro in uso.

**Core senza il contratto.** Le skill non vengono copiate per quell'agente.

**Conformità** (`user_skills`): `wsl_home_subpath` non vuoto, relativo, senza
backslash né `..`.

### 8. Limiti di utilizzo: `UsageLimits`

**Scopo.** Le finestre di limite dell'abbonamento (5 ore, settimanale).

**Firma** (`contracts/usage_limits.rs`).

```rust
fn limits(&self, target: &Target) -> UsageLimitsReply;  // bloccante (rete)
fn notice(&self) -> &'static str;                       // avviso di affidabilità (italiano)
```

`UsageLimitsReply { state, five_hour, seven_day, message }` con `state` in
`ok | expired | unavailable | disabled | unsupported`.

**Core con il contratto.** Il comando `agent_usage_limits` interroga l'agente;
l'avviso `notice` compare accanto all'interruttore dei consumi.

**Core senza il contratto.** Stato `unsupported`, nessun avviso: l'interfaccia
non mostra i limiti di quell'agente. È la scelta giusta per un agente senza
abbonamento a finestre o con limiti non leggibili in modo affidabile.

**Conformità** (`usage_limits`): `notice` non vuoto.

### 9. Consumi della sessione: `SessionUsageReader`

**Scopo.** Token di una sessione letti dal transcript.

**Firma** (`contracts/session_usage.rs`).

```rust
fn session_usage(&self, target: &Target, transcript_path: &str) -> Result<SessionUsage, String>;
```

`transcript_path` arriva dall'evento hook (`HookEvent::transcript_path`) come
path visto dall'agente nel target. L'input è non fidato: va validato (vuoto e
`..` rifiutati). Bloccante (disco): il core lo chiama fuori dal main thread. Una
cache è interna all'integrazione.

**Core con il contratto.** Il comando dei consumi mostra token, contesto e modello.

**Core senza il contratto.** `Ok(None)`: nessun dato, nessun errore.

**Conformità** (`session_usage`): i path `""` e `"../x"` sono rifiutati.

### 10. Profilo di input: `InputProfileSource`

**Scopo.** Tasti propri dell'agente nel terminale, in forma dichiarativa. Oggi
l'unico evento è `ImagePaste` (incolla con appunti senza testo): al posto del
Ctrl+V il terminale invia la sequenza della regola.

**Firma** (`contracts/input_profile.rs`).

```rust
fn input_profile(&self) -> InputProfile;   // InputProfile { rules: Vec<InputRule> }
// InputRule { event: InputEvent, env_kind: Option<TargetKind>, send: String }
```

**Core con il contratto.** Il frontend lo legge all'avvio e lo risolve con
`resolveInputOverride`.

**Core senza il contratto.** Profilo vuoto: il terminale mantiene il comportamento
standard.

**Conformità** (`input_profile`): `send` non vuoto; nessuna regola duplicata per
(evento, ambiente).

### 11. Modelli: `ModelCatalog`

**Scopo.** I modelli che l'agente consiglia e la regola per riconoscerne il nome.
Il core non nomina nessun modello: sceglie per *fascia* (`ModelTier::Standard`
per il lavoro ben definito, `ModelTier::Strong` per progettazione, modifiche
rischiose e bug difficili).

**Firma** (`contracts/models.rs`).

```rust
fn suggested(&self) -> &'static [SuggestedModel];  // { id, label, tier }, in ordine di preferenza
fn default_model(&self) -> Option<&'static str>;   // None = decide l'agente
fn is_valid(&self, model: &str) -> bool;           // la regola dell'integrazione per un nome
fn available(&self, target: &Target) -> Vec<ModelOption>; // i modelli che l'agente offre adesso (default: suggested)
```

`available` è l'elenco che il composer della chat mostra: lo legge l'agente stesso (un suo
comando, come `pi --list-models` o `opencode models`, o il suo file di cache o il suo server, come
`models_cache.json` e `model/list` di Codex) nell'ambiente del tab, quindi senza nomi di versione nel codice.
Il core (`agents/choices.rs`) lo tiene in memoria un'ora per agente e ambiente, scarta i nomi
che `is_valid` rifiuta e, se l'elenco è vuoto, lascia il «predefinito dell'agente». Un
`ModelOption` può avere i suoi livelli di ragionamento (`efforts`, con `default_effort`); se sono
vuoti valgono quelli dell'agente. `suggested` resta per la scelta per fascia (worker, bot) e può
essere vuoto.

`is_valid` deve rifiutare tutto ciò che non è sicuro come singolo argomento di una
riga di comando (spazi, `$`, virgolette, backtick, `;`, `|`, `&`, a capo, vuoto).
Claude Code accetta alias e id completi, quindi usa la forma sicura
(`validate::valid_model`) invece di un elenco chiuso.

**Due livelli di regola.** La validazione di un nome di modello ha due barriere, e
non vanno confuse:

1. **Forma generica** (`validate::valid_model_shape`, core): ASCII con cifre,
   `.`, `_`, `-`, `/`, `:`, 1-128 byte, senza `-` o `/` iniziale, `/` finale o
   `//`. Nessun metacarattere di shell. La applicano il parsing delle specifiche
   dei task (`board/spec.rs`), il `pattern` dello schema degli strumenti MCP
   (`MODEL_SHAPE_PATTERN`) e il frontend (`src/lib/model.ts`). Non sa nulla di
   nessun agente: scarta solo ciò che non potrebbe mai essere un nome.
2. **Regola dell'agente** (`ModelCatalog::is_valid`): decide cosa è un modello di
   *quell'agente* (`provider/modello` per OpenCode, alias o id per Claude Code).
   La applicano la creazione e la modifica di un task, le impostazioni dei worker
   e `automation_command`.

La regola dell'agente sta **dentro** la forma generica: la conformità richiede che
ogni modello consigliato e il `default_model` la rispettino. Un agente il cui nome
di modello non passa la forma generica non può dichiarare `models` (si estende la
forma nel core, non la si aggira).

**Cosa deve dichiarare l'integrazione.**

- `suggested`: i modelli che vuole proporre, ciascuno con `id` (il nome come lo vuole il suo
  comando), `label` (il nome per l'utente) e `tier`. Dichiara **almeno un modello per fascia**
  (`Standard` e `Strong`): `tier_models` dà un consiglio per fascia solo se ci sono entrambe, e
  senza le descrizioni degli strumenti MCP restano generiche. L'ordine conta dentro la fascia: il
  primo è quello consigliato.
- `default_model`: il modello da usare quando nessuno lo sceglie. `None` significa che l'app non
  passa nessun modello e decide l'agente (è il caso di Claude Code).
- `is_valid`: la regola per riconoscere un nome. Non è un elenco chiuso (invecchierebbe a ogni
  nuovo modello): è una regola sulla forma, sicura come argomento di una riga di comando.

**Dove finisce, nel core.** Il frontend, i tool MCP e le skill dei preset non nominano mai un
modello: leggono il catalogo.

| Dove | Cosa usa |
| --- | --- |
| Impostazioni → Integrazioni | il contratto `Modelli` fra le funzioni dichiarate |
| Form del task e Impostazioni → Workspace → Worker | `suggested` come suggerimenti del campo modello, `default_model` come segnaposto |
| `get_workspace_settings.agents` | `models` (`id`, `label`, `tier`) e `default_model`, da cui Task Intake e Project Setup scelgono il modello per fascia |
| Tool MCP `propose_tasks` / `update_task` | `tier_models`: i nomi nelle descrizioni del campo `model` |
| Creazione e modifica di task, impostazioni dei worker | `model_is_valid` → `is_valid` |
| Avvio di un worker | `automation_command` rifiuta un modello non valido; il modello è quello del task, poi quello del workspace per l'agente (`worker_agents`), poi `default_model` |

I modelli sono sempre **quelli dell'agente del task**: un modello che l'agente non accetta viene
rifiutato (`invalid model for <nome>: <modello>`) e, cambiando agente nel form, il modello scritto
si svuota se il nuovo agente non lo consiglia.

**Core senza il contratto.** Nessun consiglio: i campi modello non hanno suggerimenti, le
descrizioni del campo `model` non fanno nomi e la validità è la sola forma sicura
(`validate::valid_model_shape`, il primo livello).

**Conformità** (`models`): id consigliati senza duplicati, con etichetta e validi
per `is_valid`; `default_model`, se presente, valido; consigliati e predefinito
dentro la forma generica `valid_model_shape`; `is_valid` rifiuta nomi
vuoti o con spazi, `$`, virgolette, backtick, `;`, `|`, `&`, a capo; se l'agente
dichiara anche `automation`, il comando di avvio accetta ogni modello consigliato
(Windows e WSL). Il test architetturale vieta i nomi dei modelli dell'agente fuori
dalla sua cartella, skill dei preset comprese.

### 12. Effort: `EffortLevels`

**Scopo.** Il livello di ragionamento del modello in una sessione automatica. Il vocabolario
è del core (`Effort`: `low` | `medium` | `high` | `xhigh` | `max`, in serde minuscolo ed
esportato nei bindings); ogni agente dichiara quali livelli sa applicare. I Bot e i worker
chiedono un `Effort`, mai un flag.

**Firma** (`contracts/effort.rs`).

```rust
fn levels(&self) -> &'static [Effort];                    // dal più basso, mai vuoto
fn command_args(&self, effort: Effort) -> Option<String>; // argomenti da aggiungere alla riga di comando
fn choices(&self, target: &Target) -> Vec<EffortOption>;  // i livelli che l'agente offre adesso (default: levels)
```

`choices` è il vocabolario dell'agente mostrato nel composer, anche più ampio di `Effort`
(`off`, `minimal`, `ultra`...): Pi li dichiara una volta nel suo modulo, Claude Code li legge da
`claude --help`, Codex dai livelli di ogni modello nella sua cache. Il cambio a sessione aperta
resta limitato all'enum `Effort`.

- `command_args` è chiamato solo con un livello di `levels`. Il testo del livello viene da
  `Effort::as_str`, mai da una stringa libera: nella riga di comando non finiscono valori
  fuori dall'enum.
- `WorkerAutomation::command` aggiunge `command_args(req.effort)` **solo se** `effort` è
  impostato: con `None` il comando è identico, byte per byte, a quello di prima.
- **Agente senza il contratto** (o livello che non dichiara): l'avvio non fallisce.
  `automation_command` toglie l'effort dalla richiesta, scrive un `log::warn!` e restituisce
  l'avviso in `AutomationStart::warnings` (accanto al comando, in `launch`), così il
  chiamante lo mostra. L'integrazione non vede mai un effort che non ha dichiarato.
- Al frontend: `IntegrationInfo.effort_levels` elenca i livelli di ogni agente (vuoto senza il
  contratto), così l'interfaccia nasconde il selettore; il contratto compare anche fra le
  `capabilities` come `effort`.

**Conformità** (`effort`): almeno un livello, senza doppioni; il contratto `automation` è
richiesto; gli argomenti di ogni livello sono sicuri per la shell e compaiono nel comando di
automazione, su Windows e WSL.

**Claude Code.** Dichiara tutti e cinque i livelli: `--effort <livello>`, in coda al comando
(dopo `--model`). **OpenCode** non lo dichiara.

### 13. Avvio interattivo dei Bot: `InteractiveLauncher`

**Scopo.** Aprire un terminale interattivo *da un Bot* (`bots/agent.rs`): agente, modello,
effort e skill li sceglie il Bot e il comando lo costruisce il backend, mai una stringa
statica (come era per i preset, oggi rimossi: la skill del plugin passa da qui).

**Firma** (`contracts/interactive_launch.rs`).

```rust
fn launch(&self, req: &InteractiveRequest) -> Option<InteractiveLaunch>;
fn applies_instructions(&self) -> bool;
// InteractiveRequest { model: Option<&str>, effort: Option<Effort>, skill: Option<LaunchSkill>,
//                      instructions_file: Option<&str> }
// LaunchSkill        { Plugin(&str), User(&str) }
// InteractiveLaunch  { command: String, restore_command: String, env: Vec<(String, String)>,
//                      restore_env: Vec<(String, String)> }
fn is_safe_launch_token(value: &str) -> bool;   // funzione libera del contratto
```

- `command` è digitato nella shell del tab: valido in PowerShell, cmd e bash, e parte da
  `interactive_command()`. Contiene modello, effort e skill.
- `restore_command` tiene modello ed effort ma **mai la skill**: il tab si riapre
  riprendendo la conversazione, non rieseguendo la skill (come il ripristino dei preset).
- `restore_env` sono le variabili che il tab ripristinato dopo un riavvio rimette sul processo
  quando `restore_command` non basta a conservare le scelte del Bot (OpenCode: il modello).
  Mai la skill; stesse regole di `env`; vuota se il comando di ripristino basta (Claude Code).
- `env` segue le regole di `AutomationLaunch::env` (nomi e valori validi, nessun doppione,
  percorsi già nel formato del target); il core le prepara per quel tab (`pty/staged_env.rs`).
- **Carattere sicuro.** Ogni valore digitato nella riga (modello, nome della skill) deve
  superare `is_safe_launch_token`, lo stesso insieme di `--model` (`valid_model`: ASCII
  alfanumerico, `.`, `_`, `-`, 1-64 caratteri); altrimenti `None`. Un agente con una regola
  propria per i modelli (`ModelCatalog::is_valid`) la applica in aggiunta.
- `None` = richiesta non rappresentabile in modo sicuro: il core lo mostra come “caratteri
  non ammessi” e **non ripiega** su un avvio senza modello o skill.
- **Effort.** Il core consegna `effort` solo se `EffortLevels` dell'agente lo ammette; con un
  agente senza il contratto lo toglie e lo segnala in inglese fra gli avvisi
  (`bots::resolve::resolve_bot`). Chi non lo dichiara può quindi ignorarlo.
- **Istruzioni di sistema.** `instructions_file` è un file scritto dall'app nella sua cartella
  dati (oggi la variante interattiva dello standard di ingegneria, per i Bot con `work`), già
  nel formato di path del target: l'agente lo aggiunge alle proprie istruzioni di sistema con
  il suo meccanismo documentato, sia nell'avvio sia nel ripristino (`restore_command` o
  `restore_env`), mai come primo prompt. Un path che non supera `is_shell_safe_path` dà `None`.
  `applies_instructions` dichiara se l'agente lo sa fare: se è `false` il core non lo consegna,
  il Bot parte senza e l'avviso in inglese `<nome> does not support system instructions: the
  engineering standard is not applied` finisce fra gli avvisi del lancio.

**Core con il contratto.** `bots/launches.rs` (puro) produce le voci del menu di avvio
`bot:<id del Bot>` (una per Bot abilitato, con agente effettivo e un eventuale motivo di
blocco in italiano) e, per il Bot scelto, il lancio pronto (`BotTabLaunch`). I comandi Tauri
sono `bot_launches` (economico, nessun processo) e `bot_interactive_launch`, che il
frontend chiama con la chiave del tab che sta per aprire: valida il tab, risolve il Bot con
l'agente del workspace (o il predefinito), verifica che una skill utente esista ancora e,
se `env` non è vuota, la prepara con `pty::stage_env` perché `pty_spawn` la applichi. La
prontezza dell'agente nell'ambiente la valuta il frontend.

**Ripristino.** Al riavvio il frontend chiama `bot_restore_env` per ogni tab con `launchId`
`bot:<id>` (`app/botRestore.ts`) prima di aprirlo: il backend rimette in `pty::stage_env` la
`restore_env` del Bot (`bots::launches::build_bot_restore`), senza ricaricare la skill. Se il Bot
non esiste più o il suo agente è cambiato, il tab riparte comunque con il comando salvato e
l'utente riceve un avviso (mai un ripiego silenzioso).

**Core senza il contratto.** La voce del Bot è bloccata con `<nome> non supporta l'avvio dei
Bot.` e il lancio fallisce con lo stesso messaggio.

**Conformità** (`interactive_launch`): per ogni combinazione di modello (nessuno e i
consigliati), effort (nessuno e i livelli dichiarati) e skill (nessuna, ogni skill del plugin se
`plugin_skills`, una skill utente se `user_skills`) esiste un avvio; `command` e `restore_command`
sono sicuri per la shell e partono da `interactive_command()`; senza skill coincidono; il
ripristino non contiene mai la skill (nemmeno in `restore_env`); `env` e `restore_env` sono valide; gli argomenti dell'effort
dichiarato compaiono in entrambe le righe. Nomi di skill con `$`, `"`, spazi o vuoti e un
modello come `a b;x` sono rifiutati. Se `applies_instructions`, un file di istruzioni sicuro
compare nell'avvio e nel ripristino (nella riga o nell'ambiente) e uno con `$` è rifiutato.

**Claude Code.** `claude --dangerously-skip-permissions [--model <m>] [--effort <livello>]
[--append-system-prompt-file "<file>"] ["/cli-companion-notify:<id>" | "/<nome>"]`: nessuna
`env`. Il flag è nell'help della CLI (`claude --help`, voce `--bare`), aggiunge il file al prompt
di sistema predefinito e resta in `restore_command`; la CLI si ferma se il file non esiste.
**OpenCode.** Il TUI non ha `--model`: il modello (validato da `ModelCatalog::is_valid`)
passa da `OPENCODE_CONFIG_CONTENT` con il solo `{"model":"…"}` (niente permessi né agente
di partenza: un tab interattivo conserva la configurazione dell'utente). La skill, di plugin
o dell'utente, è il primo prompt dei preset (`--prompt "Use the skill tool to load the
skill <id>, then follow its instructions."`); `restore_command` è `opencode --standalone` e `restore_env` ripete `OPENCODE_CONFIG_CONTENT`.
Il file di istruzioni va nella stessa variabile come `{"instructions":["<file>"]}` (documentazione
v2 "Instructions": un path assoluto è usato com'è scritto e le istruzioni configurate seguono gli
`AGENTS.md`). L'effort è ignorato: OpenCode non dichiara `EffortLevels`.

### 14. Instradamento su un proxy: `ProxyRouting`

Con Headroom attivo (impostazioni globali, solo su Windows) il core sa dove sta il proxy
locale ma non come un agente sceglie l'endpoint delle sue richieste: lo chiede al contratto.

**Firma** (`contracts/proxy_routing.rs`).

```rust
pub struct ProxyTarget {
    pub base_url: String,        // http://127.0.0.1:<porta>, senza "/" finale
    pub openai_upstream: String, // upstream OpenAI effettivo del proxy, senza "/" finale
}

pub trait ProxyRouting: Sync {
    fn proxy_env(&self, proxy: &ProxyTarget) -> Option<Vec<(String, String)>>;
}
```

`proxy_env` restituisce le variabili d'ambiente da aggiungere al lancio perché l'agente usi
`base_url` (`None` = non instradabile: la sessione parte diretta, senza avvisi).
`openai_upstream` è l'URL a cui il proxy inoltra le richieste in formato OpenAI (campo
**Upstream OpenAI** delle impostazioni di Headroom, predefinito `https://api.openai.com`): serve a
un agente che deve riconoscere i propri provider OpenAI da ridirezionare. Headroom compone
l'URL inoltrato come `<upstream><percorso ricevuto>` (`/v1/chat/completions` →
`<upstream>/v1/chat/completions`), quindi l'upstream non ha `/v1`.

**Core.** `headroom::launch_env` risolve l'integrazione dall'id e usa `capabilities().proxy_routing`:
senza contratto, o con `None`, nessun cambiamento e nessun avviso. Se una delle variabili restituite è
già impostata nell'ambiente dell'app, la sessione parte senza proxy e con un avviso che la nomina.
Il core non conosce nessun nome di variabile.

**Conformità** (`proxy_routing`): le variabili restituite hanno nomi e valori validi come quelle di
`AutomationLaunch.env` (`is_valid_env_name`, `is_valid_env_value`, senza doppioni, quindi niente
prefisso riservato `CLI_COMPANION_`) e un `Some` non è vuoto.

**Claude Code.** `ANTHROPIC_BASE_URL=<base_url>`. **OpenCode.** Non dichiarato. **Pi.** Vedi
l'integrazione di riferimento n. 3.

### 15. Delega dell'esplorazione: `ExplorationDelegation`

I worker automatici girano spesso su modelli costosi e sprecano token esplorando il repository.
Se l'agente sa far partire un sotto-agente economico e di sola lettura, il core gli
suggerisce di affidargli i giri larghi e di tenere nel proprio contesto solo le conclusioni.
La politica (a quali task e con quali parole) sta nel core; all'integrazione resta la meccanica.

**Firma** (`contracts/exploration_delegation.rs`).

```rust
pub trait ExplorationDelegation: Sync {
    /// Come il worker avvia l'esploratore, come frase che completa "To delegate, ...".
    fn explorer_invocation(&self) -> String;
}
```

**Core.** `automation/exploration.rs` aggiunge in coda a `instructions` di `get_task` (dopo la riga
della skill e dopo le regole del workspace) il paragrafo `board/prompts/exploration_delegation.md`
(`texts::exploration_delegation`, con `{invocation}` sostituito), ma solo se il task ne ha bisogno e
`registry::find(&task.agent)` dichiara il contratto. Ne hanno bisogno: i task `review` (sempre); i
task `plan` senza skill o con la skill del plugin `code-research`; i task `work` senza skill o con
`bug-fix` o `safe-refactor`. Ogni skill dell'utente e ogni altra skill del plugin (`code-answer`,
`test-qa`, `docs-writer`, `git-ops`, `release-prep`, `task-intake`) esclude il paragrafo. In pratica ricevono
il paragrafo i Bot Reviewer, Planner, Researcher, General, Bug Fixer e Refactorer. Il paragrafo dice di
non delegare il giudizio che il task richiede (leggere i diff in revisione, trovare la causa, scegliere
la modifica, scrivere specifica o codice) e di verificare le righe citate prima che una conclusione
guidi una decisione.

**Conformità** (`exploration_delegation`): l'invocazione non è vuota, è su una sola riga e senza `\r`.

**Claude Code.** "call the Agent tool with subagent_type `cli-companion-notify:explorer`"
(`claude_code/exploration.rs`). Il sotto-agente `explorer` è un file del plugin,
`agents/explorer.md` (sorgente `claude_code/explorer.md`, in inglese, normalizzato a LF): modello `haiku`,
strumenti `Read, Grep, Glob`. Niente Bash apposta: una chiamata a Bash potrebbe fermare un worker non
presidiato su una richiesta di permesso. Il testo entra nella versione del plugin (`plugin_version`),
altrimenti Claude Code terrebbe in cache il plugin vecchio. **OpenCode e Pi.** Non dichiarato.

### 16. Chat: `ChatBridge`

La vista Chat mostra la sessione di un tab come conversazione (messaggi, chiamate agli strumenti con i diff,
permessi, lista di cose da fare) accanto al terminale, che resta la sorgente di verità. L'integrazione sa
leggere la sessione del proprio agente (hook, trascrizione, server locale) e la traduce in un modello neutro;
il core lo normalizza, lo tiene per tab e lo inoltra al frontend. Nel pannello del tab compare il selettore
"Terminale | Chat" solo se l'agente del tab dichiara il contratto.

**Firma** (`contracts/chat_bridge.rs`; i tipi di scambio sono in `chat/model.rs`).

```rust
/// Il terminale che sta per aprirsi (`prepare_launch`): serve a un agente per avviargli un processo di supporto.
pub struct LaunchContext {
    pub tab_id: String,
    pub target: Target,
    /// Cartella di partenza del terminale, nel formato del target.
    pub dir: String,
    /// L'ambiente che avrà il terminale (identità e segreto della sessione, variabili chieste dall'integrazione): un
    /// processo di supporto lo eredita. Contiene un segreto: mai nei log.
    pub env: Vec<(String, String)>,
}

pub struct ChatContext {
    pub tab_id: String,
    pub target: Target,
    /// Transcript della sessione (path come lo vede l'agente), se un hook del tab l'ha già indicato.
    pub transcript_path: Option<String>,
    /// Il terminale del tab: l'adattatore decide cosa scrivere, il core sa solo dove.
    pub terminal: Arc<dyn TerminalInput>,
}

pub trait TerminalInput: Send + Sync {
    fn write(&self, data: &[u8]) -> Result<(), String>;
    /// Scrive dopo `delay`, da un altro thread (l'Invio dopo un incolla).
    fn write_after(&self, delay: Duration, data: Vec<u8>);
}

/// Dove l'adattatore invia gli eventi (da qualunque thread; si clona).
#[derive(Clone)]
pub struct ChatSink(/* Arc<dyn Fn(ChatEvent) + Send + Sync> */);
impl ChatSink { pub fn new(f: impl Fn(ChatEvent) + Send + Sync + 'static) -> Self; pub fn emit(&self, event: ChatEvent) }

pub trait ChatBridge: Sync {
    /// Cosa sa fare la chat di questo agente. Stabile e pura.
    fn features(&self) -> ChatFeatures;
    /// Lato `--notify chat`: riduce lo stdin grezzo di un hook a un frame compatto e già limitato
    /// (`None` = niente da spedire). Pura e tollerante: stdin malformato dà `None`.
    fn hook_frame(&self, raw: &str) -> Option<serde_json::Value>;
    /// Apre la sorgente di un tab; gli eventi vanno a `sink`. Puo' bloccare.
    fn open(&self, ctx: ChatContext, sink: ChatSink) -> Result<Box<dyn ChatSession>, String>;
    /// Il terminale sta per aprirsi: l'agente puo' avviare un processo di supporto (senza attenderlo) e chiedere
    /// variabili per la shell (nome valido per `is_valid_env_name`: niente `CLI_COMPANION_*`). Di base niente.
    fn prepare_launch(&self, ctx: &LaunchContext) -> Result<Vec<(String, String)>, String>;
    /// La riga di avvio che sta per essere scritta nella shell, riscritta per usare cio' che `prepare_launch` ha
    /// avviato. Puo' attendere; di base la riga torna com'e'.
    fn launch_command(&self, tab_id: &str, command: &str) -> Result<String, String>;
    /// Il terminale e' finito (o l'app esce): ferma cio' che `prepare_launch` ha avviato. Idempotente.
    fn release_launch(&self, tab_id: &str);
    /// Corpo di `cli-companion --chat-bridge <agente>`, per gli agenti la cui sessione esce verso l'app da un
    /// processo che resta vivo. Ritorna quando l'agente chiude lo stdin. Di base: errore (nessun ponte).
    fn relay(&self, uplink: &dyn ChatUplink) -> Result<(), String>;
}

/// Il canale del processo ponte verso l'app: un frame alla chat del tab, con il segreto del tab, come `--notify chat`.
pub trait ChatUplink {
    /// Spedisce `frame` e aspetta che l'app l'abbia elaborato (o un timeout breve). `Err` = app non raggiungibile.
    fn send(&self, frame: serde_json::Value) -> Result<(), String>;
}

pub trait ChatSession: Send + Sync {
    fn snapshot(&self) -> Result<Vec<ChatItem>, String>;
    fn send(&self, command: ChatCommand) -> Result<(), String>;
    /// Un frame di un hook del tab (da `hook_frame`), da qualunque thread e in qualunque ordine.
    fn on_frame(&self, frame: &serde_json::Value);
    /// Idempotente.
    fn close(&self);
}
```

**Il modello** (`chat/model.rs`, DTO esportati in `src/bindings/`).

- `ChatItem`: `User`, `Assistant`, `Reasoning`, `Tool` (con `FileDiff`), `Permission`, `Question`, `Todo`,
  `Notice`, `TurnEnd`. Ogni elemento ha un `id` non vuoto: un nuovo `Upsert` con lo stesso id lo
  sostituisce al suo posto, quindi ripetere un evento è innocuo.
- `ChatEvent`, lo stesso tipo dall'adattatore all'hub e dall'hub al frontend: `Snapshot` (sostituisce la
  lista), `Upsert`, `AppendText` (testo in streaming di `Assistant`/`Reasoning`), `Remove`, `Closed`
  (la sorgente è finita, la lista resta leggibile).
- `ChatCommand` (solo Rust, dal core alla sessione): `Send`, `Interrupt`, `ReplyPermission`.
- `ChatFeatures { permission_reply, interrupt }`: cosa si può fare dalla chat; il core rifiuta i comandi
  che l'agente non dichiara, la UI li disabilita.

**Core.** `chat/hub.rs` (`ChatHub`, uno stato gestito da Tauri) tiene una chat per tab:

1. `chat_open` (`chat/commands.rs`, sul thread bloccante) risolve l'agente con `registry::find`, rifiuta
   chi non dichiara il contratto, ricava il `Target` dal workspace del tab (serve un terminale vivo) e
   chiama `ChatBridge::open` **senza tenere lock dell'hub**. Subito dopo legge `ChatSession::snapshot`; il
   primo evento sul `Channel` è sempre uno `Snapshot`. Una seconda apertura dello stesso tab con lo stesso
   agente sostituisce il canale e rimanda lo `Snapshot` senza riaprire la sessione; con un altro agente chiude
   prima la sessione precedente.
2. Gli eventi dell'adattatore (`ChatSink::emit`, qualunque thread) passano da `chat/state.rs`
   (`ChatState::apply`, logica pura): normalizza, scarta ciò che non cambia nulla (un `Upsert` uguale, un
   `AppendText` su un id sconosciuto) e restituisce gli eventi da inoltrare.
3. `chat_send`, `chat_interrupt`, `chat_reply_permission` validano e raggiungono `ChatSession::send` come
   `ChatCommand`, sul thread bloccante. Una risposta a un permesso passa solo se il permesso è ancora
   `Open` e la decisione è fra le sue `options`; se la card è dell'hub (sotto) la risposta va all'hook
   in attesa, mai alla sessione.
4. `chat_set_view` dice all'hub se il tab mostra la chat o il terminale (il frontend lo chiama a ogni
   cambio di vista; di default è il terminale).
5. `chat_close` e la fine del terminale del tab (`pty/mod.rs`) chiamano `ChatSession::close`; anche
   l'uscita dall'app chiude tutte le chat. Dopo la chiusura i comandi falliscono.

**Limiti applicati dall'hub** (`chat/limits.rs`): al massimo 1000 elementi per tab (i più vecchi escono con un
`Remove`), 64 KiB per ogni campo di testo, 128 KiB per il diff di un file, 50 diff per strumento, 100 voci di
todo, 100 risorse per permesso, 50 scelte per domanda, id di al più 128 byte, 16 KiB per un messaggio
dell'utente. Il testo si taglia su un confine di carattere e l'elemento porta `truncated`; un `AppendText` che
supererebbe il limite diventa un `Upsert` dell'elemento intero con `truncated`, poi i delta successivi
vengono ignorati. L'adattatore non deve preoccuparsene: emette il testo completo e basta.

**Conformità** (`chat_bridge`): `features()` è stabile fra due chiamate e il contratto richiede
`hook-events` (il frontend riconosce l'agente del tab dai suoi eventi, e il selettore dipende da quello).
La `FakeIntegration` implementa il contratto con `FakeChat` (`agents/testing_chat.rs`): i test dell'hub
pilotano il sink e leggono i comandi ricevuti.

**Permessi dagli hook** (`chat/permissions.rs`). Un `permission-request` ammesso arriva prima al
frontend e all'automazione come `needs-input` (pallino arancio, "Serve a te"), poi a
`IpcHandler::permission_request`, che chiama `ChatHub::ask_permission` dal thread della connessione.
Se la chat del tab è aperta con lo stesso agente, dichiara `permission_reply` ed è in vista, l'hub
pubblica una card `Permission` (id `permission:hook:<n>`, opzioni `Once`/`Reject`, mai `Always`) e
aspetta il clic; altrimenti risponde subito senza decisione. La richiesta si trattiene solo se l'hook
dell'agente sa ricevere la decisione (`HookEvents::permission_output` dà una riga): per un agente il cui hook
non la riceve (OpenCode: il plugin ignora l'esito) la card viene dalla sorgente della chat, e una seconda card
per la stessa richiesta confonderebbe. L'attesa finisce senza decisione al
passaggio al terminale, alla chiusura della chat o del tab, alla fine della sorgente, dopo 280 s
(`PERMISSION_WAIT`) o quando l'hook chiude la connessione; la card passa a `in-terminal` (l'agente
mostra il suo dialogo) o `expired` (l'hook non aspetta più). `Nega` arriva all'agente con un
`message`. Data una decisione, l'automazione la tratta come un Invio nel terminale e il frontend
riporta il tab a "al lavoro". Le richieste trattenute insieme sono al più 8 (ognuna occupa una
connessione del canale). Il `needs-input` del dialogo che compare dopo il rilascio è un duplicato
e si scarta (il cancello riapre la sua finestra di 60 s al rilascio).

**Frame degli hook.** Per gli agenti che parlano con hook c'è un secondo evento sul canale, `chat`
(`<exe> --notify chat <agent_id>`): il client passa lo stdin a `ChatBridge::hook_frame` e spedisce il frame in
`NotifyPayload.chat`, senza attendere risposta e senza mai fallire (un frame perso non deve far comparire
"hook failed" nel TUI). Il server non lo manda né al frontend né all'automazione: l'hub lo consegna a
`ChatSession::on_frame` della chat aperta del tab, se c'è e se l'agente coincide. L'hub ricorda anche
l'ultimo `transcript_path` visto in un qualunque hook ammesso del tab e lo passa in
`ChatContext.transcript_path` all'apertura (lo dimentica con il terminale).

**Lancio con un processo di supporto** (`chat/launch.rs`, `chat/launch_book.rs`). Un agente che legge la sessione
da un processo a parte (il server locale di OpenCode, a cui si collega anche il suo TUI) deve averlo prima del
terminale e riscrivere la riga di avvio con il suo indirizzo. Quattro passi, tutti neutri per il core:

1. il frontend annuncia il lancio (`chat_stage_launch(agent_id, tab_id)`) prima di aprire il terminale di un avvio
   integrato o ripristinato; i Bot lo annunciano dal backend (`bot_interactive_launch`, `bot_restore_env`). Un
   agente senza chat non ha nulla da preparare e l'annuncio non fa nulla;
2. `pty_spawn` (`pty/mod.rs`) chiede all'agente di prepararsi (`prepare_launch`) con l'ambiente che avrà la shell
   (segreto di sessione compreso: il processo di supporto vede ciò che vede l'agente); le variabili che l'agente
   restituisce vanno nell'ambiente della shell, validate come quelle di `staged_env`. Un errore non ferma il
   terminale: parte senza chat e `open` riporta il motivo. Lo stesso se una variabile non è ammessa (nome
   riservato come `CLI_COMPANION_*`, valore con caratteri di controllo): il core registra il solo nome con
   `log::warn!`, ferma ciò che l'agente ha avviato e scarta la preparazione, così la riga resta quella originale e
   la chat riporta il motivo. Un nome riservato nel codice dell'agente è quindi un errore da cogliere nei test:
   ogni integrazione prova che i nomi delle sue variabili passano `is_valid_env_name`;
3. prima di scrivere la riga nella shell, `TerminalView` la passa a `chat_launch_command(tab_id, command)`
   (`ChatBridge::launch_command`): la riga salvata nella sessione per il ripristino resta quella originale, perché
   l'indirizzo cambia a ogni avvio. Se l'agente non risponde o fallisce, si scrive la riga originale;
4. alla fine del flusso della shell (`close_tab`) o all'uscita dell'app, `release_launch` ferma il processo.

`LaunchBook` ricorda quali tab hanno annunciato un lancio e quale agente li ha preparati, per chiamare l'agente giusto
nei passi 3 e 4. Un tab senza annuncio (shell, avvio personalizzato, worker) non cambia.

**Processo ponte** (`cli-companion --chat-bridge <agente>`, `ipc::run_chat_relay`). Per un agente che ha già un suo
codice dentro il terminale (un'estensione) e vuole dire alla chat cosa succede in continuo, senza che quel codice
apra socket verso l'app (in WSL il loopback della distro non è quello dell'app). L'estensione lancia il ponte come
figlio con stdin e stdout in pipe; il ponte è un exe dell'host dell'app (in WSL lo avvia l'interop, come
`--notify`) e manda i suoi frame con il `ChatUplink` che il core gli dà (`ChatBridge::relay`). Fuori da un
terminale di cli-companion (niente tab valido o segreto) esce subito con 0. Il core non sa cosa passa: i frame
arrivano alla `ChatSession::on_frame` della chat aperta, che li valida.

**Scrivere nel terminale.** L'adattatore pulisce il testo con `pty::keys::sanitize` (niente ESC né caratteri
di controllo), lo incolla con `pty::keys::paste` (bracketed paste: il primo carattere non è mai una
scorciatoia) e dà l'Invio con `write_after(SUBMIT_DELAY, ..)`, perché un TUI può leggere un `
` arrivato con
il testo come parte dell'incolla.

**Stato attuale.** Claude Code dichiara il contratto (`agents/claude_code/chat/`, sorgente: hook e transcript);
OpenCode pure (`agents/opencode/chat/`, sorgente: il server privato del tab, vedi la sua sezione); Pi pure
(`agents/pi_agent/chat/`, sorgente: l'estensione e un processo ponte, vedi la sua sezione 15); gli altri no
(`chat_bridge: None`) e il selettore non compare per loro. Le note che seguono, fino alla procedura, descrivono
Claude Code; OpenCode e Pi hanno la loro sezione più avanti (sorgente diversa dagli hook).

- *Come.* Il plugin aggiunge hook `--notify chat claude-code` (stessa forma exec e `timeout: 10`, senza
  matcher) su `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`, `Stop` (secondo hook nel
  gruppo, dopo `finished`), `StopFailure`, `TaskCreated`, `TaskCompleted` e `MessageDisplay`; solo
  quest'ultimo è `async` (scatta a ogni gruppo di righe della risposta e non deve rallentare il TUI).
  `frame.rs` (client) limita ogni campo e converte `structuredPatch` in diff unificato; `mapping.rs` (app)
  produce elementi con id stabili e upsert idempotenti (un Pre arrivato dopo il suo Post non fa regredire lo
  strumento; `MessageDisplay` si ricompone per `message_id` anche fuori ordine; `Stop` ha il testo
  definitivo). La storia si legge una volta, all'apertura, dal transcript JSONL (ultimi 32 MiB, righe
  rotte o sconosciute saltate); non c'è una lettura continua perché `MessageDisplay` porta già il testo.
- *Cosa si perde.* Lo streaming a token (il testo arriva per righe intere), il ragionamento dal vivo
  (compare solo nella storia, se il transcript lo contiene), gli interni dei sotto-agenti (si vede la loro
  chiamata Task/Agent).
- *Permessi.* `PermissionRequest` ha `timeout: 300` e, con la chat in vista, diventa una card
  Consenti / Nega (`permission_reply: true`). In vista Terminale il dialogo del TUI compare subito, come
  prima. I tab interattivi partono con `--dangerously-skip-permissions`: le card servono soprattutto ai
  worker con `--permission-mode`.
- *WSL.* Gli hook girano via interop come gli altri e il transcript si legge da `\wsl.localhost`. Se il
  transcript non è leggibile (percorso non valido, file assente) la chat mostra un avviso e lavora dai soli
  hook.

## Procedura passo passo

1. **Leggi l'integrazione di riferimento.** `agents/claude_code/` ha un file per
   contratto (`package.rs`, `hook_events.rs`, `resume.rs`, `automation.rs`,
   `permissions.rs`, `plugin_skills.rs`, `skills.rs`, `usage_limits.rs`,
   `session_usage.rs`, `input_profile.rs`, `models.rs`, `effort.rs`, `interactive_launch.rs`,
   `proxy_routing.rs`, `exploration.rs`, e `chat.rs` se dichiara la chat) più il rilevamento in `mod.rs`.
   Copia la *struttura*, non i dettagli.
2. **Studia l'agente.** Per ogni contratto che vuoi dichiarare, scrivi su carta come
   l'agente lo realizza e *dove lo hai letto* (documentazione ufficiale, non
   memoria). Ciò che non è documentato si verifica a mano prima di scriverlo nel
   codice (vedi il punto 8).
3. **Crea la cartella `src-tauri/src/agents/<nome>/`** con `mod.rs`: una struct
   unit (`pub struct MioAgente;`), le costanti (`AGENT_ID`, comando interattivo,
   nomi propri dell'agente) e `impl AgentIntegration`. `capabilities()` elenca
   **tutti** i campi: `Some(self)` per i contratti implementati, `None` per gli
   altri. Un file per contratto, con i test del file in fondo.
4. **Rilevamento.** `detect` usa `target.run_timeout(.., DETECT_TIMEOUT)` e
   `parse_version`; su WSL risolvi il path assoluto con
   `resolve_wsl_command_cached` (scarta i programmi Windows visibili dal `PATH`
   di WSL). Il path assoluto serve a tutti i comandi successivi.
5. **Pacchetto.** Genera i file (hook → `--notify <evento> <id>`, server MCP
   `cli-companion` → `<exe> --mcp`, skill dei preset) in modo puro; calcola la
   versione da tutto ciò che genera; implementa installazione, stato e rimozione
   con i comandi o i file di configurazione dell'agente. Idempotente: reinstallare
   non deve lasciare residui (vedi `remove_obsolete_skills` in Claude Code).
   Scrivere in configurazioni dell'utente richiede un marcatore per riconoscere
   ciò che hai scritto tu, e la rimozione deve toccare solo quello.
6. **Eventi, ripresa, automazione, permessi, preset, ...** nell'ordine che ti
   serve. Tutto ciò che finisce in una riga di comando è non fidato: valida e
   rifiuta (`None`) invece di fare escape.
7. **Registra l'integrazione**: `mod <nome>;` in `agents/mod.rs` e una riga in
   `INTEGRATIONS` di `agents/registry.rs`. Il registro è l'unico punto in cui il
   core nomina gli agenti. L'ordine è quello in cui si mostrano le integrazioni e
   la prima è il ripiego quando non c'è nessuna scelta (nessun `integrations.json`
   e nessun pacchetto installato): aggiungila *dopo* quella esistente. Non basta
   registrarla perché l'utente la usi: la abilita lui da Impostazioni → Generale →
   Integrazioni (e può renderla predefinita). Poi dichiara l'agente ai test architetturali: una riga in
   `INTEGRATIONS` di `agents/architecture.rs` (cartella, id, comandi, valori
   propri degli hook come i tipi di notifica) e una in
   quello di `tests/architecture.test.mjs`. Senza la riga Rust il test fallisce
   ("le cartelle di agents/ e INTEGRATIONS devono coincidere").
8. **Esegui i test di conformità.** `cargo test conformance` verifica da solo ogni
   contratto dichiarato. Non c'è niente da registrare nella suite. Poi aggiungi i
   test del file di ogni contratto (casi principali, bordi, fallimenti).
9. **Verifica manuale** su un'installazione reale (dev: `npm run tauri dev`):
   - Impostazioni → Generale → Integrazioni: la scheda compare, con le funzioni
     dichiarate; rileva versione e percorso su Windows e in una distro WSL;
     abilitarla e renderla predefinita funziona (e disabilitarla chiede conferma);
     "Installa", "Aggiorna" e "Rimuovi" funzionano e portano lo stato a “Pronto”
     solo con il pacchetto aggiornato; "Prova notifica" riesce.
   - Avvio integrato `builtin:<id>`: l'agente parte nel tab; a fine turno
     arrivano suono e ✓; una richiesta di permesso dà ❗.
   - Riavvio dell'app: il tab riprende la conversazione (se `session_resume`).
   - Un worker: un task in coda parte con il comando di automazione, l'agente
     chiama `get_task`, consegna con `complete_task` (se `automation`). Prova sia
     scegliendo l'agente nel workspace (Impostazioni → Workspace → Worker) sia
     nel solo task (campo **Agente**), e con l'agente non pronto (pacchetto non
     installato): il task resta in coda con “In attesa” e parte appena lo è.
   - Modelli (se `models`): i suggerimenti compaiono nel form del task e nelle
     impostazioni dei worker; un modello consigliato parte davvero; un nome non
     valido è rifiutato; `get_workspace_settings` (da un Intake) elenca l'agente
     con i suoi modelli e la sua prontezza.
   - Permessi: regole allow/deny rispettate in un worker (se
     `worker_permissions`), impostate per l'agente nelle impostazioni del workspace.
   - Skill del plugin: ognuno dei tre Bot predefiniti (Intake, Project Setup,
     Skill Wizard), con l'agente fissato sul tuo, si avvia e carica la skill.
   - Ogni voce "da verificare" della tua analisi del punto 2.
10. **Documenta.** Aggiorna `README.md` solo se serve all'utente (installazione
    dell'agente) e `docs/DESIGN.MD`, sezione `agents/`, con una sottosezione per la
    tua integrazione. Questa guida cambia solo se cambia un contratto.
11. **Il test architetturale deve restare verde** (`cargo test architecture`,
    `npm test`): se fallisce hai scritto il nome dell'agente fuori dalla sua
    cartella. Il messaggio indica file e riga. Il test legge il solo codice di
    produzione: esclusi commenti, `#[cfg(test)]`/`#[test]` e i moduli dichiarati
    `#[cfg(test)] mod x;` (Rust); commenti e file `*.test.*`, `__tests__`,
    `fixtures` (frontend). Cerca il modulo dell'agente (solo `mod.rs` e
    `registry.rs` di `agents/` possono dichiararlo), le stringhe che contengono il
    suo id e le stringhe uguali ai suoi comandi. Sposta il dettaglio dentro un
    contratto (o, se il contratto non basta, estendilo: vedi sotto).

### Se un contratto non basta

Non aggiungere un `if agent == "..."` nel core. Estendi il contratto (o
aggiungine uno): un file in `contracts/`, un campo in `Capabilities` (e in
`declared()` e `Capability`), il test in `conformance.rs`, l'implementazione nelle
integrazioni esistenti (anche `None`) e la `FakeIntegration`. Poi aggiorna questa
guida.

Due casi reali, entrambi emersi con OpenCode e risolti così (non con un `if`):

- **La forma del nome del modello è demandata all'integrazione.** I modelli di
  OpenCode sono `provider/modello` (a volte `provider/a/b` o con `:tag`), e la
  vecchia barriera generica (`[A-Za-z0-9._-]`, niente `/`) li rifiutava prima
  ancora che l'agente li vedesse. Il core ora ha solo una forma larga e sicura
  (`valid_model_shape`) e lascia la regola vera a `ModelCatalog::is_valid`
  (vedi la sezione 11).
- **Un avvio può avere bisogno dell'ambiente.** OpenCode non ha flag per modello e
  agente nel TUI: si configura con variabili d'ambiente, e digitarle nella riga
  di comando richiederebbe una sintassi diversa per PowerShell, cmd e bash.
  `WorkerAutomation::command` ora ritorna un `AutomationLaunch { command, env }`
  e il core imposta le variabili sul tab (sezione 4).

## Checklist finale

- [ ] `agents/<nome>/` ha un file per contratto, tutti i campi di `Capabilities`
      elencati, nessun `Default`.
- [ ] `id` stabile, `[a-z0-9-]`; registrato in `registry.rs` (una riga).
- [ ] Il nome dell'agente non compare fuori dalla sua cartella
      (test architetturale verde, Rust e frontend).
- [ ] `detect` funziona su Windows e WSL, con timeout, e non scambia un programma
      Windows per uno Linux.
- [ ] Pacchetto: `files` e `version` puri e stabili; install/uninstall idempotenti
      e senza residui; hook su `session-start`, `finished`, `needs-input`
      (e `permission-request`/`session-end` se l'agente li ha); server MCP
      `cli-companion` con `--mcp`.
- [ ] Se dichiari `plugin_skills`: la skill di *tutte* le voci di `PRESETS` è nel
      pacchetto, testo identico al catalogo, invocabile come primo prompt.
- [ ] Se dichiari `automation`: ogni `PermissionMode` mappato; il server MCP è
      utilizzabile senza conferme; prompt, modello e path non fidati rifiutati;
      eventuali `env` con nomi e valori validi, path già nel formato del target.
- [ ] Se dichiari `interactive_launch`: modello e nome della skill passano da `is_safe_launch_token` (o dalla regola dell'agente) e, se non sicuri, `None`; `restore_command` mai con la skill; eventuali `env` con nomi e valori validi; `applies_instructions` vero solo se `instructions_file` arriva all'agente sia all'avvio sia al ripristino (altrimenti `false`: il core avvisa).
- [ ] Se dichiari `models`: `is_valid` rifiuta ciò che non è sicuro come argomento;
      almeno un modello consigliato per fascia (`Standard` e `Strong`), con
      etichetta; `default_model` valido (o `None`); i nomi dei modelli restano nella
      cartella dell'agente.
- [ ] `version` del pacchetto stabile (cambia solo se cambia ciò che generi) e
      `detect` a tempo limitato: da loro dipende la prontezza per ambiente, quindi
      se i task dell'agente partono o restano in attesa.
- [ ] Mostrata con l'integrazione abilitata (non basta registrarla): scheda nelle
      Integrazioni, avvio `builtin:<id>`, e per ogni contratto dichiarato la voce
      corrispondente (Bot con skill del plugin con `plugin_skills`; campo **Agente** dei task e
      scelta dell'agente del workspace con `automation`).
- [ ] Se dichiari `worker_permissions`: l'esempio di `RuleFormat` è valido;
      `prepare` scrive solo se cambia.
- [ ] Se dichiari `chat_bridge`: dichiari anche `hook_events`; `features()` stabile; la sessione emette elementi con `id` stabile (un `Upsert` ripetuto sostituisce, non duplica) e `close()` idempotente.
- [ ] Testi per l'utente in italiano, testi letti dal modello (skill, preset,
      esempi di regole, errori RPC) in inglese.
- [ ] Nessuna stringa dell'utente interpolata in una shell: prompt, modello e
      path validati, input degli hook parsato con tolleranza.
- [ ] `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
      `cargo test`, `npm run lint`, `npm run typecheck`, `npm test` (vedi
      [CONTRIBUTING.md](../../CONTRIBUTING.md) per i comandi e la nota su `WSLENV`).
- [ ] Verifica manuale della procedura (punto 9) fatta su un'installazione reale.
- [ ] `docs/DESIGN.MD` aggiornato.

---


## Integrazione di riferimento n. 2: OpenCode

OpenCode (`src-tauri/src/agents/opencode/`) è la seconda integrazione reale. È nata
come esercizio di progetto sulla documentazione ufficiale e poi è stata scritta e
provata: questa sezione documenta **ciò che esiste**, e per ogni punto che
l'esercizio aveva lasciato **[da verificare]** dice l'esito provato. Serve da
esempio di un agente molto diverso da Claude Code: nessun marketplace di plugin,
configurazione in file e in variabili d'ambiente, nessun transcript su file.

Verifiche fatte su **OpenCode v2.0.30, Windows** (vedi "Cosa è stato verificato e
cosa no" in fondo). Legenda: **[provato]** = visto funzionare su quella
installazione; **[limite]** = limite noto e accettato; **[non verificato]** = coperto
solo da test unitari.

### Versioni: solo la 2.x

La pagina di installazione distingue OpenCode V1 e V2 (stesso eseguibile). La v2
ha cambiato il formato della configurazione (regole `permissions` come array di
`{action, resource, effect}`, `mcp.servers`, `plugins` come array) e l'API dei
plugin (`setup(ctx)` con `ctx.mcp`, `ctx.skill`, `ctx.event`, `ctx.session`). Il
formato v1 è ancora accettato e migrato dalla v2, ma l'API dei plugin v1 è diversa.
Per questo l'integrazione supporta **solo la 2.x**: `detect` riporta qualunque
versione (la scheda la mostra), ma `install` rifiuta una versione diversa dalla 2
(`OpenCode 1.14.3 non e' supportato: serve la versione 2.x`) e, senza pacchetto
installato per una versione supportata, l'integrazione non è mai `Pronto`.

### Nucleo

- `id()` → `"opencode"`, `display_name()` → `"OpenCode"`.
- **Eseguibile** [provato]. Su Windows `opencode` è lo shim npm `opencode.cmd`, che
  lancia `node_modules\@opencode\cli\bin\opencode.exe`; `opencode --version` stampa
  `opencode v2.0.30` (`version.rs` salta il nome e la `v`). Il rilevamento usa
  `run_timeout(.., DETECT_TIMEOUT)`. **WSL** [non verificato]: sul PC di sviluppo
  non c'è un'installazione nativa nella distro (lo shim Windows visibile nel `PATH` di
  WSL è scartato da `resolve_wsl_command_cached`, come deve), quindi i percorsi WSL
  sono coperti solo da test unitari.
- `interactive_command()` → `opencode --standalone`. Vedi sotto perché il flag è
  indispensabile.

### Servizio condiviso e `--standalone`

Questa è la scoperta che ha deciso quasi tutto il resto [provato]. Per default il
TUI di OpenCode v2 si collega a un **servizio in background condiviso per utente**,
con l'ambiente di chi lo ha avviato per primo. I plugin e i server MCP locali girano
*lì*, quindi **non vedono** le variabili `CLI_COMPANION_*` del tab (il solo tool
shell le vede). Con `--standalone` il TUI avvia un server privato
(`opencode serve --stdio`) come proprio figlio, che eredita l'ambiente del
terminale: lo vedono il plugin, i figli MCP e la sostituzione `{env:NOME}`.

Conseguenze:

- Ogni comando generato (interattivo, worker, preset, ripresa) usa `--standalone`. Con la chat (sezione 16) la
  riga di un tab interattivo diventa `--server <url> --session <id>` solo all'ultimo momento: nei comandi salvati
  resta `--standalone`.
- Il plugin è **inerte** a meno che `CLI_COMPANION_SESSION` sia impostata e `argv`
  non contenga `--service`: nello stesso servizio condiviso non fa nulla, e fuori da
  un tab di cli-companion nemmeno.
- Un `opencode` digitato a mano in un tab funziona ma **senza notifiche né MCP**
  [limite documentato]. La ripresa aggiunge sempre `--standalone`.

### 1. Pacchetto

**Strada scelta: una cartella nostra, scoperta da sola** [provato]. Il pacchetto è
`<config>/plugins/cli-companion-notify/`, dove `<config>` è la cartella che riporta
`opencode debug paths` (riga `config`; `%USERPROFILE%\.config\opencode` su
Windows, `XDG_CONFIG_HOME` rispettata). OpenCode carica da solo i plugin-cartella
con un `index.ts`. File generati (puri, `version`/`files`):

```text
index.ts                       (prima riga: intestazione fissa con la versione)
skills/<id del preset>/SKILL.md
```

Il plugin, a runtime, registra **il server MCP `cli-companion`**
(`ctx.mcp.transform`, comando `<exe> --mcp`) e **le skill dei preset**
(`ctx.skill.transform`): quindi non si modifica nessun file di configurazione
dell'utente, non c'è nessun merge in `opencode.json` e non serve nessuna variabile
d'ambiente per il pacchetto. Provato: OpenCode carica il plugin *generato* con il
vero `cli-companion.exe --mcp`, chiama `get_task` contro l'app in esecuzione e
ottiene il titolo del task.

Dettagli di `install`/`uninstall`/`is_installed` (`package.rs`):

- **Riconoscimento**: la prima riga di `index.ts` è un'intestazione fissa
  (`// cli-companion-notify <versione>: generated by cli-companion, ...`). Una
  cartella con lo stesso nome senza quell'intestazione è **estranea** e l'installazione
  la rifiuta; la rimozione cancella solo la nostra cartella.
- **Copia e destinazione**: i file si scrivono anche in `plugin_root`
  (`<dati app>/agent-plugins/opencode/<target>/`), insieme a `destination.txt` con la
  cartella in cui il plugin è stato messo; `uninstall` usa quella registrata (e se
  manca, la rilegge da `debug paths`). La cartella di destinazione si rifà da zero a
  ogni installazione, niente avanzi.
- **`version`**: `<release>-h<hash>` con `fnv32` su indice e skill, quindi cambia
  quando cambia il plugin o il testo di un preset.

Alternative provate e scartate:

- `OPENCODE_CONFIG_DIR`, `OPENCODE_CONFIG` e `OPENCODE_CONFIG_CONTENT` esistono e sono
  rispettate (precedenza osservata: globale < `OPENCODE_CONFIG` / `CONFIG_DIR` <
  progetto < `CONFIG_CONTENT`). `CONFIG_DIR` non è stata scelta per il pacchetto:
  servirebbe in ogni terminale e sostituirebbe un eventuale valore dell'utente. Le
  altre due le usa l'automazione (sotto).
- Non esiste un flag `--config`.
- Un plugin **file singolo** nell'array `plugins` viene saltato in silenzio:
  valgono solo le cartelle. È il motivo della cartella con `index.ts`.

### 2. Eventi degli hook

Il plugin sottoscrive `ctx.event.subscribe` (il filtro `types` **non** è applicato
nella 2.0.30: filtra il plugin stesso; l'id di sessione è in `data.sessionID`) e per
ogni evento esegue `<exe> --notify <evento> opencode` con uno stdin JSON **nostro**
(chiavi `session_id`, `source`, `continuing`, `wait`, `message`, `tool`, `summary`,
`reason`): `normalize` è un lettore semplice e testato, senza dipendere da un
formato altrui. Esiti provati [provato salvo dove indicato]:

| Evento cli-companion | Evento OpenCode | Note |
| --- | --- | --- |
| `session-start` | `session.created` | Parte al primo prompt, non all'apertura del TUI. `source` `startup` la prima volta, `clear` le successive. Se invece compare un evento di una sessione mai vista (`--session`, `--continue`: nessun `session.created`) si manda `session-start` con `source` `resume`. |
| `finished` | `session.execution.succeeded` | `session.idle` e `session.status` esistono nei tipi ma non scattano mai. |
| `needs-input` | `permission.asked` (`wait` permission, `tool` = azione, `summary` = risorse), `form.created` con `metadata.kind` question (`wait` question), `session.execution.failed` (`wait` other, il messaggio d'errore, ad es. la quota finita) | `permission.asked` manda anche `permission-request`. |
| `session-end` | `session.deleted` | **Solo questo** [limite]: chiudere il TUI non emette nulla (il server privato è terminato senza eseguire i gestori d'uscita: provati `exit`, `beforeExit`, segnali, chiusura di stdin). Un worker il cui OpenCode è stato chiuso resta `running` finché il tab non viene chiuso. |

Le sessioni dei subagenti (con `parentID`) sono ignorate.

**Blocco del fine turno** [provato]. `stop_block_output` scrive su stdout
`{"continue":"<motivo>"}`; il plugin lo legge dall'output di `--notify finished` e
chiama `ctx.session.prompt({ sessionID, text })`: parte un secondo turno e il
`finished` successivo porta `continuing: true`, che il core traduce in
`already_continuing`. `transcript_path` resta `None` (le sessioni stanno in SQLite).

### 3. Ripresa della sessione

`opencode --session <id>` riprende (gli id iniziano con `ses`; un id inesistente ne
crea una nuova), `--continue` l'ultima [provato].

```rust
ResumeSpec {
    command_names: ["opencode", "opencode.exe", "opencode.cmd"],
    strip_flags: [ --standalone, --session/-s (con valore), --continue/-c, --fork ],
    resume_template: "{command} --standalone --session {id}",
}
```

Si toglie anche `--standalone` per non duplicarlo: il modello lo rimette sempre.

### 4. Automazione dei worker

**`opencode run` non è adatto** [provato]: esce alla prima fine di turno (quindi
non può essere bloccato e fatto proseguire) e si blocca se stdin è una pipe aperta.
I worker usano il **TUI**: `opencode --standalone --prompt "<bootstrap>"` (`--prompt`
invia da solo), più `--auto` per il `Bypass`. Il TUI **non ha** `--model` né
`--agent`, quindi il resto passa dall'`env` di `AutomationLaunch` (la prima
applicazione reale di quel contratto):

| Variabile | Contenuto |
| --- | --- |
| `OPENCODE_CONFIG_CONTENT` | JSON compatto: `model` (se dato), `default_agent` (`plan` o `build`) e le regole di permesso della modalità |
| `OPENCODE_CONFIG` | solo se il workspace ha regole: il file preparato da `WorkerPermissions::prepare` (path nel formato del target) |

Mappatura dei livelli (`mode_rules.rs`):

| `PermissionMode` | Agente | Regole di primo livello |
| --- | --- | --- |
| `Plan` | `plan` | tutto `ask`; `read`/`glob`/`grep`/`skill`/`question`/`execute` e `cli-companion_*` `allow`; i file `*.env` e `*.env.*` `ask` (gli `*.env.example` `allow`) |
| `Default` | `build` | le stesse regole di `Plan` |
| `AcceptEdits` | `build` | quelle di `Default` più `edit` `allow` |
| `Bypass` | `build` | solo `execute` e `cli-companion_*` `allow`, con `--auto` |

Le regole del workspace stanno nel file di `OPENCODE_CONFIG` sotto
`agents.build.permissions` e `agents.plan.permissions`: vengono *dopo* tutte le regole
di primo livello e l'ultima che corrisponde vince, quindi **le regole del workspace
battono quelle di modalità**. Con `--auto` i `deny` espliciti valgono ancora
[provato: `git log` negato, `git status` consentito, `echo` chiesto].

**Server MCP senza conferme** [provato]. Il modello non chiama il tool direttamente:
con il "Code Mode" predefinito di OpenCode usa il tool `execute` e scrive
`tools["cli-companion"].get_task()`. L'azione di permesso è `cli-companion_<tool>`; la
regola `cli-companion_*` `allow` (più `execute` `allow`) lo rende utilizzabile senza
conferme. Il prompt di bootstrap, "Call the get_task tool", funziona **invariato**
(provato con più modelli gratuiti); ogni chiamata MCP porta
`_meta["ai.opencode/sessionID"]`.

**Modello**: `provider/modello`. Il `command` rifiuta (`None`) un modello che
`ModelCatalog::is_valid` non accetta; il modello valido va nel JSON, mai nella riga.

### 5. Permessi dei worker

Sintassi utente: `azione(risorsa)` oppure solo `azione` (= qualunque risorsa),
esempio `shell(git status *)` (`RuleFormat::example`); `*` e `?` come wildcard,
l'ultima regola che corrisponde vince. `validate_rules` fa trim, scarta righe vuote e
doppioni, controlla forma, lunghezza e caratteri di controllo. `prepare` scrive
`<dati app>/worker-permissions/opencode/<ws>.json` (solo se cambia) con le regole
`allow` e poi `deny` sotto `agents.build/plan.permissions`, e ritorna il path per
`OPENCODE_CONFIG`; un path non sicuro per la shell è un errore. La `guide` spiega
che nel bypass i `deny` restano validi.

### 6. Preset

Le skill dei preset le registra il **plugin** (non servono comandi personalizzati).
Una skill **non è un comando slash**: si carica con il tool `skill`, quindi il primo
prompt è `opencode --standalone --prompt "Use the skill tool to load the skill <id>,
then follow its instructions."` [provato nel TUI]. `skill_path` è
`skills/<id>/SKILL.md` e il contenuto è `preset.skill_text()` identico (lo verifica la
conformità). Un file di comando personalizzato avrebbe funzionato (`--prompt "/cmd"`
si espande nel TUI, non in `run`) ma non serve.

### 7. Skill utente

Dichiarata: `windows_dir()` → `<config>/skills` (`XDG_CONFIG_HOME/opencode/skills`
o `~/.config/opencode/skills`), `wsl_home_subpath()` → `.config/opencode/skills`.
OpenCode legge anche `~/.claude/skills`; a parità di id vince
`~/.config/opencode/skills` [provato con una home finta]: abilitando entrambe le
integrazioni non ci sono doppioni.

### 8. Limiti di utilizzo, 9. Consumi, 10. Profilo di input

Non dichiarati (`None`):

- `usage_limits`: OpenCode usa chiavi e abbonamenti dei provider, nessuna finestra.
- `session_usage`: le sessioni stanno nel database SQLite `opencode.db`, non c'è un
  transcript su file e il contratto prende un path (vedi "Punti in cui il core
  dovrebbe crescere").
- `input_profile`: l'incolla di immagini non è stata verificata, vale il comportamento
  standard del terminale.

### 11. Modelli

Forma `provider/modello` (anche `provider/a/b`, `:tag`, es. `ollama/llama3:8b`).
Consigliati (`models.rs`): `opencode/gpt-5.4-mini` (Standard), `opencode/gpt-5.5`
(Strong) e `opencode/big-pickle` (Standard), tutti di OpenCode Zen; `default_model`
`None` (vale la configurazione dell'utente). `is_valid` = `valid_model_shape` più un
provider valido (minuscole, cifre, `.`, `_`, `-`) e segmenti non vuoti dopo la prima
`/`: un nome senza provider è rifiutato. È il secondo livello descritto nella
sezione 11 dei contratti.

### 12-13. Effort e avvio interattivo dei Bot

L'effort non è dichiarato (nessun flag nel TUI). L'avvio interattivo dei Bot (`interactive_launch.rs`)
riusa le parti già provate: il modello va in `OPENCODE_CONFIG_CONTENT` con il solo campo `model`
(stessa variabile dei worker, senza permessi né agente di partenza), la skill è il primo prompt
(`plugin_skills::skill_command`, condiviso) e il ripristino è `opencode --standalone`. Il file di
istruzioni di sistema è la chiave `instructions` dello stesso JSON (`mode_rules::interactive_content`).

### 16. Chat: `ChatBridge`

La chat di OpenCode usa l'architettura del **server condiviso** (analisi: `docs/analisi/chat-unificata.md`, sezioni 2
e 4.3): l'app avvia per ogni tab un `opencode serve` privato e il TUI nel terminale e la chat sono **due client dello
stesso server**, quindi della stessa sessione. Un messaggio scritto da una parte compare nell'altra e un permesso si
risponde da entrambe. Codice: `agents/opencode/chat/`.

**Ciclo di vita** (i passi 1-4 del lancio con un processo di supporto, contratto 16 sopra):

1. *Apertura del terminale* (`prepare_launch`, `launch.rs`/`server.rs`). Si sceglie una porta libera su `127.0.0.1`, si
   genera una password casuale (256 bit) e si avvia `opencode serve --hostname 127.0.0.1 --port <porta>` come figlio
   dell'app, nella cartella del workspace e con l'**ambiente del terminale** (`CLI_COMPANION_SESSION`, `_TOKEN`, `_PORT`
   e `OPENCODE_CONFIG_CONTENT` di un Bot comprese): il plugin e le notifiche funzionano come con `--standalone`. La
   password va **solo** nell'ambiente del processo e in `OPENCODE_SERVER_PASSWORD` della shell del tab: mai su `argv`,
   nei log o al frontend (il frontend usa comandi Tauri, non parla HTTP col server). Non si attende che sia pronto.
   Solo Windows e Linux nativi: in WSL non si avvia nulla, il terminale parte con `--standalone` e la chat riporta
   «non ancora disponibile in WSL» (task a parte).
2. *Riga di avvio* (`launch_command`, `command.rs`). Si controlla la versione (solo la 2.x, `version.rs`, esito in
   memoria per un minuto), si attende il server (`GET /api/info`, fino a 25 s), si sceglie la sessione (quella di
   `--session <id>` se è una ripresa, altrimenti una nuova con `POST /api/session`) e `opencode --standalone [...]`
   diventa `opencode --server http://127.0.0.1:<porta> --session <id> [...]`. Si tolgono `--standalone`, `--continue` e
   `--fork`; il resto (es. `--prompt "..."` di un Bot con skill) resta com'è. Una riga che già indica `--server` o che
   non lancia `opencode` non si tocca. Se qualcosa fallisce la riga resta quella originale: il tab si apre senza chat.
3. *Chat* (`open`, `session.rs`). Un thread si abbona a `GET /api/event` (SSE), poi legge la storia da
   `GET /api/session/<id>/message`: ciò che arriva nel mezzo resta nel flusso e si applica dopo. Se il flusso cade
   si riconnette (0,5 s, raddoppiando fino a 5 s), rilegge la storia e manda uno `Snapshot`; se il processo del server è
   finito manda `Closed` con il motivo. Chiudere la chat ferma il thread ma **non** il server: è del terminale.
4. *Fine del terminale* (`release_launch`). Il server si ferma con tutto il suo albero (`taskkill /T /F` su Windows, il
   gruppo di processi su Linux); all'uscita dell'app si fermano tutti.

**Comandi.** Messaggio: `POST /api/session/<id>/prompt` (compare subito nella chat con un id provvisorio, che
l'evento del server sostituisce; se il server rifiuta, sparisce). Interrompi: `POST .../interrupt`. Permesso:
`POST .../permission/<richiesta>/reply` con `{"decision":"once|always|reject"}` [provato]: la card ha le tre
risposte, si chiude su `permission.replied` anche se la risposta è partita dal TUI. `features()` dice `permission_reply`
e `interrupt`. Gli allegati arrivano come percorsi nel testo (il comportamento di base di `send_message`).

**Mappatura** (`mapping.rs`, eventi in diretta; `history.rs`, storia). `session.text.*` e `session.reasoning.*` →
`Assistant`/`Reasoning` in streaming (`AppendText`, chiusi da `.ended` o dall'inizio di uno strumento);
`session.tool.called/progress/success/failed` → `Tool` con input, output e diff (se il server non manda un diff,
per `write` e `edit` lo calcola l'adattatore dagli argomenti, `diff.rs`); `permission.asked/replied` → `Permission`
(id `permission:<id del server>`, mai `permission:hook:`); `session.usage.updated` → consumi del `TurnEnd`;
`session.execution.started/succeeded/failed/interrupted` → fine turno (chiude testo in streaming, strumenti in corso,
permessi e domande aperte); `session.retry.scheduled`, `session.compaction.started` → `Notice`; `form.created` →
`Question` (si risponde nel terminale); `session.inbox.enqueued` → `User` (`Chat` se corrisponde a un messaggio
scritto dalla chat, altrimenti `Terminal`). **Gli eventi che non si conoscono si ignorano**, come i campi: tutta la
conoscenza dei nomi sta in `wire.rs` (più nomi per campo, mai un errore).

**Perdite e limiti.**

- L'API è «Experimental» (v0.0.1) e i **nomi dei campi di eventi e risposte sono dedotti** dall'esperimento 7.1 e dal
  plugin, non registrati: le fixture dei test (`chat/tests/fixtures/*.sse`) sono scritte a mano su quegli eventi. Per
  sostituirle con flussi veri, avviare l'app con `CLI_COMPANION_OPENCODE_SSE_LOG=<file>` e usare la chat: ogni evento
  del server si accoda al file (una riga JSON; contiene il contenuto della conversazione, solo per prove locali, e solo nelle build di sviluppo).
- Il corpo di `prompt` ha tre forme provate in ordine (`{"text"}`, `{"prompt":{"text"}}`, `{"parts":[...]}`): si passa
  alla successiva solo se il server risponde 400/422, e quella che funziona si ricorda (`api.rs`).
- Una sessione chiesta con `--session` non si verifica: se il server non la conosce la crea il TUI, come sempre, e la
  chat resta sulla vecchia.
- Un `opencode` digitato a mano nel terminale, un avvio personalizzato e i worker (task T5) restano senza chat.
- Restano fuori le funzioni sperimentali del server (voce, artifacts) e le domande (`form`): si rispondono nel terminale.
- Un'app uscita male (crash) lascia in vita i server dei suoi tab: ascoltano solo su `127.0.0.1` e con la loro password.
- Il plugin manda comunque `permission-request` all'app; il core non lo trattiene come card (l'hook di OpenCode non
  sa ricevere una decisione, vedi il contratto 16), quindi in vista Chat c'è una sola card, quella del server.

### Riepilogo: cosa dichiara OpenCode

| Contratto | Esito | Perché |
| --- | --- | --- |
| `package` | Sì | cartella plugin nostra; MCP e skill registrati a runtime; solo 2.x |
| `hook_events` | Sì | stdin deciso dal nostro plugin; blocco del fine turno provato |
| `session_resume` | Sì | `--session`/`--continue` provati, sempre con `--standalone` |
| `automation` | Sì | TUI con `--prompt` e `env` (`OPENCODE_CONFIG_CONTENT`/`OPENCODE_CONFIG`); `run` non adatto |
| `worker_permissions` | Sì | `azione(risorsa)`, file in `OPENCODE_CONFIG` che batte le regole di modalità |
| `plugin_skills` | Sì | skill del plugin caricate dal primo prompt |
| `user_skills` | Sì | `<config>/skills`; nessun doppione con `~/.claude/skills` |
| `usage_limits` | No | nessuna finestra di utilizzo |
| `session_usage` | No | niente transcript su file |
| `input_profile` | No | incolla immagini non verificato |
| `models` | Sì | `provider/modello`, regola propria dentro la forma generica |
| `effort` | No | nessun flag di effort nel TUI né nell'avvio (solo `run --model provider/modello#variante`, non verificato in `OPENCODE_CONFIG_CONTENT`) |
| `interactive_launch` | Sì | modello in `OPENCODE_CONFIG_CONTENT` (il TUI non ha `--model`), skill dal primo prompt, effort ignorato (non dichiarato) |
| `chat_bridge` | Sì | server privato per tab (`opencode serve`) con TUI `--server` e chat come client alla pari; solo Windows e Linux nativi |

Cosa vede l'utente: abilitata da Impostazioni → Generale → Integrazioni e con il
pacchetto installato (**Installa**) per una 2.x rilevata, una scheda “OpenCode”, l'avvio
`builtin:opencode`, OpenCode come agente fissabile nei Bot (anche con skill del plugin),
OpenCode come **Agente** dei worker e dei task con i modelli suggeriti e le regole
nelle impostazioni dei worker. Senza pacchetto o con una versione diversa dalla 2 i
task che lo usano restano in coda con “In attesa”.

### Cosa è stato verificato e cosa no

Fatto a mano su questo PC (OpenCode v2.0.30, Windows):

- rilevamento della versione e di `opencode debug paths`;
- ciclo reale installa / `is_installed` / rimuovi in una home finta (test ignorato
  `opencode_real_install_cycle_in_a_fake_home`, lanciabile con `cargo test -- --ignored`);
- OpenCode che carica il plugin **generato** con il vero `cli-companion.exe --mcp`,
  chiama `get_task` contro l'app in esecuzione e riceve il titolo del task;
- il prototipo del plugin nel TUI: `session-start`, `finished`, blocco e
  continuazione, `permission-request`/`needs-input`, caricamento di una skill da
  `--prompt`;
- le regole di precedenza dei permessi, `--auto` con `deny`, la home finta delle skill.

**Non fatto attraverso l'interfaccia dell'app** (la build di sviluppo non può girare
accanto all'app installata: stessa cartella dati). Checklist manuale rimasta:

- [ ] pagina Integrazioni: OpenCode “Trovato” e poi “Pronto” dopo **Installa**;
- [ ] tab `builtin:opencode`: parte, a fine turno suono e ✓, richiesta di permesso ❗;
- [ ] un Bot con una skill del plugin (con OpenCode come agente fissato e come agente del workspace);
- [ ] un worker completo fino a `complete_task`, con modello e regole del workspace;
- [ ] ripresa del tab dopo il riavvio dell'app;
- [ ] WSL con un OpenCode nativo nella distro;
- [ ] chat (sezione 16), con un modello gratuito `opencode/*`: il selettore Terminale | Chat compare; un tab nuovo e uno
      ripreso dopo il riavvio mostrano la stessa sessione nel TUI e nella chat; un messaggio scritto da una parte compare
      nell'altra; testo e ragionamento arrivano in streaming; uno strumento mostra input, output e diff; una card di
      permesso (Consenti una volta / sempre / Nega) sblocca l'agente e si chiude anche se si risponde dal TUI; Interrompi
      ferma il turno; chiudendo il tab il processo `opencode serve` sparisce (Gestione attività); con
      `CLI_COMPANION_OPENCODE_SSE_LOG` si registrano gli eventi veri per sostituire le fixture.

### Fonti

Documentazione v2 di OpenCode (consultata il 2026-11-04):
[Home](https://opencode.ai/v2/docs/) ·
[Config](https://opencode.ai/v2/docs/config/) ·
[Plugins](https://opencode.ai/v2/docs/plugins/) ·
[Scrivere plugin](https://opencode.ai/v2/docs/build/plugins/) ·
[Server](https://opencode.ai/v2/docs/build/server/) ·
[MCP servers](https://opencode.ai/v2/docs/mcp-servers/) ·
[Permissions](https://opencode.ai/v2/docs/permissions/) ·
[Skills](https://opencode.ai/v2/docs/skills/) ·
[Commands](https://opencode.ai/v2/docs/commands/) ·
[CLI](https://opencode.ai/v2/docs/cli/).
Dove la documentazione e il comportamento differivano ha vinto la prova sulla 2.0.30
(per esempio il filtro `types` degli eventi, `session.idle`).

### Punti in cui il core è cresciuto, e quelli che restano

Emersi dall'integrazione (il core non si aggira con un `if`, si estende un contratto).
**Fatti**, con Claude Code che continua a passare:

1. **Modelli `provider/modello`**: la validazione del *nome* è demandata
   all'integrazione (`ModelCatalog::is_valid`, usata da `automation_command`,
   `resolve_spec_agent` e dalle impostazioni dei worker); resta una prima barriera
   generica sulla forma, `valid_model_shape` (ammette `/` e `:`), nel parsing delle
   specifiche (`board/spec.rs`), nel `pattern` degli strumenti MCP
   (`MODEL_SHAPE_PATTERN`) e nel frontend.
2. **Variabili d'ambiente per un avvio**: `AutomationLaunch { command, env }`, con
   validatori nel contratto, preparazione per tab nel backend (`pty/staged_env.rs`,
   `pty/env.rs`) e inoltro su WSL con `WSLENV` e `/u`.

**Restano**:

3. **Consumi senza transcript su file**: `SessionUsageReader` presuppone un file
   (`transcript_path`); OpenCode ha le sessioni in SQLite.
4. **Fine sessione senza un evento di uscita**: il core conosce `session-end` solo se
   l'agente lo manda; un agente che muore in silenzio lascia il worker `running` fino
   alla chiusura del tab.

Ognuno è un cambio del core coperto da test di conformità e dalla
`FakeIntegration`, e va fatto con le integrazioni esistenti che continuano a passare.

## Integrazione di riferimento n. 3: Pi

Pi (pi coding agent, pacchetto npm `@earendil-works/pi-coding-agent`) è la terza
integrazione, in `agents/pi_agent/`. L'id è `pi-agent` e non `pi`: il test
architetturale cerca il nome di ogni agente come sottostringa nel core, e `pi`
compare in `api`, `pipe`, `spinner`… La conformità passa senza nessun `if` nel core.
L'unico cambio è nella suite di conformità: il file dei permessi si controlla solo
per chi dichiara `worker_permissions`.

### Versioni: solo la 1.x

`pi --version` stampa `1.6.0`. `version.rs` accetta solo la major 1; con un'altra
versione l'installazione è rifiutata con un messaggio che la nomina.

### Nucleo

- **Cartella dell'agente**: `PI_CODING_AGENT_DIR` (con `~` espansa) o `~/.pi/agent`.
  Su WSL è letta con `bash -lc` nella distro e tradotta con `wsl_to_windows_path`
  (`agent_dir.rs`).
- **Estensione**: `extension.ts` è un modulo TypeScript che Pi carica da solo da
  `<agente>/extensions/<nome>/index.ts`. `extension.rs` lo genera sostituendo i
  segnaposto `__NOTIFY_COMMAND__`, `__AGENT_ID__`, `__MCP_SERVER__` e `__MCP_COMMAND__`.
  Senza `CLI_COMPANION_SESSION` è inerte, quindi un `pi` lanciato fuori da
  cli-companion non cambia.

### 1. Pacchetto

Destinazione `<agente>/extensions/cli-companion-notify/`, con `index.ts` e
`skills/<preset>/SKILL.md`. Nessun file di configurazione di Pi (`settings.json`,
`models.json`) viene toccato.
- La riga di intestazione di `index.ts` fa da marcatore: una cartella con lo stesso
  nome ma senza il marcatore è di qualcun altro e l'installazione la rifiuta.
- In `plugin_root` restano una copia del pacchetto e `destination.txt` con la
  destinazione, che serve alla disinstallazione.
- `version` è l'fnv32 dei file generati, così un cambio del pacchetto si vede come
  aggiornamento.

L'estensione registra il server MCP con `pi.registerMcpServer` (`exposure: "direct"`)
e le skill dei preset con l'evento `resources_discover`.

### 2. Eventi degli hook

| Evento di Pi | Evento del core |
| --- | --- |
| `session_start` | `session-start` |
| `agent_before_settle`, `outcome: "completed"` | `finished` |
| `agent_before_settle`, altro esito | `needs-input` (other) |
| `ui_prompt_start` | `needs-input` (question, col titolo) |
| `session_shutdown` | `session-end` |

`hook_events.rs` normalizza `source`/`reason`:
- `new` diventa `clear`;
- `resume`, `fork` e `reload` diventano `resume`;
- gli altri valori (`startup`, `quit`…) passano invariati.

Il blocco del fine turno (`stop_block_output`) è `{"continue":"<motivo>"}`.
L'estensione lo consegna con `pi.sendUserMessage(motivo, {deliverAs: "followUp"})` e
risponde `{continue: true}` ad `agent_before_settle`.

Limiti del processo di notifica, uguali a OpenCode:
- timeout di 10 s;
- stdout letto fino a 64 KB;
- prompt troncato a 2000 caratteri;
- eventi senza id di sessione ignorati.

### 3. Ripresa della sessione

Il comando è `{command} --session {id}`, con `command_names` `pi`, `pi.exe` e
`pi.cmd`. Dal comando originale si tolgono `-c`/`--continue`, `-r`/`--resume`,
`--session`, `--session-id`, `--fork` e `--no-session`.

### 4. Automazione dei worker

```
pi [--model <provider/modello>] [--thinking <livello>] [--tools read,grep,find,ls] "<bootstrap>"
```

`--tools` compare solo in Plan. È una allowlist degli strumenti integrati: lascia
quelli MCP, quindi il worker può ancora parlare con cli-companion. Non servono
variabili d'ambiente (`env` vuoto).

### 5. Permessi dei worker

Non dichiarati: Pi non ha un sistema di permessi né un flag per disattivare le
conferme. In Plan l'unico limite è `--tools`; nelle altre modalità i worker lavorano
senza limiti. Lo si dice all'utente nel README.

### 6-7. Preset e skill utente

Le skill dei preset arrivano dal pacchetto e un preset si invoca con il prompt
`/skill:<nome>`. Le skill dell'utente stanno in `<agente>/skills`.

### 8. Limiti di utilizzo, 9. Consumi, 10. Profilo di input

- **Limiti di utilizzo**: non dichiarati. Pi parla con provider diversi e nessuno
  espone un piano comune.
- **Consumi**: dal transcript JSONL v3 (`.../sessions/<cartella>/<file>.jsonl`). Si
  sommano gli `usage` dei messaggi `assistant`, contati una volta per id di voce;
  contesto e modello vengono dall'ultimo messaggio `assistant`. La lettura è
  incrementale, con una cache degli offset limitata a 512 file.
- **Profilo di input**: non dichiarato.

### 11. Modelli

Nessun catalogo e nessun suggerito: Pi usa i provider configurati dall'utente. Il
nome è `provider/modello` e `is_valid` chiede:
- `valid_model_shape`;
- nessun `:` (in Pi il suffisso `:livello` è il thinking, che qui è l'effort);
- al più 64 caratteri.

### 12-13. Effort e avvio interattivo dei Bot

L'effort Low…Max diventa `--thinking low…max`. L'avvio di un Bot è:

```
pi [--model m] [--thinking x] [--append-system-prompt "<file istruzioni>"] ["/skill:<nome>"]
```

Il comando di ripristino è lo stesso senza la skill.

### 14. Proxy Headroom: `ProxyRouting`

Pi non legge `ANTHROPIC_BASE_URL` né `OPENAI_BASE_URL`: l'endpoint è il `baseUrl` del provider
(da `models.json` o da un'estensione), e l'app non modifica mai i file dell'utente. Il contratto
(`proxy_routing.rs`) restituisce quindi due variabili lette dall'estensione `cli-companion-notify`:
`COMPANION_PROXY_URL` (base URL del proxy) e `COMPANION_PROXY_OPENAI_UPSTREAM` (upstream OpenAI
effettivo). I nomi non hanno il prefisso `CLI_COMPANION_`, riservato al core.

A `session_start` l'estensione (sempre inerte senza `CLI_COMPANION_SESSION`) scorre
`ctx.modelRegistry.getAll()`, che comprende anche i provider di `models.json`, e ridireziona con
`pi.registerProvider(nome, { baseUrl })` (solo `baseUrl`: modelli, autenticazione e API restano) i provider:

- con API `anthropic-messages` e `baseUrl` `https://api.anthropic.com` → l'URL del proxy;
- con API `openai-completions` o `openai-responses` e `baseUrl` uguale all'upstream (confronto senza
  maiuscole, senza `/` e `/v1` finali) → l'URL del proxy più `/v1`.

Ogni errore è ignorato: la sessione non si rompe mai per il proxy. Verificato con un proxy Headroom con
`--openai-api-url https://api.deepseek.com` e un provider `deepseek` (`openai-completions`) di
`models.json`: `POST /v1/chat/completions` in entrata sul proxy, inoltrata a
`https://api.deepseek.com/v1/chat/completions`.

### 15. Chat: `ChatBridge`

La chat di Pi è lo **specchio dall'estensione** (analisi: `docs/analisi/chat-unificata.md`, sezioni 2 e 4.3):
l'estensione gira dentro il processo del TUI, riceve gli stessi eventi del modo RPC e li manda alla chat; Pi non
permette a un secondo client di collegarsi a un TUI già avviato, e il modo RPC è un processo senza TUI. Il lancio
non cambia e le notifiche (sezione 2) restano quelle di prima. Codice: `agents/pi_agent/chat/`; estensione:
`extension.ts` (`chatMirror`).

```text
estensione (nel TUI) --stdin/stdout JSONL--> cli-companion --chat-bridge pi-agent
ponte --frame `hello` {porta, chiave} via IPC (come --notify chat, col segreto del tab, ogni secondo se nessuno è collegato)--> app
app (PiChat) --TCP 127.0.0.1:<porta del ponte>, prima riga {"key":..}--> ponte
```

1. **Estensione.** `chatMirror` parte a `session_start` solo se `ctx.mode === "tui"` (e solo con
   `CLI_COMPANION_SESSION`, come tutto il resto: fuori da un tab è inerte). Lancia **una volta** il figlio
   `<exe> --chat-bridge pi-agent` con stdin/stdout in pipe (`stdio: ["pipe","pipe","ignore"]`; nessun socket da
   Node) e lo ferma a `session_shutdown`. Il figlio non tiene in vita Pi; se esce da solo si rilancia al più 3
   volte (dopo 1, 5 e 30 s). Pi ricarica l'estensione a ogni sostituzione di sessione (`/new`, `/resume`, `/fork`,
   `/reload`): il vecchio ponte muore con `session_shutdown`, il nuovo si annuncia e la chat si ricollega.
2. **Ponte** (`relay.rs`, `protocol.rs`). Apre una porta effimera su `127.0.0.1` con una chiave casuale di 256
   bit e la annuncia all'app (`hello`) finché nessuno è collegato; accetta una connessione alla volta (la nuova
   sostituisce la vecchia, al più 4 insieme) e solo da chi presenta la chiave, che viaggia soltanto sul canale
   autenticato col segreto del tab. Collegata l'app dice all'estensione `attach` (manda la storia e poi gli
   eventi); alla chiusura dice `detach` e riprende gli annunci. Gli eventi passano **così come sono** sul socket
   (l'IPC è per frame piccoli); i comandi dell'app (`send`, `abort`) il ponte li ricostruisce da capo prima di
   scriverli sullo stdout: all'estensione arriva solo ciò che il ponte ha costruito. Esce quando lo stdin si chiude.
   Limiti: 1 MiB per un evento, 64 KiB per un comando, 32 KiB per un messaggio; una riga troppo lunga si scarta.
   Le righe si separano **solo su LF** (U+2028 e U+2029 stanno dentro le stringhe JSON): niente `readline`.
3. **Frame** (estensione → app, `t`): `hist_begin`/`hist`/`hist_end` (la storia da `sessionManager.getBranch()`,
   ultime 400 voci, a ogni `attach`, con `busy`), `msg_start`/`msg_end` (messaggi ridotti per ruolo: `user`,
   `assistant` con blocchi `text`/`thinking`/`tool`, `toolResult`, `bashExecution`, `custom`, `summary`), `delta`
   (testo o ragionamento, raggruppati per 40 ms), `tool_start`/`tool_update`/`tool_end` (risultati parziali al più
   ogni 250 ms; le chiamate fatte da un altro strumento, con `parentToolCallId`, si ignorano), `settled` (da
   `agent_settled`), `compaction` (da `session_compact` e `session_compact_failed`), `prompt`/`prompt_end` (da
   `ui_prompt_*`) ed `error`. Ogni testo ha un tetto (32 KiB, output 32 KiB, argomenti 64 KiB, diff 96 KiB) e una
   riga oltre 1 MB (in byte) non si manda.
4. **Mappatura** (`mapping.rs`, pura). Gli id vengono da Pi, così storia e dal vivo parlano degli stessi elementi:
   `user:<ts>`, `text:<ts>:<indice>`, `think:<ts>:<indice>`, `tool:<id chiamata>`, `bash:<ts>` (il comando `!`
   dell'utente); avvisi, domande e fine turno hanno un contatore. Il diff viene dagli argomenti di `edit`
   (`oldText`/`newText`) e `write` (`content`), poi, a strumento finito, dal diff unificato che `edit` mette in
   `details.patch`. `agent_settled` chiude gli strumenti rimasti aperti (`Interrotto` / `Non eseguito`) e produce il
   `TurnEnd` (Interrotto se `aborted`, Fallito se l'ultima risposta era un errore); l'`usage` dei messaggi del turno
   si somma lì. L'origine di un messaggio utente è `chat` o `automation` se l'ha inviato l'estensione (ne ricorda
   gli ultimi 16), altrimenti `terminal`.
5. **Comandi.** Invio: `pi.sendUserMessage(testo, { expandPromptTemplates: true })`, con `deliverAs: "steer"` se Pi
   sta lavorando (`ctx.isIdle()` falso). Interruzione: `ctx.abort()`. Gli allegati arrivano come percorsi in fondo
   al testo (comportamento di base del contratto: Pi legge i file e le immagini con `read`).
6. **Sessione** (`session.rs`). Aspetta l'`hello` (da `on_frame`), si collega fuori dal thread dell'hub e traduce
   gli eventi; la storia rimandata sostituisce la lista (`Snapshot`). Se il ponte sparisce la chat lo dice e si
   ricollega al prossimo `hello`; se dopo 5 s non si è mai collegato avvisa che serve l'estensione attiva (Pi già
   aperto prima dell'aggiornamento dell'app: va riavviato).
7. **Cosa si perde.** I dialoghi delle estensioni (`ctx.ui.*`) restano nel terminale (la chat mostra una domanda
   "rispondi nel terminale"); i nuovi tentativi automatici del modello (`auto_retry_*`) non sono eventi delle
   estensioni, quindi si vede l'errore del modello come avviso e poi la risposta; niente permessi (Pi non li ha) né
   todo; modello, ragionamento e modalità non si cambiano dalla chat (`live_controls` di base). La sessione di un
   `pi` lanciato a mano fuori da un tab, o in modo RPC/JSON/print, non ha chat.

### Riepilogo: cosa dichiara Pi

| Contratto | Pi |
| --- | --- |
| Pacchetto | estensione in `<agente>/extensions/cli-companion-notify/` |
| Eventi | sì, dall'estensione |
| Ripresa | `--session {id}` |
| Automazione | sì; Plan con `--tools` |
| Permessi dei worker | no |
| Preset | sì, `/skill:<nome>` |
| Skill utente | `<agente>/skills` |
| Limiti di utilizzo | no |
| Consumi | sì, dal JSONL |
| Profilo di input | no |
| Modelli | `provider/modello`, nessun suggerito |
| Effort | `--thinking` |
| Avvio interattivo | sì, con `--append-system-prompt` |
| Proxy Headroom | sì, tramite l'estensione (`COMPANION_PROXY_URL`, `COMPANION_PROXY_OPENAI_UPSTREAM`) |
| Chat | sì, specchio dall'estensione tramite il processo ponte `--chat-bridge` |

### Cosa è stato verificato e cosa no

Verificato con Pi 1.6.0 su Windows: un prototipo dell'estensione caricata da
`extensions/`, gli eventi ricevuti, `registerMcpServer`, i flag `--tools`,
`--thinking`, `--model`, `--append-system-prompt` e `--session`, e il formato JSONL
delle sessioni.

Da verificare: il pacchetto installato dall'app, da capo a fondo (installazione,
notifiche, worker, consumi) e l'ambiente WSL.

La chat (sezione 15) è scritta sulla documentazione di Pi 1.6 (`docs/extensions.md`, `docs/json.md`,
`docs/session-format.md`): le fixture dei test di mappatura sono costruite a mano su quei formati e nessun modello
è stato chiamato. Da provare nell'app, con un modello a basso costo: streaming di testo e ragionamento, uno
strumento `edit` e uno `write` (diff), invio dalla chat mentre Pi lavora (steer), interruzione, `/new` e `/resume`
con la chat aperta, Pi in WSL.

## Integrazione di riferimento n. 4: Codex

Codex CLI ha il suo pacchetto (profilo `cli-companion` con MCP e hook, skill), il suo avvio per i worker
(`codex --no-daemon --profile cli-companion ...`), i limiti dell'account (`app-server --stdio`) e i modelli (cache
di Codex, o `model/list` del server di un tab). Questa sezione descrive il contratto che li usa tutti insieme nel
modo più ricco: la **chat** (task T-Codex, analisi: `docs/analisi/codex-chat.md`). Codice: `agents/codex/chat/`.

### Versioni: dalla 0.178 in poi

`codex app-server` si dichiara `[experimental]` e il suo protocollo può cambiare fra una versione e l'altra. La chat
si apre con ogni `0.x` da `0.178` in poi (`version.rs`: `MAJOR` e `MIN_MINOR`); con una versione precedente, un'altra
major o una versione illeggibile il tab funziona come sempre, solo con il terminale, e `open` riporta «La chat richiede
Codex 0.178 o successivo (versione trovata: ...)». Il formato dei messaggi si legge con tolleranza: se una versione più
nuova cambia il protocollo davvero, a decidere sono `initialize` e l'apertura/ripresa del thread, che se falliscono
lasciano il tab con il solo terminale e il motivo. Provare una nuova minor = registrare i flussi (vedi sotto),
rigenerare gli schemi (`codex app-server generate-json-schema --out <cartella>`), aggiornare le fixture; se il
protocollo si rompe, si adatta l'adattatore (`wire`, `items`, `mapping`).

### 16. Chat: `ChatBridge`

Architettura del **server condiviso**, come OpenCode: l'app avvia per ogni tab un `codex app-server` privato, il TUI nel
terminale (`codex --remote ws://127.0.0.1:<porta>`) e la chat sono **due client dello stesso server**, quindi della
stessa sessione. Un messaggio scritto da una parte compare nell'altra, un permesso si risponde da entrambe,
l'interruzione dalla chat ferma il turno nel TUI.

**Ciclo di vita.**

1. *Apertura del terminale* (`prepare_launch`, `launch.rs`/`server.rs`). Porta libera su `127.0.0.1` e token casuale
   (256 bit). Il processo parte **in un thread a parte** (la sonda degli hook costa un secondo la prima volta e
   `prepare_launch` non può aspettare): `codex app-server --listen ws://127.0.0.1:<porta> --ws-auth capability-token
   --ws-token-sha256 <digest> -c ...`, nella cartella del workspace e con l'ambiente del terminale
   (`CLI_COMPANION_SESSION`, `_TOKEN`, `_PORT`). Il token resta **nella memoria dell'app** e nella variabile
   `CODEX_CLI_COMPANION_TOKEN` della shell del tab: sulla riga di comando del server c'è solo il **digest
   SHA-256** (`--ws-token-sha256`, provato), da cui il token non si ricava; nessun file del token su disco. In WSL non si
   avvia nulla: il terminale parte con `--no-daemon` e la chat riporta «non ancora disponibile in WSL».
2. *Riga di avvio* (`launch_command`, `command.rs`). Si attende il server (`GET /readyz`, fino a 40 s) e
   `codex --no-daemon --profile cli-companion [--model ...] [-c ...] ["prompt"]` diventa `codex --remote
   ws://127.0.0.1:<porta> --remote-auth-token-env <VAR> --profile cli-companion [...]`. Una **ripresa** (`... resume
   <id>`) tiene `--profile` davanti e mette le opzioni del server **dopo l'id** (`codex resume <id> --remote ...`, la
   forma provata). Una riga che già indica `--remote` o che non lancia `codex` non si tocca; se qualcosa fallisce la
   riga resta quella originale e il tab si apre senza chat.
3. *Chat* (`open`, `session.rs`). Un thread si collega al server (`rpc.rs`, `ws.rs`), poi cerca la conversazione (vedi
   sotto) e vi si sottoscrive. Se la connessione cade si riconnette (0,5 s, raddoppiando fino a 5 s), rilegge la storia e
   rimanda uno `Snapshot`; se il processo del server è finito manda `Closed` con il motivo. Chiudere la chat non ferma il
   server: è del terminale.
4. *Fine del terminale* (`release_launch`). Il server si ferma con il suo albero (`taskkill /T /F`; il gruppo di
   processi su Linux); all'uscita dell'app si fermano tutti.

**Il profilo non arriva al server: `-c` e il trust degli hook.** `app-server` non accetta `--profile`, e il TUI in
modalità `--remote` non porta al server né il server MCP né gli hook del profilo (provato). Gli si danno con `-c`
(`overrides.rs`), identici a quelli del profilo (un test li confronta con `package::profile`): `mcp_servers.cli-companion`
e un `hooks.<Evento>` per `SessionStart`, `Stop`, `PermissionRequest`, `SessionEnd`. Gli hook dati con `-c` restano
`untrusted` e non partono: servono `hooks.state` con l'impronta (`currentHash`) che solo Codex calcola. Una **sonda**
(`trust.rs`: `codex app-server --stdio` con gli stessi hook, `hooks/list`) la legge; l'impronta dipende solo dal
contenuto dell'hook, non dall'origine (provato: uguale a quella dello stesso hook nel `config.toml`), quindi la sonda si
fa una volta per percorso dell'app e versione di Codex e si ricorda. Su Windows Codex si lancia da `cmd /c` (gli shim
npm): ogni valore `-c` usa stringhe letterali TOML e contiene almeno uno spazio (così Rust lo mette sempre fra
virgolette), e il percorso dell'app non può avere i caratteri che `cmd` interpreta (`exe_is_safe`; altrimenti il server
non parte e il tab resta senza chat). `-c` è «Deprecated» nell'help: è il rischio dichiarato, mitigato dal ripiego al
solo terminale.

**Client WebSocket scritto a mano** (`ws.rs`, `sha1.rs`). Nel grafo delle dipendenze non c'è nessun client WebSocket;
`tungstenite` avrebbe portato `sha1`, `rand`, `bytes` e altro in `Cargo.lock` senza poterlo verificare, per usare poche
funzioni: handshake con `Authorization: Bearer` e verifica di `Sec-WebSocket-Accept` (SHA-1 scritto a mano, con i
vettori di prova), frame di testo, ping/pong, chiusura, frammenti, lunghezze a 64 bit, limite di dimensione (32 MiB), nessuna
estensione. Il token non compare mai in `Debug`, nei log o negli errori.

**Sessione** (`session.rs`, `history.rs`). Il thread lo crea il TUI. La chat lo scopre da `thread/started` (arriva
anche alle connessioni non sottoscritte) o, se si apre dopo il TUI, da `thread/loaded/list` + `thread/read` (si sceglie
quello della ripresa, altrimenti il più recente; i sotto-agenti e i thread effimeri si escludono), poi si sottoscrive con
`thread/resume`. Finché nessun messaggio è stato scritto il server non ha un rollout e risponde `no rollout found`:
si riprova ogni secondo. La storia viene da `thread/turns/list` (gli ultimi 50 turni, in ordine inverso; ripiego su
`thread/read` con i turni, che il server dichiara deprecato) e dà uno `Snapshot`; le richieste di approvazione in
attesa vengono ricapitolate dal server dopo il resume. `/new`, `/fork` e `/resume` nel TUI aprono un altro thread: la
chat riparte da uno `Snapshot` vuoto e lo segue. `initialize` chiede `experimentalApi` (serve a
`thread/settings/update`) e disattiva le notifiche che la chat non usa.

**Comandi.** Messaggio: `turn/start` con `clientUserMessageId` (`cli-companion:...`: il server lo restituisce in
`userMessage.clientId`, [provato], così si distingue `Chat` da `Terminal`); con un turno in corso `turn/steer`, e se il
turno è finito nel frattempo `turn/start`. Compare subito con un id provvisorio che l'elemento del server sostituisce.
Interrompi: `turn/interrupt` (nessun turno = niente da fare). Permesso: la risposta alla richiesta del server con lo
stesso `id` (`accept` / `acceptForSession` / `decline`); le opzioni della card vengono da `availableDecisions` (le regole
persistenti, `acceptWithExecpolicyAmendment` e `applyNetworkPolicyAmendment`, **non** si mostrano) e la card si chiude su
`serverRequest/resolved` anche se la risposta è partita dal TUI. Permessi aggiuntivi, domande all'utente
(`requestUserInput`, elicitation) e le richieste legacy sono `Question`: si rispondono nel terminale.

**Controlli a sessione aperta** (`live_controls`: modello, ragionamento e modalità sono tutti live).
`thread/settings/update` applica la scelta subito al thread, quindi anche al prossimo messaggio scritto nel TUI; la
scelta si ricorda anche per i `turn/start` della chat e, se il thread non c'è ancora, si applica quando compare.
Modalità: `Plan` = read-only + `never`, `Default` = read-only + `on-request`, `AcceptEdits` = workspace-write +
`on-request` (su Windows solo se `windowsSandbox/readiness` è `ready`, altrimenti errore con il motivo), `Bypass` solo
all'avvio. L'elenco dei modelli viene da `model/list` di un server di tab pronto (`catalog.rs`, con `models_cache.json`
come ripiego), con i livelli di ragionamento di ciascuno; il core valida il nome e i livelli (`Effort` conosce `low`...
`max`: `ultra` e `persistent` non si scelgono dalla chat).

**Allegati.** Le immagini vanno come `localImage` (Codex le legge dal disco e le passa al modello come `input_image`)
se il modello le accetta (`inputModalities`, letto da `model/list`); gli altri file restano percorsi nel testo
(`compose`). Un messaggio con la sola immagine compare come «[immagine]».

**Mappatura** (`items.rs`, `mapping.rs`). Gli elementi hanno id `user:`, `text:`, `reasoning:`, `tool:` + `item.id`;
`turn:<id>` per il fine turno, `permission:<id richiesta>`, `question:<id richiesta>`, `todo:<id turno>`. Gli
strumenti hanno i nomi che il frontend riconosce per categoria: `exec_command` (titolo = il comando letto dalle azioni di
Codex, input = la riga vera con la shell), `apply_patch` (diff veri: per un file nuovo o tolto il server manda il
contenuto intero, per uno modificato i blocchi `@@` senza intestazione; l'adattatore li porta a diff unificati con
percorsi relativi alla cartella di lavoro), `mcp__<server>__<tool>`, `web_search`, `view_image`, `subagent`.
`agentMessage` e `reasoning` nascono al primo delta (un messaggio o ragionamento senza testo non compare) e si
chiudono da `item/completed`; le parti del riassunto si separano con una riga vuota. `turn/plan/updated` → `Todo`.
`thread/tokenUsage/updated` → consumi del `TurnEnd`: la crescita del totale del thread nel turno. Gli errori con
`willRetry` sono un solo avviso per turno che si aggiorna; l'errore finale è una `Notice` e il turno `Failed`. Un avviso
identico non si ripete. **Le notifiche e i campi che non si conoscono si ignorano**; i nomi stanno in `wire.rs`,
`items.rs` e `mapping.rs`.

**Perdite e limiti.**

- Il testo grezzo del ragionamento si mostra solo se il modello non manda un riassunto; le durate, i token in cache e le
  classificazioni dei comandi si perdono; le immagini generate e le ricerche web hanno solo titolo e stato.
- La coda dei messaggi (`thread/queue/*`), il piano (`collaborationMode`) e i sotto-agenti non sono gestiti.
- In WSL la chat non c'è (porta non provata); i worker Codex restano senza chat (task a parte).
- Un `codex` digitato a mano nel terminale e un avvio personalizzato restano senza chat.
- «Consenti per la sessione» ha nel frontend l'etichetta «Consenti sempre»: per Codex vale solo per la sessione.
- Un'app uscita male (crash) lascia in vita i server dei suoi tab: ascoltano solo su `127.0.0.1` e con il loro token.
- Con i dati di un account vero il server può mandare cose che qui non sono state viste (`apply_patch` di un modello
  vero, output in streaming di un comando lungo, ragionamento grezzo, `requestUserInput`).

**Fixture.** `agents/codex/chat/tests/fixtures/*.jsonl` sono flussi veri di Codex 0.178.0 registrati con un provider
finto locale (`codex app-server` con `model_provider` su `127.0.0.1`, `CODEX_HOME` temporaneo): un turno di solo testo,
comandi con approvazione accettata e rifiutata, `apply_patch` per file nuovo, modificato e tolto, un turno fallito dopo
cinque tentativi. Per registrarne di nuovi dall'app: avviare una build di debug (nella release la variabile è ignorata) con `CLI_COMPANION_CODEX_RPC_LOG=<file>` e usare la
chat: ogni messaggio del server si accoda al file (una riga JSON; contiene il contenuto della conversazione, solo per
prove locali). Il server finto dei test (`tests/fake_server.rs`) parla WebSocket su `127.0.0.1`, con il token.

### Riepilogo: cosa dichiara Codex

| Contratto | Esito | Perché |
| --- | --- | --- |
| `package` | Sì | profilo `cli-companion` (MCP + hook) e skill nella cartella di Codex |
| `hook-events` | Sì | `SessionStart`, `Stop`, `PermissionRequest`, `SessionEnd` |
| `session-resume` | Sì | `codex resume {id}` |
| `automation` | Sì | `codex --no-daemon --profile cli-companion --sandbox ... "<prompt>"` |
| `usage-limits` | Sì | `app-server --stdio`, `account/rateLimits/read` |
| `models`, `effort` | Sì | `model/list` del server di un tab, o `models_cache.json` |
| `interactive-launch` | Sì | con `--model` e `-c model_reasoning_effort=...` |
| Proxy Headroom, consumi, profilo di input | No | — |
| Chat | Sì, server condiviso `app-server` su WebSocket | Codex 0.178 o successivo, solo Windows e Linux nativi |

### Cosa è stato verificato e cosa no

Verificato con Codex 0.178.0 su Windows (CLI, provider finto, `CODEX_HOME` temporaneo): `app-server` su WebSocket con
`--ws-token-sha256` (e con il file del token), l'handshake e il formato dei frame, due client sullo stesso server
(scoperta del thread, `no rollout found`, resume, richiesta pendente ricapitolata, `serverRequest/resolved`), `clientId`
nell'`userMessage`, `thread/turns/list`, `thread/settings/update` con `experimentalApi`, `item/fileChange/*` con
`apply_patch` (file nuovo, modificato, tolto) e la loro approvazione, gli errori con nuovi tentativi, gli override `-c`
passati da `cmd /c` (MCP, quattro hook) e il trust con `hooks.state` (gli hook partono), l'uguaglianza dell'impronta fra
`-c` e `config.toml`.

**Da provare nell'app** (non si è potuta compilare né aprire un PTY): il TUI `--remote` nel PTY dell'app (ConPTY) con
ridimensionamento e Ctrl+C; la riga riscritta (anche una ripresa e con `--model`/`-c model_reasoning_effort`, se il
TUI remoto le applica); se il TUI mostra modello, ragionamento e modalità cambiati dalla chat; i permessi dei file e dei
comandi con un account vero; `/new`, `/resume` e `/fork` con la chat aperta; l'immagine incollata; la chiusura del tab
(server terminato) e l'uscita dell'app; il tab con una versione di Codex non supportata; WSL.
