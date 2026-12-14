use super::*;
use crate::project::model::{
    BacklogKind, BacklogState, GoalState, MilestoneState, ProjectEntity, ProjectEventKind, ProjectRef,
};
use serde_json::{json, Value};

const NOW: i64 = 1_800_000_000_000;

fn ops(value: Value) -> Vec<ProjectOp> {
    serde_json::from_value(value).unwrap()
}

fn apply(project: &Project, value: Value) -> Result<Applied, ValidationError> {
    apply_ops(project, &ops(value), &ProjectAuthor::Pm, &TaskLinks::default(), NOW)
}

/// Il progetto dopo le operazioni, con la storia aggiornata.
fn applied(project: &Project, value: Value) -> Project {
    let Applied { mut project, events } = apply(project, value).unwrap();
    project.record(events, NOW);
    project
}

fn error(project: &Project, value: Value) -> ValidationError {
    apply(project, value).unwrap_err()
}

fn kinds(project: &Project) -> Vec<ProjectEventKind> {
    project.history.iter().map(|e| e.kind).collect()
}

/// Una milestone `m1` congelata con l'obiettivo `g1` dentro e `g2` fuori.
fn frozen() -> Project {
    applied(
        &Project::default(),
        json!([
            {"op": "create_milestone", "id": "m1", "title": "Beta", "target_date": "2027-03-31"},
            {"op": "create_milestone", "id": "m2", "title": "GA"},
            {"op": "create_goal", "id": "g1", "title": "Login", "milestone": "m1"},
            {"op": "create_goal", "id": "g2", "title": "Export"},
            {"op": "set_milestone_state", "id": "m1", "state": "frozen"}
        ]),
    )
}

fn replan(reason: &str) -> Value {
    json!({"reason": reason})
}

// --- operazioni valide ---

#[test]
fn one_proposal_creates_and_links_every_kind_of_item() {
    let project = applied(
        &Project::default(),
        json!([
            {"op": "create_milestone", "id": "m1", "title": " Beta ", "description": "Prima uscita", "target_date": "2027-03-31"},
            {"op": "create_goal", "id": "g1", "title": "Login", "milestone": "m1"},
            {"op": "create_backlog_item", "id": "b1", "kind": "bug", "title": "Crash", "goal": "g1", "state": "backlog"},
            {"op": "add_decision", "id": "d1", "title": "OAuth", "decision": "Usiamo OAuth", "goals": ["g1", "g1"]}
        ]),
    );
    let m = &project.milestones[0];
    assert_eq!((m.title.as_str(), m.description.as_str(), m.state), ("Beta", "Prima uscita", MilestoneState::Draft));
    assert_eq!(m.target_date.as_deref(), Some("2027-03-31"));
    let g = &project.goals[0];
    assert_eq!((g.milestone.as_deref(), g.state), (Some("m1"), GoalState::Open));
    let b = &project.backlog[0];
    assert_eq!((b.kind, b.state, b.goal.as_deref()), (BacklogKind::Bug, BacklogState::Backlog, Some("g1")));
    assert_eq!((&b.source, b.created_at), (&ProjectAuthor::Pm, NOW));
    let d = &project.decisions[0];
    assert_eq!((d.goals.as_slice(), d.decided_at, d.superseded_by.as_deref()), (&["g1".to_string()][..], NOW, None));
    use ProjectEventKind::*;
    assert_eq!(kinds(&project), [MilestoneCreated, GoalCreated, BacklogCreated, DecisionAdded]);
    assert!(project.history.iter().all(|e| e.author == ProjectAuthor::Pm && e.at == NOW));
    assert_eq!(project.history[1].refs, [ProjectRef::new(ProjectEntity::Goal, "g1")]);
}

#[test]
fn patches_change_only_the_fields_present_and_null_clears() {
    let project = frozen();
    let project = applied(
        &project,
        json!([
            {"op": "update_milestone", "id": "m2", "set": {"title": "GA 1.0", "target_date": "2027-06-30"}},
            {"op": "update_goal", "id": "g1", "set": {"state": "done", "description": "fatto"}}
        ]),
    );
    assert_eq!(project.milestones[1].target_date.as_deref(), Some("2027-06-30"));
    assert_eq!((project.goals[0].state, project.goals[0].title.as_str()), (GoalState::Done, "Login"));
    let project = applied(&project, json!([{"op": "update_milestone", "id": "m2", "set": {"target_date": null}}]));
    assert_eq!((project.milestones[1].target_date.as_deref(), project.milestones[1].title.as_str()), (None, "GA 1.0"));
}

#[test]
fn operations_have_a_strict_json_shape() {
    let parse = |v: Value| serde_json::from_value::<Vec<ProjectOp>>(v);
    assert!(parse(json!([{"op": "create_goal", "id": "g", "title": "t", "colour": "red"}])).is_err());
    assert!(parse(json!([{"op": "update_goal", "id": "g", "set": {"titel": "x"}}])).is_err());
    assert!(parse(json!([{"op": "delete_everything"}])).is_err());
    let op = &parse(json!([{"op": "remove_goal", "id": "g"}])).unwrap()[0];
    assert_eq!(serde_json::to_value(op).unwrap(), json!({"op": "remove_goal", "id": "g"}));
}

#[test]
fn closing_a_backlog_item_is_its_own_event() {
    let project =
        applied(&Project::default(), json!([{"op": "create_backlog_item", "id": "b1", "kind": "idea", "title": "x"}]));
    let project = applied(&project, json!([{"op": "update_backlog_item", "id": "b1", "set": {"state": "closed"}}]));
    let project = applied(&project, json!([{"op": "update_backlog_item", "id": "b1", "set": {"kind": "debt"}}]));
    use ProjectEventKind::*;
    assert_eq!(kinds(&project), [BacklogCreated, BacklogClosed, BacklogUpdated]);
    assert_eq!((project.backlog[0].state, project.backlog[0].kind), (BacklogState::Closed, BacklogKind::Debt));
}

// --- id ---

#[test]
fn ids_are_unique_per_kind() {
    let e = error(
        &Project::default(),
        json!([
            {"op": "create_milestone", "id": "x", "title": "a"},
            {"op": "create_milestone", "id": "x", "title": "b"}
        ]),
    );
    assert_eq!(e.code(), ErrorCode::ProjectIdDuplicate);
    assert_eq!(e.message_en(), "operations[1]: id already in use: x");
    let project = applied(
        &Project::default(),
        json!([
            {"op": "create_milestone", "id": "x", "title": "a"},
            {"op": "create_goal", "id": "x", "title": "b"},
            {"op": "create_backlog_item", "id": "x", "kind": "idea", "title": "c"},
            {"op": "add_decision", "id": "x", "title": "d", "decision": "e"}
        ]),
    );
    assert_eq!(project.history.len(), 4);
    let e = error(&project, json!([{"op": "add_decision", "id": "x", "title": "d", "decision": "e"}]));
    assert_eq!(e.code(), ErrorCode::ProjectIdDuplicate);
}

#[test]
fn ids_follow_the_slug_rule() {
    let e = error(&Project::default(), json!([{"op": "create_goal", "id": "Goal 1", "title": "a"}]));
    assert_eq!(e.code(), ErrorCode::ProjectIdInvalid);
}

// --- riferimenti ---

#[test]
fn missing_references_are_rejected() {
    let project = frozen();
    let cases = [
        (
            json!({"op": "create_goal", "id": "g9", "title": "a", "milestone": "nope"}),
            ErrorCode::ProjectMilestoneNotFound,
        ),
        (json!({"op": "update_goal", "id": "g2", "set": {"milestone": "nope"}}), ErrorCode::ProjectMilestoneNotFound),
        (
            json!({"op": "create_backlog_item", "id": "b", "kind": "bug", "title": "a", "goal": "nope"}),
            ErrorCode::ProjectGoalNotFound,
        ),
        (
            json!({"op": "add_decision", "id": "d", "title": "a", "decision": "b", "goals": ["nope"]}),
            ErrorCode::ProjectGoalNotFound,
        ),
        (json!({"op": "update_goal", "id": "nope", "set": {"title": "a"}}), ErrorCode::ProjectGoalNotFound),
        (json!({"op": "remove_milestone", "id": "nope"}), ErrorCode::ProjectMilestoneNotFound),
        (json!({"op": "remove_backlog_item", "id": "nope"}), ErrorCode::ProjectBacklogItemNotFound),
        (json!({"op": "supersede_decision", "id": "nope", "by": "other"}), ErrorCode::ProjectDecisionNotFound),
    ];
    for (op, code) in cases {
        assert_eq!(error(&project, json!([op])).code(), code, "{op}");
    }
}

#[test]
fn an_item_created_earlier_in_the_proposal_can_be_referenced() {
    let project = applied(
        &Project::default(),
        json!([
            {"op": "create_goal", "id": "g1", "title": "a"},
            {"op": "create_backlog_item", "id": "b1", "kind": "feature", "title": "b"},
            {"op": "update_backlog_item", "id": "b1", "set": {"goal": "g1"}}
        ]),
    );
    assert_eq!(project.backlog[0].goal.as_deref(), Some("g1"));
}

#[test]
fn referenced_items_cannot_be_removed() {
    let project = applied(
        &frozen(),
        json!([
            {"op": "create_backlog_item", "id": "b1", "kind": "bug", "title": "a", "goal": "g2"},
            {"op": "create_goal", "id": "g3", "title": "c"},
            {"op": "add_decision", "id": "d1", "title": "a", "decision": "b", "goals": ["g3"]}
        ]),
    );
    let e = error(&project, json!([{"op": "remove_goal", "id": "g2"}]));
    assert_eq!(
        e.message_en(),
        "operations[0]: goal g2 is still referenced by tasks, backlog items or decisions: set its state to dropped instead"
    );
    assert_eq!(error(&project, json!([{"op": "remove_goal", "id": "g3"}])).code(), ErrorCode::ProjectGoalReferenced);
    let dropped = applied(&project, json!([{"op": "update_goal", "id": "g3", "set": {"state": "dropped"}}]));
    assert_eq!(dropped.goals[2].state, GoalState::Dropped);
    let e = error(&project, json!([{"op": "remove_milestone", "id": "m1", "replan": replan("via")}]));
    assert_eq!(e.code(), ErrorCode::ProjectMilestoneHasGoals);
    let unlinked = applied(
        &project,
        json!([{"op": "update_backlog_item", "id": "b1", "set": {"goal": null}}, {"op": "remove_goal", "id": "g2"}]),
    );
    assert!(unlinked.goals.iter().all(|g| g.id != "g2"));
}

// --- milestone congelata ---

#[test]
fn a_frozen_milestone_rejects_scope_and_date_changes_without_replan() {
    let project = frozen();
    let cases = [
        json!({"op": "create_goal", "id": "g9", "title": "a", "milestone": "m1"}),
        json!({"op": "update_goal", "id": "g1", "set": {"milestone": null}}),
        json!({"op": "update_goal", "id": "g2", "set": {"milestone": "m1"}}),
        json!({"op": "update_goal", "id": "g1", "set": {"milestone": "m2"}}),
        json!({"op": "remove_goal", "id": "g1"}),
        json!({"op": "update_milestone", "id": "m1", "set": {"target_date": "2027-04-30"}}),
        json!({"op": "update_milestone", "id": "m1", "set": {"target_date": null}}),
        json!({"op": "set_milestone_state", "id": "m1", "state": "draft"}),
    ];
    for op in cases {
        let e = error(&project, json!([op]));
        assert_eq!(e.code(), ErrorCode::ProjectMilestoneFrozen, "{op}");
        assert!(e.message_en().contains("milestone m1 is frozen"), "{}", e.message_en());
    }
}

#[test]
fn a_replan_with_a_reason_is_allowed_and_recorded() {
    let project = applied(
        &frozen(),
        json!([
            {"op": "update_milestone", "id": "m1", "set": {"target_date": "2027-04-30"}, "replan": replan("Ritardo fornitore")},
            {"op": "update_goal", "id": "g2", "set": {"milestone": "m1"}, "replan": replan("Export serve in beta")}
        ]),
    );
    assert_eq!(project.milestones[0].target_date.as_deref(), Some("2027-04-30"));
    assert_eq!(project.goals[1].milestone.as_deref(), Some("m1"));
    let replans: Vec<_> = project.history.iter().filter(|e| e.kind == ProjectEventKind::Replanned).collect();
    assert_eq!(replans.len(), 2);
    assert_eq!(replans[0].text, "Ritardo fornitore");
    assert_eq!(replans[0].refs, [ProjectRef::new(ProjectEntity::Milestone, "m1")]);
    assert_eq!(replans[1].text, "Export serve in beta");
    assert_eq!(
        replans[1].refs,
        [ProjectRef::new(ProjectEntity::Milestone, "m1"), ProjectRef::new(ProjectEntity::Goal, "g2")]
    );
    // Il motivo e' obbligatorio.
    let e = error(&frozen(), json!([{"op": "remove_goal", "id": "g1", "replan": replan("  ")}]));
    assert_eq!(e.message_en(), "operations[0]: replan.reason is missing");
}

#[test]
fn moving_a_goal_between_two_frozen_milestones_is_one_replan_on_both() {
    let project = applied(&frozen(), json!([{"op": "set_milestone_state", "id": "m2", "state": "frozen"}]));
    let project = applied(
        &project,
        json!([{"op": "update_goal", "id": "g1", "set": {"milestone": "m2"}, "replan": replan("Spostato")}]),
    );
    let replan = project.history.iter().find(|e| e.kind == ProjectEventKind::Replanned).unwrap();
    assert_eq!(
        replan.refs,
        [
            ProjectRef::new(ProjectEntity::Milestone, "m1"),
            ProjectRef::new(ProjectEntity::Milestone, "m2"),
            ProjectRef::new(ProjectEntity::Goal, "g1")
        ]
    );
}

#[test]
fn changes_that_keep_the_commitment_need_no_replan() {
    let project = applied(
        &frozen(),
        json!([
            {"op": "update_milestone", "id": "m1", "set": {"title": "Beta 1", "target_date": "2027-03-31"}},
            {"op": "update_goal", "id": "g1", "set": {"title": "Accesso", "state": "done", "milestone": "m1"}},
            {"op": "set_milestone_state", "id": "m1", "state": "done"}
        ]),
    );
    assert_eq!(project.milestones[0].state, MilestoneState::Done);
    assert!(project.history.iter().all(|e| e.kind != ProjectEventKind::Replanned));
}

#[test]
fn a_replan_where_none_is_needed_is_rejected() {
    let e = error(
        &frozen(),
        json!([{"op": "update_goal", "id": "g2", "set": {"title": "x"}, "replan": replan("perche' si")}]),
    );
    assert_eq!(e.code(), ErrorCode::ProjectReplanUnneeded);
    let e = error(
        &frozen(),
        json!([{"op": "create_goal", "id": "g9", "title": "a", "milestone": "m2", "replan": replan("no")}]),
    );
    assert_eq!(e.code(), ErrorCode::ProjectReplanUnneeded);
}

#[test]
fn unfreezing_is_a_replan_and_then_changes_are_free() {
    let project = applied(
        &frozen(),
        json!([
            {"op": "set_milestone_state", "id": "m1", "state": "draft", "replan": replan("Nuovo perimetro")},
            {"op": "remove_goal", "id": "g1"},
            {"op": "remove_milestone", "id": "m1"}
        ]),
    );
    assert!(project.milestones.iter().all(|m| m.id != "m1"));
    use ProjectEventKind::*;
    assert_eq!(kinds(&project)[5..], [Replanned, MilestoneUnfrozen, GoalRemoved, MilestoneRemoved]);
}

#[test]
fn milestone_states_move_only_along_the_allowed_transitions() {
    let done = applied(&frozen(), json!([{"op": "set_milestone_state", "id": "m1", "state": "done"}]));
    for (id, state) in [("m1", "frozen"), ("m1", "draft"), ("m1", "done"), ("m2", "draft")] {
        let e = error(&done, json!([{"op": "set_milestone_state", "id": id, "state": state}]));
        assert_eq!(e.code(), ErrorCode::ProjectMilestoneTransition, "{id} -> {state}");
    }
    let e = error(&done, json!([{"op": "set_milestone_state", "id": "m1", "state": "frozen"}]));
    assert!(e.message_en().contains("m1: done -> frozen"), "{}", e.message_en());
}

// --- roadmap ---

#[test]
fn the_roadmap_is_reordered_only_with_every_milestone_once() {
    let project = applied(
        &frozen(),
        json!([{"op": "create_milestone", "id": "m3", "title": "c"}, {"op": "reorder_roadmap", "order": ["m3", "m1", "m2"]}]),
    );
    let order: Vec<&str> = project.milestones.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(order, ["m3", "m1", "m2"]);
    assert_eq!(project.history.last().unwrap().text, "m3, m1, m2");
    for order in [json!(["m1"]), json!(["m1", "m1"]), json!(["m1", "m2", "m2"])] {
        let e = error(&frozen(), json!([{"op": "reorder_roadmap", "order": order}]));
        assert_eq!(e.code(), ErrorCode::ProjectRoadmapOrderInvalid, "{order}");
    }
    let e = error(&frozen(), json!([{"op": "reorder_roadmap", "order": ["m1", "zz"]}]));
    assert_eq!(e.code(), ErrorCode::ProjectMilestoneNotFound);
}

// --- decisioni ---

#[test]
fn a_decision_is_superseded_only_by_one_in_force() {
    let project = applied(
        &Project::default(),
        json!([
            {"op": "add_decision", "id": "d1", "title": "REST", "decision": "a"},
            {"op": "add_decision", "id": "d2", "title": "GraphQL", "decision": "b"},
            {"op": "add_decision", "id": "d3", "title": "gRPC", "decision": "c"},
            {"op": "supersede_decision", "id": "d1", "by": "d2"}
        ]),
    );
    assert_eq!(project.decisions[0].superseded_by.as_deref(), Some("d2"));
    let last = project.history.last().unwrap();
    assert_eq!((last.kind, last.text.as_str()), (ProjectEventKind::DecisionSuperseded, "REST"));
    let cases = [
        (json!({"op": "supersede_decision", "id": "d1", "by": "d3"}), ErrorCode::ProjectDecisionSuperseded),
        (json!({"op": "supersede_decision", "id": "d3", "by": "d1"}), ErrorCode::ProjectDecisionSuperseded),
        (json!({"op": "supersede_decision", "id": "d3", "by": "d3"}), ErrorCode::ProjectDecisionSelf),
    ];
    for (op, code) in cases {
        assert_eq!(error(&project, json!([op])).code(), code, "{op}");
    }
}

#[test]
fn a_decision_needs_its_text() {
    let e = error(&Project::default(), json!([{"op": "add_decision", "id": "d1", "title": "a", "decision": " "}]));
    assert_eq!(e.message_en(), "operations[0]: decision is missing");
}

// --- limiti e tutto-o-niente ---

#[test]
fn empty_patches_and_operation_lists_are_rejected() {
    assert_eq!(error(&frozen(), json!([])).code(), ErrorCode::ProjectOpsEmpty);
    let too_many: Vec<Value> =
        (0..=OPS_MAX).map(|i| json!({"op": "create_goal", "id": format!("g{i}x"), "title": "a"})).collect();
    let e = error(&Project::default(), Value::Array(too_many));
    assert_eq!(e.message_en(), format!("too many operations in one proposal (max {OPS_MAX})"));
    for op in
        [json!({"op": "update_milestone", "id": "m1", "set": {}}), json!({"op": "update_goal", "id": "g1", "set": {}})]
    {
        assert_eq!(error(&frozen(), json!([op])).code(), ErrorCode::ProjectPatchEmpty, "{op}");
    }
}

#[test]
fn the_number_of_items_is_bounded() {
    let mut project = Project::default();
    for chunk in (0..MILESTONES_MAX).collect::<Vec<_>>().chunks(OPS_MAX) {
        let batch: Vec<Value> =
            chunk.iter().map(|i| json!({"op": "create_milestone", "id": format!("m{i}"), "title": "a"})).collect();
        project = applied(&project, Value::Array(batch));
    }
    let e = error(&project, json!([{"op": "create_milestone", "id": "one-more", "title": "a"}]));
    assert_eq!(
        e.message_en(),
        format!("operations[0]: too many milestones in the project (max {MILESTONES_MAX}): remove some first")
    );
}

#[test]
fn a_failing_operation_leaves_the_project_as_it_was() {
    let project = frozen();
    let before = project.clone();
    let e = error(
        &project,
        json!([
            {"op": "create_goal", "id": "g9", "title": "a"},
            {"op": "remove_milestone", "id": "m2"},
            {"op": "create_goal", "id": "g9", "title": "again"}
        ]),
    );
    assert_eq!(e.message_en(), "operations[2]: id already in use: g9");
    assert_eq!(project, before);
}

#[test]
fn a_goal_with_linked_tasks_is_dropped_not_removed() {
    use crate::board::TaskStatus;
    use crate::project::links::tests::linked;
    let project = frozen();
    let links = TaskLinks::new([linked("t1", "g2", TaskStatus::Done)]);
    let remove = ops(json!([{"op": "remove_goal", "id": "g2"}]));
    let e = apply_ops(&project, &remove, &ProjectAuthor::Pm, &links, NOW).unwrap_err();
    assert_eq!(e.code(), ErrorCode::ProjectGoalReferenced);
    let drop = ops(json!([{"op": "update_goal", "id": "g2", "set": {"state": "dropped"}}]));
    let dropped = apply_ops(&project, &drop, &ProjectAuthor::Pm, &links, NOW).unwrap().project;
    assert_eq!(dropped.goals[1].state, GoalState::Dropped);
    let other = TaskLinks::new([linked("t1", "g1", TaskStatus::Queued)]);
    assert!(apply_ops(&project, &remove, &ProjectAuthor::Pm, &other, NOW).is_ok());
}

#[test]
fn a_single_direct_operation_has_no_index_in_its_error() {
    let op = ops(json!([{"op": "remove_goal", "id": "nope"}])).remove(0);
    let e = apply_one(&Project::default(), &op, &ProjectAuthor::User, &TaskLinks::default(), NOW).unwrap_err();
    assert_eq!(e.message_it(), "obiettivo non trovato: nope");
}
