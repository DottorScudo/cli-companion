import { describe, it } from "node:test";
import assert from "node:assert/strict";
import { createSerialQueue } from "../src/lib/serialQueue.ts";

/** Una promessa che si risolve (o rifiuta) quando lo dice il test. */
function gate() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("serialQueue", () => {
  it("la stessa chiave: il secondo compito parte solo quando il primo è finito", async () => {
    const queue = createSerialQueue();
    const log = [];
    const first = gate();
    const a = queue.run("ws", async () => {
      log.push("a:start");
      await first.promise;
      log.push("a:end");
      return 1;
    });
    const b = queue.run("ws", async () => {
      log.push("b:start");
      return 2;
    });
    await Promise.resolve();
    assert.deepEqual(log, ["a:start"]);
    first.resolve();
    assert.deepEqual([await a, await b], [1, 2]);
    assert.deepEqual(log, ["a:start", "a:end", "b:start"]);
  });

  it("il compito legge lo stato lasciato dai precedenti, non quello di quando è stato accodato", async () => {
    const queue = createSerialQueue();
    let count = 0;
    const plusOne = () =>
      queue.run("board", async () => {
        const current = count;
        await Promise.resolve();
        count = current + 1;
      });
    await Promise.all([plusOne(), plusOne(), plusOne()]);
    assert.equal(count, 3);
  });

  it("chiavi diverse non si aspettano", async () => {
    const queue = createSerialQueue();
    const slow = gate();
    const log = [];
    const a = queue.run("uno", async () => {
      await slow.promise;
      log.push("uno");
    });
    await queue.run("due", async () => {
      log.push("due");
    });
    assert.deepEqual(log, ["due"]);
    slow.resolve();
    await a;
    assert.deepEqual(log, ["due", "uno"]);
  });

  it("un compito fallito rifiuta solo il suo risultato e non blocca i successivi", async () => {
    const queue = createSerialQueue();
    const failing = queue.run("ws", async () => {
      throw new Error("no");
    });
    const next = queue.run("ws", async () => "ok");
    await assert.rejects(failing, /no/);
    assert.equal(await next, "ok");
  });

  it("un compito che lancia in modo sincrono è un rifiuto, non un'eccezione", async () => {
    const queue = createSerialQueue();
    const failing = queue.run("ws", () => {
      throw new Error("subito");
    });
    await assert.rejects(failing, /subito/);
    assert.equal(await queue.run("ws", async () => "dopo"), "dopo");
  });
});
