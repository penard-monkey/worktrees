// The phone layout's own furniture (docs/proposals/web-edition-layouts.md): the
// bar at the bottom, its More sheet, and a lane's header. App decides what each
// button does; nothing here holds state.
import type { ReactNode } from "react";
import * as Icons from "./icons";
import { CtxMenu } from "./CtxMenu";

export type PhoneTab = { key: string; label: string; icon: ReactNode; on: boolean; off?: boolean; mark?: boolean; run: () => void };

export function PhoneBar({ tabs }: { tabs: PhoneTab[] }) {
  return (
    <nav className="phone-bar" data-testid="phone-bar" aria-label="Sections">
      {tabs.map((t) => (
        <button key={t.key} type="button" className={"phone-tab" + (t.on ? " on" : "")} data-testid={`phone-tab-${t.key}`}
          aria-current={t.on ? "page" : undefined} disabled={t.off} onClick={t.run}>
          <span className="phone-tab-in">{t.icon}{t.mark && <span className="phone-tab-mark" aria-label="new" />}</span>
          <span className="phone-tab-label">{t.label}</span>
        </button>
      ))}
    </nav>
  );
}

export type MoreItem = { key: string; label: string; icon: ReactNode; run: () => void } | "sep";

export function PhoneMore({ items, onClose }: { items: MoreItem[]; onClose: () => void }) {
  return (
    <CtxMenu x={0} y={0} onClose={onClose}>
      {items.map((i, n) => i === "sep" ? <div key={n} className="ctx-sep" /> : (
        <button key={i.key} className="pop-item" data-testid={`phone-more-${i.key}`} onClick={() => { onClose(); i.run(); }}>{i.icon}{i.label}</button>
      ))}
    </CtxMenu>
  );
}

export function PhoneHeader(p: {
  name: string; sub: string; live: boolean; editor: ReactNode | null;
  onBack: () => void; onEnter: () => void; onMenu: (e: React.MouseEvent) => void;
}) {
  return (
    <header className="topbar phone-top">
      <button type="button" className="phone-ic" aria-label="Places" data-testid="phone-back" onClick={p.onBack}><Icons.ChevronLeft size={20} /></button>
      <div className="phone-id">
        {p.editor ?? <><b className="phone-name">{p.name}</b><span className="phone-sub">{p.sub}</span></>}
      </div>
      {p.live ? <span className="status-dot on" role="img" aria-label="session live" /> : <button className="enter-btn" onClick={p.onEnter}>Enter</button>}
      <button type="button" className="phone-ic" aria-label={`Actions for ${p.name}`} data-testid="phone-actions" onClick={p.onMenu}><Icons.Ellipsis size={20} /></button>
    </header>
  );
}
