export type DeckId = "left" | "right";
export type PlaybackStatus = "playing" | "paused" | "stopped" | "fading" | "missing";
export interface Track { id: string; name: string; path: string; durationMs: number; missing?: boolean; }
export interface Deck { id: DeckId; tracks: Track[]; currentId: string | null; status: PlaybackStatus; positionMs: number; volume: number; muted: boolean; looping: boolean; }
export interface SoundEffect { id: string; name: string; path: string; durationMs: number; volume: number; color: string; icon?: string; missing?: boolean; }
export function reorder<T>(items: T[], from: number, to: number): T[] { if (from < 0 || to < 0 || from >= items.length || to >= items.length) return items; const next = [...items]; const [item] = next.splice(from, 1); next.splice(to, 0, item); return next; }
/** The queue keeps its order. This returns the playable track after `fromId`, going back to the top after the last one. */
export function nextTrack(tracks: Track[], fromId: string | null): Track | null {
  const start = tracks.findIndex(track => track.id === fromId);
  for (let step = 1; step <= tracks.length; step += 1) {
    const track = tracks[(start + step) % tracks.length];
    if (track.id !== fromId && !track.missing) return track;
  }
  return null;
}
export type SilentReason = "muted" | "level" | "blend";
/** Same curve as `crossfade_gain` in the audio engine. `crossfade` runs from 0 (deck A) to 100 (deck B). */
export function blendGain(id: DeckId, crossfade: number): number {
  return Math.min(1, (id === "left" ? 100 - crossfade : crossfade) / 50);
}
/** Why a playing deck cannot be heard, or null when it can. */
export function silentReason(deck: Deck, crossfade: number): SilentReason | null {
  if (deck.status !== "playing") return null;
  if (deck.muted) return "muted";
  if (deck.volume <= 0.02) return "level";
  return blendGain(deck.id, crossfade) <= 0.1 ? "blend" : null;
}
export function isDuplicatePath(tracks: Track[], path: string): boolean { const normalized = path.replaceAll("/", "\\").toLocaleLowerCase(); return tracks.some(track => track.path.replaceAll("/", "\\").toLocaleLowerCase() === normalized); }
