# Progetto

Il **Progetto** è uno strato organizzativo opzionale sopra la coda dei task di un workspace: una **roadmap** fatta di
**milestone**, gli **obiettivi**, un **backlog** (bug, feature, debito, idee), le **decisioni** prese e una **storia**
degli eventi. Serve a tenere una visione a lungo termine del progetto senza file di tracciamento sparsi nel
repository: tutto vive nei dati dell'app.

È **puramente organizzativo**: scheduler, coda, branch, worktree e consegna non lo conoscono e non cambiano. I "goal"
della v0.26, rimossi nella v0.28 (commit `387a201`), erano invece legati all'esecuzione (branch `goal/`, task
`deliver`, correzione a giri): è il precedente da non ripetere.

Il codice sta in `src-tauri/src/project.rs` e `src-tauri/src/project/`; dipendenze e posto nella mappa dei moduli
sono in [DESIGN.MD](DESIGN.MD), "`project/`". Questo documento descrive il backend di base: modello, regole,
persistenza, proposte, comandi ed evento. Tool MCP, collegamento con i task, bot Project Manager e interfaccia
arrivano dopo.

## Interruttore

`project_enabled` nel workspace (`workspaces.json`), **spento di default** e scritto solo quando è acceso. Si cambia
con il comando `set_project_enabled(id, value)`, che restituisce il `Workspace` aggiornato.

Con il Progetto **spento**:

- non si crea nessun file;
- `project_get` funziona (legge, se c'è, il file già salvato) e non crea nulla;
- le modifiche (`project_proposal_decide`, `project_backlog_add`, `project_backlog_close` e la registrazione di una
  proposta) sono rifiutate: «il Progetto e' spento per questo workspace: attivalo nelle impostazioni»;
- nessun comportamento esistente cambia.

Spegnerlo **non cancella** i dati già salvati: riaccendendolo si ritrovano.

## Modello

La gerarchia è roadmap → milestone → obiettivi → task, e **ogni livello è facoltativo**: un obiettivo può non avere
milestone, un progetto può non avere roadmap. Il collegamento tra obiettivi e task arriva in un passo successivo.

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

`id`, `title`, `description`, `milestone` facoltativa, `state`: `open` (di partenza) | `done` | `dropped`.

Un obiettivo **non si rimuove** se qualcosa lo riferisce: un elemento del backlog promosso in esso o una decisione
collegata (e, quando ci sarà il collegamento, un task). In quel caso lo si porta a `dropped`. La regola sta in un
punto solo (`ensure_removable` in `project/apply/goals.rs`), dove si aggiungeranno i task.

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
`proposal_approved`, `proposal_discarded`. Gli eventi delle operazioni portano come autore chi ha proposto;
`proposal_approved` e `proposal_discarded` l'utente.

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

Per i tool MCP c'è la funzione interna `project::commands::submit_proposal(app, workspace_id, ProposalRequest {
author, reason, operations, replaces })`: registra o sostituisce una proposta e ne restituisce l'id. Gli errori sono
un `ProjectError`: `message_en()` per il modello, `message_it()` per l'interfaccia.

Gli errori di validazione sono `validate::ValidationError` con i due testi: in italiano nell'interfaccia, in inglese
per il modello.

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
