# Progetto

Il **Progetto** è uno strato organizzativo opzionale sopra la coda dei task di un workspace: una **roadmap** fatta di
**milestone**, gli **obiettivi**, un **backlog** (bug, feature, debito, idee), le **decisioni** prese e una **storia**
degli eventi. Serve a tenere una visione a lungo termine del progetto senza file di tracciamento sparsi nel
repository: tutto vive nei dati dell'app.

È **puramente organizzativo**: scheduler, coda, branch, worktree e consegna non lo conoscono e non cambiano. I "goal"
della v0.26, rimossi nella v0.28 (commit `387a201`), erano invece legati all'esecuzione (branch `goal/`, task
`deliver`, correzione a giri): è il precedente da non ripetere.

Il codice sta in `src-tauri/src/project.rs` e `src-tauri/src/project/`; il cablaggio con la board e i tool MCP in
`src-tauri/src/automation/project.rs`. Dipendenze e posto nella mappa dei moduli sono in [DESIGN.MD](DESIGN.MD),
"`project/`". Questo documento descrive il backend: modello, regole, persistenza, proposte, comandi ed evento, i due
tool MCP, il collegamento tra obiettivi e task, il flusso dei task che aggiorna il progetto da solo, il Bot Project
Manager che lo gestisce in conversazione con l'utente e l'interfaccia nell'app.

## Interruttore

`project_enabled` nel workspace (`workspaces.json`), **spento di default** e scritto solo quando è acceso. Si cambia
con il comando `set_project_enabled(id, value)`, che restituisce il `Workspace` aggiornato.

Con il Progetto **spento**:

- non si crea nessun file;
- `project_get` funziona (legge, se c'è, il file già salvato) e non crea nulla;
- le modifiche (`project_proposal_decide`, `project_backlog_add`, `project_backlog_close` e la registrazione di una
  proposta) sono rifiutate: «il Progetto e' spento per questo workspace: attivalo nelle impostazioni»;
- i tool MCP `get_project` e `propose_project_changes` e il campo `goal` dei task non compaiono: elenco dei tool,
  schemi e istruzioni restano quelli di sempre (vedi "Tool MCP");
- la conclusione dei task non scrive nulla nel progetto e `get_task` non porta il blocco `goal` (vedi "Il flusso
  dei task");
- nessun comportamento esistente cambia.

Spegnerlo **non cancella** i dati già salvati: riaccendendolo si ritrovano.

## Modello

La gerarchia è roadmap → milestone → obiettivi → task, e **ogni livello è facoltativo**: un obiettivo può non avere
milestone, un progetto può non avere roadmap. Un task si collega a un obiettivo con il suo campo `goal` (vedi
"Obiettivo dei task").

### Id

Gli id li sceglie chi propone, con la stessa regola dei task: `^[a-z0-9][a-z0-9-]{0,39}$`, unici **per tipo** (una
milestone e un obiettivo possono chiamarsi entrambi `auth`). Servono perché una stessa proposta possa creare un
obiettivo e riferirlo nell'operazione successiva. Un elemento del backlog aggiunto dall'interfaccia riceve un id
ricavato dal titolo (`crash-all-avvio`, poi `crash-all-avvio-2`...). Le proposte hanno id generati dall'app
(`pp-<millisecondi>-<n>`).

### Milestone

`id`, `title`, `description`, `target_date` facoltativa (`YYYY-MM-DD`, una data che esiste), `state`. La posizione
nella roadmap è l'ordine dell'elenco: una milestone nuova va in fondo, `reorder_roadmap` cambia l'ordine.

Stati: `draft` (bozza, di partenza) → `frozen` (congelata) → `done`. Le transizioni ammesse sono:

| Da | A | Significato |
|---|---|---|
| `draft` | `frozen` | congela: perimetro e data diventano un impegno |
| `frozen` | `draft` | scongela: rilascia l'impegno, quindi è una ripianificazione (vedi sotto) |
| `draft` o `frozen` | `done` | chiude |

Ogni altro cambio (per esempio da `done`, o verso lo stesso stato) è rifiutato.

### Obiettivo

`id`, `title`, `description`, `milestone` facoltativa, `state`: `open` (di partenza) | `done` | `dropped`,
`completions`: i task collegati conclusi `done`, registrati dall'app (`task_id`, `title`, `summary` del report,
`at`; vedi "Il flusso dei task").

Un obiettivo **non si rimuove** se qualcosa lo riferisce: un task della board collegato, un completamento
registrato, un elemento del backlog promosso in esso o una decisione collegata. In quel caso lo si porta a `dropped`. La regola sta in un punto solo
(`ensure_removable` in `project/apply/goals.rs`).

### Elemento del backlog

`id`, `kind`: `bug` | `feature` | `debt` | `idea`, `title`, `body`, `goal` facoltativo (l'obiettivo in cui è stato
promosso), `state`: `inbox` (appena arrivato, di partenza) | `backlog` (accolto) | `closed`, `source` (chi l'ha
portato: `{"kind": "user"}`, `{"kind": "task", "id": "<task>"}` o `{"kind": "pm"}`), `created_at`.

### Decisione

`id`, `title`, `context`, `decision`, `alternatives`, `goals` (obiettivi collegati), `decided_at` (l'istante in cui
è entrata nel progetto). È **immutabile**: non si modifica né si rimuove; al massimo viene marcata `superseded_by`
un'altra decisione, che deve esistere ed essere **in vigore** (non a sua volta sostituita). Così le sostituzioni non
formano cicli. Una decisione non sostituisce se stessa.

### Storia

Eventi solo in aggiunta: `at` (istante), `kind`, `text` breve (titolo dell'elemento o motivo, al massimo 200
caratteri), `refs` (riferimenti `{entity, id}`, con `entity` `milestone` | `goal` | `backlog` | `decision` |
`proposal`) e `author`. Ogni modifica, che arrivi da una proposta approvata o da un'azione diretta, produce i suoi
eventi; scartare una proposta produce `proposal_discarded`. Il file tiene le **ultime 1000** voci.

Tipi: `milestone_created`, `milestone_updated`, `milestone_frozen`, `milestone_unfrozen`, `milestone_done`,
`milestone_removed`, `roadmap_reordered`, `goal_created`, `goal_updated`, `goal_removed`, `backlog_created`,
`backlog_updated`, `backlog_closed`, `backlog_removed`, `decision_added`, `decision_superseded`, `replanned`,
`proposal_approved`, `proposal_discarded`, `task_completed`, `task_failed`, `review_issues`. Gli eventi delle
operazioni portano come autore chi ha proposto; `proposal_approved` e `proposal_discarded` l'utente; gli eventi
dei task conclusi (vedi "Il flusso dei task") il task (`{"kind": "task", "id": "<task>"}`), con il titolo del task
come testo e l'obiettivo come riferimento.

### Limiti

| Cosa | Limite |
|---|---|
| Titolo | 120 caratteri |
| Descrizione, corpo, contesto, decisione, alternative | 10.000 caratteri |
| Motivo di una proposta o di una ripianificazione | 2.000 caratteri |
| Milestone / obiettivi / elementi del backlog / decisioni | 100 / 500 / 2.000 / 1.000 |
| Obiettivi collegati a una decisione | 50 |
| Operazioni in una proposta | 100 |
| Proposte in attesa | 20 |
| Voci della storia conservate | 1.000 |
| Completamenti conservati per obiettivo (i più vecchi escono) | 500 |
| Riepilogo di un completamento | 1.000 caratteri |

I testi si salvano senza spazi iniziali e finali; un titolo vuoto è rifiutato.

## Milestone congelata e ripianificazione

Una milestone **congelata** ha perimetro (gli obiettivi che contiene) e data come impegno. Un'operazione che li tocca
è ammessa solo come **ripianificazione esplicita**: il campo `replan: {"reason": "..."}` sull'operazione, con un
motivo non vuoto. Senza `replan` la validazione la rifiuta («milestone m1 is frozen...»); con `replan` passa e la
storia registra un evento `replanned` con il motivo e i riferimenti alle milestone congelate toccate e all'elemento
cambiato.

Toccano l'impegno:

- `update_milestone` che cambia `target_date` (anche toglierla);
- `set_milestone_state` da `frozen` a `draft` (scongelare);
- `remove_milestone` di una milestone congelata (che, come ogni milestone, deve essere già senza obiettivi);
- `create_goal` dentro una milestone congelata;
- `update_goal` che sposta l'obiettivo dentro o fuori una milestone congelata (spostarlo tra due congelate è una
  sola ripianificazione su entrambe);
- `remove_goal` di un obiettivo dentro una milestone congelata.

Non lo toccano, e non vogliono `replan`: titolo e descrizione della milestone, una `target_date` uguale a quella
attuale, titolo, descrizione e stato di un obiettivo (portarlo a `done` o `dropped` è avanzamento, non perimetro),
chiudere una milestone (`done`), riordinare la roadmap. Un `replan` su un'operazione che non tocca una milestone
congelata è rifiutato: la storia non deve registrare ripianificazioni che non ci sono state.

Le operazioni di una proposta si valutano in ordine, ciascuna sullo stato lasciato dalle precedenti: congelare una
milestone e poi aggiungerle un obiettivo nella stessa proposta richiede `replan`.

## Proposte

L'agente propone, l'utente approva, come per le proposte di impostazioni. Una proposta ha `id`, `author`, `reason`
(obbligatorio), la lista ordinata di `operations` e `created_at`.

Operazioni (`{"op": "<nome>", ...}`; campi sconosciuti rifiutati):

| Operazione | Campi |
|---|---|
| `create_milestone` | `id`, `title`, `description?`, `target_date?` |
| `update_milestone` | `id`, `set: {title?, description?, target_date?}`, `replan?` |
| `set_milestone_state` | `id`, `state` (`draft` \| `frozen` \| `done`), `replan?` |
| `reorder_roadmap` | `order`: tutti gli id delle milestone, ciascuno una volta |
| `remove_milestone` | `id`, `replan?` |
| `create_goal` | `id`, `title`, `description?`, `milestone?`, `replan?` |
| `update_goal` | `id`, `set: {title?, description?, milestone?, state?}`, `replan?` |
| `remove_goal` | `id`, `replan?` |
| `create_backlog_item` | `id`, `kind`, `title`, `body?`, `goal?`, `state?` (default `inbox`) |
| `update_backlog_item` | `id`, `set: {kind?, title?, body?, goal?, state?}` |
| `remove_backlog_item` | `id` |
| `add_decision` | `id`, `title`, `context?`, `decision`, `alternatives?`, `goals?` |
| `supersede_decision` | `id`, `by` |

Nelle patch (`set`) cambiano solo i campi presenti; `null` azzera i campi facoltativi (`target_date`, `milestone`,
`goal`); una patch vuota è rifiutata. Portare un elemento del backlog a `closed` produce `backlog_closed`. Le
decisioni non si rimuovono.

Regole:

- **Una sola funzione pura** applica le operazioni: `apply_ops` (`project/apply.rs`). Lavora su una copia e
  restituisce la copia con gli eventi; la stessa funzione valida (si scarta il risultato) e applica (lo si tiene).
- **Tutto o niente**: al primo errore nulla cambia. L'errore indica l'operazione: `operations[2]: goal not found: g9`.
- **Validazione alla creazione e all'approvazione**: una proposta si registra solo se è valida sullo stato di quel
  momento e, all'approvazione, si rivalida sullo stato corrente (come `proposal_decide` per i task). Se nel frattempo
  qualcosa è cambiato (un id ora occupato, una milestone congelata), l'approvazione è rifiutata con l'errore e la
  proposta resta in attesa: l'utente la può scartare.
- **Sostituzione**: una proposta in attesa si può sostituire con una nuova (`replaces`, per il tool MCP). La nuova si
  valida come ogni altra, prende la posizione della vecchia e non conta nel tetto delle 20 in attesa; se non è valida
  la vecchia resta.
- Approvare applica le operazioni, toglie la proposta e scrive gli eventi delle operazioni più `proposal_approved`;
  scartare toglie la proposta e scrive solo `proposal_discarded`.

## Obiettivo dei task

Un task della board può portare il campo facoltativo **`goal`**: l'id dell'obiettivo a cui contribuisce. È solo
organizzativo: scheduler, worktree e consegna non lo guardano. Si scrive in `propose_tasks`, `update_proposal` e
`update_task` (e in ogni altra via che legge una specifica di task, `parse_spec`); `null` in una modifica lo toglie.

Regole (`automation/project.rs`, `check_task_goals`; la regola dell'obiettivo è `Project::check_task_goal` in
`project/links.rs`):

- l'obiettivo **esiste ed è `open`**; altrimenti `task 'a': goal not found: g9` o
  `task 'a': goal g2 is not open: link tasks only to open goals`;
- con il Progetto **spento** un `goal` valorizzato è rifiutato (`task 'a': cannot link goal g1: the Project is
  disabled for this workspace: ...`);
- si **rivalida all'accettazione** di una proposta di task: se nel frattempo l'obiettivo è stato chiuso o rimosso
  l'accettazione è rifiutata e la proposta resta in attesa;
- una modifica del task che **non cambia** l'obiettivo non lo rivalida: un task resta collegato a un obiettivo che
  poi si chiude;
- un task senza `goal` non legge il Progetto: chi non lo usa non paga nulla.

Il progetto riceve i task collegati come `TaskLinks` (`project/links.rs`: id, titolo, stato, riepilogo dell'ultimo
report, obiettivo): sono i task **presenti nella board**. Li usano il progresso di `get_project` e la regola di
rimozione di un obiettivo, sia alla registrazione di una proposta sia all'approvazione.

Il **progresso** di un obiettivo (`{done, total}`, `TaskLinks::progress`) è:

- `done`: i completamenti registrati nell'obiettivo (vedi "Il flusso dei task");
- `total`: `done` più i task collegati della board non ancora conclusi (`queued` o `running`) e non già registrati.

I task archiviati escono dalla board, ma il loro completamento resta nell'obiettivo: il progresso sopravvive
all'archiviazione. Un task `failed` non conta finché non riparte; un task `done` non registrato (concluso con il
Progetto spento) non conta. Il progresso di una milestone è la somma di quello dei suoi obiettivi. All'approvazione dall'interfaccia (`project_proposal_decide`) li fornisce una sorgente registrata
da `lib.rs` (`project::set_task_source(automation::goal_tasks)`), perché `project` non dipende da `automation`; i tool
MCP li leggono dalla board e li passano nella `ProposalRequest`.

Sul file della board `goal` è un campo del task (e della specifica nelle proposte), scritto solo se c'è. Lo schema
resta 4: il passo 3 → 4 toglie ancora il `goal` dei vecchi goal della v0.26 dai file con schema 3, mentre una board
già allo schema 4 conserva il nuovo campo.

## Tool MCP

Due tool, solo per la sessione normale (`Role::Session`) e **solo con il Progetto acceso** nel workspace del tab:
`whoami` lo dichiara con `project: true` (assente se spento) e il server MCP li mostra solo allora, insieme al campo
`goal` dei task in `propose_tasks` e `update_task` e a una frase in più nelle istruzioni. Worker, revisore e
pianificatore non li vedono mai. Nella tabella dei ruoli sono metodi con l'interruttore `Gate::Project`
(`automation/roles.rs`); chiamati con il Progetto spento rispondono «the Project is disabled for this workspace: the
user can enable it in the workspace settings». L'interruttore si legge all'avvio del server MCP: dopo averlo
cambiato, i tool compaiono nelle sessioni aperte da quel momento.

### `get_project`

Sola lettura (`project/agent_view.rs`). Senza argomenti restituisce un'**istantanea** compatta:

| Campo | Contenuto |
|---|---|
| `enabled` | l'interruttore |
| `roadmap` | le milestone in ordine: `id`, `title`, `state`, `target_date?`, `tasks` (il progresso dei suoi obiettivi, vedi "Obiettivo dei task") e `goals` (`id`, `title`, `state`, `tasks`) |
| `goals_without_milestone` | gli obiettivi **aperti** fuori dalla roadmap |
| `backlog` | prima l'inbox, poi il backlog accolto (`id`, `kind`, `title`, `state`, `goal?`); i chiusi sono omessi; al massimo 100, gli altri contati in `backlog_not_shown` |
| `decisions` | le ultime 10: `id`, `title`, `decision` (al massimo 300 caratteri), `superseded_by?` |
| `history` | gli ultimi 20 eventi: `at`, `kind`, `text`, `by` (`user`, `pm`, `task:<id>`), `refs` (`goal:g1`...) |
| `pending_proposals` | `id`, `by`, `reason` (al massimo 300 caratteri), numero di `operations` |

Descrizioni e corpi non ci sono: stanno nel dettaglio. Con `id` restituisce il **dettaglio** completo degli elementi
con quell'id, uno per tipo (gli id sono unici per tipo): `milestone` (campi, `position`, obiettivi, progresso, task
collegati ai suoi obiettivi), `goal` (campi, `completions` compresi, progresso, `linked_tasks` della board con id,
titolo, stato e riepilogo, backlog promosso, decisioni collegate), `backlog_item`, `decision`; ognuno con gli ultimi 20 eventi della sua storia. Un id
che non esiste è un errore.

### `propose_project_changes`

Argomenti: `reason` (obbligatorio), `ops` (le operazioni della tabella sopra, al massimo 100) e `replaces`
facoltativo (l'id di una proposta di progetto in attesa da sostituire). Lo schema delle operazioni è l'unione piatta
dei loro campi, con i nomi presi da `ProjectOp::NAMES` (un test li confronta con il tipo); il server le legge una per
una con il tipo `ProjectOp` (`operations[i]: unknown field ...`) e le valida tutte o niente con `apply_ops`. Restituisce
`{proposal, status: "pending"}`: l'utente decide nell'app e l'agente non aspetta. Le proposte di una sessione portano
l'autore `pm`.

## Il flusso dei task

Il progetto resta aggiornato **senza che nessuno debba ricordarselo**: alla conclusione di un task è l'app, non
l'agente, a portarne l'esito nel progetto. Vale solo con il Progetto **acceso**; da spento nulla cambia.

Ogni conclusione passa di qui: `complete_task` (`completed` o `failed`), ogni altro passaggio a `failed` ("Ferma",
avvio fallito, worker uscito) e "Segna come fatto" su un task fallito (`TaskAction::MarkDone`, dalla board o
confermato dall'HUB). Il registro dell'automazione accoda `Effect::ProjectOutcome` con il task (id,
titolo, `goal`, esito, riepilogo e `follow_ups` del report); l'effetto si applica fuori dal lock, su un thread
dell'host, con `Host::record_task_outcome` → `project::commands::record_task_outcome`, che passa dalla persistenza
di ogni altra modifica ed emette `project-update`. Un task senza `goal` e senza `follow_ups` non produce nulla. Il
dominio è la funzione pura `Project::record_task_outcome` (`project/outcomes.rs`):

| Esito del task | Con `goal` | `follow_ups` del report |
|---|---|---|
| `done` | completamento nell'obiettivo (`task_id`, `title`, `summary` accorciato, `at`) ed evento `task_completed` | idee nell'inbox |
| `done` di una revisione con verdetto `issues` | solo l'evento `review_issues` | idee nell'inbox |
| `failed` | solo l'evento `task_failed` | idee nell'inbox (se c'è un report) |
| `failed` poi segnato come fatto | come `done`, con il riepilogo del report del tentativo fallito (vuoto se non c'è) | nessuna: il report è quello del fallimento, che le ha già portate |

- **Completamenti**: un task conta una volta sola (ripartito e concluso di nuovo, il nuovo completamento sostituisce
  il vecchio); si registrano anche su un obiettivo nel frattempo chiuso. Se l'obiettivo è stato rimosso il
  completamento si salta (nel log).
- **Follow-up**: ogni voce diventa un elemento del backlog in `inbox`, `kind` `idea`, `source` il task, id ricavato
  dal titolo. Il titolo è il testo su una riga, accorciato a 120 caratteri (in quel caso il testo intero va nel
  corpo). **Niente doppioni**: se un elemento non chiuso ha già lo stesso titolo normalizzato (minuscolo, spazi
  compattati), la voce non si aggiunge. Vale anche per i task senza `goal`. Passano da `apply_one`, quindi dalle
  regole e dagli eventi (`backlog_created`) di ogni altra aggiunta; con il backlog pieno la voce si salta (nel log).
- **Errori**: una scrittura del progetto che fallisce (disco, file illeggibile, Progetto spento nel frattempo) va
  nel log e basta. Non blocca né fa fallire il completamento del task, la consegna o la pulizia; scheduler, coda,
  branch e worktree non ne risentono.

### Il blocco `goal` di `get_task`

Al worker di un task con `goal` (di ogni tipo: lavoro, revisione, pianificazione), con il Progetto acceso,
`get_task` aggiunge il blocco `goal` (`project/goal_brief.rs`, chiavi in inglese perché lo legge un modello):

| Campo | Contenuto |
|---|---|
| `id`, `title`, `description` | l'obiettivo |
| `milestone` | `title` e `target_date` (se c'è) della sua milestone; assente se l'obiettivo è fuori dalla roadmap |
| `decisions` | le decisioni collegate all'obiettivo e non sostituite (`title`, `decision`, al massimo 2.000 caratteri), le 20 più recenti |

Il blocco è omesso senza `goal`, con il Progetto spento o se l'obiettivo non esiste più. Lo compone
`automation/project.rs` (`add_goal_brief`) fuori dal lock del registro: `board`, che costruisce il resto della
risposta, non dipende dal progetto. Un progetto illeggibile non ferma il worker: il blocco manca e l'errore va nel
log.

## Bot Project Manager

Il Bot predefinito **Project Manager** (`project-manager`) è l'agente con cui l'utente parla per gestire il progetto
nel lungo periodo. È un **aiuto in più, non un processo obbligatorio**: si può non usarlo affatto, e chi lo usa può
limitarsi al backlog o agli obiettivi senza roadmap.

| Campo | Valore |
|---|---|
| Nome | Project Manager |
| `kinds` | `[]`: solo interattivo, mai per un task automatico |
| Modello, effort | fascia `strong`, `high` |
| Skill | `project-manager` (`src-tauri/src/agents/presets/project-manager.md`, in inglese) |
| Acceso alla creazione | sì |

Arriva agli utenti con un `bots.json` già salvato con il passo di migrazione 7 → 8 (`add_project_manager_bot`): una
volta sola, in fondo all'elenco, "Project Manager 2" se il nome è preso; un Bot cancellato non ricompare (vedi
[BOARD.MD](BOARD.MD), "Bot predefiniti"). Nessun tool MCP nuovo: usa quelli di una sessione normale.

**Come si usa.** Si accende il Progetto nelle impostazioni del workspace, poi si apre un tab del Bot Project Manager
(come ogni Bot interattivo) e gli si parla. Il Bot:

- all'inizio di ogni conversazione legge `get_project`, `list_tasks` e `get_workspace_settings`, ed esplora il
  repository in sola lettura quando serve;
- dà il **quadro della situazione**: avanzamento e ritardi delle milestone rispetto alle date, obiettivi fermi,
  inbox da smistare, ultime cose fatte, proposte in attesa;
- **smista l'inbox** (anche le idee arrivate dai `follow_ups` dei task): promuove a obiettivo (l'elemento chiuso porta
  il `goal`), sposta nel backlog, chiude i doppioni;
- pianifica **roadmap, milestone e obiettivi**, congela una milestone solo quando l'utente si impegna su perimetro e
  data, e ripianifica una milestone congelata solo con `replan` e un motivo detto prima all'utente;
- registra le **decisioni** prese con l'utente (immutabili: una nuova sostituisce la vecchia);
- trasforma un **obiettivo pronto in task** con `propose_tasks` e `goal`, con lo stesso metodo della skill
  `task-intake` (specifica, scelta del Bot e del modello, dimensionamento, review, scenari E2E). L'obiettivo deve
  già esistere ed essere aperto: un obiettivo ancora in una proposta in attesa non riceve task.

Regole: non implementa e non fa merge; propone e basta (le modifiche al progetto si approvano nell'app, i task nel
pannello Task); è passivo, non aspetta e non interroga; raggruppa le modifiche in una sola `propose_project_changes`
quando può e corregge una proposta in attesa con `replaces`; **non crea mai file di tracciamento** (roadmap, note,
known issues, handoff) nel repository, perché tutto vive nel Progetto; non impone milestone, date o decisioni che
l'utente non vuole.

Con il Progetto **spento** il Bot non ha i tool del Progetto: spiega che il Progetto si accende dalle impostazioni del
workspace (i tool compaiono nelle sessioni aperte dopo) e si ferma.

**Task Intake e il Progetto.** Con il Progetto acceso l'Intake legge `get_project` all'inizio e imposta `goal` sui task
quando la richiesta appartiene chiaramente a un obiettivo aperto; per pianificazione, backlog e decisioni rimanda al
Project Manager e non usa `propose_project_changes`. Con il Progetto spento l'Intake lavora come sempre.

## Azioni dirette dell'utente

Senza proposta, dall'interfaccia:

- **aggiungere un elemento al backlog** (`project_backlog_add`): in `inbox`, fonte `user`, id ricavato dal titolo;
- **chiudere un elemento** (`project_backlog_close`): passa a `closed`; uno già chiuso resta com'è, senza un nuovo
  evento;
- **approvare o scartare una proposta** (`project_proposal_decide`).

Le prime due passano dalla stessa funzione delle proposte (`apply_one`, un'operazione sola), quindi dalle stesse
regole e dagli stessi eventi.

## Comandi ed evento

| Comando | Argomenti | Risultato |
|---|---|---|
| `project_get` | `workspace_id` | `ProjectView` (anche con il Progetto spento) |
| `project_proposal_decide` | `workspace_id`, `proposal_id`, `accept` | `ProjectView` |
| `project_backlog_add` | `workspace_id`, `kind`, `title`, `body` | `ProjectView` |
| `project_backlog_close` | `workspace_id`, `item_id` | `ProjectView` |
| `set_project_enabled` | `id`, `value` | `Workspace` |

`ProjectView` è il progetto (`milestones`, `goals`, `backlog`, `decisions`, `proposals`, `history`, `updated_at`)
con `workspace_id` ed `enabled`. L'evento **`project-update`** (payload `ProjectView`) parte a ogni modifica; una
chiamata che non cambia nulla non salva e non emette.

Per i tool MCP ci sono le funzioni interne `project::commands::load(app, workspace_id)` (il progetto com'è, anche
spento) e `project::commands::submit_proposal(app, workspace_id, ProposalRequest { author, reason, operations,
replaces, links })`: registra o sostituisce una proposta e ne restituisce l'id. Gli errori sono un `ProjectError`:
`message_en()` per il modello, `message_it()` per l'interfaccia. Per l'automazione c'è anche
`project::commands::record_task_outcome(app, workspace_id, &TaskOutcome)`, l'esito di un task concluso (vedi "Il
flusso dei task"). L'automazione le raggiunge dal trait `Host` (`project`, `submit_project_proposal`,
`record_task_outcome`).

Gli errori di validazione sono `validate::ValidationError` con i due testi: in italiano nell'interfaccia, in inglese
per il modello.

## Interfaccia

Solo con il Progetto **acceso** nel workspace. Spento non compare nulla: nessuna vista, nessun chip dell'obiettivo,
nessuna voce in "Serve a te", il progetto non si legge nemmeno; l'interfaccia è identica a quella senza Progetto.

**Interruttore.** Impostazioni del workspace › Worker, sotto "Rispetta le fasce orarie": casella "Progetto" con una
riga che spiega a cosa serve e che è facoltativo. Chiama `set_project_enabled`.

**Vista Progetto.** Nel Tasks Manager, accanto a Kanban, Lista e Dipendenze (con un contatore delle proposte in attesa),
la scelta si ricorda per workspace; se era la vista ricordata e il Progetto si spegne, il manager torna al Kanban. La
ricerca dei task non c'è in questa vista. Sezioni:

- **Proposte del progetto**, in alto, solo se ce ne sono: motivo, autore, operazioni in forma leggibile (le prime
  cinque, poi "Mostra tutte") e **Approva** / **Scarta** (`project_proposal_decide`). Una proposta che **ripianifica**
  una milestone congelata (un'operazione con `replan`) è evidenziata con un avviso e, accanto a ogni operazione
  interessata, il motivo. Se l'approvazione non passa la rivalidazione, l'errore resta nella scheda e la proposta
  resta in attesa.
- **Roadmap**: le milestone nell'ordine del progetto, con stato (Bozza / Congelata / Chiusa), data obiettivo e, se la
  data è passata e la milestone non è chiusa, «In ritardo di N giorni»; sotto ognuna i suoi obiettivi con una barra di
  avanzamento (`fatti/totali task`) e, in fondo, il gruppo «Obiettivi senza milestone». L'avanzamento di un obiettivo
  ha la regola di "Obiettivo dei task" (completamenti registrati più task collegati ancora in coda o in corso), calcolata
  dall'interfaccia con i task della board; quello della milestone è la somma dei suoi obiettivi.
- **Backlog**: filtro per tipo (Tutti, Bug, Feature, Debito, Idea), l'**inbox** da smistare con il conteggio e poi gli
  elementi accolti; gli elementi chiusi non compaiono. Ogni riga mostra tipo, titolo, testo, **provenienza** (Utente,
  `Task <id>` cliccabile se il task è ancora sulla board, Project Manager), quando è arrivato e l'obiettivo in cui è
  stato promosso. **Aggiungi** (titolo, tipo, testo: `project_backlog_add`, nasce in inbox) e **Chiudi**
  (`project_backlog_close`).
- **Decisioni**: dalla più recente, con data e contesto, e «Decisione e alternative» a scomparsa; una superata è
  attenuata e rimanda alla decisione che la sostituisce.
- **Storia**: gli ultimi 50 eventi, dal più recente, con tipo, testo, autore (un task è cliccabile) e quando.

**Stati.** Caricamento, errore (con «Riprova») e, per un progetto acceso ma senza niente dentro, uno **stato vuoto** che
spiega che il Project Manager costruisce roadmap e backlog parlando con l'utente e ha un pulsante che apre un nuovo tab
del primo Bot abilitato con la skill `project-manager` (senza un Bot così avvisa, come Task Intake).

**Chip dell'obiettivo.** Un task con `goal` mostra, su scheda del Kanban, riga della Lista e dettaglio, un chip con il
titolo dell'obiettivo (l'id se non lo si trova). Il clic apre la vista Progetto e porta in vista l'obiettivo,
evidenziandolo per un attimo. Nelle schede e nelle righe, che sono già bottoni, il chip è un collegamento (`role="link"`)
raggiungibile da tastiera (Invio o Spazio) che non attiva la selezione del task.

**Serve a te.** Le proposte di progetto in attesa compaiono anche nella sezione "SERVE A TE" del pannello Task (e nel
suo contatore), dopo quelle di task e di impostazioni, con la stessa scheda e gli stessi pulsanti.

**Aggiornamento dal vivo.** Un unico gestore dell'evento `project-update` scrive in un archivio per workspace: la vista,
il contatore, le voci di "Serve a te" e i chip leggono da lì. Un progetto più vecchio di quello noto (`updated_at`) non
lo sostituisce, così la risposta tardiva di un comando non cancella una modifica più recente.

**Cosa non fa.** Dall'interfaccia non si modificano roadmap, milestone, obiettivi o decisioni: si passa dal Project
Manager e dalle proposte. Si possono solo aggiungere e chiudere elementi di backlog e decidere le proposte.

La logica pura (avanzamento, raggruppamento della roadmap, ritardo, filtro del backlog, decisioni, storia, testo delle
operazioni) sta in `src/lib/project.ts` e `src/lib/projectOps.ts`; i componenti in `src/components/project/`. Vedi
anche [DESIGN.MD](DESIGN.MD), "Frontend".

## Persistenza

`<app_data>/projects/<workspace_id>.json`, separato dalla board, nella busta di `store/` (`{schema_version, data}`,
schema 1 con `adopt_envelope`, scrittura atomica, backup dei file corrotti; vedi DESIGN.MD, "`store/`"). Il file
nasce solo al primo salvataggio: con il Progetto spento, o acceso ma mai modificato, non esiste.

In memoria i progetti stanno in `ProjectState` (`project/state.rs`): un progetto si legge la prima volta che serve e
resta caricato con il suo `JsonFile`, che ricorda se il file non si è potuto leggere (e quindi non va sovrascritto).
Una modifica si applica a una copia, si salva e solo poi si pubblica; le modifiche di un progetto sono serializzate e
chi legge non aspetta l'I/O.

Alla **rimozione di un workspace** il suo file si cancella, come la sua board (`project::forget_workspace`, chiamato da
`remove_workspace`).
