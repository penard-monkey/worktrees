// Settings → Remote → Remote MCP (docs/proposals/remote-mcp.md §7): the
// address Claude's apps connect to, and who may use it. Every act is a console
// row (`remote_mcp_*`), the same ones `worktrees serve mcp …` drives, and the
// state shown is `remote_mcp_status` as serve last answered it.
//
// What a client may do is chosen HERE, before it connects: the public page only
// shows the choice, and the owner's passkey approves it there. What is taken
// from one that is connected goes at its next call, with no passkey.
import { useCallback, useEffect, useState } from "react";
import { invoke, notGranted } from "./ipc";
import { copyToClipboard } from "./clipboard";
import { ConfirmDialog, useProjects } from "./remoteui";
import { GrantNote } from "./GrantNote";
import { clock } from "./PairWindow";
import "./RemoteAccess.css";

type Reach = "tailnet" | "public";
export type McpClient = {
  id: string; name: string; address: string; can: string[]; projects: "*" | string[];
  removes: boolean; words: string[]; approved_at: number; last_used: number; signed_in: boolean;
};
export type McpStatus = {
  on: boolean;
  serving: boolean;
  url: string | null;
  reach: Reach | null;
  https_port: number;
  error: string | null;
  door: { name: string; client: string | null; ends_in: number; words: string[] } | null;
  clients: McpClient[];
};

/** What a client can be let do, in the words of the choice. `see` always. */
const CAN: [string, string][] = [
  ["write", "Organize: notes, labels, workspaces, ideas and plans"],
  ["instruct", "Start lanes and chats, and write to agents. An agent runs commands on this computer, so this is close to giving it a shell"],
  ["answer", "Answer agents’ questions and permission prompts for you"],
];

type Form = { client: string | null; name: string; can: string[]; removes: boolean; only: string[] | null };

/** What a change does to a connected client, as serve's `connect` decides it:
 *  whether it loses something, and whether it must sign in again. */
export function mcpChange(c: McpClient | undefined, f: Form): { less: boolean; door: boolean } {
  if (!c) return { less: false, door: true };
  const had = c.projects;
  const lessIn = had === "*" ? f.only !== null : f.only !== null && had.some((p) => !f.only!.includes(p));
  const moreIn = had !== "*" && (f.only === null || f.only.some((p) => !had.includes(p)));
  const less = lessIn || c.can.some((x) => !f.can.includes(x)) || (c.removes && !f.removes);
  const more = moreIn || f.can.some((x) => !c.can.includes(x)) || (f.removes && !c.removes);
  return { less, door: more || !less || !c.signed_in || f.name.trim() !== c.name };
}

export function mcpHeadline(st: McpStatus): { dot: "off" | "on" | "warn"; text: string } {
  if (st.serving) return { dot: "on", text: st.reach === "public" ? "On. The address is on the internet; only clients you approved can use it." : "On, for this tailnet only." };
  if (st.on) return { dot: "warn", text: `On, but not serving: ${st.error ?? "starting"}.` };
  return st.error ? { dot: "warn", text: `Off: ${st.error}.` } : { dot: "off", text: "Off. No Claude app can reach this computer." };
}

export function RemoteMcpSection({ onReport }: { onReport: (msg: string) => void }) {
  const [st, setSt] = useState<McpStatus | null>(null);
  const [readErr, setReadErr] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [reach, setReach] = useState<Reach | null>(null);
  const [port, setPort] = useState(443);
  const [form, setForm] = useState<Form | null>(null);
  const [confirm, setConfirm] = useState<"off" | "all" | McpClient | null>(null);
  const [copied, setCopied] = useState(false);
  const projects = useProjects();

  const read = useCallback(async () => {
    try {
      setSt(await invoke<McpStatus>("remote_mcp_status"));
      setReadErr(null);
    } catch (e) {
      setReadErr(String(e));
    }
  }, []);
  // The approval happens on another page, so the list is read as it changes.
  useEffect(() => {
    if (notGranted("remote_mcp_status")) return;
    void read();
    const t = window.setInterval(() => void read(), 2000);
    return () => window.clearInterval(t);
  }, [read]);

  if (notGranted("remote_mcp_status")) return <GrantNote cmd="remote_mcp_status" label="Remote MCP" refused />;
  if (!st) {
    return (
      <section className="setting ra" data-testid="remote-mcp">
        <label>Remote MCP</label>
        <div className="ra-note">{readErr ? `Remote MCP could not be read: ${readErr}` : "Reading remote MCP…"}</div>
      </section>
    );
  }

  const act = async (cmd: string, args?: Record<string, unknown>, after?: () => void) => {
    setBusy(true);
    setErr(null);
    try {
      setSt(await invoke<McpStatus>(cmd, args));
      after?.();
    } catch (e) {
      setErr(String(e));
    } finally {
      setBusy(false);
      void read();
    }
  };
  const openForm = (c: McpClient | null) => {
    setErr(null);
    setForm({ client: c?.id ?? null, name: c?.name ?? "", can: c?.can ?? ["read", "write"], removes: c?.removes ?? false, only: c && c.projects !== "*" ? c.projects : null });
  };
  const flip = (list: string[], x: string) => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);
  const copy = () => copyToClipboard(st.url!).then(() => { setCopied(true); window.setTimeout(() => setCopied(false), 2000); }, (e) => onReport(String(e)));
  const h = mcpHeadline(st);
  const change = form && mcpChange(st.clients.find((c) => c.id === form.client), form);

  return (
    <>
      <section className="setting ra" data-testid="remote-mcp">
        <label>Remote MCP</label>
        <div className="ra-status" role="status" data-state={st.serving ? "serving" : st.on ? "error" : "off"}>
          <span className={`ra-dot ${h.dot}`} aria-hidden />
          <span>{h.text}</span>
        </div>
        <div className="ra-note">Claude on the web and on your phone can follow and organize your projects from here, and talk to your agents if you let it.</div>
        {st.serving && st.url && (
          <div className="ra-kv">
            <span>Address</span>
            <code data-testid="mcp-url">{st.url}</code>
            <button className="ctrl sm" onClick={copy}>{copied ? "Copied" : "Copy"}</button>
          </div>
        )}
        {err && <div className="ra-err" role="alert">{err}</div>}
        {!reach && (
          <div className="ver-actions">
            <button className="ctrl sm" onClick={() => { setErr(null); setPort(st.https_port); setReach(st.reach ?? "tailnet"); }}>{st.on ? "Change…" : "Turn on…"}</button>
            {st.on && <button className="ctrl sm ra-danger" onClick={() => setConfirm("off")}>Turn off</button>}
          </div>
        )}
        {reach && (
          <div className="ra-picker" data-testid="mcp-reach">
            <div className="ra-field-l">Who can reach the address</div>
            <label className="ra-check"><input type="radio" name="mcp-reach" checked={reach === "tailnet"} onChange={() => setReach("tailnet")} />
              <span><b>This tailnet only.</b> For Claude Code on your own computers.</span></label>
            <label className="ra-check"><input type="radio" name="mcp-reach" checked={reach === "public"} onChange={() => setReach("public")} />
              <span><b>The internet.</b> What claude.ai and the phone app need. Anyone can find the address; only a client you approved with a passkey gets past it.</span></label>
            <label className="ra-check mid"><span>Port</span>
              <select value={port} onChange={(e) => setPort(Number(e.currentTarget.value))}>
                {[...new Set([443, 8443, 10000, port])].map((p) => <option key={p} value={p}>{p}</option>)}
              </select></label>
            <div className="ver-actions">
              <button className="enter-btn sm" disabled={busy} onClick={() => act("remote_mcp_enable", { reach, https_port: port }, () => setReach(null))}>
                {busy ? "Turning on…" : reach === "public" ? "Put it on the internet" : "Turn on"}</button>
              <button className="ctrl sm" disabled={busy} onClick={() => setReach(null)}>Cancel</button>
            </div>
          </div>
        )}
      </section>

      {(st.serving || st.clients.length > 0) && (
        <section className="setting ra" data-testid="mcp-clients">
          <label>Connected Claude apps</label>
          {st.clients.length === 0 && !st.door && <div className="ra-note">None yet.</div>}
          {st.clients.map((c) => (
            <div key={c.id} className="ra-dev" data-client={c.id}>
              <div className="ra-dev-head">
                <span className={`ra-dot ${c.signed_in ? "on" : "off"}`} aria-hidden />
                <span className="ra-dev-name">{c.name}</span>
                <span className="ra-note">{c.signed_in ? `last used ${new Date(c.last_used * 1000).toLocaleString()}` : "signed out"}</span>
              </div>
              <ul className="ra-note">{c.words.map((w) => <li key={w}>{w}</li>)}</ul>
              <div className="ra-note">Agents write to it at <code>{c.address}</code></div>
              <div className="ver-actions">
                {st.serving && <button className="ctrl sm" disabled={busy} onClick={() => openForm(c)}>{c.signed_in ? "Change what it can do…" : "Connect again…"}</button>}
                <button className="ctrl sm ra-danger" disabled={busy} onClick={() => setConfirm(c)}>Remove</button>
              </div>
            </div>
          ))}
          {st.door && (
            <div className="ra-ask" data-testid="mcp-door">
              <span className="ra-dot warn" aria-hidden />
              <div>
                <div>Waiting for “{st.door.name}”, for {clock(st.door.ends_in)} more. In Claude, add a custom connector with the address above, then approve it with your passkey on the page that opens.</div>
                <ul className="ra-note">{st.door.words.map((w) => <li key={w}>{w}</li>)}</ul>
                <div className="ver-actions"><button className="ctrl sm" disabled={busy} onClick={() => act("remote_mcp_connect_cancel")}>Cancel</button></div>
              </div>
            </div>
          )}
          {((st.serving && !st.door && !form) || st.clients.length > 1) && (
            <div className="ver-actions">
              {st.serving && !st.door && !form && <button className="ctrl sm" onClick={() => openForm(null)}>Connect a Claude app…</button>}
              {st.clients.length > 1 && <button className="ctrl sm ra-danger" disabled={busy} onClick={() => setConfirm("all")}>Remove all</button>}
            </div>
          )}
          {form && (
            <form className="ra-picker" data-testid="mcp-connect" onSubmit={(e) => {
              e.preventDefault();
              void act("remote_mcp_connect", { name: form.name, client: form.client, can: form.can, projects: form.only, removes: form.removes }, () => setForm(null));
            }}>
              <label className="ra-field"><span className="ra-field-l">Name</span>
                <input className="ra-name-input" value={form.name} maxLength={60} placeholder="Claude on my phone" onChange={(e) => setForm({ ...form, name: e.currentTarget.value })} /></label>
              <div className="ra-caps">
                <div className="ra-field-l">It can see your projects, places, chats, ideas and plans. Let it also</div>
                {CAN.map(([cap, label]) => (
                  <label key={cap} className="ra-check"><input type="checkbox" checked={form.can.includes(cap)} onChange={() => setForm({ ...form, can: flip(form.can, cap) })} /><span>{label}</span></label>
                ))}
                <label className="ra-check"><input type="checkbox" checked={form.removes} onChange={() => setForm({ ...form, removes: !form.removes })} />
                  <span>Remove worktrees, ideas and workspaces</span></label>
              </div>
              <div className="ra-field-l">In</div>
              <label className="ra-check"><input type="radio" name="mcp-projects" checked={form.only === null} onChange={() => setForm({ ...form, only: null })} /><span>Every project, and those you add later</span></label>
              <label className="ra-check"><input type="radio" name="mcp-projects" checked={form.only !== null} onChange={() => setForm({ ...form, only: form.only ?? [] })} /><span>Only these</span></label>
              {form.only && (
                <div className="ra-projects">
                  {projects === null && <div className="ra-note">Reading the projects…</div>}
                  {projects?.map((p) => (
                    <label key={p.root} className="ra-check"><input type="checkbox" checked={form.only!.includes(p.root)} onChange={() => setForm({ ...form, only: flip(form.only!, p.root) })} /><span>{p.name}</span></label>
                  ))}
                </div>
              )}
              {change?.less && <div className="ra-note" data-testid="mcp-less">What you take away is gone at its next call.{change.door && " The rest waits for your passkey: connect again in Claude."}</div>}
              <div className="ver-actions">
                <button className="enter-btn sm" type="submit" disabled={busy || !form.name.trim() || form.only?.length === 0}>{change?.door === false ? "Take it away now" : "Let it in for 10 minutes"}</button>
                <button className="ctrl sm" type="button" disabled={busy} onClick={() => setForm(null)}>Cancel</button>
              </div>
            </form>
          )}
        </section>
      )}
      {confirm && (
        <ConfirmDialog
          title={confirm === "off" ? "Turn off remote MCP?" : confirm === "all" ? `Remove all ${st.clients.length} Claude apps?` : `Remove ${confirm.name}?`}
          confirm={confirm === "off" ? "Turn off" : confirm === "all" ? "Remove all" : "Remove"}
          danger
          busy={busy}
          error={err}
          onClose={() => setConfirm(null)}
          onConfirm={() => {
            const done = () => setConfirm(null);
            if (confirm === "off") void act("remote_mcp_disable", {}, done);
            else if (confirm === "all") void act("remote_mcp_clients_remove_all", {}, done);
            else void act("remote_mcp_client_remove", { id: confirm.id }, done);
          }}
        >
          <div className="ra-line">{confirm === "off"
            ? "The address stops answering at once. The apps you approved stay approved for when it is on again; until then their lanes report to (main)."
            : confirm === "all"
              ? "They are signed out at once and their addresses are closed: their lanes report to (main) from now on. To let one back in, connect it as a new app."
              : "It is signed out at once and its address is closed: its lanes report to (main) from now on. To let it back in, connect it as a new app."}</div>
        </ConfirmDialog>
      )}
    </>
  );
}
