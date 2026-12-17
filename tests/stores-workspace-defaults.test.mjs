import { describe, it } from "node:test";
import assert from "node:assert/strict";
import {
  INITIAL_WORKSPACE_DEFAULTS,
  createWorkspaceDefaultsStore,
  defaultsFailed,
  defaultsLoaded,
} from "../src/stores/workspaceDefaults.ts";

const FACTORY = {
  worker_permission: "accept-edits",
  delivery: { mode: "commit", parallel: false, merge_method: "squash" },
};
const CHANGED = {
  worker_permission: "bypass",
  delivery: { mode: "push", parallel: false, merge_method: "squash" },
};

describe("predefiniti dei nuovi workspace", () => {
  it("prima della lettura non ci sono valori né errori", () => {
    assert.deepEqual(INITIAL_WORKSPACE_DEFAULTS, { defaults: null, loadError: null });
  });

  it("i valori letti sostituiscono quelli noti e tolgono l'errore", () => {
    const failed = defaultsFailed(INITIAL_WORKSPACE_DEFAULTS, "disco");
    const loaded = defaultsLoaded(failed, FACTORY);
    assert.deepEqual(loaded, { defaults: FACTORY, loadError: null });
    assert.equal(defaultsLoaded(loaded, CHANGED).defaults, CHANGED);
    assert.equal(defaultsLoaded(loaded, FACTORY), loaded);
  });

  it("una lettura fallita tiene i valori già noti", () => {
    const loaded = defaultsLoaded(INITIAL_WORKSPACE_DEFAULTS, CHANGED);
    const failed = defaultsFailed(loaded, "disco");
    assert.deepEqual(failed, { defaults: CHANGED, loadError: "disco" });
    assert.equal(defaultsFailed(failed, "disco"), failed);
  });

  it("l'archivio notifica solo i cambi", () => {
    const store = createWorkspaceDefaultsStore();
    let notified = 0;
    store.subscribe(() => notified++);
    store.loaded(FACTORY);
    store.loaded(FACTORY);
    store.failed("disco");
    assert.equal(notified, 2);
    assert.deepEqual(store.getState(), { defaults: FACTORY, loadError: "disco" });
  });
});
