// The Plan tab — what this place is FOR, how far along it is, and whether
// anyone is working on it right now.
//
// Fed by files the place's claude session already writes under the
// planning-with-files skill (`task_plan.md`, `.planning/brief.md`). The app
// never writes any of them — same owner rule as `ui-state.json` and
// `~/.claude.json` (CLAUDE.md). Every rule about WHICH file and WHAT it says
// lives in `worktrees_core::plan` and arrives as a `PlanSummary`; this file only
// renders it, so there is no mirror here for a `*-check.mjs` to guard.
//
// The header is a SUMMARY, not a second markdown renderer: a handful of fields
// the core extractor pulled out of a file whose format varies wildly between
// sessions (the survey in the contract: 2 of 15 used the template's phases). The
// body below it is the file itself, rendered by the same `Markdown` component
// the Files tab uses, so the summary can be wrong without hiding anything.
//
// Every string in the payload is session-written free text. It is rendered as
// text nodes only; `Markdown` already renders raw HTML as inert text.
import { useCallback, useEffect, useId, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { useScrollKeep } from "./scrollkeep";
import { invoke } from "./ipc";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Markdown } from "./markdown";
import { useDocPathLinks } from "./useDocPathLinks";
import { HARNESS_LABEL, type Harness } from "./harness";

export type PlanPhaseStatus = "pending" | "in_progress" | "complete" | "blocked" | "unknown";
export type PlanPhase = { name: string; status: PlanPhaseStatus; done: number; total: number };

/** `worktrees_core::plan::PlanSummary`, field for field. */
export type PlanSummary = {
  source: "plan" | "brief" | "none";
  /** A closed union in core too (`plan::Resolved`). `pending`,
   *  `invalid_pointer` and `show_path` arrive only from a project that opted
   *  into owned planning (`level` show/full). */
  how_resolved: "active_plan" | "newest" | "root" | "pending" | "invalid_pointer" | "show_path" | null;
  plan_path: string | null;
  plan_rel: string | null;
  mtime_ms: number;
  title: string | null;
  goal: string | null;
  current: string | null;
  checks_done: number;
  checks_total: number;
  phases: PlanPhase[];
  errors: number;
  files: { task_plan: boolean; findings: boolean; progress: boolean };
  brief_path: string | null;
  brief_title: string | null;
  brief_lead: string | null;
  markdown: string | null;
  truncated: boolean;
  /** The project's effective planning level when this was resolved. */
  level: "off" | "show" | "full";
  /** Full: the topic a VALID `.active_plan` names (an invalid one never arrives). */
  topic: string | null;
  /** Show only: `main` = the plan is MAIN's copy, never this place's own. */
  plan_scope: "place" | "main" | null;
  /** Show only, on failure: why nothing is shown. */
  reason: string | null;
  /** Full, a lane only: (main)'s plan beside this place's own, read from
   *  MAIN's working tree. `rel` null = no project plan yet. Never this
   *  place's plan, and labelled as main's wherever it is shown. Optional: an
   *  older core sends none. */
  project?: { rel: string | null; goal: string | null; current: string | null; mtime_ms: number } | null;
};

/** The project line a lane's tab shows above its own plan: (main)'s goal and
 *  current phase, labelled as main's (owned-planning §2.5.2), or null when
 *  the summary carries no project (off, show, or (main) itself). */
export function projectLine(p: Pick<PlanSummary, "project">): string | null {
  const pr = p.project;
  if (!pr) return null;
  if (!pr.rel) return "project: no project plan yet ((main)'s)";
  const what = pr.goal ?? pr.rel;
  return `project ((main)'s plan): ${what}${pr.current ? ` · ${pr.current}` : ""}`;
}

/** One line saying how the plan resolved — only for a project that opted in
 *  (show / full). Off renders exactly as before, so this is null there. Every
 *  `how_resolved` value has its own words; a value this does not know would be
 *  a core change this file missed, and says so rather than guessing. */
export function resolutionLine(p: Pick<PlanSummary, "level" | "how_resolved" | "topic" | "plan_rel" | "plan_scope" | "reason">): string | null {
  if (p.level === "off") return null;
  switch (p.how_resolved) {
    case "active_plan": return `active plan: ${p.topic ?? "?"}`;
    case "root": return p.topic
      ? `root task_plan.md (the legacy location) — the active plan, ${p.topic}, is not written yet`
      : "root task_plan.md (the legacy location)";
    case "pending": return `no plan yet — the session writes it in .planning/${p.topic ?? "?"}/`;
    case "invalid_pointer": return p.plan_rel
      ? ".planning/.active_plan is not usable — fix or remove it · showing the root plan"
      : ".planning/.active_plan is not usable — fix or remove it";
    case "show_path":
      if (!p.plan_rel) return `your plan path: ${p.reason ?? "unreadable"}`;
      return p.plan_scope === "main" ? `main's copy of ${p.plan_rel}` : `your plan at ${p.plan_rel}`;
    case "newest": return "newest plan folder (a guess)";
    case null: return "no active plan";
    default: return `resolved: ${String(p.how_resolved)}`;
  }
}

/** The slice of App's `Place` the empty state renders — structural, like
 *  `DocsPlace`, so App passes its `Place` as is. Every fact here is already
 *  on the `ls` snapshot; nothing is re-derived. */
export type PlanPlace = {
  branch: string | null;
  /** Commits ahead of / behind the project's BASE ref (`project.rs`), not the
   *  upstream. */
  ahead: number | null;
  behind: number | null;
  dirty: boolean | null;
  dirty_files?: number | null;
  last_commit_subject?: string | null;
  last_commit_epoch?: number | null;
  tmux_session: { name: string; up: boolean };
  declared: { note?: string; last_worked_epoch?: number } | null;
};

export type PlanPaneProps = {
  /** The place directory — what `place_plan` resolves the plan under. */
  root: string;
  repo: string;
  /** The place's slug — the title of last resort. */
  slug: string;
  /** Bumped by `places:changed` and by the header's ↻ (DocsPane's `placesToken`). */
  reloadToken: number;
  /** `useWindowAwake`. A `focus` re-read only happens while the window is visible. */
  pageVisible: boolean;
  /** The place itself, for the empty state's "what this place already
   *  knows" rows and for the session "Generate plan" pastes into. */
  place: PlanPlace;
  /** `cliSkew(planning_status)`: the plan hook's CLI and this app on
   *  different releases. Shown only at full, where the hook exists. */
  cliSkew?: string | null;
  agentSession: string | null;
  agentProvider: Harness;
  /** When Claude last finished work here, epoch SECONDS (`workedAt`: the
   *  declared stamp merged with the live `sessions:done` overlay, which a
   *  snapshot alone does not carry). */
  workedEpoch?: number;
  /** The place's live claude state (`activityOf`). */
  activity: "busy" | "waiting" | "";
  /** The unsent prompt at claude's prompt, if any (`draftPaths`). */
  draft?: string;
  /** The Files tab's markdown reading size (`files_md_zoom`, a PERCENTAGE,
   *  100 = normal), so the plan reads at the size this place's docs do. */
  mdZoom?: number;
  /** Open a file in the Files tab's renderer. */
  onOpen: (path: string, at?: { line?: number; col?: number }) => void;
  /** Tells the dock header which file its "open" button opens (null: none). */
  onPlanPath?: (path: string | null) => void;
  onError: (e: unknown) => void;
};

/** Compact age from epoch MILLISECONDS, short enough for the status band
 *  ("7m", "3h", "2d"); the band's `title` carries the full timestamp. */
function shortAge(ms: number): string {
  if (!ms) return "";
  const s = Math.floor((Date.now() - ms) / 1000);
  if (s < 60) return "now";
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}

const GLYPH: Record<PlanPhaseStatus, string> = {
  pending: "○", in_progress: "◐", complete: "●", blocked: "✕", unknown: "·",
};
const STATUS_WORD: Record<PlanPhaseStatus, string> = {
  pending: "pending", in_progress: "in progress", complete: "complete", blocked: "blocked", unknown: "status unknown",
};

/** `href` from a rendered plan, against the plan's own directory. */
function resolveFrom(dir: string, href: string): string {
  if (href.startsWith("/")) return href;
  const out: string[] = [];
  for (const p of `${dir}/${href}`.split("/")) {
    if (p === "." || p === "") continue;
    if (p === "..") out.pop();
    else out.push(p);
  }
  return "/" + out.join("/");
}

/** The plan text without its HTML comments, for DISPLAY only.
 *
 *  The skill's template is mostly `<!-- WHAT: … WHY: … -->` guidance, and the
 *  dock's `Markdown` shows raw HTML as literal inert text (by design — see
 *  markdown.tsx), so a fresh template would render as a column of code blocks
 *  around the few lines the session actually wrote. Core's extractor makes the
 *  same pre-pass. Fenced blocks are left byte-for-byte alone, since a comment
 *  inside a fence is code, not guidance. The Files tab (the header's "open")
 *  still shows the file exactly as written. */
export function withoutComments(md: string): string {
  const parts = md.split(/(^(?:```|~~~)[^\n]*\n[\s\S]*?^(?:```|~~~)[ \t]*$)/m);
  // A comment that owns its lines takes its newline with it; one that shares a
  // line with text must not, or it would glue that line to the next.
  const strip = (p: string) => p.replace(/^[ \t]*<!--[\s\S]*?-->[ \t]*\n/gm, "").replace(/<!--[\s\S]*?-->/g, "");
  return parts.map((p, i) => (i % 2 ? p : strip(p))).join("");
}

/** A row of short facts separated by `·`, rendered as TEXT between siblings.
 *
 *  Not `::before` on the items: an item that ellipsises takes its own
 *  pseudo-element with it, and a squeezed span left a bare "· " with nothing
 *  after it (the first cut's meta line). Here each item owns its LEADING
 *  separator as a real sibling of its text, and the row sits one separator
 *  width to the left inside an `overflow: hidden` box, so whichever item
 *  starts a line — the first, or one the row wrapped — has its separator
 *  clipped. A wrap can therefore never leave a separator dangling at either
 *  end of a line. `grow` marks the one item allowed to take (and give back)
 *  the slack; its text ellipsises, its separator does not. */
function SepRow({ className, items }: { className: string; items: { key: string; node: ReactNode; grow?: boolean }[] }) {
  if (items.length === 0) return null;
  return (
    <div className={"plan-seprow " + className}>
      <div className="plan-seprow-in">
        {items.map((it) => (
          <span key={it.key} className={"plan-bi" + (it.grow ? " grow" : "")}>
            <span className="plan-sep" aria-hidden>·</span>
            {it.node}
          </span>
        ))}
      </div>
    </div>
  );
}

/** The phase list. Module scope: a component declared inside `PlanPane` would
 *  be a new identity per render and remount (CLAUDE.md). */
function PhaseRows({ phases, id }: { phases: PlanPhase[]; id?: string }) {
  return (
    <ol className="plan-phases" id={id}>
      {phases.map((ph, i) => (
        <li key={i} className={"plan-phase " + ph.status} title={`${ph.name} — ${STATUS_WORD[ph.status]}`}>
          {/* Hue lives in the glyph only; the words take a text token
              (CLAUDE.md: an accent token is a fill, not text). */}
          <span className="plan-glyph" aria-hidden>{GLYPH[ph.status]}</span>
          <span className="plan-phase-name">{ph.name}</span>
          {/* Blocked is the one state a reader must not miss, and its glyph's
              hue is the weakest channel there is (2.5:1 in nord), so it also
              says so in words. The other states stay a glyph + a screen-reader
              word: a column of "complete" would be noise. */}
          {ph.status === "blocked"
            ? <span className="plan-phase-word">blocked</span>
            : <span className="plan-sr">{STATUS_WORD[ph.status]}</span>}
          {ph.total > 0 && <span className="plan-phase-n">{ph.done}/{ph.total}</span>}
        </li>
      ))}
    </ol>
  );
}

/** The phase the collapsed line names: the one in progress, else the first
 *  that is not done (blocked or next up), else the last. */
function currentPhase(phases: PlanPhase[]): number {
  const ip = phases.findIndex((p) => p.status === "in_progress");
  if (ip >= 0) return ip;
  const open = phases.findIndex((p) => p.status !== "complete");
  return open >= 0 ? open : phases.length - 1;
}

/** "Phase 3: Frontend pane" → "Frontend pane", since the line already says
 *  "Phase 3 of 5". A name that does not follow the template is kept whole. */
function bareName(name: string): string {
  return name.replace(/^phase\s+\d+\s*[:.\u2014\u2013-]\s*/i, "") || name;
}

/** Phases, collapsed by default to ONE line naming the current phase, its
 *  position and its status as a word; the disclosure expands the full list.
 *  Local state and no persistence: `PlanPane` is keyed on the place, so a
 *  switch collapses it again, which is the point — the list is a look-up, the
 *  line is the answer. */
function PhaseSummary({ phases }: { phases: PlanPhase[] }) {
  const [open, setOpen] = useState(false);
  const listId = useId();
  const i = currentPhase(phases);
  const ph = phases[i];
  return (
    <div className="plan-phase-box">
      <button
        type="button"
        className={"plan-phase-toggle " + ph.status}
        data-track="dock.plan.phases"
        aria-expanded={open}
        aria-controls={listId}
        title={open ? "Hide the phase list" : "Show every phase"}
        onClick={() => setOpen((o) => !o)}
      >
        <span className="plan-chev" aria-hidden>{open ? "▾" : "▸"}</span>
        <span className="plan-glyph" aria-hidden>{GLYPH[ph.status]}</span>
        <span className="plan-phase-pos">Phase {i + 1} of {phases.length}</span>
        <span className="plan-sep" aria-hidden>·</span>
        <span className="plan-phase-cur" title={ph.name}>{bareName(ph.name)}</span>
        <span className="plan-sep" aria-hidden>·</span>
        <span className="plan-phase-status">{STATUS_WORD[ph.status]}</span>
      </button>
      {open && <PhaseRows phases={phases} id={listId} />}
    </div>
  );
}

/** ahead/behind the base as words; null when git did not say (no base ref). */
function againstBase(p: PlanPlace): string | null {
  if (typeof p.ahead !== "number" || typeof p.behind !== "number") return null;
  if (p.ahead === 0 && p.behind === 0) return "even with the base";
  const parts = [p.ahead > 0 && `${p.ahead} ahead`, p.behind > 0 && `${p.behind} behind`].filter(Boolean);
  return `${parts.join(", ")} of the base`;
}

/** "3 dirty files" / "clean"; null when the snapshot does not know. */
function dirtyWords(p: PlanPlace): string | null {
  if (p.dirty == null) return null;
  if (!p.dirty) return "clean";
  const n = p.dirty_files ?? 0;
  return n === 1 ? "1 dirty file" : n > 0 ? `${n} dirty files` : "dirty";
}

/** What the place already knows, for a place with no plan and no brief — so
 *  the tab is never a blank card. Every row is a fact off the `ls` snapshot or
 *  the live session probe; nothing here is read from a file. Module scope
 *  (CLAUDE.md: a component declared inside another remounts every render). */
function KnownRows({ place, workedEpoch, actItem, draftRow }: {
  place: PlanPlace;
  workedEpoch: number;
  actItem: { key: string; node: ReactNode }[];
  draftRow: ReactNode;
}) {
  const dirty = dirtyWords(place);
  const base = againstBase(place);
  const subject = place.last_commit_subject ?? "";
  const commitAge = shortAge((place.last_commit_epoch ?? 0) * 1000);
  const worked = shortAge(workedEpoch * 1000);
  const note = place.declared?.note?.trim() ?? "";
  const live: { key: string; node: ReactNode }[] = [...actItem];
  if (worked) live.push({
    // Not `grow`: beside a live chip at the 240px floor it wraps whole to a
    // line of its own rather than ellipsising to "Claude finished…".
    key: "worked",
    node: (
      <span className="plan-age" title={`Claude finished ${new Date(workedEpoch * 1000).toLocaleString()}`}>
        {worked === "now" ? "Claude finished just now" : `Claude finished ${worked} ago`}
      </span>
    ),
  });
  return (
    <div className="plan-known">
      <div className="plan-known-id">
        <span className="plan-known-branch" title={place.branch ?? "detached HEAD"}>{place.branch || "detached"}</span>
        {dirty && <span className="plan-known-dirty">{dirty}</span>}
      </div>
      {base && <div className="plan-known-line" title={base}>{base}</div>}
      {(subject || commitAge) && (
        <div className="plan-known-last" title={subject || undefined}>
          {subject && <span className="plan-known-subj">{subject}</span>}
          {commitAge && <span className="plan-age">{commitAge}</span>}
        </div>
      )}
      <SepRow className="plan-band" items={live} />
      {draftRow}
      {note && <div className="plan-known-note" title={note}>{note}</div>}
    </div>
  );
}

export function PlanPane({ root, slug, place, agentSession, agentProvider, workedEpoch, reloadToken, pageVisible, activity, draft, mdZoom, onOpen, onPlanPath, onError, cliSkew }: PlanPaneProps) {
  const [plan, setPlan] = useState<PlanSummary | null>(null);
  const [failed, setFailed] = useState(false);
  // "Generate plan": `pasted` is the one-line confirmation, cleared by the next
  // reload (a plan the session then writes arrives through that same reload).
  const [pasted, setPasted] = useState(false);
  const [pasting, setPasting] = useState(false);
  const [brief, setBrief] = useState<string | null>(null);
  const bodyRef = useRef<HTMLDivElement | null>(null);

  // A stale answer must never paint over a fresh one (DocsPane has the note).
  const seq = useRef(0);
  const load = useCallback(() => {
    const mine = ++seq.current;
    invoke<PlanSummary | null>("place_plan", { root })
      .then((r) => {
        if (seq.current !== mine) return;
        // A typed invoke can still answer `null` (the harness for an unknown
        // command, an older backend) — render as "nothing here", not a crash.
        setPlan(r ?? null);
        setFailed(!r);
      })
      .catch((e) => {
        if (seq.current !== mine) return;
        setPlan(null);
        setFailed(true);
        onError(e);
      });
  }, [root, onError]);

  useEffect(() => { setPasted(false); load(); }, [load, reloadToken]);
  // No interval: `places:changed` already bumps `reloadToken`, and coming back
  // to the window is the other moment a plan is likely to have moved. Same
  // `pageVisible` gate as every other poll in the app.
  useEffect(() => {
    if (!pageVisible) return;
    const on = () => load();
    window.addEventListener("focus", on);
    return () => window.removeEventListener("focus", on);
  }, [load, pageVisible]);

  const planPath = plan?.source === "plan" ? plan.plan_path : null;
  // A brief with no plan: the brief IS the document, so it is read in full
  // through the same `read_file` the Files tab uses.
  const briefPath = plan?.source === "brief" ? plan.brief_path : null;
  // What the dock header's "open" button opens: the plan, or — when there is
  // only a brief — the brief, since that is what the body is showing.
  const docPath = planPath ?? briefPath;
  useEffect(() => { onPlanPath?.(docPath); }, [docPath, onPlanPath]);
  useEffect(() => () => onPlanPath?.(null), [onPlanPath]);

  useEffect(() => {
    // Not cleared on a reload of the SAME brief: a blank flash on every
    // `places:changed` would read as the document disappearing.
    if (!briefPath) { setBrief(null); return; }
    let alive = true;
    invoke<{ content: string } | null>("read_file", { path: briefPath })
      .then((r) => { if (alive) setBrief(r?.content ?? null); })
      .catch((e) => { if (alive) onError(e); });
    return () => { alive = false; };
  }, [briefPath, reloadToken, onError]);

  const onLink = useCallback((href: string) => {
    if (/^[a-z][a-z0-9+.-]*:/i.test(href)) {
      // Only http(s) leaves the app — the plan is untrusted input.
      if (/^https?:/i.test(href)) openUrl(href).catch(onError);
      else onError(new Error(`refused to open ${href.split(":")[0]}: link`));
      return;
    }
    if (href.startsWith("#")) {
      const id = decodeURIComponent(href.slice(1));
      bodyRef.current?.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView({ behavior: "smooth", block: "start" });
      return;
    }
    if (!docPath) return;
    onOpen(resolveFrom(docPath.slice(0, docPath.lastIndexOf("/")), href.split("#")[0]));
  }, [docPath, onOpen, onError]);
  // Paths the plan names → links into the Files tab (mdpaths.ts). Relative to
  // the plan's own directory first: `findings.md` in a plan means its sibling.
  const { pathLinks, menu: pathMenu } = useDocPathLinks(docPath ? root : null, docPath, reloadToken, onOpen);

  // Above the early returns (hooks keep their order), and memoised: the text
  // can be 512 KiB and the pane re-renders on every activity flip.
  const raw = plan?.source === "plan" ? plan.markdown : plan?.source === "brief" ? brief : null;
  const body = useMemo(() => (raw == null ? null : withoutComments(raw)), [raw]);
  // A refresh with the same text already leaves the body alone (`body` is the
  // same string, Markdown is memoised). This adds the other two: a plan that
  // CHANGED while you read it keeps the block you were on, and flipping dock
  // tabs or places and back returns to it (scrollkeep.ts).
  useScrollKeep(bodyRef, docPath ? `${docPath}\0plan` : null, body, ".md > *");

  // Mirrors the terminal's mention drop target (App.tsx `dropTargetAt`): a
  // session that is UP is a target, and `paste_to_ai` answers honestly when no
  // Claude is in it. No second, stricter predicate of our own.
  const session = agentSession;
  const generate = useCallback(() => {
    if (!session || pasting) return;
    setPasting(true);
    invoke("plan_prompt", { session, provider: agentProvider })
      .then(() => setPasted(true))
      .catch(onError)
      .finally(() => setPasting(false));
  }, [session, agentProvider, pasting, onError]);

  const draftLine = (draft ?? "").split("\n").find((l) => l.trim()) ?? "";
  const actItem = activity ? [{
    key: "act",
    node: (
      <span className="plan-act" title={activity === "busy" ? "Claude is working" : "Claude needs input"}>
        <span className={"status-dot " + activity} aria-hidden />
        <span>{activity === "busy" ? "working" : "needs input"}</span>
      </span>
    ),
  }] : [];
  const draftRow = draftLine ? <div className="plan-draft" title={draft}>✎ {draftLine}</div> : null;
  // Before a summary exists (and when there is nothing to summarise) the band
  // carries only the live state, so a waiting session is visible either way.
  const status = actItem.length > 0 || draftRow ? (
    <>
      <SepRow className="plan-band" items={actItem} />
      {draftRow}
    </>
  ) : null;

  const resLine = plan ? resolutionLine(plan) : null;
  const projLine = plan ? projectLine(plan) : null;
  const skewLine = plan?.level === "full" ? cliSkew ?? null : null;
  const resolved = resLine || projLine || skewLine ? (
    <div className="plan-resolved" data-testid="plan-resolved">
      {projLine && <div className="plan-resolved-how" data-testid="plan-project"
        title={plan?.project?.rel ? `(main)'s ${plan.project.rel}, read from main's working tree — not this place's plan` : undefined}>{projLine}</div>}
      {resLine && <div className="plan-resolved-how" title={plan?.plan_path ?? undefined}>{resLine}</div>}
      {skewLine && <div className="plan-resolved-skew" data-testid="plan-skew">{skewLine}</div>}
    </div>
  ) : null;

  if (!plan) {
    return (
      <div className="planpane">
        {status && <div className="plan-head">{status}</div>}
        <div className="plan-note">{failed ? "could not read this place's plan" : "reading…"}</div>
      </div>
    );
  }

  if (plan.source === "none") {
    // No head band here: the live state and the draft are rows of the card,
    // beside the rest of what the place knows, rather than a strip above it.
    return (
      <div className="planpane">
        <div className="plan-empty">
          <div className="plan-empty-card">
            <div className="plan-empty-title">No plan or brief here yet</div>
            {resolved}
            <KnownRows place={place} workedEpoch={workedEpoch ?? place.declared?.last_worked_epoch ?? 0} actItem={actItem} draftRow={draftRow} />
            <div className="plan-gen">
              <button
                type="button"
                className="ctrl sm plan-gen-btn"
                data-track="dock.plan.generate"
                disabled={!session || pasting}
                title={session
                  ? `Put a fixed prompt at this place's ${HARNESS_LABEL[agentProvider]} prompt asking it to write its plan files. Nothing is sent until you press Enter there.`
                  : "start an agent session in this place first"}
                onClick={generate}
              >
                Generate plan
              </button>
              {pasted && <div className="plan-gen-note">prompt pasted into the session — press Enter there</div>}
            </div>
            <div className="plan-empty-sub">
              Reads <code>.planning/brief.md</code> and a <code>task_plan.md</code> when this place's session writes them.
            </div>
          </div>
        </div>
      </div>
    );
  }

  // Brief first: the brief is the one document the TOOL wrote, so its title and
  // lead sentence say what this place is FOR on every briefed place, whatever
  // shape the session's plan took. Core clamps both to 280 chars.
  const title = plan.brief_title || plan.title || slug;
  const lead = plan.brief_lead || plan.goal;
  // With both files, the plan's own title names the WORKSTREAM under the
  // assignment — a second, dimmer line, never above the brief.
  const sub = plan.source === "plan" && plan.brief_title && plan.title && plan.title !== plan.brief_title
    ? plan.title : null;
  const pct = plan.checks_total > 0 ? Math.round((plan.checks_done / plan.checks_total) * 100) : 0;
  const missing = plan.source === "plan"
    ? [!plan.files.findings && "findings.md", !plan.files.progress && "progress.md"].filter(Boolean) as string[]
    : [];
  const age = shortAge(plan.mtime_ms);
  const hasPhases = plan.phases.length > 0;
  // `current` usually IS the current phase's heading; when the phase line
  // below already names it, the band does not say it twice.
  const curPh = hasPhases ? plan.phases[currentPhase(plan.phases)] : null;
  const showCurrent = !!plan.current && !(curPh && curPh.name.trim() === plan.current.trim());

  const band: { key: string; node: ReactNode; grow?: boolean }[] = [...actItem];
  if (plan.checks_total > 0) band.push({
    key: "prog",
    node: (
      <span className="plan-prog">
        <span
          className="plan-bar"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={plan.checks_total}
          aria-valuenow={plan.checks_done}
          aria-label="Checklist progress"
        >
          <span className="plan-bar-fill" style={{ width: `${pct}%` } as CSSProperties} />
        </span>
        <span className="plan-count">{plan.checks_done}/{plan.checks_total}</span>
      </span>
    ),
  });
  if (age) band.push({
    key: "age",
    node: <span className="plan-age" title={`changed ${new Date(plan.mtime_ms).toLocaleString()}`}>{age}</span>,
  });
  // `current` LAST: it is the one long item, so when the band cannot hold it
  // (the 240px floor with a live state) it wraps to a line of its own at full
  // width, rather than the age orphaning onto line 2 while `current` shrinks
  // to three letters on line 1.
  if (showCurrent) band.push({ key: "cur", grow: true, node: <span className="plan-current" title={plan.current!}>{plan.current}</span> });

  const shorts: { key: string; node: ReactNode }[] = [];
  if (plan.source === "brief") shorts.push({ key: "nop", node: <span>no task_plan.md</span> });
  if (plan.errors > 0) shorts.push({ key: "err", node: <span className="plan-errs">{plan.errors} {plan.errors === 1 ? "error" : "errors"} logged</span> });
  if (missing.length > 0) shorts.push({ key: "miss", node: <span className="plan-missing">no {missing.join(" / ")}</span> });

  return (
    <div className="planpane">
      <div className="plan-head">
        <div className="plan-title" title={title}>{title}</div>
        {lead && (
          // A brief-only place shows the WHOLE lead: that sentence is the
          // entire document. With a plan under it, 6 lines at most (see CSS).
          <div className={"plan-lead" + (plan.source === "plan" ? " clamp" : "")} title={lead}>{lead}</div>
        )}
        {sub && <div className="plan-sub" title={sub}>{sub}</div>}
        <SepRow className="plan-band" items={band} />
        {draftRow}
        {hasPhases && <PhaseSummary phases={plan.phases} />}
        <div className="plan-meta">
          {plan.source === "plan" ? (
            <div className="plan-file" title={plan.plan_path ?? undefined}>{plan.plan_rel}</div>
          ) : (
            <div className="plan-file" title={plan.brief_path ?? undefined}>.planning/brief.md</div>
          )}
          <SepRow className="plan-meta-row" items={shorts} />
        </div>
        {resolved}
        {plan.truncated && (
          <div className="plan-trunc">Only the first 512 KiB of this plan is shown.</div>
        )}
      </div>
      {body != null && (
        <div ref={bodyRef} className="scroll plan-body" style={{ "--md-zoom": String((mdZoom ?? 100) / 100) } as CSSProperties}>
          <Markdown src={body} onLink={onLink} pathLinks={pathLinks} />
          {pathMenu}
        </div>
      )}
    </div>
  );
}
