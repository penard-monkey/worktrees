import assert from 'node:assert/strict';
const {chromium,webkit}=await import(process.env.PLAYWRIGHT_MODULE??'playwright');
const base=process.env.IDEAS_MOCK_URL??'http://localhost:1478';
const A='01JC8Z4K3M9QX2T7VB00000901';
const call=(p,c,a={})=>p.evaluate(([cmd,args])=>window.__TAURI_INTERNALS__.invoke(cmd,args),[c,a]);
async function boot(p) {
 p.setDefaultTimeout(2500);
 await p.addInitScript(()=>sessionStorage.setItem('wt-mock-ui-state',JSON.stringify({settings_rev:5,nav_pinned:true,nav_view:'workspaces',beta_ideas:true,restore_last:false})));
 await p.goto(`${base}/?ideas=seed&workspaces=1&folding=0`);
 await p.getByTestId('ideas-rail').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=unlinked] [data-idea='${A}'] [data-testid=drawer-row-open]`).click();
 await p.locator('[data-testid=main-doc] .cm-content').waitFor();
}
async function action(p,id) {
 await p.getByTestId('doc-menu-open').click(); await p.getByTestId(id).click();
}
async function relate(p) {
 await boot(p); const before=await call(p,'idea_related',{id:A}); await action(p, 'ideas-relate');
 const candidates=await p.getByTestId('ideas-pick-row').evaluateAll(ns=>ns.map(n=>n.dataset.idea));
 const target=candidates.find(id=>!before.some(r=>r.id===id)); assert.ok(target);
 await p.locator(`[data-testid=ideas-pick-row][data-idea='${target}']`).click();
 await p.locator(`[data-testid=ideas-related-chip][data-idea='${target}']`).waitFor();
 assert.ok((await call(p,'idea_related',{id:A})).some(r=>r.id===target));
}
async function plan(p,name) {
 await boot(p); await p.getByTestId('plans-make').click();
 await p.getByTestId('plan-panel').waitFor(); assert.ok(await p.getByTestId('plan-idea').count());
 await p.getByTestId('plan-add-idea').click(); await p.getByTestId('ideas-pick-row').first().click();
 await p.waitForFunction(()=>document.querySelectorAll('[data-testid=plan-idea]').length===2);
 await p.getByTestId('plan-add-project').click(); await p.getByTestId('plan-pick-project-row').first().click();
 await p.getByTestId('plan-project').first().waitFor();
 if(process.env.IDEAS_SCREENSHOTS) await p.screenshot({path:`${process.env.IDEAS_SCREENSHOTS}/idea-plan-main-${name}.png`});
 for(const width of [720,1400]) {
  await p.setViewportSize({width,height:900});
  const hit=await p.getByTestId('plan-add-idea').evaluate(el=>{el.scrollIntoView({block:'nearest'});const r=el.getBoundingClientRect();return el.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2));});
  assert.ok(hit,`plan control reachable at ${width}`);
 }
 const id=await p.getByTestId('main-doc').getAttribute('data-doc'); await p.getByTestId('plan-make-ws').click();
 await p.waitForFunction(async id=>(await window.__TAURI_INTERNALS__.invoke('workspaces_list',{})).workspaces.some(w=>w.plan===id),id);
}
async function mergeUndo(p) {
 await boot(p); const before=await call(p,'idea_read',{id:A});
 await action(p,'ideas-merge'); const other=await p.getByTestId('ideas-pick-row').first().getAttribute('data-idea');
 await p.getByTestId('ideas-pick-row').first().click(); await p.getByTestId('ideas-pick-confirm').click();
 await p.waitForFunction(id=>document.querySelector('[data-testid=main-doc]')?.dataset.doc===id,other);
 await p.getByTestId('ideas-undo').click();

 await p.waitForTimeout(150);
 assert.equal((await call(p,'idea_read',{id:A})).content,before.content);
}
async function splitCopy(p) {
 await boot(p); const before=await call(p,'idea_read',{id:A});
 const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click();
 await p.keyboard.press('Meta+End'); await p.keyboard.press('ArrowUp'); await p.keyboard.press('Home'); await p.keyboard.press('Shift+End');
 await action(p,'ideas-split'); await p.getByTestId('ideas-split-ask').waitFor();
 await p.getByTestId('ideas-split-title').fill('A copy'); await p.getByTestId('ideas-split-extract').check();
 await p.getByTestId('ideas-split-go').click(); await p.getByTestId('ideas-undo').waitFor();
 assert.equal((await call(p,'idea_read',{id:A})).content,before.content);
 const list=await call(p,'ideas_list'); assert.ok(list.ideas.some(i=>i.title==='A copy'));
 await p.getByTestId('ideas-undo').click();
}
async function splitMove(p) {
 await boot(p); let d=await call(p,'idea_read',{id:A}); const words='Split 🥔 UTF16';
 await call(p,'idea_write',{id:A,expectedMtime:d.mtime_ms,content:d.content+'\n'+words+'\n'});
 await p.waitForFunction(()=>document.querySelector('[data-testid=main-doc] .cm-content')?.textContent.includes('Split 🥔 UTF16'));
 d=await call(p,'idea_read',{id:A}); const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click();
 await p.keyboard.press('Meta+End'); await p.keyboard.press('ArrowUp'); await p.keyboard.press('Home'); await p.keyboard.press('Shift+End');
 await action(p,'ideas-split'); await p.getByTestId('ideas-split-title').fill('Split main proof'); await p.getByTestId('ideas-split-go').click(); await p.getByTestId('ideas-undo').waitFor();
 const made=(await call(p,'ideas_list')).ideas.find(i=>i.title==='Split main proof'); assert.ok(made);
 assert.equal((await call(p,'idea_read',{id:A})).content,d.content.replace(words,`[Split main proof](idea:${made.id})`));
 await p.getByTestId('ideas-undo').click(); await p.waitForTimeout(150);
 assert.equal((await call(p,'idea_read',{id:A})).content,d.content);
}
async function link(p) {
 await boot(p); await p.getByTestId('plans-link-ws').click();
 await p.getByTestId('plan-pick-ws-row').first().click();
 await p.getByTestId('idea-ws-chip').first().waitFor();
 await p.getByTestId('idea-ws-unlink').first().click();
 await p.waitForFunction(()=>document.querySelectorAll('[data-testid=idea-ws-chip]').length===0);
}
async function work(p) {
 await boot(p); const d=await call(p,'plan_make',{ideas:[A]});
 await call(p,'idea_write',{id:d.id,expectedMtime:d.mtime_ms,content:d.content+'\n## Projects\n- worktrees (registered)\n- ans (clone: https://github.com/demo/ans.git)\n\n## Work\n### First\nproject: worktrees\nbranch: feat/ideas-main-proof\nbrief: Do the first thing.\n\n### Second\nproject: worktrees\nbranch: feat/ideas-main-second\nbrief: Do the second thing.\n'});
 await p.getByTestId('ideas-rail').click(); await p.getByTestId('drawer-all').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=all] [data-idea='${d.id}'] [data-testid=drawer-row-open]`).click();
 await p.getByTestId('plan-panel').waitFor();
 await p.getByTestId('plan-review').first().click(); await p.getByTestId('start-brief').fill('Reviewed in main.'); await p.getByTestId('start-go').click();
 await p.getByTestId('start-done').waitFor(); await p.keyboard.press('Escape');
 const v=await call(p,'plan_read',{id:d.id}); assert.ok(v.work[0].place); assert.equal(v.work[1].place,null);
 await p.getByTestId('plan-link-place').first().click(); await p.getByTestId('pick-place-row').first().click();
 await p.waitForTimeout(150); assert.ok((await call(p,'plan_read',{id:d.id})).work[1].place);
 await p.locator('[data-testid=plan-bring][data-name=ans]').click(); await p.getByTestId('clone-dialog').waitFor();
 assert.equal(await p.getByTestId('clone-url').inputValue(),'https://github.com/demo/ans.git');
 await p.getByTestId('clone-cancel').click();
}
async function combine(p) {
 await boot(p); await action(p,'ideas-combine'); await p.getByTestId('ideas-pick-row').first().click();
 await p.getByTestId('ideas-combine-title').fill('Together in main'); await p.getByTestId('ideas-combine-go').click();
 await p.waitForFunction(()=>document.querySelector('[data-testid=idea-title]')?.textContent.includes('Together in main'));
 await p.getByTestId('ideas-undo').click(); await p.waitForTimeout(150);
 assert.ok((await call(p,'ideas_list')).ideas.some(i=>i.id===A));
}
async function failedSave(p) {
 await boot(p); const before=await call(p,'ideas_list');
 await p.evaluate(()=>window.__mock.ideaFailWrites('Read-only disk'));
 const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click(); await p.keyboard.press('Meta+End'); await p.keyboard.type(' unsaved proof');
 await p.getByTestId('plans-make').click(); await p.getByTestId('idea-act-notice').waitFor();
 assert.equal((await call(p,'ideas_list')).ideas.length,before.ideas.length);
 assert.ok((await cm.textContent()).includes('unsaved proof'));
}
async function staleSplit(p) {
 await boot(p); const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click();
 await p.keyboard.press('Meta+End'); await p.keyboard.press('ArrowUp'); await p.keyboard.press('Home'); await p.keyboard.press('Shift+End');
 await action(p,'ideas-split'); await p.getByTestId('ideas-split-ask').waitFor();
 const d=await call(p,'idea_read',{id:A}); await call(p,'idea_write',{id:A,content:d.content+'\nNew text from another editor.\n',expectedMtime:d.mtime_ms});
 const before=(await call(p,'ideas_list')).ideas.length;
 await p.getByTestId('ideas-split-go').click(); await p.getByTestId('idea-act-notice').waitFor();
 assert.match(await p.getByTestId('idea-act-notice').innerText(),/changed|Save/);
 assert.equal((await call(p,'ideas_list')).ideas.length,before);
}
async function drawerAction(p,name) {
 await boot(p); await p.getByTestId('ideas-rail').click();
 const box=await p.getByTestId('ideas-drawer').boundingBox(), top=await p.getByTestId('idea-topbar').boundingBox();
 console.log(`${name} geometry ${JSON.stringify({drawer:box,topbar:top})}`);
 if(process.env.IDEAS_SCREENSHOTS) await p.screenshot({path:`${process.env.IDEAS_SCREENSHOTS}/ideas-drawer-step4-${name}.png`});
 await p.locator(`[data-scope=unlinked] [data-idea='${A}'] [data-testid=drawer-row-menu]`).click();
 await p.getByTestId('drawer-menu-relate').click(); await p.getByTestId('ideas-pick').waitFor();
 await p.keyboard.press('Escape'); assert.equal(await p.getByTestId('ideas-pick').count(),0);
}
let failures=0;
for(const [name,engine] of [['chromium',chromium],['webkit',webkit]]) {
 const browser=await engine.launch({headless:true});
 for(const [label,test] of Object.entries({relate,plan,mergeUndo,splitCopy,splitMove,link,work,combine,failedSave,staleSplit,drawerAction}).filter(([label])=>!process.env.IDEAS_CASE || process.env.IDEAS_CASE.split(",").includes(label))) {
  const page=await browser.newPage({viewport:{width:1400,height:900}});
  try{await test(page,name);console.log(`PASS ${name} ${label}`)}catch(e){failures++;console.log(`FAIL ${name} ${label}: ${e.message}`)}finally{await page.close()}
 }
 await browser.close();
}
process.exitCode=failures?1:0;
