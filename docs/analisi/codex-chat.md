# Chat unificata per Codex (fase 4b) — analisi e raccomandazione

> Le sezioni 1-8 sono l'analisi (scritta senza modificare il codice dell'app); cosa è stato implementato, gli esiti
> della fase 0 e cosa resta da provare a mano sono in «Stato attuale».
> Documento gemello di `docs/analisi/chat-unificata.md` (Claude Code, OpenCode,
> Pi): stesso modello comune (`ChatItem`/`ChatEvent`/`ChatCommand`), stesso
> contratto `ChatBridge`, stesse architetture (a) specchio / (b) server o
> headless / (c) ibrida, stessa distinzione verificato / dedotto.
> Ambiente verificato il 2026-12-16 su Windows 11 con **Codex CLI 0.178.0**
> (`codex-cli 0.178.0`, pacchetto npm `@openai/codex`, binario
> `codex-win32-x64/.../bin/codex.exe`). Gli esperimenti sono stati fatti sotto la
> cartella temporanea dello scratchpad di sessione, fuori dal repo, con un
> `CODEX_HOME` temporaneo creato apposta e **cancellato alla fine** (sezione 7).
> Nessun file, config, auth o sessione di `~/.codex` è stato usato, letto o
> copiato. Nessuna chiamata a un modello reale: le prove con un turno completo
> usano un provider finto locale (sezione 7.2).
> Piano: `docs/design/piano-ui-essenziale.html`, fase "3·" (verifica) e "4b".

## Stato attuale (implementazione T-Codex, 2026-12-16)

Le sezioni 1-8 sono l'analisi che ha preceduto il lavoro; il task T-Codex è **implementato** in
`src-tauri/src/agents/codex/chat/` (guida: `docs/wiki/integrare-un-coding-agent.md`, «Integrazione di riferimento n. 4:
Codex»; DESIGN: «Chat di un tab»). Il codice è stato scritto **senza poterlo compilare né eseguire** (nessun `cargo`,
`npm`, `rustc`, `clippy`, `rustfmt`): le verifiche di progetto e la prova nell'app restano da fare (sotto).

### Cosa c'è

- **Contratto `ChatBridge` per Codex** (`chat_bridge: Some(self)`): `features()` con permessi e interruzione,
  `prepare_launch` / `launch_command` / `release_launch` (server privato per tab, riga riscritta, arresto con il
  terminale), `open` (sessione), `live_controls()` con modello, ragionamento e modalità live. Il core non nomina Codex.
- **Client WebSocket scritto a mano** (`ws.rs`, `sha1.rs`), scelto al posto di `tungstenite`: nessuna dipendenza nuova,
  quindi nessun cambiamento di `Cargo.toml` e `Cargo.lock`; l'unica cosa che `tungstenite` avrebbe dato in più era SHA-1,
  scritto qui in venti righe con i vettori di prova. Handshake con token, frame di testo, ping/pong, frammenti, lunghezze
  a 64 bit, limite di 32 MiB, nessuna estensione; il token non compare in `Debug`, log o errori.
- **JSON-RPC** (`rpc.rs`): un thread legge e smista (risposte a chi aspetta, notifiche e richieste del server su un
  canale), così ogni thread può chiamare e attendere.
- **Server per tab** (`server.rs`, `launch.rs`): porta libera su `127.0.0.1`, token da `getrandom`, `codex app-server
  --listen ws://127.0.0.1:<porta> --ws-auth capability-token --ws-token-sha256 <digest> -c ...`, avviato **in un
  thread a parte** (versione controllata, sonda degli hook, spawn); `wait_ready` su `GET /readyz`; arresto con
  `taskkill /T /F`.
- **Riga di avvio** (`command.rs`): `--no-daemon` → `--remote <url> --remote-auth-token-env CLI_COMPANION_CODEX_REMOTE_TOKEN`;
  per le riprese le opzioni vanno dopo l'id.
- **Override `-c`** (`overrides.rs`, `trust.rs`): server MCP e quattro hook uguali a quelli del profilo (un test li
  confronta con `package::profile`), più `hooks.state` con le impronte lette da una sonda (`hooks/list`), in memoria per
  percorso dell'app e versione di Codex.
- **Sessione** (`session.rs`, `history.rs`): scoperta del thread (`thread/started`, `thread/loaded/list`), resume con
  nuovi tentativi su `no rollout found`, storia da `thread/turns/list`, riconnessione, `Closed`, `/new` e simili.
- **Mappatura** (`items.rs`, `mapping.rs`): messaggi, ragionamento, comandi, modifiche ai file con diff unificati,
  strumenti MCP, piano, permessi come card, domande, avvisi, errori, consumi del turno.
- **Comandi e controlli**: `turn/start` / `turn/steer`, `turn/interrupt`, risposta alle approvazioni,
  `thread/settings/update` per modello/ragionamento/modalità (la modalità «accetta modifiche» su Windows solo con il
  sandbox configurato), immagini come `localImage` se il modello le accetta, elenco modelli da `model/list`
  (`catalog.rs`, ripiego sulla cache).
- **Variabile `CLI_COMPANION_CODEX_RPC_LOG=<file>`**: registra ogni messaggio ricevuto dal server (una riga JSON); solo nelle build di debug.
- **Test** (Rust): 126 test in `agents/codex/chat/`, di cui 104 in `tests/` (client WebSocket, JSON-RPC, riga
  riscritta, override, mappatura su flussi veri, storia, sessione contro un server finto con WebSocket) e il resto in
  linea in `launch.rs`, `server.rs`, `version.rs`, `trust.rs`, `sha1.rs`. Fixture in `tests/fixtures/` (flussi veri di
  Codex 0.178.0).

### Che cosa è cambiato rispetto al piano (scoperto in fase 0)

| Piano (sezioni 4 e task) | Fatto | Perché |
| --- | --- | --- |
| Token su un file nella cartella dati, da eliminare con il tab | **Digest SHA-256 sulla riga** (`--ws-token-sha256`), nessun file | Provato: funziona e rifiuta il token sbagliato. Dal digest il token non si ricava; non c'è nulla da cancellare né permessi da gestire |
| Cambio modello/ragionamento solo nel `turn/start` | **`thread/settings/update`** (con `capabilities.experimentalApi`) | Provato: applica al thread subito, quindi anche al prossimo messaggio scritto nel TUI; per i `turn/start` della chat le scelte si mandano comunque |
| `thread/read` con i turni per la storia | **`thread/turns/list`** (50 turni, `itemsView: full`, ordine inverso), ripiego su `thread/read` | `thread/read` con i turni emette `deprecationNotice` («Full-history hydration is deprecated»); `turns/list` funziona e non è deprecato |
| Diff «nativi» dei `fileChange` | Si costruiscono: per un file nuovo o tolto il server manda il **contenuto intero**, per uno modificato i blocchi `@@` **senza intestazione** | Provato con `apply_patch` reali (`item.changes[].diff`) |
| Hook in `-c` con il trust: «provare in fase 0» | Funziona, con la **sonda** | L'impronta (`currentHash`) dipende solo dal contenuto dell'hook: uguale a quella dello stesso hook in `config.toml`; con `hooks.state` i quattro hook partono |
| `-c` come argomenti normali | Valori in **stringhe letterali TOML**, ognuno con uno spazio | Su Windows `codex` si lancia da `cmd /c`: un argomento senza spazi non verrebbe messo fra virgolette e `<` `>` di `<session-flags>` sarebbero redirezioni |
| Dichiarare `ModelCatalog` solo dalla cache | `available()` prova il server di un tab pronto | Il catalogo dipende dall'account e dal provider |
| Task: `command.rs` per i comandi | `session.rs` (comandi) e `command.rs` (riga di avvio) | Come OpenCode: `command.rs` è la riga riscritta |

### Esiti della fase 0

Fatta con la CLI `codex` 0.178.0 (stdio e WebSocket) e un `CODEX_HOME` temporaneo con un provider finto locale (provider
Responses che risponde a `POST /v1/responses`; il nome di modello `gpt-6.3-astra`, presente nell'elenco incorporato, fa
offrire a Codex anche `apply_patch`). Le prove **nel PTY dell'app** non si sono potute fare (serve compilare l'app):
restano da fare a mano.

| Punto del task | Esito |
| --- | --- |
| 0.1 TUI `--remote` e server nel PTY dell'app (ConPTY), ridimensionamento, Ctrl+C | **Da fare a mano.** Con la CLI: server WebSocket e `codex --remote` accettano gli argomenti (anche `resume` con `--remote` prima o dopo l'id); il TUI non si può avviare senza terminale |
| 0.2 `--ws-token-sha256` | **Funziona**; il file con newline finale pure; token sbagliato o assente → HTTP 401 |
| 0.3 Hook in `-c` con `hooks.state` | **Funziona**, quattro hook su quattro `trusted`, partono `session-start` e `finished`; l'impronta coincide con quella di un hook identico in `config.toml` (non si è potuto approvare in `/hooks` nel TUI: l'approvazione scrive `currentHash`) |
| 0.4 Il TUI mostra le scelte della chat? `thread/settings/updated` con `experimentalApi` | La notifica **arriva** al client che l'ha chiesta; **se il TUI aggiorna l'interfaccia resta da provare** (il thread cambia davvero: il turno successivo usa il nuovo modello, anche se scritto nel TUI) |
| 0.5 Eco di `clientUserMessageId` in `userMessage.clientId` | **Sì**, sia in `item/started` sia nella storia (null se il messaggio non lo porta) |
| 0.6 Modello vero: `apply_patch`, output in streaming, `/new` `/resume` `/fork` | `apply_patch` **provato** con il provider finto (file nuovo, modificato, tolto; richiesta `item/fileChange/requestApproval` senza `availableDecisions`; `turn/diff/updated` in più). **Non provati**: l'output in streaming di un comando (`outputDelta`), il ragionamento grezzo, `request_user_input`, `turn/plan/updated` (il finto non offre `update_plan`), `/new` `/resume` `/fork` nel TUI |

Altro provato in questa sessione: due client WebSocket sullo stesso server (il secondo scopre il thread con
`thread/started`, `thread/resume` fallisce con `no rollout found` prima del primo messaggio, poi riceve la richiesta
di approvazione pendente e risponde; il primo vede `serverRequest/resolved`); `thread/loaded/list`; `thread/read` senza
turni; `turn/steer` e `turn/interrupt` senza turno attivo (errori `no active turn to ...`); un turno fallito (cinque
`error` con `willRetry: true`, `thread/status/changed → systemError`, un `error` finale, `turn/completed` con
`status: failed` e `turn.items` vuoto: gli elementi non vanno letti da lì); `optOutNotificationMethods` con un nome
sconosciuto (ignorato); l'intero lancio come lo costruisce `serve_command` (server su WebSocket, token sha256, MCP e
quattro hook con trust, via `cmd /c`).

### Da provare a mano nell'app (con un account o un provider di prova)

1. Un tab Codex nuovo e uno ripreso mostrano l'interruttore Terminale | Chat; il TUI parte con `--remote` nel PTY
   dell'app (aspetto, ridimensionamento, Ctrl+C, `exit`).
2. Messaggio dalla chat → compare nel TUI; messaggio digitato nel TUI → compare nella chat, con ragionamento e risposta in
   streaming.
3. Comando con approvazione: la card risponde e sblocca; risponde il TUI → la card si chiude. Modifica di un file con
   `apply_patch`: diff e permesso.
4. Interrompi dalla chat ferma il turno anche nel TUI.
5. Modello, ragionamento e modalità dal composer: il turno successivo li usa **anche se scritto nel TUI**; il TUI li
   mostra? «Accetta modifiche» è disattivato con il motivo se il sandbox di Windows non è configurato.
6. Un'immagine incollata arriva all'agente (con un modello che accetta immagini e con uno che non le accetta).
7. Chiudere il tab ferma il server (nessun `codex.exe` rimasto) e il token non resta da nessuna parte; uscire dall'app
   ferma tutti i server.
8. MCP (`mcp__cli-companion__*` nel TUI), stato «al lavoro»/«serve a te» e id di sessione per il ripristino continuano a
   funzionare (gli hook in `-c`); `-c model_reasoning_effort` e `--model` nella riga riscritta sono applicati dal TUI
   remoto?
9. `/new`, `/resume`, `/fork` nel TUI con la chat aperta (la chat segue il nuovo thread); un sotto-agente non cambia la
   chat.
10. Versione di Codex non supportata (la chat non si apre, il tab funziona e dice perché); server che non parte; WSL
    (nessuna chat, motivo mostrato); riavvio dell'app con tab ripristinati.

### Verifiche di progetto da eseguire

Da `src-tauri/`: `cargo fmt --check` (i test e qualche riga lunga possono richiedere un `cargo fmt`, il codice non è
stato formattato con `rustfmt`), `cargo clippy --all-targets -- -D warnings`, `env -u WSLENV cargo test` (compresi
`conformance` e `architecture`). Dalla radice: `npm run bindings` (nessun DTO nuovo né modificato: nessun diff atteso),
`npm run lint`, `npm run format:check`, `npm run typecheck`, `npm test`.

### Pulizia degli esperimenti (fase 0)

Tutte le prove con la CLI hanno usato `CODEX_HOME` puntato a una cartella temporanea nuova dello scratchpad di sessione
(con `config.toml` del provider finto e un profilo `cli-companion.config.toml` finto), con `timeout` e i processi chiusi
(`taskkill /T /F`); la cartella e i file di prova (script Node, schemi, flussi registrati, log) sono stati **cancellati
alla fine**. `~/.codex` non è stato usato, letto, copiato né modificato.

---

## Sintesi

- **Per Codex "stessa sessione" in Terminale e in Chat si può avere con
  fedeltà piena, con l'architettura (b) "server condiviso"** [provato su Windows].
  Codex 0.178.0 ha un server di protocollo, `codex app-server`, con trasporto
  WebSocket su loopback e autenticazione a token (`--listen ws://127.0.0.1:<porta>
  --ws-auth capability-token --ws-token-file <file>`), e il TUI sa collegarsi a un
  server esistente: `codex --remote ws://127.0.0.1:<porta> --remote-auth-token-env
  <VAR>`. Nell'esperimento il TUI e un secondo client JSON-RPC erano collegati allo
  stesso server:
  - un messaggio inviato dal client (`turn/start`) è comparso nel TUI, con
    ragionamento e risposta in streaming;
  - un messaggio digitato nel TUI è stato visto dal client (`item/started`);
  - la richiesta di approvazione di un comando è arrivata a **entrambi**; il
    client ha risposto `accept`, il TUI ha chiuso il suo dialogo e il comando è
    partito;
  - `turn/interrupt` dal client ha fermato il turno nel TUI.

  È lo stesso schema di OpenCode (server privato per tab, TUI e chat client alla
  pari), con un protocollo più ricco e con approvazioni, diff dei file, piano,
  token e limiti già nel flusso.
- **Differenze rispetto a OpenCode che pesano sul progetto** (tutte provate):
  1. il profilo `cli-companion` (`-p`) **non si può dare al server** (`app-server`
     non accetta `--profile`) e in modalità `--remote` il TUI manda al server solo
     le impostazioni di modello, non **il server MCP né gli hook** del profilo.
     Vanno dati al server con `-c` (MCP: funziona; hook: funzionano solo con il
     trust esplicito, sezione 4.1);
  2. un thread **senza nessun messaggio non ha rollout**: un secondo client non
     può fare `thread/resume` e `codex resume <id> --remote` fallisce
     ("no rollout found"). Il thread lo crea il TUI e la chat lo aggancia dopo il
     primo messaggio (sezione 4.2);
  3. su questo PC il sandbox di Windows è `notConfigured` e una richiesta
     `workspace-write` diventa `readOnly`: la modalità "accetta modifiche" va
     condizionata (sezione 5);
  4. nessuna libreria WebSocket nel grafo delle dipendenze (`Cargo.lock`): serve
     un client WebSocket (sezione 6, T-Codex).
- **Controlli a sessione aperta**: modello e ragionamento si cambiano dalla chat
  (override per turno che persistono sul thread, e il TUI li usa al turno
  successivo) [provato]. L'approvazione si cambia allo stesso modo [provato per
  `approvalPolicy`]; il sandbox solo dove disponibile.
- **Allegati**: le immagini arrivano nativamente (`localImage` → `input_image` con
  data URL nella richiesta al modello) [provato]; gli altri file restano percorsi
  nel testo (comportamento di base del contratto).
- **Raccomandazione**: architettura (b) con un `app-server` per tab, nessun
  daemon condiviso, adattatore `agents/codex/chat/` sullo schema di
  `agents/opencode/chat/`. Specchio dal rollout (a) e passaggio di consegne (c)
  scartati (sezione 2). Un solo task, **T-Codex**, con una **fase 0 di prove
  nel PTY dell'app** (sezione 8), stima 6–9 giorni-sviluppatore.
- **Rischio maggiore**: `app-server` e `remote-control` sono etichettati
  `[experimental]` e la versione è 0.x; il protocollo è lo stesso che l'app usa
  già per i limiti (`agents/codex/usage_limits.rs`), quindi il rischio è già
  accettato dal repo ma va isolato come per OpenCode (adattatore tollerante,
  versione controllata, degradazione al solo Terminale).

---

## 1. Canali strutturati di Codex 0.178.0

### 1.1 Elenco dei canali

| Canale | Cosa espone | Stabilità | Prova |
| --- | --- | --- | --- |
| **`codex app-server`** (JSON-RPC, una riga JSON per messaggio) | Il protocollo completo di un client ricco: thread, turni, item, delta, approvazioni, modelli, configurazione, account, limiti. Trasporti: `stdio://` (predefinito), `ws://IP:PORT`, `unix://[PATH]`, `off`. Autenticazione WebSocket: `--ws-auth capability-token` (+ `--ws-token-file` o `--ws-token-sha256`) oppure `signed-bearer-token` (JWT) | **`[experimental]`** nell'help; lo schema ha un livello sperimentale separato (`--experimental`). È il protocollo dei client ufficiali (l'help cita l'estensione VS Code) | E1, E2, E3, E5, E7 |
| **TUI remoto**: `codex --remote <ADDR> [--remote-auth-token-env <VAR>]`, anche per `resume`, `queue`, `agents` | Il TUI diventa un client di un app-server esistente (`ws://`, `wss://`, `unix://`). Il token viaggia in una variabile d'ambiente. `--remote-auth-token-env` richiede `wss://` o `ws://` su loopback (altrimenti errore) | Opzione del TUI senza etichetta "experimental", ma dipende da `app-server` | E1, E8 |
| **Daemon condiviso** (`daemon_auto_start` stabile; `codex app-server daemon start/stop/...`, `app-server proxy --sock`, `remote-control`) | Un server in background condiviso fra i terminali. È il motivo per cui l'app avvia `codex --no-daemon ...` (`agents/codex/mod.rs:39-41`) | `[experimental]` (`remote-control`, `proxy`); `daemon_auto_start` è stabile e **attivo** | E1, E13 (`feature list`) |
| **`codex exec --json`** | JSONL di un solo run: `thread.started`, `turn.started`, `item.completed` (`reasoning`, `agent_message`, `error`...), `turn.completed` con `usage`. **Rifiuta subito le richieste di approvazione** ("runs non-interactively and immediately rejects approval requests") | Pubblico, ma non interattivo | E13 |
| **Rollout JSONL** (`<CODEX_HOME>/sessions/AAAA/MM/GG/rollout-<data>-<id>.jsonl`) | Una riga per record con `ordinal`: `session_meta`, `turn_context`, `response_item/{message,reasoning,...}`, `event_msg/{task_started,item_completed,token_count,task_complete,turn_aborted,thread_settings_applied}`, `world_state`, `token_usage_record`. Item **completi**, nessun delta | Formato interno (nessun contratto) | E14 |
| **Hook** (`[[hooks.<Evento>]]` nel profilo; eventi del protocollo: `sessionStart`, `userPromptSubmit`, `preToolUse`, `permissionRequest`, `postToolUse`, `preCompact`, `postCompact`, `subagentStart`, `subagentStop`, `stop`, `interrupt`, `sessionEnd`, `preModelRequest`, `postModelRequest`) | L'app ne usa 4 (`SessionStart`, `Stop`, `PermissionRequest`, `SessionEnd`: `agents/codex/package.rs:21-26`). I campi letti oggi: `session_id`, `transcript_path`, `source`, `reason`, `stop_hook_active`, `last_assistant_message`, `tool_name`, `message` (`agents/codex/mod.rs:62-85`). Un hook **non** dà un flusso di delta e non riceve decisioni dall'app | Pubblico; richiede il **trust** dell'hook (stato `untrusted`/`trusted`/`modified`) | E12 |
| **`codex mcp`** | Gestione dei server MCP *esterni* di Codex (`list/get/add/remove/login/logout`) | Pubblico | E13 |
| **`codex mcp-server`** | **Non esiste più** in 0.178.0: il comando viene trattato come prompt dell'interfaccia principale | — | E13 |
| `notify` in `config.toml` | Nello schema di `config/read` esiste la chiave `notify` (null); non è un flusso di chat | Non indagato oltre | E3 |

**Conclusione.** L'unico canale che dà un flusso strutturato completo *e* una
sessione condivisa con il TUI è `app-server` + `--remote`. Gli altri sono
parziali: l'hook non porta delta né risposte; il rollout è interno e non ha
approvazioni; `exec --json` non è interattivo.

### 1.2 Protocollo di `app-server`: ciò che serve alla chat

Schemi generati con `codex app-server generate-json-schema --out <dir>`
(333 file JSON) e `generate-ts` (842 file TS) [E2]. Livello stabile:
**110 richieste del client**, **88 notifiche del server**, **10 richieste del
server** (approvazioni e domande), 1 notifica del client (`initialized`).
Con `--experimental` le richieste del client salgono a 196 (le notifiche e le
richieste del server restano uguali).

**Apertura e sessione**

| Metodo | Uso nella chat | Stato |
| --- | --- | --- |
| `initialize` {`clientInfo`, `capabilities`?} poi notifica `initialized` | Handshake. `capabilities.experimentalApi` abilita i metodi sperimentali; `capabilities.optOutNotificationMethods` sopprime notifiche per connessione (es. `account/rateLimits/updated`, `thread/started`). La risposta riporta `codexHome` | Provato (senza `capabilities`) |
| `thread/start` {`cwd`, `model`, `approvalPolicy`, `sandbox`, `config`, ...} | Crea un thread. `config` accetta override arbitrari (provato: `mcp_servers` sì, `hooks` no) | Provato |
| `thread/resume` {`threadId`, `excludeTurns`, override...} | **Sottoscrive** la connessione agli eventi del thread. Fallisce con `no rollout found for thread id` se il thread non ha ancora avuto un messaggio | Provato |
| `thread/loaded/list`, `thread/list`, `thread/read` {`includeTurns`}, `thread/turns/list`, `thread/items/list` | Scoperta dei thread e storia. `thread/read` funziona anche senza sottoscrizione. `thread/loaded/list` elenca i thread caricati nel server | Provato (`loaded/list`, `read`, `list`); `turns/list` e `items/list` solo da schema |
| `thread/fork`, `thread/archive`, `thread/name/set`, `thread/compact/start`, `thread/revert`, `thread/shellCommand` | Fuori dal primo giro | Solo schema |
| `thread/unsubscribe` | Chiusura della chat senza fermare il thread | Solo schema |

**Turno**

| Metodo | Uso | Stato |
| --- | --- | --- |
| `turn/start` {`threadId`, `input`[], `model`, `effort`, `approvalPolicy`, `sandboxPolicy`, `clientUserMessageId`, ...} | Invia un messaggio. Funziona **anche senza `thread/resume`**. Gli override valgono "per questo turno e i successivi" e **persistono** sul thread | Provato |
| `turn/steer` {`threadId`, `expectedTurnId`, `input`} | Messaggio durante un turno attivo (come `deliverAs: "steer"` di Pi). Risposta `{turnId}`; il turno in corso ha proseguito con il nuovo input | Provato (con modello finto) |
| `turn/interrupt` {`threadId`, `turnId`} | Interrompe. `{}`; poi `turn/completed` con `status: "interrupted"`. Senza turno attivo: errore `no active turn to interrupt` | Provato |
| `thread/settings/update`, `turn/settings/update` (sperimentali) | Cambiare modello/effort/approvazione/sandbox/`permissions`/`collaborationMode` senza avviare un turno, o per il turno in corso | Solo schema |
| `thread/queue/*` (sperimentali), `codex queue` | Coda di messaggi per un thread | Solo schema e help |
| `review/start` | Revisione del codice | Solo schema |

**Notifiche del server** (88; quelle che contano) e **richieste del server**:

| Evento | Contenuto | Stato |
| --- | --- | --- |
| `thread/started` {thread} | Arriva a **tutte le connessioni** (anche non sottoscritte): così la chat scopre il thread creato dal TUI | Provato |
| `thread/status/changed` {`status`: `idle` \| `active`{`activeFlags`: `waitingOnApproval`, `waitingOnUserInput`} \| `notLoaded` \| `systemError`} | Stato del thread; `waitingOnApproval` = in attesa di te | Provato |
| `turn/started`, `turn/completed` {turn: `status` `completed`/`interrupted`/`failed`/`inProgress`, `error`, `durationMs`} | Inizio e fine turno | Provato |
| `item/started`, `item/completed` {item, `turnId`, tempi in ms} | Ciclo di vita di ogni item (vedi 3) | Provato per `userMessage`, `reasoning`, `agentMessage`, `commandExecution`; gli altri solo da schema |
| `item/agentMessage/delta` {`itemId`, `delta`} | Testo della risposta in streaming | Provato |
| `item/reasoning/summaryTextDelta`, `summaryPartAdded`, `item/reasoning/textDelta` | Ragionamento: riassunto (provato) o testo grezzo (solo se il modello lo dà) | Riassunto provato; grezzo solo schema |
| `item/commandExecution/outputDelta`, `item/commandExecution/terminalInteraction` | Output dei comandi in streaming | Solo schema (il comando di prova non produceva output) |
| `item/fileChange/patchUpdated`, `turn/diff/updated` {`diff` unificato aggregato}, `item/fileChange/outputDelta` (deprecata, "il server non la emette più") | Diff delle modifiche | Solo schema |
| `turn/plan/updated` {`plan`: [{`step`, `status`: `pending`/`inProgress`/`completed`}], `explanation`}, `item/plan/delta` | Piano di lavoro | Solo schema |
| `thread/tokenUsage/updated` {`total`/`last`: `inputTokens`, `cachedInputTokens`, `outputTokens`, `reasoningOutputTokens`, `totalTokens`; `modelContextWindow`} | Consumi | Provato |
| `account/rateLimits/updated` (+ richiesta `account/rateLimits/read`, già usata da `usage_limits.rs`) | Limiti dell'account, anche in diretta | Notifica provata (vuota senza account); lettura: errore senza login |
| `error` {`error`, `willRetry`}, `warning`, `guardianWarning`, `model/rerouted`, `deprecationNotice`, `configWarning`, `thread/compacted` | Errori, avvisi, ripetizioni, compaction | `warning` provato (modello non noto) |
| `hook/started`, `hook/completed` | Esecuzione degli hook | Provato |
| `serverRequest/resolved` {`requestId`, `threadId`} | **Una richiesta del server è stata risolta** (da chiunque): chiude la card | Provato |
| **Richiesta del server** `item/commandExecution/requestApproval` {`command`, `cwd`, `commandActions`, `reason`, `availableDecisions`, `proposedExecpolicyAmendment`, ...} → risposta `{decision}` | Approvazione di un comando | Provato |
| **Richiesta del server** `item/fileChange/requestApproval` {`reason`, `grantRoot`...} → `{decision}`; `item/permissions/requestApproval`; `item/tool/requestUserInput` (domande, sperimentale); `mcpServer/elicitation/request`; `item/tool/call`; `applyPatchApproval` e `execCommandApproval` (legacy) | Altri permessi e domande | Solo schema |
| Decisioni dei comandi: `accept`, `acceptForSession`, `acceptWithExecpolicyAmendment`, `applyNetworkPolicyAmendment`, `decline`, `cancel` (= rifiuta **e** interrompe il turno). Dei file: `accept`, `acceptForSession`, `decline`, `cancel` | `availableDecisions` dice quali valgono *per quella richiesta* (nel provato: `accept`, `acceptWithExecpolicyAmendment`, `cancel`; `decline` è stato accettato lo stesso) | Provato per `accept` e `decline` |

**Modelli e controlli**

| Metodo | Contenuto | Stato |
| --- | --- | --- |
| `model/list` | Senza autenticazione ha risposto con 12 modelli: `id`, `displayName`, `description`, `hidden`, `isDefault`, `supportedReasoningEfforts` [{`reasoningEffort`, `description`}], `defaultReasoningEffort`, `inputModalities` (`text`, `image`, `audio`), `serviceTiers` | Provato |
| `permissionProfile/list` | `:read-only`, `:workspace`, `:danger-full-access` (con `allowed`) | Provato |
| `windowsSandbox/readiness` | `{"status":"notConfigured"}` su questo PC | Provato |
| `config/read` {`includeLayers`, `cwd`} | Config effettiva del server (non del profilo del TUI) | Provato |
| `hooks/list` {`cwds`} | Hook visibili al server con `trustStatus` (`untrusted`/`trusted`/`modified`/`managed`), `key` e `currentHash` | Provato |
| `collaborationMode/list` (sperimentale) | Modalità di collaborazione (piano) | Solo schema |

---

## 2. Architetture per "la stessa sessione" in Terminale e in Chat

### (a) Specchio

Il TUI gira nel PTY come oggi (`codex --no-daemon --profile cli-companion`). La
chat si ricostruisce da una sorgente passiva:

- **Rollout JSONL** (tail di `<CODEX_HOME>/sessions/...`): record completi, mai
  delta; formato interno; nessuna traccia delle approvazioni nei record che
  abbiamo visto; input solo scrivendo nel PTY.
- **Hook** `userPromptSubmit`, `preToolUse`, `postToolUse`, `stop`,
  `permissionRequest`: il percorso di Claude Code. Il contenuto dei payload non
  è stato provato (l'app oggi ne legge solo pochi campi). Come per Claude Code
  niente token e interruzione con `Esc` nel PTY.

### (b) Server condiviso

L'app avvia per ogni tab un `codex app-server` privato su `127.0.0.1`. Il TUI nel
PTY è `codex --remote ws://127.0.0.1:<porta> ...` e la chat è un secondo client
JSON-RPC sullo stesso server: stessa sessione, stessi eventi, approvazioni
visibili a entrambi.

### (c) Passaggio di consegne

Un processo alla volta sulla stessa sessione con `codex resume <id>`:
- `codex exec resume --json` è non interattivo e **rifiuta le approvazioni**
  (E13);
- un `app-server --stdio` è per un solo client e non ha un TUI.
Cambiare vista riavvierebbe il processo e perderebbe i permessi "per la
sessione".

### Confronto

| | (a) specchio rollout/hook | (b) server condiviso `--remote` | (c) consegna con `resume` |
| --- | --- | --- | --- |
| Fedeltà della chat | Item completi (rollout) o granularità di tool/turno (hook). Niente token | **Piena**: delta di testo e ragionamento, item con stato, diff, piano, token, approvazioni, errori | Alta ma solo con un processo alla volta |
| Scrivere dalla chat | Testo nel PTY (bracketed paste), nessun id del messaggio | `turn/start` / `turn/steer` con `clientUserMessageId` | Si riavvia il processo |
| Permessi dalla chat | Solo con hook bloccante: **non provato** che l'hook `PermissionRequest` di Codex accetti una decisione | Risposta JSON-RPC alla richiesta del server; la card si chiude su `serverRequest/resolved` [provato] | Rifiutati da `exec` |
| Interrompere | `Esc` nel PTY | `turn/interrupt` [provato] | — |
| Modello, ragionamento, modalità live | No | Sì, per turno [provato] | No |
| Cambiamenti al lancio | Nessuno | Riscrittura della riga e processo di supporto per tab (come OpenCode) | Riavvio a ogni cambio |
| Profilo `cli-companion` (MCP + hook) | Invariato | **Va dato al server** con `-c` (E12) | Invariato |
| Stabilità | Rollout interno | `app-server` sperimentale | Pubblico ma limitato |

### Scelta

**(b)**. Motivo: è l'unico canale che dà fedeltà piena e sessione condivisa
senza ricostruzioni, e l'app ha già il meccanismo per un processo di supporto
per tab (`prepare_launch` / `launch_command` / `release_launch`, usato da
OpenCode). (a) resta come degradazione solo se il server non parte; non
la implementiamo in T-Codex.

### Comportamenti trasversali (architettura (b))

| Aspetto | Comportamento |
| --- | --- |
| Scrivere in un lato | Il messaggio del client compare nel TUI e quello del TUI arriva al client [provato] |
| Scoperta del thread | Il TUI crea il thread all'avvio: `thread/started` arriva alla chat [provato] |
| Primo messaggio | Fino al primo messaggio non c'è rollout: `thread/resume` fallisce e `codex resume <id> --remote` pure [provato]. La chat riprova a sottoscrivere; nel frattempo non c'è nulla da mostrare. Se la chat invia per prima il messaggio con `turn/start` (funziona senza resume), subito dopo si sottoscrive e legge la storia con `thread/read` |
| Permessi | La richiesta arriva a TUI e chat; risponde chi arriva prima; l'altro vede `serverRequest/resolved` e chiude il dialogo [provato]. Una richiesta già in attesa viene recapitata a un client che si sottoscrive dopo [provato: la chat ha ricevuto una richiesta pendente dopo `thread/resume`] |
| Interruzione | `turn/interrupt` dalla chat; il TUI mostra "Conversation interrupted" [provato] |
| Slash command e skill | `UserInput` supporta `skill` e `mention` (`{name,path}`); i comandi `/...` sono del TUI. Non provati |
| Immagini | Vedi 4.5 |

---

## 3. Mappatura verso il modello comune e cosa si perde

Il modello comune è in `src-tauri/src/chat/model.rs` (`ChatItem`: `User`,
`Assistant`, `Reasoning`, `Tool`, `Permission`, `Question`, `Todo`, `Notice`,
`TurnEnd`; `ChatEvent`: `Snapshot`, `Upsert`, `AppendText`, `Remove`,
`Closed`; `ChatCommand`: `Send`, `Interrupt`, `ReplyPermission`).

### Item e notifiche → `ChatItem`

| Codex | `ChatItem` / `ChatEvent` | Note e perdite |
| --- | --- | --- |
| `userMessage` (`content[]`) | `User`; `origin` `Chat` se l'id del messaggio coincide con il `clientUserMessageId` inviato (ricordare gli ultimi), altrimenti `Terminal` (o `Automation`) | Che `clientId` torni nell'item **non è provato** (con `clientUserMessageId` assente è `null`). Alternativa: ricordare il testo come fa l'adattatore di Pi. Immagini → segnaposto nel testo |
| `agentMessage` + `item/agentMessage/delta` | `Assistant` (`streaming`) con `AppendText`; `item/completed` chiude con il testo finale | `phase`, `memoryCitation`, `moderation` si perdono |
| `reasoning` (`summary[]`, `content[]`) + `summaryTextDelta` | `Reasoning` con `AppendText` | Di norma solo il **riassunto**; il testo grezzo solo se il modello lo manda (non provato). Più `summaryIndex`: concatenare con riga vuota |
| `commandExecution` (`command`, `cwd`, `status`, `exitCode`, `aggregatedOutput`, `commandActions`) | `Tool` (`name` "Comando", `input` = comando, `output`, stato) | `inProgress`→`Running`, `completed`→`Done`, `failed`→`Error`, `declined`→`Error` con "Rifiutato". `commandActions` (lettura/ricerca/...) e `durationMs` si perdono. L'output in streaming (`outputDelta`) passa per `Upsert` dell'item, non per `AppendText` |
| `fileChange` (`changes[]`: `path`, `kind` `add`/`delete`/`update`+`move_path`, `diff`) | `Tool` con `diffs: Vec<FileDiff>` | **Diff nativi**, nessun calcolo come per OpenCode e Pi. `turn/diff/updated` (diff aggregato del turno) non serve come item; **non provato** con un `apply_patch` reale (il modello finto non lo offre) |
| `mcpToolCall` (`server`, `tool`, `arguments`, `result`, `error`) | `Tool` (`name` `server.tool`) | `mcpAppUi` e risorse si perdono |
| `dynamicToolCall`, `webSearch`, `imageView`, `imageGeneration`, `sleep`, `collabAgentToolCall`, `subAgentActivity` | `Tool` generico o `Notice` | Dettagli dei sotto-agenti e delle immagini generate si perdono |
| `turn/plan/updated` (`plan[]`) e item `plan` | `Todo` (`pending`→`Pending`, `inProgress`→`InProgress`, `completed`→`Done`) | Corrispondenza esatta |
| `requestApproval` (comando, file, permessi) | `Permission` (id `permission:<requestId>`, `tool`, `summary` = comando o `reason`, `resources` = `cwd`/`grantRoot`) | Opzioni da `availableDecisions` (vedi 4.3). `serverRequest/resolved` chiude la card |
| `item/tool/requestUserInput`, `mcpServer/elicitation/request` | `Question` con le scelte; si risponde nel terminale (nessun `ChatCommand::Answer` oggi) | Come per OpenCode `form` |
| `turn/completed` (+ `thread/tokenUsage/updated`) | `TurnEnd` (`completed`→`Ok`, `interrupted`→`Interrupted`, `failed`→`Failed`) con `ChatUsage{input_tokens, output_tokens}` da `last` | `cachedInputTokens`, `reasoningOutputTokens`, `modelContextWindow` si perdono (il modello comune non li ha). Un `turn.error` diventa anche una `Notice` `Error` |
| `error` (`willRetry`), `warning`, `model/rerouted`, `thread/compacted`, item `contextCompaction` | `Notice` (`Warn` se `willRetry`, altrimenti `Error`; `Info` per compaction e reroute) | `deprecationNotice` e `configWarning` si ignorano |
| `hook/started`, `hook/completed`, `account/*`, `mcpServer/*`, `fs/changed` | Ignorati dalla chat | `account/rateLimits/updated` potrebbe alimentare i limiti già mostrati (fuori scopo) |

**Idempotenza.** Ogni item di Codex ha un `id` stabile (`item.id`); gli id dei
messaggi di sistema sono UUID, quelli delle chiamate ai tool vengono dal
modello (`call_...`). Gli `Upsert` ripetuti sostituiscono, come richiede il
contratto.

### `ChatCommand` → Codex

| Comando | Codex |
| --- | --- |
| `Send{text}` / `send_message(OutgoingMessage)` | `turn/start` con `input[]`; se c'è un turno attivo, `turn/steer` con `expectedTurnId` (ricordato dagli eventi `turn/started`) |
| `Interrupt` | `turn/interrupt` {`threadId`, `turnId`} (nessun turno = niente da fare) |
| `ReplyPermission{id, decision}` | Risposta JSON-RPC alla richiesta con lo stesso `id` del server: `Once`→`accept`; `Always`→`acceptForSession` (comando e file) se presente in `availableDecisions`; `Reject`→`decline` |
| (assente) | `cancel` = rifiuta e interrompe il turno: da esporre solo se serve; per ora `Reject` + `Interrupt` esplicito |

### Cosa si perde, in sintesi

- Il testo grezzo del ragionamento (di norma solo il riassunto).
- I dettagli dei sotto-agenti, delle immagini generate e delle ricerche web.
- La classificazione dei comandi, le durate e i token in cache.
- Le domande all'utente (`request_user_input`): solo nel terminale.
- La coda dei messaggi (`thread/queue/*`, sperimentale).

---

## 4. Il contratto `ChatBridge` per Codex

Si segue lo schema di `agents/opencode/chat/` (`mod.rs`, `launch.rs`,
`server.rs`, `session.rs`, `mapping.rs`, `history.rs`, `wire.rs`, `http.rs`,
`tests/`) con questo contratto (`agents/contracts/chat_bridge.rs`): `features()`,
`hook_frame()`, `open()`, `live_controls()`, `interactive_mode()`,
`prepare_launch()`, `launch_command()`, `release_launch()`.
`chat_bridge: None` in `agents/codex/mod.rs:61` diventa `Some(self)`.

### 4.1 Lancio: server privato per tab

1. **`prepare_launch`** (all'apertura del terminale; non attende che il server sia pronto):
   - sceglie una porta libera su `127.0.0.1` e genera un token casuale di 256 bit;
   - avvia come figlio dell'app, con l'ambiente del tab (`CLI_COMPANION_SESSION`,
     `_TOKEN`, `_PORT`, variabili del Bot):
     `codex app-server --listen ws://127.0.0.1:<porta> --ws-auth capability-token
     --ws-token-file <file> <override -c>`;
   - il token non va mai su `argv` né nei log: sul file (cartella dati dell'app,
     accessibile solo all'utente; da eliminare con il tab) e, per il TUI, in una
     variabile d'ambiente della shell del tab (`--remote-auth-token-env`).
     `--ws-token-sha256` (digest al posto del file) è previsto dall'help ma
     **non provato**: da verificare in fase 0;
   - restituisce le variabili da mettere nell'ambiente della shell (il token).
2. **`launch_command`**: riscrive `codex --no-daemon --profile cli-companion
   [--model ...] [-c model_reasoning_effort=...]` in
   `codex --remote ws://127.0.0.1:<porta> --remote-auth-token-env <VAR> --profile
   cli-companion [...]` (si toglie `--no-daemon`, inutile con `--remote`). Una
   ripresa (`codex resume <id>`) diventa `codex resume <id> --remote ...`
   [`resume` accetta `--remote`]. Una riga che già contiene `--remote` o che non
   lancia `codex` non si tocca. Se la riscrittura fallisce, il terminale parte
   con la riga originale e la chat riporta il motivo.
3. **`release_launch`**: ferma il server con l'albero dei processi (`taskkill /T /F`
   su Windows, il gruppo di processi su Linux) ed elimina il file del token.

**Profilo, MCP e hook** [provato, E12]. `--profile` è rifiutato da `app-server`
("only applies to runtime commands"). Il TUI con `--remote -p <profilo>` manda al
server il `model` del profilo, ma **non** `[mcp_servers]` né `[[hooks]]`: con lo
stesso profilo il TUI embedded (`--no-daemon`) carica entrambi, quello remoto
nessuno. Quindi il server riceve ciò che oggi sta nel profilo con `-c`:

- **MCP**: `-c 'mcp_servers.cli-companion={command="<exe>",args=["--mcp"],env_vars=["CLI_COMPANION_SESSION","CLI_COMPANION_TOKEN","CLI_COMPANION_PORT"],required=true}'`
  → lo strumento compare nella richiesta al modello [provato con un MCP finto].
  `thread/start` con `config.mcp_servers` funziona allo stesso modo, ma con il
  TUI che crea il thread non è sotto il nostro controllo.
- **Hook**: `-c 'hooks.Stop=[{hooks=[{type="command",command=...,commandWindows=...}]}]'`
  li registra ma restano `untrusted` (`hooks/list`: `key`
  `C:\<session-flags>\config.toml:<evento>:0:0`, `currentHash`). Non partono.
  Con `-c 'hooks.state={"<key>"={trusted_hash="<currentHash>"}}'` **partono**
  [provato, con un solo hook]. L'hash si ottiene da `hooks/list` di un server di
  prova con gli stessi hook (una volta per exe e versione di Codex, in cache):
  da provare in fase 0 se il valore coincide con quello che Codex scrive nel
  profilo dopo l'approvazione in `/hooks`.
  `thread/start` con `config.hooks` **non** li attiva.
- **`-c` è etichettato "Deprecated" nell'help** (si preferisce un file di
  configurazione): rischio dichiarato, mitigato dalla degradazione (se il
  server non parte con quegli override, la chat non si apre e il tab parte con
  la riga originale).

Gli hook servono ancora a tutto il resto dell'app (stato "al lavoro" /
"serve a te", id di sessione per il ripristino, `Stop` dei worker): con gli hook
in `-c` e con il trust restano invariati. La **decisione** da prendere in T-Codex,
se il trust automatico non regge, è rinunciare agli hook per i soli tab con
chat e derivare `finished`/`needs-input`/id sessione dal flusso del server
(serve un'estensione neutra del contratto per iniettare eventi); la
raccomandazione è partire con gli hook in `-c`.

### 4.2 Sessione della chat (`open`)

- Un thread (`session.rs`) apre la connessione WebSocket a `ws://127.0.0.1:<porta>`
  con `Authorization: Bearer <token>` (l'upgrade **senza** token è rifiutato
  [provato]), fa `initialize` + `initialized` e **non** tiene il token nel `Debug`.
- **Scoperta del thread**: se il tab è una ripresa si conosce l'id (`codex resume
  <id>`): `thread/resume` e `thread/read {includeTurns}` per la storia. Se è
  nuovo, si attende `thread/started` (il server è del tab: il primo thread è il
  suo; confrontare `cwd`) e si **ritenta `thread/resume`** ogni secondo finché
  risponde `no rollout found` (primo messaggio non ancora inviato). Dopo
  il resume: `thread/read` → `Snapshot`, poi gli eventi in diretta (quelli
  arrivati nel mezzo si accodano e si applicano dopo, come in OpenCode).
  `thread/status/changed` e `thread/started` arrivano anche a una connessione
  non sottoscritta [provato per un turno avviato dalla stessa connessione];
  non provato per un turno avviato dal TUI: il polling resta il piano.
- **Riconnessione**: se il flusso cade si ricollega con attesa crescente, rifà
  `thread/resume` e `thread/read` e manda uno `Snapshot`. Se il processo del
  server è finito: `ChatEvent::Closed` con il motivo. Chiudere la chat
  non ferma il server (è del terminale); `thread/unsubscribe` è opzionale.
- **`initialize`**: `capabilities.optOutNotificationMethods` per togliere
  `account/rateLimits/updated`, `remoteControl/status/changed` e altro rumore;
  non servono metodi sperimentali.
- **Tolleranza**: campi sconosciuti ignorati, notifiche sconosciute ignorate,
  tutta la conoscenza dei nomi in un solo `wire.rs`. Fixture dei test:
  registrare flussi veri (variabile `CLI_COMPANION_CODEX_RPC_LOG=<file>`, come
  `CLI_COMPANION_OPENCODE_SSE_LOG` di OpenCode).

### 4.3 Permessi dalla chat

- La richiesta del server (`item/commandExecution/requestApproval`, ...) diventa
  `ChatItem::Permission` con le opzioni ricavate da `availableDecisions`
  (`accept`→`Once`; `acceptForSession`→`Always` se offerto; sempre `Reject`).
  `acceptWithExecpolicyAmendment` e `applyNetworkPolicyAmendment` (regole
  persistenti) **non** si mostrano nella prima versione: sono scelte che
  scrivono regole e vanno in una card dedicata, come le card dagli hook di Claude Code, che non
  offrono mai `Always`. La risposta è la risposta JSON-RPC con lo
  stesso `id` della richiesta.
- La card passa a `Answered` sulla risposta della chat e a `Answered` (da altro
  client) o `InTerminal` su `serverRequest/resolved` ricevuto senza una nostra
  risposta. `thread/status/changed` con `waitingOnApproval` conferma
  l'attesa.
- **Non usare** l'hook `PermissionRequest` per trattenere la richiesta: la
  decisione la prende il server, non l'hook (come per OpenCode). `HookEvents` di
  Codex non ha `permission_output` (`stop_block_output` solo), quindi l'hub non
  trattiene l'hook: una sola card, quella del server.
- `features()`: `permission_reply: true`, `interrupt: true`.
- `item/tool/requestUserInput` e le richieste legacy `applyPatchApproval` /
  `execCommandApproval` → `Question` / `Permission`; da provare con un modello
  vero (fase 0).

### 4.4 Controlli a sessione aperta (`LiveControls`)

| Controllo | Possibile? | Come | Stato |
| --- | --- | --- | --- |
| Modello | **Sì** (`None`) | `set_model` ricorda il valore e lo passa come `model` al prossimo `turn/start` (o `thread/settings/update` sperimentale). Persiste sul thread e il TUI lo usa al turno successivo | Provato: il turno scritto nel TUI dopo il cambio ha usato il modello della chat |
| Ragionamento | **Sì** (`None`) | `effort` nello stesso `turn/start` | Provato (stesso test) |
| Modalità | **Sì, con limiti** (`None`, con avvisi) | `set_mode(PermissionMode)` → `approvalPolicy` + `sandboxPolicy` nel `turn/start`. Mappa dei worker (`launch.rs:63-68`): `Plan` = read-only + `never`; `Default` = read-only + `on-request`; `AcceptEdits` = workspace-write + `on-request`; `Bypass` = `dangerFullAccess` + `never` | `approvalPolicy: never` provato (nessuna richiesta di approvazione). Il sandbox no: vedi sotto |
| Elenco modelli | `model/list` dal server del tab (id, nome, descrizione, `hidden`, livelli di ragionamento per modello, default, `inputModalities`) | Provato senza account. Oggi `ModelCatalog::available` legge `<CODEX_HOME>/models_cache.json` (`models.rs`), file **che non è comparso** nella cartella temporanea nemmeno dopo `model/list`: tenerlo come ripiego |

- **Windows**: il sandbox su questo PC è `notConfigured` (`windowsSandbox/readiness`)
  e `thread/start {sandbox: "workspace-write"}` ha risposto `sandbox: readOnly`
  [provato]. La modalità `AcceptEdits` va quindi offerta solo se la
  readiness non è `notConfigured`, altrimenti `LiveControls.mode` riporta il motivo
  ("il sandbox di Windows non è configurato"). Cosa sia uno stato "pronto" non è stato
  provato (serve un PC con il sandbox configurato).
- **Bypass** dalla chat: pericoloso e fuori dal consueto; proposta: `mode` live
  solo fra `Plan`, `Default`, `AcceptEdits`; `Bypass` si sceglie all'avvio
  (motivo mostrato).
- Il TUI non mostra necessariamente il cambio fatto dalla chat (la notifica
  `thread/settings/updated` **non è arrivata** nei test, forse perché
  richiede `experimentalApi`): da verificare in fase 0 se l'interfaccia del TUI si aggiorna.
- `interactive_mode()`: `None` (Codex parte con la modalità dell'utente nel suo profilo/trust).

### 4.5 Allegati

- **Immagini**: `UserInput` `{type:"localImage", path}` oppure `{type:"image", url}`
  (data URL). Provato: la richiesta al modello contiene `input_image` con data
  URL base64, `detail: "high"` e un testo
  `<image name=[Image #1] path="...">`. `send_message(OutgoingMessage)` va
  sostituito (come per gli adattatori nativi): le immagini (`mime`
  `image/*`) vanno come `localImage` o data URL (meglio in WSL, dove `host_path`
  e il percorso dell'agente differiscono), il resto resta come percorsi nel testo
  (`OutgoingMessage::text_with_paths`). `model/list.inputModalities` dice se il
  modello accetta immagini: se no, solo percorsi.
- **Altri file**: `{type:"mention", name, path}` è accettato ma, nella prova, **non
  ha prodotto nessun contenuto** nell'input al modello (solo l'item
  `userMessage`). Si resta sui percorsi nel testo; il modello legge con i suoi
  strumenti.
- `thread/attachment/*` (sperimentale) e `--image` del TUI (solo il primo
  prompt): non serve.
- Audio (`audio`, `localAudio`): fuori scopo.

---

## 5. Vincoli dell'ambiente

- **Windows nativo**:
  - verificato: server WebSocket su loopback con token, TUI `--remote`, secondo
    client, approvazioni, interruzione (E7-E10);
  - il TUI è stato provato in un pseudo-terminale `winpty` (non è quello
    dell'app): la prova nel PTY dell'app (`portable-pty`) è la prima voce della fase 0;
  - il server è un figlio dell'app: va terminato alla chiusura del tab (albero dei
    processi) e all'uscita dell'app;
  - le porte vanno scelte libere e legate a `127.0.0.1` (il server lo dice:
    "binds localhost only");
  - `GET /healthz` e `/readyz` rispondono 200 **senza** token (solo stato);
  - un `CODEX_HOME` con percorso lungo fa fallire il solo daemon (`path must be
    shorter than SUN_LEN`): non riguarda il WebSocket, che non usa il socket;
  - sandbox: `notConfigured` su questo PC (sezione 4.4).
- **Linux**: stesso binario, stessi flag. È la piattaforma in cui `unix://PATH` è
  possibile (più privato di una porta TCP) ma non è stato provato; si parte dal
  WebSocket come su Windows. Non verificato su Linux.
- **WSL**: l'agente gira nella distro (`wsl.exe`), e `app-server` e TUI con lui.
  La chat (processo Windows) deve raggiungere `127.0.0.1:<porta>` della distro:
  - port forwarding `localhost` di WSL2 (**da verificare**, stessa incognita di
    OpenCode in `docs/analisi/chat-unificata.md`, sezione 5);
  - alternativa non provata: `wsl.exe -d <distro> -- codex app-server proxy --sock
    <path>` come ponte stdio verso un `--listen unix://<path>` della distro;
  - in mancanza, solo Terminale (degradazione dichiarata, come oggi OpenCode in WSL);
  - nessun test possibile qui: nel PC c'è solo la distro `docker-desktop`
    (`wsl -l -v`).
  - `--ws-token-file` deve essere un percorso della distro; il token del TUI
    passa per `WSLENV`. `unix://` su Windows **non ha funzionato** nella prova
    (server senza output, `proxy`: "failed to connect to socket").
- **Worker automatici**: restano **invariati** (`codex --no-daemon --profile
  cli-companion --sandbox ... "<prompt>"`, `agents/codex/launch.rs:59-72`): il
  profilo con MCP e hook funziona nel TUI embedded. La chat dei worker Codex è
  un task a parte (richiederebbe il server per il tab del worker, il prompt via
  `turn/start` e gli hook in `-c`).
- **Proxy Headroom**: Codex non ha `ProxyRouting` (`chat_bridge`/`proxy_routing: None`
  in `mod.rs`). Se l'avrà, le variabili vanno al **server**, che chiama il modello.
- **Account e limiti**: `account/read` risponde `requiresOpenaiAuth: true` senza
  login; `account/rateLimits/read` risponde "codex account authentication required".
  La chat funziona solo con un account/provider configurato nella CLI.
- **Cartella non fidata**: nel TUI remoto compare lo stesso "Trust this folder?"
  [provato]; la scelta è salvata nella configurazione del server (`CODEX_HOME`).
- **Sicurezza**:
  - token casuale ≥ 32 byte per tab, mai su `argv`, nei log né al frontend; il
    frontend usa comandi Tauri, non parla col server. Chiunque abbia il token ha i
    poteri dell'agente (`fs/*`, `command/exec`, `process/spawn` nell'API);
  - rendering di testo, output e diff come testo/markdown senza HTML grezzo;
  - `Always`/regole persistenti mai di default; `accept` solo da clic esplicito;
  - il server è un processo in più per tab, con un numero limitato di
    connessioni: la chat apre una sola.

---

## 6. Rischi, incognite e stima

| Rischio | Impatto | Mitigazione |
| --- | --- | --- |
| `app-server` `[experimental]`, versione 0.x: metodi ed eventi possono cambiare in qualunque minor | Alto | Adattatore isolato e tollerante (campi e notifiche sconosciuti ignorati), controllo della versione (accettata ogni `0.x` da `0.178` in poi; versioni precedenti o altra major → solo Terminale con motivo; se `initialize` o l'apertura del thread falliscono davvero, il tab resta solo Terminale con il motivo), fixture dei flussi per versione, `generate-json-schema` come controllo manuale a ogni salto |
| `-c` "Deprecated" per dare MCP e hook al server | Alto | Come sopra; ripiego: se `-c` non funziona il server non parte e il tab resta Terminale. Valutare `config/value/write` solo se non scrive nel `config.toml` dell'utente (non provato: **non** usarlo) |
| Trust degli hook in `-c` (hash da `hooks/list`) | Medio | Sonda con cache per exe e versione; se non regge, gli hook si tolgono per i tab con chat e gli stati vengono dal server (T-Codex, fase 0) |
| Nessun client WebSocket nel grafo (`Cargo.lock`: nessun `tungstenite`; c'è `httparse`) | Medio | Aggiungere `tungstenite` (sincrono, nessun runtime asincrono) con le sole funzioni necessarie e motivarlo, oppure un client minimo (handshake, maschera, frame di testo/ping/chiusura, ~250 righe) sulla scia di `opencode/chat/http.rs`. Il solo `sha2` è nel grafo (serve SHA-1 per verificare `Sec-WebSocket-Accept`: o `sha1` o si omette il controllo) |
| TUI remoto nel PTY dell'app (ConPTY) non provato; provato con `winpty` | Medio | **Fase 0** di T-Codex: prova manuale nell'app prima di scrivere l'adattatore; se fallisce, fermarsi e riportare |
| Corsa sul primo messaggio (`no rollout found`) e sul riaggancio dopo `/new`, `/resume`, `/fork` del TUI | Medio | Retry di `thread/resume`; ascolto di `thread/started` per i nuovi thread; la chat segue sempre l'ultimo thread attivo del server |
| Ordine di `turn/start` della chat e stato del TUI | Basso | `turn/steer` se un turno è attivo; mai due `turn/start` insieme |
| Sandbox di Windows non configurato (`workspace-write` → `readOnly`) | Medio | Modalità condizionata a `windowsSandbox/readiness`; avviso nella chat |
| WSL: raggiungibilità della porta | Medio | Task a parte / degradazione (sezione 5) |
| Un server per tab: memoria e processi | Basso | Avviato solo per i tab Codex con chat; chiuso con il tab |
| Un thread titolato: Codex fa una seconda richiesta al modello per generare il titolo ("Generate a concise, single-line task title...") | Basso | Informare nelle note; non è nostro |

**Incognite da chiudere nel task** (fase 0):
1. TUI remoto nel PTY vero dell'app (ConPTY), compresi ridimensionamento e Ctrl+C.
2. `--ws-token-sha256` al posto del file; permessi del file del token.
3. Trust degli hook in `-c`: l'hash da `hooks/list` coincide con quello del
   profilo approvato in `/hooks`? Più hook (4) con `hooks.state`.
4. Se il TUI mostra il modello/effort/modalità cambiati dalla chat
   (`thread/settings/updated` con `experimentalApi`).
5. Eco di `clientUserMessageId` in `userMessage.clientId`.
6. Comportamento con un modello e un account veri: `apply_patch` (`fileChange`,
   `item/fileChange/requestApproval`, `turn/diff/updated`), `outputDelta` dei
   comandi, ragionamento grezzo, `request_user_input`, `/new` `/resume` `/fork`
   nel TUI con la chat aperta.
7. Un solo `thread/started` per tab? (sotto-agenti e `/new` ne creano altri.)
8. WSL (porta o `proxy`) e Linux.

**Stima** (giorni-sviluppatore, inclusi test e documentazione):

| Parte | Giorni |
| --- | --- |
| Fase 0: prove nel PTY dell'app, hook in `-c`, WebSocket | 1 |
| Client WebSocket + JSON-RPC, server per tab, lancio e riscrittura della riga | 2–3 |
| Mappatura item → `ChatItem`, storia, riconnessione, permessi | 2–3 |
| Controlli (modelli da `model/list`, modo), allegati nativi | 1 |
| Documentazione (wiki, DESIGN) e fixture | 0,5–1 |
| **Totale T-Codex** | **6–9** |

---

## 7. Esperimenti

Tutti con **`CODEX_HOME` impostato a una cartella temporanea nuova** sotto lo
scratchpad di sessione (`.../scratchpad/codex-home`) in **ogni** comando, e con
cartelle di lavoro (`.../scratchpad/work/proj`) fuori dal repo. Gli script Node
(client JSON-RPC su stdio e WebSocket, provider finto, MCP finto) erano file
temporanei nello scratchpad e non sono conservati. Ogni processo aperto è stato
lanciato con un timeout e chiuso (albero dei processi) alla fine di ogni prova.
`~/.codex` non è stato mai toccato.

### 7.1 Help e schemi

- **E1** `codex --help`, `codex app-server --help`, `codex app-server daemon --help`,
  `codex app-server proxy --help`, `codex remote-control --help`, `codex resume --help`,
  `codex queue --help`, `codex agents --help` (tutti con `timeout 20`). Trovato:
  - `--remote <ADDR>` (`ws://`, `wss://`, `unix://`), `--remote-auth-token-env <VAR>`,
    `--no-daemon` ("Run without the shared background server"), `-p/--profile`,
    `-s/--sandbox`, `-a/--ask-for-approval` (`on-request`, `never`), `-i/--image`,
    `--dangerously-bypass-hook-trust`;
  - `app-server`: `--listen <URL>` (`stdio://` predefinito, `unix://`, `ws://IP:PORT`,
    `off`), `--stdio`, `--ws-auth <capability-token|signed-bearer-token>`,
    `--ws-token-file`, `--ws-token-sha256`, `-c` ("Deprecated"), sottocomandi
    `daemon`, `proxy`, `generate-ts`, `generate-json-schema` ("[experimental]");
  - `resume`, `queue`, `agents` accettano anch'essi `--remote`.
- **E2** `codex app-server generate-json-schema --out schema-json` (anche con
  `--experimental`) e `generate-ts --out schema-ts`: 333 file JSON, 842 TS. Il
  conteggio di `ClientRequest` (110, 196 con `--experimental`), `ServerNotification` (88)
  e `ServerRequest` (10) viene dal bundle `ClientRequest.json` ecc.

### 7.2 Handshake e provider finto

- **E3** `printf '<initialize>\n<initialized>\n<account/read>\n<model/list>\n<account/rateLimits/read>\n<config/read>\n' | timeout 20 codex app-server --stdio`:
  - `initialize` → `{userAgent, codexHome (= la cartella temporanea), platformFamily}`;
  - `account/read` → `requiresOpenaiAuth: true`;
  - `account/rateLimits/read` → errore `codex account authentication required to read rate limits`;
  - `model/list` → 12 modelli con `supportedReasoningEfforts`, `inputModalities`;
  - `config/read` → config effettiva (`chatgpt_base_url`, `cli_auth_credentials_store: "file"`, `notify: null`...);
  - nella cartella temporanea compaiono gli `.sqlite` di stato, **non** `models_cache.json`.
- **E4** Provider finto: un piccolo server HTTP Node su `127.0.0.1:47821` che
  risponde a `POST /v1/responses` con eventi SSE (`response.created`,
  `response.output_item.added/done`, `response.output_text.delta`,
  `response.reasoning_summary_text.delta`, `response.completed` con `usage`) e,
  se il testo contiene `RUNCMD <comando>`, con una `function_call` a
  `exec_command`. Configurato in `CODEX_HOME/config.toml`
  (`model_provider = "mock"`, `[model_providers.mock] base_url = ".../v1"`,
  `wire_api = "responses"`, `requires_openai_auth = false`). Serve solo a
  esercitare il protocollo senza modello vero né account. Il server registra le
  richieste: gli strumenti offerti al modello erano `exec_command`,
  `write_stdin`, `message_user`, `view_image`, `list_agent_models`,
  `multi_agent_v1`, `goals`, `web_search` (**non** `apply_patch`, per un modello
  sconosciuto: il mappaggio dei `fileChange` è quindi solo da schema).

### 7.3 Protocollo su stdio

- **E5** Client stdio: `initialize`, `thread/start {cwd}`, `turn/start` con un
  messaggio. Sequenza osservata: `thread/started`, `warning` (metadata del
  modello finto), risposta a `turn/start` (`turn.status: inProgress`),
  `thread/status/changed` (`active`), `turn/started`, `item/started`+`item/completed`
  (`userMessage`), `item/started` (`reasoning`), `item/reasoning/summaryPartAdded`,
  `item/reasoning/summaryTextDelta` (×3), `item/completed` (`reasoning`),
  `item/started` (`agentMessage`), `item/agentMessage/delta` (×4),
  `item/completed` (`agentMessage`), `thread/tokenUsage/updated`
  (`total`/`last`, `modelContextWindow`), `account/rateLimits/updated`,
  `thread/status/changed` (`idle`), `turn/completed` (`status: completed`,
  `durationMs`). Il rollout compare in
  `<CODEX_HOME>/sessions/2026/12/16/rollout-...-<id>.jsonl`.
- **E6** Approvazioni: `thread/start {approvalPolicy:"on-request", sandbox:"read-only"}`
  e due turni `RUNCMD echo ciao > out1.txt` / `... out2.txt`. Il server ha mandato
  `item/commandExecution/requestApproval` (id 0, `command` con la shell scelta
  da Codex, `cwd`, `commandActions`, `availableDecisions: ["accept",
  {"acceptWithExecpolicyAmendment":...}, "cancel"]`) con
  `thread/status/changed` → `active{activeFlags:["waitingOnApproval"]}`. Risposta
  `{decision:"accept"}` → `serverRequest/resolved`, `item/completed`
  (`status: completed`, `exitCode: 0`), `out1.txt` creato. La seconda, con
  `decline`, → `item/completed` `status: declined`, `out2.txt` **non** creato.
  La risposta di `thread/start` riporta `approvalPolicy`, `sandbox`,
  `reasoningEffort`, `model`, `instructionSources`.

### 7.4 Server WebSocket e più client

- **E7** `codex app-server --listen ws://127.0.0.1:47831 --ws-auth capability-token
  --ws-token-file <file>` (il file contiene il token). Output: `listening on:
  ws://127.0.0.1:47831`, `readyz`, `healthz`, "binds localhost only".
  - `new WebSocket(url)` **senza** token → connessione rifiutata;
  - `GET /readyz` e `/healthz` senza token → 200;
  - due client (A e B) con `Authorization: Bearer <token>`: A fa `thread/start`;
    B vede il thread in `thread/loaded/list` ma **non riceve** notifiche del
    turno di A finché non fa `thread/resume`; dopo il resume riceve tutto
    (`turn/started`, `item/*`, `item/agentMessage/delta`, `turn/completed`) e
    la **richiesta di approvazione arriva a entrambi**; un turno avviato da B è
    visto da A.
- **E8** TUI remoto con `winpty -Xallow-non-tty -Xplain <codex.exe> --remote
  ws://127.0.0.1:<porta> --remote-auth-token-env CODEX_TOK --no-alt-screen [-s
  read-only -a on-request] -C <proj>` (un pseudo-terminale; l'uscita del TUI
  salvata e ripulita dalle sequenze ANSI):
  - il TUI compare ("OpenAI Codex (v0.178.0)"; la prima volta chiede "Trust this
    folder?"), crea il thread sul server: un client già connesso riceve
    `thread/started`;
  - un secondo client fa `turn/start` sul thread **senza** resume (ok, ma niente
    eventi dell'item): il TUI mostra il messaggio "Messaggio inviato dal client
    B", il ragionamento e la risposta in streaming;
  - `thread/resume` prima del primo messaggio → errore `-32600 no rollout found
    for thread id ...`; dopo il primo messaggio → ok (con `approvalPolicy` e
    `sandbox` presi dalle opzioni del TUI);
  - testo digitato nel TUI (`RUNCMD echo dal-tui > tuiout.txt`, poi Invio in una
    scrittura separata: un testo + Invio insieme resta nel compositore come
    incolla) → il client sottoscritto riceve `item/started`, la richiesta di
    approvazione (pendente, recapitata dopo il resume) e, dopo la sua
    risposta `accept`, `serverRequest/resolved`; il dialogo del TUI si chiude, il
    comando gira ("Ran echo...") e `tuiout.txt` esiste;
  - `turn/steer` dal client durante un turno (ok, `{turnId}`, il TUI mostra
    "correzione in corsa"); `turn/interrupt` (ok `{}`) → `turn/completed
    {status: interrupted}` e il TUI mostra "Conversation interrupted".
- **E9** `codex resume <id> --remote ...` (TUI) su un thread creato dal client
  senza turni: il TUI mostra `Error: Failed to resume session from <rollout>:
  thread/resume failed during TUI bootstrap: ... no rollout found`. Dopo un
  primo turno inviato dal client, `codex resume <id> --remote` riapre il thread
  mostrando la storia ("primo messaggio dalla chat") e i messaggi successivi in
  diretta.

### 7.5 Controlli e allegati

- **E10** Un turno per ogni override sullo stesso thread
  (`approvalPolicy: on-request`, sandbox `read-only`):
  - T1 `on-request` → 1 richiesta di approvazione;
  - T2 `turn/start {approvalPolicy:"never", sandboxPolicy: workspaceWrite}` →
    **0** richieste (il comando è stato rifiutato dal server: "blocked by policy",
    sandbox non disponibile);
  - T3 `{model:"altro-modello", effort:"high"}` → richiesta al provider con
    `model=altro-modello`, `reasoning.effort=high`;
  - T4/T5 senza override → stesso modello ed effort (persistono); `thread/list`
    riporta `model: "altro-modello"`, `reasoningEffort: "high"`;
  - dopo un override dalla chat, un messaggio digitato nel TUI è partito con
    `modello-dalla-chat` ed `effort: high`;
  - `thread/settings/updated` **mai emessa** in questi test.
- **E11** `turn/start` con `[{text}, {type:"localImage", path:"pixel.png"},
  {type:"mention", name:"notes.txt", path:...}]`: la richiesta al provider contiene
  `input_text "<image name=[Image #1] path=...>"`, `input_image
  {image_url:"data:image/png;base64,...", detail:"high"}`, `input_text "</image>"`; la
  `mention` **non** compare nell'input al modello (resta nell'item `userMessage`).

### 7.6 Profilo, MCP, hook

- **E12**
  - `codex app-server -p test --help` → `error: unexpected argument '-p'`;
    `codex -p test app-server ...` → `Error: --profile only applies to runtime
    commands, codex mcp, ...`;
  - profilo di prova (`probe.config.toml`: `model = "profile-model"`, un MCP
    finto `mcp_servers.fakeprobe`, un hook `userPromptSubmit` che scrive un
    file):
    - TUI **embedded** (`--no-daemon -p probe --dangerously-bypass-hook-trust`):
      richiesta con `model=profile-model`, strumento `mcp__fakeprobe`, hook
      eseguito (file scritto);
    - TUI **remoto** (`--remote ... -p probe --dangerously-bypass-hook-trust`):
      `model=profile-model` (e `thread/resume` riporta `profile-model`), ma **nessuno**
      strumento `mcp__fakeprobe` e **nessun** hook eseguito;
  - server con `-c 'mcp_servers.fakeprobe={command="node",args=[...]}'` → `mcp__fakeprobe`
    presente; con `-c 'hooks.UserPromptSubmit=[...]'` → `hooks/list` lo elenca
    `untrusted` (`key` `C:\<session-flags>\config.toml:user_prompt_submit:0:0`,
    `currentHash`) e **non** parte; con in più
    `-c 'hooks.state={"<key>"={trusted_hash="<currentHash>"}}'` → parte
    (`hook/started`, `hook/completed`, file scritto);
  - `thread/start {config:{mcp_servers:{...}, hooks:{...}}}` → lo strumento MCP
    compare, l'hook no (`hooks/list` vuoto).

### 7.7 Altri canali

- **E13** `codex exec --json --skip-git-repo-check "ciao exec"` (con il provider
  finto): `thread.started`, `item.completed` (`error` warning, `reasoning`,
  `agent_message`), `turn.started`, `turn.completed {usage}`, più l'avviso "codex
  exec ... immediately rejects approval requests". `codex mcp --help`: solo
  gestione di server esterni. `codex mcp-server --help` stampa l'help del comando
  principale (il sottocomando non c'è). `codex app-server daemon version` →
  `failed to connect to ...app-server-control.sock ... path must be shorter than
  SUN_LEN` (percorso del socket troppo lungo; nessun daemon avviato).
  `codex features list`: `daemon_auto_start stable true`, `hooks stable true`,
  `app_server_websocket_compression under development false`.
- **E14** Rollout e sandbox: analisi di un rollout della prova (25 righe per
  due turni: `session_meta`, `turn_context`, `response_item/message|reasoning`,
  `event_msg/task_started|item_completed|token_count|task_complete|turn_aborted|thread_settings_applied`,
  `world_state`, `token_usage_record`, campo `ordinal`). `windowsSandbox/readiness`
  → `{"status":"notConfigured"}`; `thread/start {sandbox:"workspace-write"}` →
  `sandbox: {"type":"readOnly"}`. `codex app-server --listen unix://<percorso>` su
  Windows: nessun output; `app-server proxy --sock <percorso>` → `failed to
  connect to socket`; con `C:/tmp` l'errore è `socket directory is not private
  to the current user`. `wsl.exe -l -v`: solo `docker-desktop` (fermo).
  `apply_patch`: la richiesta di una `custom_tool_call apply_patch` al modello
  finto ha risposto `unsupported custom tool call: apply_patch` (lo strumento non
  era offerto): nessuna prova dei `fileChange`.

### 7.8 Pulizia

Processi chiusi (server, TUI/winpty, provider e MCP finti: `taskkill /T /F`);
cartella `.../scratchpad/codex-home` e `.../scratchpad/work` **cancellate**
(nessuna cartella `codex-home` presente dopo la pulizia); file di prova nello
scratchpad rimossi. Il servizio `codex-windows-sandbox-service` che si trova in
esecuzione sul PC non è stato avviato da questi esperimenti e non è stato toccato.

---

## 8. Raccomandazione e piano

1. **Una sola implementazione, T-Codex**, dopo le fondamenta della chat (fase 4a):
   `agents/codex/chat/` sullo schema di OpenCode, architettura (b).
2. **Fase 0 obbligatoria** del task: le prove nel PTY dell'app (sezione 6, punti
   1-5) prima di scrivere l'adattatore; se il TUI `--remote` non regge in ConPTY
   o gli hook in `-c` non si fidano, **fermarsi e riportare l'esito**: le
   alternative sono (a) specchio da rollout/hook (fedeltà minore) o la chat di
   sola lettura.
3. **Differenze mostrate nell'interfaccia** (criterio della fase 4b del piano):
   - modalità: solo quelle che il sandbox permette; "accetta modifiche" disattivata
     con il motivo se il sandbox di Windows non è configurato; `Bypass` solo
     all'avvio;
   - modello e ragionamento: dal catalogo del server del tab, cambiabili dal composer;
   - allegati: immagini native, altri file come percorsi;
   - domande all'utente: nel terminale;
   - in WSL: solo Terminale finché non si verifica la porta.
4. **Fuori da T-Codex**: worker Codex con chat, WSL, `thread/queue/*`,
   `collaborationMode` (piano), sotto-agenti.

---

## Distinzione verificato / dedotto

**Verificato** (esperimenti 7.1–7.7, Codex 0.178.0 su Windows 11):
- Schemi: conteggio di metodi e notifiche; parametri di `turn/start`
  (override di modello, effort, approvazione, sandbox), `thread/start`,
  `thread/resume`, `UserInput`, `ThreadItem`, decisioni di approvazione.
- `app-server --stdio`: `initialize`, `model/list`, `permissionProfile/list`,
  `hooks/list`, `windowsSandbox/readiness`, `config/read`; `account/*` e
  `rateLimits` rispondono con errore senza login.
- Flusso completo di un turno con testo, ragionamento, comando, approvazione
  accettata e rifiutata, token (con un provider finto locale).
- `app-server --listen ws://127.0.0.1:<porta>` con `capability-token`
  (`--ws-token-file`): rifiuto senza token, `/healthz`, `/readyz`; più client;
  sottoscrizione con `thread/resume`; approvazioni a entrambi;
  `serverRequest/resolved`; richiesta pendente recapitata a un client che si
  sottoscrive dopo.
- TUI `--remote` (in `winpty`, non nel PTY dell'app) sullo stesso server:
  messaggi in entrambe le direzioni, approvazione data dal client, steer,
  interrupt, `codex resume <id> --remote`.
- `thread/resume` e `codex resume --remote` falliscono su un thread senza
  messaggi; `thread/started` arriva alle connessioni non sottoscritte.
- Modello ed effort sono cambiabili dalla chat e il TUI li usa dopo; `approvalPolicy: never`
  elimina le richieste.
- Immagini locali come `input_image`; `mention` non espande il file.
- `--profile` non vale per `app-server`; il TUI remoto manda il modello del profilo
  ma non MCP né hook; `-c` per MCP funziona; `-c` per gli hook + `hooks.state` funziona;
  `thread/start config` per gli MCP funziona e per gli hook no.
- Il sandbox di Windows è `notConfigured` e `workspace-write` diventa `readOnly`;
  `codex mcp-server` non esiste; `exec --json` rifiuta le approvazioni;
  `daemon_auto_start` è attivo.
- Repo: `chat_bridge: None` per Codex (`agents/codex/mod.rs:61`); il profilo
  installa MCP e quattro hook (`package.rs`); `usage_limits.rs` usa già
  `app-server --stdio`; `models.rs` legge `models_cache.json`; nessun client
  WebSocket in `Cargo.lock`.

**Documentato (help/schema) ma non provato**:
- `--ws-token-sha256`, `signed-bearer-token`, `unix://` e `proxy` (su Windows
  `unix://` non ha funzionato), `thread/settings/update`, `turn/settings/update`,
  `thread/queue/*`, `thread/unsubscribe`, `thread/turns/list`, `thread/items/list`,
  `collaborationMode/list`, `optOutNotificationMethods`.
- Item `fileChange`, `mcpToolCall`, `webSearch`, `plan`; richieste
  `fileChange/requestApproval`, `permissions/requestApproval`,
  `tool/requestUserInput`, `mcpServer/elicitation/request`; `outputDelta`,
  `turn/diff/updated`, `turn/plan/updated`; `acceptForSession`.
- Eco di `clientUserMessageId`.

**Dedotto**:
- L'adattatore, il lancio (`prepare_launch` / `launch_command` / `release_launch`)
  e la mappatura verso `ChatItem`.
- Il comportamento nel PTY dell'app (ConPTY) e di `portable-pty`.
- Linux e WSL: stessi flag e stesso protocollo; la raggiungibilità della porta in
  WSL; `app-server proxy` come ponte.
- Che il `trusted_hash` coincida con quello del profilo approvato in `/hooks`.
- Che il TUI aggiorni la propria interfaccia dopo un cambio dalla chat.
- Il comportamento con modelli e account veri (ragionamento grezzo, `apply_patch`).
- Le stime.

---

## Task proposto

> Insieme al task va passato questo documento (`docs/analisi/codex-chat.md`) e
> `docs/analisi/chat-unificata.md`. Comandi di verifica del progetto
> (`CONTRIBUTING.md:27-35`):
> - da `src-tauri/`: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
>   `env -u WSLENV cargo test`;
> - dalla radice: `npm run bindings` (nessun diff), `npm run lint`,
>   `npm run format:check`, `npm run typecheck`, `npm test`.

### T-Codex — `chat-codex`: chat unificata su Codex con `app-server` condiviso

> **Eseguito** (codice scritto, da verificare e provare nell'app): vedi «Stato attuale» in cima. Il testo qui sotto è il
> task com'era stato proposto.

- **Dipendenze**: fondamenta della chat di fase 4a (contratto `ChatBridge`, hub,
  `chat/launch.rs`, composer con allegati e controlli: `src-tauri/src/chat/`,
  `src-tauri/src/agents/contracts/chat_bridge.rs`). Nessun altro task.
- **Obiettivo**: nell'intestazione di un tab Codex compare l'interruttore
  **Terminale | Chat** (come per gli altri agenti). Il TUI nel terminale e la
  chat sono due client dello stesso `codex app-server` privato del tab, quindi
  della stessa sessione. La chat mostra:
  - messaggi dell'utente (dalla chat e dal terminale) e risposte in streaming,
    ragionamento;
  - comandi con output e stato, modifiche ai file con diff, strumenti MCP;
  - piano (todo);
  - richieste di approvazione come card Consenti / Consenti per la sessione /
    Nega, che sbloccano l'agente e si chiudono anche quando risponde il TUI;
  - errori, avvisi, fine turno con consumi.

  Dal composer si inviano messaggi (con `turn/steer` se un turno è attivo), si
  interrompe, si cambiano modello, ragionamento e modalità a sessione aperta
  (dove Codex lo permette, il resto disattivato con il motivo) e si allegano
  immagini in modo nativo.
- **Contesto**:
  - questo documento (sezioni 1.2, 2, 3, 4, 5, 6) e `docs/analisi/chat-unificata.md`;
  - integrazione attuale: `src-tauri/src/agents/codex/` (`mod.rs:39-62`
    `interactive_command`/`capabilities`; `launch.rs` modelli, effort, avvio
    interattivo e worker; `models.rs`; `package.rs` profilo, MCP e hook;
    `usage_limits.rs` già parla con `app-server --stdio`);
  - riferimento di struttura: `src-tauri/src/agents/opencode/chat/`
    (`launch.rs`, `server.rs`, `session.rs`, `mapping.rs`, `history.rs`, `wire.rs`,
    `tests/`) e `agents/pi_agent/chat/`; contratto in
    `agents/contracts/chat_bridge.rs`; modello in `src-tauri/src/chat/`
    (`model.rs`, `outgoing.rs`, `controls.rs`, `launch.rs`, `hub.rs`);
  - wiki: `docs/wiki/integrare-un-coding-agent.md` (contratto 16 e le sezioni
    OpenCode e Pi);
  - schemi del protocollo: `codex app-server generate-json-schema --out <cartella
    fuori dal repo>` con la versione installata (e `--experimental` per i metodi
    sperimentali);
  - piano: `docs/design/piano-ui-essenziale.html`, fasi "3·" e "4b".
- **Lavoro**:
  0. **Fase 0, prove nell'app** (fermarsi e riportare l'esito se una fallisce):
     1. nel PTY dell'app (`portable-pty`/ConPTY, non `winpty`), con
        `CODEX_HOME` temporaneo e un provider locale finto (o l'account
        dell'utente se disponibile): `codex app-server --listen ws://127.0.0.1:<porta>
        --ws-auth capability-token --ws-token-file <file>` e `codex --remote
        ws://127.0.0.1:<porta> --remote-auth-token-env <VAR> --profile cli-companion`
        funzionano, compresi ridimensionamento e Ctrl+C;
     2. `--ws-token-sha256` al posto del file;
     3. hook in `-c` con `hooks.state`: ottenere `currentHash` da `hooks/list`
        di un server di prova, controllare se coincide con il `trusted_hash`
        del profilo approvato in `/hooks`, e provare tutti e quattro gli hook
        (`SessionStart`, `Stop`, `PermissionRequest`, `SessionEnd`);
     4. se il TUI mostra modello/ragionamento/modalità cambiati dalla chat, e se
        `thread/settings/updated` arriva con `capabilities.experimentalApi`;
     5. `clientUserMessageId` ritorna in `userMessage.clientId`;
     6. con un modello vero: un `apply_patch` (item `fileChange`, richiesta di
        approvazione, diff), l'output in streaming di un comando, `/new`
        `/resume` `/fork` nel TUI con la chat aperta.
  1. **Client WebSocket** a `127.0.0.1` (modulo dentro `agents/codex/chat/`, il core
     non lo vede): scegliere fra `tungstenite` (sincrono, nessun runtime asincrono;
     va aggiunto a `Cargo.toml` con le sole funzioni necessarie e motivato) e un
     client minimo (handshake con `Sec-WebSocket-Key`, frame mascherati di testo,
     ping/pong, chiusura, lunghezze fino a 64 bit, limite di dimensione) sulla
     scia di `opencode/chat/http.rs` e con test. Il token mai nel `Debug`, nei
     log o negli errori. JSON-RPC: richieste con id, risposte, notifiche,
     richieste del server con risposta.
  2. **Lancio** (`launch.rs`, `server.rs`): `prepare_launch` come in 4.1 (porta
     libera su `127.0.0.1`, token da `getrandom`, file del token nella cartella
     dati dell'app con permessi dell'utente, processo figlio con l'ambiente del
     tab, override `-c` per il server MCP `cli-companion` e per gli hook con il
     trust, variabile del token nell'ambiente della shell); `launch_command`
     riscrive `codex --no-daemon ...` e `codex resume <id>` per `--remote`;
     `release_launch` ferma l'albero dei processi ed elimina il file del token;
     controllo della versione (solo i minor di Codex provati; altrimenti il tab
     parte senza chat e `open` riporta il motivo); errori che non fermano mai il
     terminale. In WSL non si avvia nulla: il terminale parte come oggi e la chat
     riporta "non ancora disponibile in WSL".
  3. **Sessione** (`session.rs`, `history.rs`): connessione, scoperta del thread
     (`thread/started` o id della ripresa), retry di `thread/resume` finché
     `no rollout found`, `thread/read` per lo `Snapshot`, eventi in diretta,
     riconnessione con attesa crescente, `Closed` quando il processo finisce.
     `initialize` con `optOutNotificationMethods` per il rumore.
  4. **Mappatura** (`mapping.rs`, `wire.rs`): sezione 3; id stabili e `Upsert`
     idempotenti; unico file con i nomi dei campi e delle notifiche, tolleranti
     (sconosciuti ignorati, mai un errore); `TurnEnd` e `Notice` come in tabella;
     origine del messaggio (`Chat`/`Terminal`) con `clientUserMessageId` o testo
     ricordato; `Permission` da `availableDecisions` e chiusura su
     `serverRequest/resolved` e `thread/status/changed`.
  5. **Comandi** (`command.rs`): `turn/start` o `turn/steer`, `turn/interrupt`,
     risposta alle richieste del server; `features()`: `permission_reply` e
     `interrupt` veri; `send_message` con immagini native (`localImage` o data
     URL; il resto come percorsi nel testo) e controllo di `inputModalities`.
  6. **Controlli**: `live_controls()` con modello ed effort live e modalità live
     (`Plan`, `Default`, `AcceptEdits`, quest'ultima solo se `windowsSandbox/readiness`
     non è `notConfigured`; `Bypass` all'avvio con il motivo); `set_model`,
     `set_effort`, `set_mode` passano gli override al prossimo `turn/start`.
     Elenco modelli e livelli da `model/list` del server del tab, con
     `models_cache.json` come ripiego (`ModelCatalog`/`EffortLevels`).
  7. **Dichiarazione**: `chat_bridge: Some(self)` in `agents/codex/mod.rs`,
     `conformance.rs`; `hook_events` è già dichiarato.
  8. **Test e documentazione**:
     - fixture dei flussi veri registrati (variabile
       `CLI_COMPANION_CODEX_RPC_LOG=<file>`, solo per prove locali);
     - un server finto in test (come `opencode/chat/tests/fake_server.rs`);
     - aggiornare `docs/wiki/integrare-un-coding-agent.md` (sezione Codex:
       contratti, lancio, `-c`, limiti), `docs/DESIGN.MD` e questo documento
       (stato attuale e prove della fase 0).
- **Vincoli**:
  - il core (`src-tauri/src/chat/`, `agents/contracts/`) non nomina Codex
    (`agents/architecture.rs`, `tests/architecture.test.mjs`);
  - niente `cargo`/`npm` fuori dai comandi di verifica del progetto;
  - il token del server non va mai su `argv`, nei log, nel `Debug` né al
    frontend; il frontend non parla col server;
  - il server resta su `127.0.0.1`, mai `0.0.0.0`;
  - non toccare il `config.toml` dell'utente né usare `config/value/write` o
    `config/batchWrite` (scrivono nella configurazione dell'utente);
  - il comportamento dei worker Codex resta invariato (`codex --no-daemon
    --profile cli-companion ...`) e quello degli altri agenti pure;
  - `allow`/`accept` solo da clic esplicito; le regole persistenti
    (`acceptWithExecpolicyAmendment`, `applyNetworkPolicyAmendment`) non nella
    prima versione;
  - nuove dipendenze solo se necessarie (il client WebSocket), motivate;
  - rendering come testo/markdown senza HTML grezzo (già del frontend).
- **Fatto quando**:
  - un tab Codex nuovo o ripreso mostra l'interruttore;
  - in Chat si vedono messaggi e ragionamento in streaming, comandi, diff dei
    file e piano;
  - un messaggio inviato dalla chat compare nel TUI e uno digitato nel TUI nella
    chat;
  - una card di permesso risponde e sblocca l'agente, e si chiude se risponde il
    TUI;
  - Interrompi ferma il turno;
  - modello, ragionamento e modalità (dove consentita) si cambiano dal composer e
    il turno successivo li usa, anche se scritto nel TUI;
  - un'immagine incollata arriva all'agente;
  - chiudendo il tab il server termina e il file del token sparisce;
  - MCP, hook e id di sessione del ripristino continuano a funzionare;
  - con una versione di Codex non supportata o un server che non parte il tab
    funziona come oggi, senza chat, con il motivo;
  - le differenze (modalità non disponibili, domande nel terminale, WSL) sono
    spiegate nell'interfaccia.
- **Verifica**:
  - tutti i comandi di verifica sopra;
  - test Rust del client WebSocket (handshake, frame, limiti, token mai nel
    `Debug`), del lancio (riga riscritta, `-c`, ambiente, `release_launch`
    idempotente), della mappatura su fixture (campi e notifiche sconosciuti,
    ordine, `Upsert` ripetuti), della sessione (riconnessione, `no rollout
    found`, `Closed`);
  - test dell'hub e del `chatKeeper` invariati; `cargo test conformance`;
  - prova manuale nell'app, descritta nel report: Terminale ↔ Chat, invio,
    interruzione, permesso, modello e ragionamento, immagine, chiusura del tab,
    versione non supportata; con un account o un provider di prova reale.
