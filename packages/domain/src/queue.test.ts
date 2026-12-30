import assert from "node:assert/strict";
import test from "node:test";
import { nextTrack, reorder } from "./index.ts";
import type { Track } from "./index.ts";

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
