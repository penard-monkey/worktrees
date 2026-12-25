// Two agents live in one place (builds before one agent per place allowed it).
// The place shows one of them; this line says who else is there, shows it, and
// is where the person chooses which one to keep. Nothing closes one by itself.
import { useEffect, useState } from "react";
import { HARNESS_LABEL, type Harness } from "./harness";

export function OtherAgents({ place, shown, live, waits, onShow, onKeep }: {
  /** Which place this is: the line stays mounted as the selection moves. */
  place: string;
  shown: Harness;
  live: readonly Harness[];
  /** This agent waits on an answer of the person's. */
  waits: (h: Harness) => boolean;
  onShow: (h: Harness) => void;
  /** Keep `shown` and close `others`, the ones named here. Absent where it
   *  cannot be asked. */
  onKeep?: (h: Harness, others: readonly Harness[]) => void;
}) {
  const others = live.filter((h) => h !== shown);
  const who = others.join();
  // The second click closes exactly the agents the first one named, in the
  // place it named them in.
  const [armed, setArmed] = useState<string | null>(null);
  const key = `${place}|${shown}>${who}`;
  useEffect(() => setArmed(null), [key]);
  useEffect(() => {
    if (armed === null) return;
    const t = setTimeout(() => setArmed(null), 4000);
    return () => clearTimeout(t);
  }, [armed]);
  if (!others.length) return null;
  const names = (hs: readonly Harness[]) => hs.map((h) => HARNESS_LABEL[h]).join(" and ");
  const waiting = others.filter(waits);
  const line = waiting.length
    ? `${names(waiting)} ${waiting.length > 1 ? "are" : "is"} also waiting for you.`
    : `${names(others)} ${others.length > 1 ? "are" : "is"} also running here.`;
  return (
    <div className={"other-agents" + (waiting.length ? " waiting" : "")} role="status" data-testid="other-agents">
      <span>{line}</span>
      {others.map((h) => (
        <button key={h} type="button" className="ctrl sm" data-testid={`show-agent-${h}`} data-track="place.agent.show" onClick={() => onShow(h)}>Show {HARNESS_LABEL[h]}</button>
      ))}
      {onKeep && (armed === key
        ? <button type="button" className="ctrl sm danger" data-testid="keep-agent" data-track="place.agent.keep"
            onClick={() => { setArmed(null); onKeep(shown, others); }}>Close {names(others)}?</button>
        : <button type="button" className="ctrl sm" data-testid="keep-agent" data-track="place.agent.keep"
            title={`Closes ${names(others)}. The worktree and its files stay.`} onClick={() => setArmed(key)}>Keep only {HARNESS_LABEL[shown]}</button>)}
    </div>
  );
}
