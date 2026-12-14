import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  INITIAL_PROJECTS,
  clearProjectError,
  createProjectsStore,
  setProjectError,
  storeProject,
} from "../src/stores/project.ts";

const view = (workspace_id, updated_at, extra = {}) => ({
  workspace_id,
  enabled: true,
  milestones: [],
  goals: [],
  backlog: [],
  decisions: [],
  proposals: [],
  history: [],
  updated_at,
  ...extra,
});

describe("project store", () => {
  it("memorizza il progetto per workspace", () => {
    const a = view("w1", 5);
    const s = storeProject(INITIAL_PROJECTS, a);
    assert.equal(s.views.w1, a);
    assert.equal(storeProject(s, view("w2", 1)).views.w1, a);
  });

  it("un progetto piu' vecchio non sostituisce quello noto", () => {
    const newer = view("w1", 9);
    const s = storeProject(INITIAL_PROJECTS, newer);
    assert.equal(storeProject(s, view("w1", 3)), s);
  });

  it("uno piu' recente lo sostituisce", () => {
    const s = storeProject(INITIAL_PROJECTS, view("w1", 3));
    const newer = view("w1", 4);
    assert.equal(storeProject(s, newer).views.w1, newer);
  });

  it("lo stesso istante e lo stesso interruttore non notificano; un interruttore diverso si', anche a parita' di istante", () => {
    const s = storeProject(INITIAL_PROJECTS, view("w1", 3));
    assert.equal(storeProject(s, view("w1", 3)), s);
    const off = view("w1", 3, { enabled: false });
    assert.equal(storeProject(s, off).views.w1, off);
  });

  it("errori: impostazione e rimozione, idempotenti", () => {
    const s = setProjectError(INITIAL_PROJECTS, "w1", "boom");
    assert.equal(s.errors.w1, "boom");
    assert.equal(setProjectError(s, "w1", "boom"), s);
    assert.equal(clearProjectError(s, "w1").errors.w1, undefined);
    assert.equal(clearProjectError(INITIAL_PROJECTS, "w1"), INITIAL_PROJECTS);
  });

  it("l'archivio notifica solo quando lo stato cambia davvero", () => {
    const store = createProjectsStore();
    let calls = 0;
    store.subscribe(() => (calls += 1));
    store.store(view("w1", 5));
    store.store(view("w1", 2));
    store.store(view("w1", 5));
    assert.equal(calls, 1);
    store.setError("w1", "x");
    store.clearError("w1");
    assert.equal(calls, 3);
    assert.equal(store.getState().errors.w1, undefined);
  });
});
