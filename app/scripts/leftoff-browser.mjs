// VITE_MOCK=1 vite --port 1437 --strictPort --force, after every source edit.
// PLAYWRIGHT_MODULE=/tmp/pw/node_modules/playwright/index.mjs node app/scripts/leftoff-browser.mjs
import assert from 'node:assert/strict';
import fs from 'node:fs';
const { chromium, webkit } = await import(process.env.PLAYWRIGHT_MODULE ?? 'playwright');
const base = process.env.LEFTOFF_URL ?? 'http://127.0.0.1:1437';
const shots = process.env.LEFTOFF_SHOTS;
const panel = '[data-testid=left-off-panel]';
if (shots) fs.mkdirSync(shots, { recursive: true });
async function boot(browser, width, { on = true, mode = '', delayed = false, mirror = false, composer = false, query = '' } = {}) {
  const p = await browser.newPage({ viewport: { width, height: 900 } });
  p.setDefaultTimeout(8000);
  await p.addInitScript(({ on, delayed, mirror, composer }) => {
    sessionStorage.setItem('wt-mock-ui-state', JSON.stringify({ beta_left_off: on, left_off_last_active: Date.now() - 7 * 3600000,
      restore_last: false, nav_pinned: true, nav_view: 'projects', chat_view: composer, chat_default_v1: true,
      places_side: mirror ? 'right' : 'left', dock_side: mirror ? 'left' : 'right', settings_rev: 5 }));
    window.__lopCalls = []; window.__lopHeld = []; window.__lopLogs = [];
    let internals;
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, get: () => internals, set(value) {
      const invoke = value.invoke;
      value.invoke = async (cmd, args) => {
        if (cmd === 'log_event' && args?.msg?.startsWith('left off:')) window.__lopLogs.push(args.msg);
        if (cmd === 'digest') {
          window.__lopCalls.push(args);
          if (delayed && args.since !== undefined) await new Promise(resolve => window.__lopHeld.push(resolve));
        }
        return invoke(cmd, args);
      };
      internals = value;
    } });
  }, { on, delayed, mirror, composer });
  const params = [mode ? 'digest=' + mode : '', query].filter(Boolean).join('&');
  await p.goto(base + '/' + (params ? '?' + params : ''));
  await p.waitForSelector('[data-track=settings]');
  return p;
}
const selection = p => p.evaluate(() => [...document.querySelectorAll('li.row.sel')].map(e => [e.closest('[data-project-root]')?.dataset.projectRoot, e.dataset.slug]));
const geometry = p => p.evaluate(sel => {
  const box = document.querySelector(sel), r = box.getBoundingClientRect();
  const controls = [...box.querySelectorAll('button')].map(el => { const b = el.getBoundingClientRect(); return { hit: el.contains(document.elementFromPoint(b.x+b.width/2,b.y+b.height/2)), width:b.width, height:b.height }; });
  const overflow = [box, ...box.querySelectorAll('.lop-row,.lop-row-body')].filter(e => e.scrollWidth > e.clientWidth + 1).length;
  // The head's close and the actions stay in view however short the window: only the rows scroll.
  const kept = [...box.querySelectorAll('.lop-head button,.lop-actions button')].every(el => { const b = el.getBoundingClientRect(); return b.top >= r.top && b.bottom <= r.bottom; });
  return { rect: {x:r.x,y:r.y,width:r.width,height:r.height}, controls, overflow, kept, contained: r.x>=0 && r.y>=0 && r.right<=innerWidth && r.bottom<=innerHeight, documentOverflow: document.documentElement.scrollWidth > innerWidth };
}, panel);
for (const [engine, type] of Object.entries({chromium, webkit})) {
  const browser = await type.launch({headless:true});
  try {
    for (const width of [900,1280]) {
      const p = await boot(browser,width,{ delayed:true, mirror:width === 900 });
      await p.waitForFunction(() => window.__lopHeld.length > 0);
      // Use the real nav's selection and focus the actual terminal while the
      // digest is held. Opening must preserve BOTH through its later reply.
      await p.locator('li.row[data-slug="(main)"]').first().click();
      await p.locator('.xterm-helper-textarea').first().waitFor({state:'attached'});
      await p.waitForTimeout(200);
      await p.locator('.xterm-helper-textarea').first().focus();
      const before = await selection(p);
      await p.evaluate(() => { window.__lopFocus = document.activeElement; window.__lopHeld.splice(0).forEach(f => f()); });
      await p.waitForSelector(panel);
      assert.deepEqual(await selection(p), before, 'opening preserves selection');
      assert(await p.evaluate(() => document.activeElement === window.__lopFocus), 'opening preserves terminal focus');
      // Since #795 the first view is the recap: two places, one workspace
      // chat and one idea conversation. What else reveals the ranked rows.
      assert.deepEqual(await p.locator(panel+' .lop-row').evaluateAll(rows => rows.map(row => row.getAttribute('data-kind'))), ['place','place','chat','idea']);
      await p.locator(panel).getByRole('button',{name:'What else',exact:true}).click();
      await p.waitForFunction(sel=>document.querySelectorAll(sel+' .lop-row').length===5,panel);
      const g = await geometry(p);
      assert(g.contained && !g.overflow && !g.documentOverflow && g.kept && g.controls.every(c=>c.hit),JSON.stringify(g));
      console.log(engine,width,'terminal focus and selection preserved; hit test / overflow',JSON.stringify(g));
      if (shots) await p.screenshot({path:`${shots}/leftoff-${engine}-${width}.png`});
      await p.locator(panel+' .lop-row').first().click();
      await p.locator(panel).getByRole('button',{name:'Next',exact:true}).click();
      assert.equal(await p.locator(panel+' .highlighted').getAttribute('data-slug'),'messaging');
      assert.equal((await selection(p))[0][1],'messaging');
      await p.locator(panel).getByRole('button',{name:'What else',exact:true}).click();
      await p.waitForFunction(sel=>document.querySelectorAll(sel+' .lop-row').length===2,panel);
      assert((await p.locator(panel).innerText()).includes('That’s everything'));
      await p.locator(panel).getByRole('button',{name:'First page again',exact:true}).click();
      await p.waitForFunction(sel=>document.querySelectorAll(sel+' .lop-row').length===5,panel);
      // Escape is the panel's only while focus is inside it (the owner,
      // 2026-12-06). From xterm's focused element it belongs to the terminal:
      // the panel stays and the event is not stopped on its way.
      await p.locator('.xterm-helper-textarea').first().focus();
      const toTerminal = await p.evaluate(() => { const e = new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true}); document.activeElement.dispatchEvent(e); return !e.defaultPrevented; });
      await p.waitForTimeout(200);
      assert(toTerminal && await p.locator(panel).count() === 1, 'Escape from the terminal must not shrink the panel');
      // Focus inside the panel: Escape shrinks it.
      await p.locator(panel).getByRole('button',{name:'Next',exact:true}).focus();
      await p.evaluate(() => document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true})));
      await p.waitForSelector(panel,{state:'detached'});
      const n = await p.evaluate(()=>window.__lopCalls.length);
      await p.locator('[data-testid=left-off-rail]').click();
      await p.waitForSelector(panel);
      assert(await p.evaluate(n=>window.__lopCalls.length>n && window.__lopCalls.at(-1).since===undefined,n));
      await p.getByRole('button',{name:'Shrink where you left off',exact:true}).click();
      await p.locator('.home-item').click();
      await p.waitForSelector('[data-testid=left-off-home]');
      assert.deepEqual(await p.locator('[data-testid=left-off-home] .lop-row').evaluateAll(rows => rows.map(row => row.getAttribute('data-kind'))), ['place','place','chat','idea']);
      console.log(engine,width,'next / paging / wrap / Escape / fresh reopen / Home passed');
      // Reopen for all-theme text contrast against composited backgrounds.
      await p.locator('[data-testid=left-off-rail]').click(); await p.waitForSelector(panel);
      for (const theme of ['tokyo-night','tokyo-day','catppuccin-mocha','catppuccin-latte','nord','gruvbox-dark','hecaton','hecaton-light','riverpup-dark','riverpup-light']) {
        await p.evaluate(t=>{document.documentElement.dataset.theme=t;},theme);
        const contrast = await p.evaluate(sel=>{
          function rgba(s) { if(s.startsWith('color(srgb')) {const v=s.slice(11,-1).trim().split(/[\s/]+/).map(Number); return [v[0]*255,v[1]*255,v[2]*255,v[3]??1];} const v=s.match(/[\d.]+/g)?.map(Number)??[0,0,0,0];return [v[0],v[1],v[2],v[3]??1]; }
          const over=(a,b)=>[0,1,2].map(i=>a[i]*a[3]+b[i]*(1-a[3])).concat(1);
          const bg=e=>{const layers=[];for(let n=e;n;n=n.parentElement)layers.push(rgba(getComputedStyle(n).backgroundColor));return layers.reverse().reduce((b,a)=>over(a,b),[255,255,255,1]);};
          const lum=c=>c.slice(0,3).map(v=>v/255).map(v=>v<=.04045?v/12.92:((v+.055)/1.055)**2.4).reduce((s,v,i)=>s+v*[.2126,.7152,.0722][i],0);
          const sw=document.createElement('span');document.body.append(sw);
          const neutrals=['--txt-hi','--txt-dim'].map(t=>{sw.style.color=`var(${t})`;return getComputedStyle(sw).color;});sw.remove();
          return [...document.querySelectorAll(sel+' .lop-title,'+sel+' .lop-line,'+sel+' .lop-project')].map(e=>{const color=getComputedStyle(e).color;const a=lum(over(rgba(color),bg(e))),b=lum(bg(e));return {neutral:neutrals.includes(color),ratio:(Math.max(a,b)+.05)/(Math.min(a,b)+.05)};});
        },panel);
        assert(contrast.every(c=>c.neutral && c.ratio>=3),JSON.stringify({theme,contrast}));
        console.log(engine,width,theme,'minimum text contrast',Math.min(...contrast.map(c=>c.ratio)).toFixed(2));
        if(shots && width===1280) await p.locator(panel).screenshot({path:`${shots}/leftoff-${engine}-${theme}.png`});
      }
      await p.close();
    }
    const composerPage = await boot(browser, 1280, { delayed: true, composer: true });
    await composerPage.waitForFunction(() => window.__lopHeld.length > 0);
    await composerPage.locator('li.row[data-slug="(main)"]').first().click();
    await composerPage.locator('.chat-field').waitFor();
    await composerPage.locator('.chat-field').fill('Draft that must keep its focus');
    await composerPage.locator('.chat-field').focus();
    await composerPage.evaluate(() => { window.__lopFocus=document.activeElement; window.__lopHeld.splice(0).forEach(f=>f()); });
    await composerPage.waitForSelector(panel);
    assert(await composerPage.evaluate(() => document.activeElement===window.__lopFocus), 'opening preserves composer focus');
    assert.equal(await composerPage.locator('.chat-field').inputValue(), 'Draft that must keep its focus');
    await composerPage.evaluate(() => document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true})));
    await composerPage.waitForTimeout(200);
    assert(await composerPage.locator(panel).count() === 1, 'Escape from the composer must not shrink the panel');
    console.log(engine, 'Escape from the composer leaves the panel');
    await composerPage.setViewportSize({width:900,height:420});
    await composerPage.waitForTimeout(100);
    const short = await geometry(composerPage);
    assert(short.contained && !short.overflow && short.kept, JSON.stringify(short));
    console.log(engine, 'composer draft/focus preserved; short-window panel contained', JSON.stringify(short.rect));
    await composerPage.close();
    // The update bubble shares the corner (found in the real app on a VM,
    // 2026-12-06): the panel must sit above it, never under it.
    for (const mirror of [false, true]) {
      const bp = await boot(browser, 1280, { query: 'harnessupdates=1', mirror });
      await bp.waitForSelector('[data-testid=update-bubble]', { timeout: 12000 });
      await bp.waitForSelector(panel);
      await bp.waitForTimeout(300);
      const clash = await bp.evaluate(sel => {
        const a = document.querySelector(sel).getBoundingClientRect(), b = document.querySelector('[data-testid=update-bubble]').getBoundingClientRect();
        return { overlap: !(a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top), panelBottom: a.bottom, bubbleTop: b.top };
      }, panel);
      const bg = await geometry(bp);
      assert(!clash.overlap && bg.contained && bg.kept && bg.controls.every(c => c.hit), JSON.stringify({ clash, bg }));
      console.log(engine, mirror ? 'mirrored' : 'left', 'panel clears the update bubble', JSON.stringify(clash));
      if (shots) await bp.screenshot({ path: `${shots}/leftoff-${engine}-with-bubble${mirror ? '-mirrored' : ''}.png` });
      // The VM's window: short, with the bubble taking the corner's lower part.
      await bp.setViewportSize({ width: 1280, height: 560 }); await bp.waitForTimeout(200);
      const sb = await geometry(bp);
      assert(sb.contained && sb.kept && sb.controls.filter(c => c.height < 40).every(c => c.hit), JSON.stringify(sb));
      console.log(engine, mirror ? 'mirrored' : 'left', 'short window with bubble keeps the actions', JSON.stringify(sb.rect));
      await bp.close();
    }
    // Focus must not stick to the panel. WebKit (the app's engine) fires no
    // focusout when the focused element is REMOVED (measured: Chromium does), so
    // a focused row replaced by What else left the panel believing it held focus,
    // and a later Escape from the terminal shrank it (review of 0ff42cc6). The
    // click is dispatched so it moves no focus, as a click in WKWebView does not.
    {
      const fp = await boot(browser, 1280, { query: 'recap=0' });
      await fp.waitForSelector(panel);
      await fp.locator('li.row[data-slug="(main)"]').first().click();
      await fp.locator('.xterm-helper-textarea').first().waitFor({state:'attached'});
      await fp.locator(panel+' .lop-row').first().focus();
      await fp.locator(panel).getByRole('button',{name:'What else',exact:true}).dispatchEvent('click');
      await fp.waitForFunction(sel=>document.querySelectorAll(sel+' .lop-row').length===2,panel);
      await fp.waitForTimeout(100);
      await fp.locator('.xterm-helper-textarea').first().focus();
      await fp.evaluate(() => document.activeElement.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true})));
      await fp.waitForTimeout(200);
      assert(await fp.locator(panel).count() === 1, 'after the focused row was replaced, Escape from the terminal must not shrink the panel');
      console.log(engine, 'focus does not stick to the panel when its focused row is replaced');
      await fp.close();
    }
    // Settings opened over a fresh panel: Escape closes Settings, the panel stays.
    {
      // The panel opens late (its digest held) on top of a Settings already up:
      // it lands above Settings in activation order.
      const sp = await boot(browser, 1280, { delayed: true });
      await sp.waitForFunction(() => window.__lopHeld.length > 0);
      await sp.click('[data-track=settings]'); await sp.waitForSelector('.settings-body');
      await sp.evaluate(() => window.__lopHeld.splice(0).forEach(f => f()));
      await sp.waitForSelector(panel, { state: 'attached' });
      await sp.evaluate(() => (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true,cancelable:true})));
      await sp.waitForSelector('.settings-body', { state: 'detached' });
      assert(await sp.locator(panel).count() === 1, 'Escape over Settings must close Settings, not shrink the panel');
      console.log(engine, 'Escape over Settings closes Settings and leaves the panel');
      await sp.close();
    }
    for(const [on,mode] of [[false,''],[true,'empty'],[true,'old']]) {
      const p=await boot(browser,1280,{on,mode});await p.waitForTimeout(400);
      assert.equal(await p.locator(panel).count(),0);
      assert.equal(await p.locator('[data-testid=left-off-rail]').count(),0);
      // Home keeps its resume list whatever the digest said (and asks nothing when off).
      await p.locator('.home-item').click(); await p.waitForSelector('.resume'); await p.waitForTimeout(300);
      assert.equal(await p.locator('[data-testid=left-off-home]').count(),0);
      assert((await p.locator('.resume-h').first().innerText()).includes('RESUME WHERE YOU LEFT OFF'));
      if(!on) assert.equal(await p.evaluate(()=>window.__lopCalls.length),0);
      else assert((await p.evaluate(()=>window.__lopLogs.length))>0);
      console.log(engine,'quiet gate',on,mode||'off','passed');await p.close();
    }
  } finally { await browser.close(); }
}
