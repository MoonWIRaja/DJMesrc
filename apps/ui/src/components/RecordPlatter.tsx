import type { DeckId } from "@djmesrc/domain";

type Props = { deckId: DeckId; spinning: boolean; cued: boolean; progress: number };

// Tonearm angles measured from the pivot in turntable-base.svg: parked, first groove, last groove.
const parkedAngle = 6;
const firstGrooveAngle = 27.4;
const lastGrooveAngle = 46.5;

export function RecordPlatter({ deckId, spinning, cued, progress }: Props) {
  const angle = cued ? firstGrooveAngle + (lastGrooveAngle - firstGrooveAngle) * Math.max(0, Math.min(1, progress)) : parkedAngle;
  return (
    <div className="turntable" aria-hidden="true">
      <img className="turntable-base" src="/assets/turntable-base.svg" alt="" draggable={false} />
      <div className={`record-vinyl ${spinning ? "record-active" : ""}`} data-spinning={spinning}>
        <img src="/assets/vinyl-grooves.svg" alt="" draggable={false} />
        <span className="record-label"><strong>{deckId === "left" ? "A" : "B"}</strong></span>
        <span className="record-spindle" />
      </div>
      <img className="tonearm" src="/assets/tonearm.svg" alt="" draggable={false} style={{ transform: `rotate(${angle.toFixed(2)}deg)` }} />
    </div>
  );
}
