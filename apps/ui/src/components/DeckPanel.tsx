import { Repeat2, VolumeX } from "lucide-react";
import { useState } from "react";
import type { MouseEvent as ReactMouseEvent } from "react";
import type { Deck, SilentReason, Track } from "@djmesrc/domain";
import type { AudioMeter } from "../lib/audio";
import { Button } from "@/components/ui/button";
import { Slider } from "@/components/ui/slider";
import { KeycapBadge } from "./KeycapBadge";
import { Playlist } from "./Playlist";
import { RecordPlatter } from "./RecordPlatter";
import { TransportControls } from "./TransportControls";
import { VolumeControl } from "./VolumeControl";

type Props = {
  deck: Deck;
  meter: AudioMeter;
  silent: SilentReason | null;
  onCenterBlend: () => void;
  bindings: Record<string, string>;
  keybindMode: boolean;
  onAdd: () => void;
  onRemove: (id: string) => void;
  onLocate: (track: Track) => void;
  onMove: (from: number, to: number) => void;
  onPlayNow: (id: string) => void;
  onTrackContextMenu: (event: ReactMouseEvent<HTMLElement>, track: Track) => void;
  onSelect: (id: string) => void;
  onControl: (action: "PLAY" | "PAUSE" | "STOP" | "RESTART") => void;
  onVolume: (volume: number) => void;
  onMuteChange: (muted: boolean) => void;
  onLoop: (enabled: boolean) => void;
  onSeek: (positionMs: number) => void;
};

const statusLabel: Record<Deck["status"], string> = { playing: "NOW PLAYING", paused: "PAUSED", stopped: "READY", fading: "FADING OUT", missing: "FILE MISSING" };
const formatTime = (ms: number) => `${Math.floor(ms / 60000)}:${String(Math.floor(ms / 1000) % 60).padStart(2, "0")}`;

export function DeckPanel({ deck, meter, silent, onCenterBlend, bindings, keybindMode, onAdd, onRemove, onLocate, onMove, onPlayNow, onTrackContextMenu, onSelect, onControl, onVolume, onMuteChange, onLoop, onSeek }: Props) {
  const [seekDraft, setSeekDraft] = useState<number | null>(null);
  const current = deck.tracks.find(track => track.id === deck.currentId);
  const positionMs = deck.status === "stopped" || deck.status === "missing" ? deck.positionMs : meter.positionMs;
  const durationMs = current?.durationMs ?? 0;
  const progress = durationMs ? Math.min(1, positionMs / durationMs) : 0;
  const active = deck.status === "playing" || deck.status === "fading";
  const silentHelp = silent && {
    blend: { text: `No sound: BLEND is all the way on ${deck.id === "left" ? "B" : "A"}`, label: "CENTER BLEND", fix: onCenterBlend },
    muted: { text: "No sound: this deck is muted", label: "UNMUTE", fix: () => onMuteChange(false) },
    level: { text: "No sound: this deck's level is at 0%", label: "RAISE LEVEL", fix: () => onVolume(0.72) },
  }[silent];
  const seekValue = Math.min(seekDraft ?? positionMs, current?.durationMs ?? 0);

  return (
    <article className={`deck-panel deck-${deck.id} ${active ? "deck-active" : ""}`} data-drop-deck={deck.id}>
      <div className="deck-upper">
        <RecordPlatter deckId={deck.id} spinning={active} cued={active || deck.status === "paused"} progress={progress} />
        <div className="deck-control-column">
          <div className="now-playing">
            <div className="now-title"><span className="eyebrow">{current ? statusLabel[deck.status] : "EMPTY DECK"}</span><h3 title={current?.name}>{current?.name ?? "Add music to begin"}</h3></div>
            <div className="timecode"><strong>{formatTime(positionMs)}</strong>{current && <span>-{formatTime(Math.max(0, durationMs - positionMs))} left</span>}</div>
          </div>
          <div className="progress-track" aria-label="Track progress">
            <Slider
              className="seek-slider"
              aria-label={`Seek ${current?.name ?? "track"}`}
              min={0}
              max={Math.max(1, current?.durationMs ?? 0)}
              step={500}
              value={seekValue}
              thumbLabel="Track position"
              disabled={!current || current.missing || deck.status === "missing"}
              onValueChange={setSeekDraft}
              onValueCommit={position => { onSeek(position); setSeekDraft(null); }}
            />
          </div>
          <TransportControls deckId={deck.id} bindings={bindings} status={deck.status} onPlay={() => onControl("PLAY")} onPause={() => onControl("PAUSE")} onStop={() => onControl("STOP")} onRestart={() => onControl("RESTART")} />
          <div className="deck-mix-controls">
            <VolumeControl deckId={deck.id} value={deck.volume} muted={deck.muted} bindings={bindings} onChange={onVolume} onMute={() => onMuteChange(!deck.muted)} />
            <Button className={deck.looping ? "loop-toggle active" : "loop-toggle"} size="sm" variant="outline" data-tutorial-steps="4" data-keybind-action={`DECK:${deck.id}:LOOP`} aria-pressed={deck.looping} onClick={() => onLoop(!deck.looping)}>
              <Repeat2 size={14} /><span>LOOP</span><KeycapBadge code={bindings[`DECK:${deck.id}:LOOP`]} />
            </Button>
          </div>
        </div>
      </div>
      <Playlist deckId={deck.id} tracks={deck.tracks} currentId={deck.currentId} looping={deck.looping} active={active} progress={progress} peak={active ? meter.peak : 0} bindings={bindings} keybindMode={keybindMode} onAdd={onAdd} onSelect={onSelect} onRemove={onRemove} onLocate={onLocate} onMove={onMove} onPlayNow={onPlayNow} onTrackContextMenu={onTrackContextMenu} />
      {silentHelp && <div className="deck-silent" role="status">
        <VolumeX size={18} aria-hidden="true" /><span>{silentHelp.text}</span>
        <Button size="sm" variant="outline" data-keybind-ignore="true" onClick={silentHelp.fix}>{silentHelp.label}</Button>
      </div>}
    </article>
  );
}
