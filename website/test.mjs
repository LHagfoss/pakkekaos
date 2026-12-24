import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

const module = new WebAssembly.Module(readFileSync(new URL("./public/game.wasm", import.meta.url)));
function room() {
  const engine = new WebAssembly.Instance(module).exports;
  const decoder = new WebAssembly.Instance(module).exports;
  const read = (e, n) =>
    JSON.parse(new TextDecoder().decode(new Uint8Array(e.memory.buffer, e.output_ptr(), n)));
  const maps = read(engine, engine.init(1234));
  function snapshot() {
    engine.tick(0);
    const n = engine.snapshot_len();
    const ptr = decoder.input_ptr();
    new Uint8Array(decoder.memory.buffer, ptr, n).set(
      new Uint8Array(engine.memory.buffer, engine.output_ptr(), n),
    );
    return read(decoder, decoder.decode(n)).State;
  }
  function join(name) {
    const data = new TextEncoder().encode(name),
      ptr = engine.input_ptr();
    new Uint8Array(engine.memory.buffer, ptr, data.length).set(data);
    return engine.join(data.length);
  }
  return { engine, maps, join, snapshot };
}
test("Player slots, normalized names, joystick, dash and rejoin", () => {
  const { engine: e, join, snapshot } = room();
  assert.equal(join("Snø"), 0);
  assert.ok(join("snø") < 0);
  assert.ok(join("!@") < 0);
  for (let i = 1; i < 12; i++) assert.equal(join("N" + i), i);
  assert.ok(join("Extra") < 0);
  e.start();
  for (let i = 0; i < 152; i++) e.tick(1 / 30);
  let p = snapshot().players[0];
  e.turn(0, -1, 0);
  e.dash(0);
  e.tick(1 / 30);
  const q = snapshot().players[0];
  assert.ok(p.x > q.x && q.dash > 0);
  e.leave(0);
  assert.equal(join("Snø"), 0);
  assert.equal(snapshot().players.length, 12);
});
test("12 players finish five maps at full chaos, choose upgrades and replay", () => {
  const { engine: e, join, maps, snapshot } = room(),
    seen = new Set();
  join("Test");
  for (let i = 0; i < 11; i++) e.bot();
  e.adjust(2, true);
  e.adjust(2, true);
  e.adjust(1, false);
  e.adjust(1, false);
  e.start();
  for (let i = 1; i <= 5; i++) {
    const g = snapshot();
    assert.equal(g.phase, "Countdown");
    seen.add(maps[g.level].name);
    assert.equal(g.players.length, 12);
    assert.equal(g.rules.kaos, 3);
    for (let j = 0; j < 1960; j++) e.tick(1 / 30);
    const end = snapshot();
    assert.equal(end.phase, "RoundEnd");
    if (i < 5) {
      assert.equal(end.players[0].offer.length, 3);
      e.pick(0, 1);
      assert.equal(snapshot().players[0].upgrades.length, i);
    }
    e.start();
  }
  assert.equal(seen.size, 5);
  assert.equal(snapshot().phase, "Podium");
  e.start();
  assert.equal(snapshot().phase, "Lobby");
});
