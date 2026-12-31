import assert from "node:assert/strict";
import test from "node:test";
import { nextTrack, reorder, silentReason } from "./index.ts";
import type { Deck, Track } from "./index.ts";

const make = (names: string): Track[] => [...names].map(name => ({ id: name.toLowerCase(), name, path: `/${name}.mp3`, durationMs: 1000, missing: name === name.toLowerCase() }));

test("playback moves down the queue and the queue keeps its order", () => {
  const tracks = make("ABC");
  const played: string[] = [];
  let current: string | null = "a";
  for (let turn = 0; turn < 4; turn += 1) { current = nextTrack(tracks, current)?.id ?? null; played.push(current!); }
  assert.deepEqual(played, ["b", "c", "a", "b"]);
  assert.equal(tracks.map(track => track.name).join(""), "ABC");
});
test("missing files are skipped", () => assert.equal(nextTrack(make("AbC"), "a")?.id, "c"));
test("no other playable track means no next track", () => {
  assert.equal(nextTrack(make("A"), "a"), null);
  assert.equal(nextTrack(make("Ab"), "a"), null);
  assert.equal(nextTrack([], null), null);
});
test("dragging moves only the chosen track", () => assert.equal(reorder(make("ABCD"), 0, 2).map(track => track.name).join(""), "BCAD"));
test("a playing deck says why it is silent", () => {
  const deck: Deck = { id: "right", tracks: [], currentId: "a", status: "playing", positionMs: 0, volume: 0.72, muted: false, looping: false };
  assert.deepEqual([0, 5, 6, 50, 100].map(blend => silentReason(deck, blend)), ["blend", "blend", null, null, null]);
  assert.deepEqual([0, 50, 100].map(blend => silentReason({ ...deck, id: "left" }, blend)), [null, null, "blend"]);
  assert.equal(silentReason({ ...deck, muted: true }, 50), "muted");
  assert.equal(silentReason({ ...deck, volume: 0 }, 50), "level");
  assert.equal(silentReason({ ...deck, status: "stopped", muted: true }, 0), null);
});
