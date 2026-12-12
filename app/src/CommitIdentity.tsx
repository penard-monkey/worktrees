// Who a new project's commits are by (the owner's rule, 2026-12-11): before a
// new repository's first commit, ASK which name and email it is attributed
// to. The engine writes the answer to THAT repository's own git config
// (`worktrees_core::commitident`) and never falls back to the global identity,
// so every path that makes a first commit asks here: New project…, the
// git-init offer for a plain folder, "Create initial commit" on an unborn
// repo, and approving a chat's or idea conversation's request for a new
// project.
//
// The choices are the identities the person already uses — each registered
// project's own, and the global one (`commit_identities`, a console row) —
// and NONE is preselected: picking one fills the two fields, which are what
// is sent. A repository that already has its own `user.email` is not asked
// at all (`local`). The engine checks the values (`commitident::checked`);
// here is only what keeps the button off until there is something to send.
import { useEffect, useState } from "react";
import { invoke } from "./ipc";
import { useEscape } from "./useEscape";

export type Ident = { name: string; email: string };
export type IdentChoice = Ident & { projects: string[]; global: boolean };
export type Identities = {
  choices: IdentChoice[];
  /** With `repo`: that repository's own identity (empty when it has none). */
  local?: { name?: string; email?: string };
};

export const EMPTY_IDENT: Ident = { name: "", email: "" };

const EMAIL_SHAPE = /^[^@\s]+@[^@\s]+$/;

/** Enough to send: a name, and an email shaped name@host. Anything else the
 *  engine refuses is said in the dialog's own error. */
export function identReady(v: Ident): boolean {
  return !!v.name.trim() && EMAIL_SHAPE.test(v.email.trim());
}

/** What the arguments of a row that makes a first commit carry. */
export function identArgs(v: Ident | null): { authorName?: string; authorEmail?: string } {
  return v ? { authorName: v.name.trim(), authorEmail: v.email.trim() } : {};
}

/** A choice in words: the identity, then where it is used. */
export function choiceLabel(c: IdentChoice): string {
  const shown = c.projects.slice(0, 3).join(", ") + (c.projects.length > 3 ? ` +${c.projects.length - 3}` : "");
  const where = [shown, c.global ? "global git config" : ""].filter(Boolean).join(", ");
  return `${c.name} <${c.email}>${where ? ` · ${where}` : ""}`;
}

/** `commit_identities`, asked once per mount (and again when `repo` or `on`
 *  changes); nothing is asked while `on` is false. `null` while asked. A
 *  refusal — a remote window, where the row is the host console's — is no
 *  choices: the person types one. */
export function useIdentities(repo?: string | null, on = true): Identities | null {
  const [ids, setIds] = useState<Identities | null>(null);
  useEffect(() => {
    setIds(null);
    if (!on) return;
    let live = true;
    invoke<Identities>("commit_identities", repo ? { repo } : {})
      .then((r) => { if (live) setIds({ choices: r?.choices ?? [], local: r?.local }); })
      .catch(() => { if (live) setIds({ choices: [] }); });
    return () => { live = false; };
  }, [repo, on]);
  return ids;
}

/** The two fields and the choices that fill them. Module scope (AGENTS.md):
 *  it owns inputs, and its hosts re-render on every poll. */
export function CommitIdentityFields({ value, onChange, ids, disabled, stacked, onEnter }: {
  value: Ident;
  onChange: (v: Ident) => void;
  ids: Identities | null;
  disabled?: boolean;
  /** One field under another (the nav's narrow init prompt). */
  stacked?: boolean;
  onEnter?: () => void;
}) {
  const choices = ids?.choices ?? [];
  // The pick is DERIVED from the fields: none until one matches exactly, and
  // editing a field after a pick shows it as typed, not as the pick.
  const picked = choices.findIndex((c) => c.name === value.name.trim() && c.email === value.email.trim());
  const emailBad = !!value.email.trim() && !EMAIL_SHAPE.test(value.email.trim());
  const key = (e: React.KeyboardEvent) => { if (e.key === "Enter") onEnter?.(); };
  const fields = (
    <>
      <input className="np-input" data-testid="ci-name" aria-label="name the commits are by" value={value.name} disabled={disabled}
        placeholder="Your Name" spellCheck={false} autoCapitalize="off" autoCorrect="off"
        onChange={(e) => onChange({ ...value, name: e.currentTarget.value })} onKeyDown={key} />
      <input className="np-input" data-testid="ci-email" aria-label="email the commits are by" value={value.email} disabled={disabled}
        placeholder="you@example.com" spellCheck={false} autoCapitalize="off" autoCorrect="off" type="email"
        onChange={(e) => onChange({ ...value, email: e.currentTarget.value })} onKeyDown={key} />
    </>
  );
  return (
    <div className="np-field ci-fields" data-testid="commit-identity">
      <span className="np-label">Commits by</span>
      {ids === null ? (
        <div className="np-hint" data-testid="ci-loading">Looking for the identities you use…</div>
      ) : choices.length > 0 && (
        <select className="np-input ci-choice" data-testid="ci-choice" aria-label="an identity you already use"
          value={picked < 0 ? "" : String(picked)} disabled={disabled}
          onChange={(e) => {
            const c = choices[Number(e.currentTarget.value)];
            if (e.currentTarget.value !== "" && c) onChange({ name: c.name, email: c.email });
          }}>
          <option value="">{stacked ? "Pick one, or type below…" : "Pick one you already use, or type one below…"}</option>
          {choices.map((c, i) => <option key={`${c.name}\n${c.email}`} value={String(i)}>{choiceLabel(c)}</option>)}
        </select>
      )}
      {stacked ? fields : <div className="np-row">{fields}</div>}
      {emailBad
        ? <div className="np-hint warn" data-testid="ci-problem">An email is name@host.</div>
        : <div className="np-hint">Written to the new repository's own git config, never your global one.</div>}
    </div>
  );
}

/** A modal that asks only who the commits are by: approving a request for a
 *  new project, where the rest was already said by the request. */
export function IdentityDialog({ title, what, goLabel, busy, error, onGo, onClose }: {
  title: string;
  what: string;
  goLabel: string;
  busy: boolean;
  error: string;
  onGo: (v: Ident) => void;
  onClose: () => void;
}) {
  const ids = useIdentities();
  const [v, setV] = useState<Ident>(EMPTY_IDENT);
  useEscape(() => { if (!busy) onClose(); });
  const ready = identReady(v) && !busy;
  const go = () => { if (ready) onGo(v); };
  return (
    <div className="scrim scrim-center" onClick={() => !busy && onClose()}>
      <div className="sync-modal" role="dialog" aria-label={title} data-testid="identity-dialog" onClick={(e) => e.stopPropagation()}>
        <header className="sync-h"><b>{title}</b></header>
        <div className="sync-body">
          <div className="np-path" data-testid="identity-what">{what}</div>
          <CommitIdentityFields value={v} onChange={setV} ids={ids} disabled={busy} onEnter={go} />
          {error && <div className="sync-err" data-testid="identity-error">{error}</div>}
        </div>
        <footer className="sync-foot">
          <button className="ctrl" onClick={onClose} disabled={busy}>Cancel</button>
          <button className="enter-btn" data-testid="identity-go" disabled={!ready} onClick={go}>{busy ? "Working…" : goLabel}</button>
        </footer>
      </div>
    </div>
  );
}
