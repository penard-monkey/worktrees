import assert from 'node:assert/strict';
const {chromium,webkit}=await import(process.env.PLAYWRIGHT_MODULE??'playwright');
const base=process.env.IDEAS_MOCK_URL??'http://localhost:1478';
const A='01JC8Z4K3M9QX2T7VB00000901';
const call=(p,c,a={})=>p.evaluate(([cmd,args])=>window.__TAURI_INTERNALS__.invoke(cmd,args),[c,a]);
async function boot(p,q='') {
 p.setDefaultTimeout(2500);
 await p.addInitScript(()=>sessionStorage.setItem('wt-mock-ui-state',JSON.stringify({settings_rev:5,nav_pinned:true,nav_view:'workspaces',beta_ideas:true,restore_last:false})));
 await p.goto(`${base}/?ideas=seed&workspaces=1&folding=0${q}`);
 await p.getByTestId('ideas-rail').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=unlinked] [data-idea='${A}'] [data-testid=drawer-row-open]`).click();
 await p.locator('[data-testid=main-doc] .cm-content').waitFor();
}
async function action(p,id) {
 await p.getByTestId('doc-menu-open').click(); await p.getByTestId(id).click();
}
const live=async(p,id)=>{try{return (await call(p,'idea_read',{id})).id===id}catch{return false}};
const others=async(p)=>(await call(p,'ideas_list')).ideas.filter(i=>i.id&&i.id!==A&&i.kind!=='plan'&&!i.problem).map(i=>i.id);
/** Pop `id` out of main from the drawer: its pane window's page. */
async function popOut(p,id) {
 if(!(await p.$('[data-testid=ideas-drawer]'))) await p.getByTestId('ideas-rail').click();
 await p.getByTestId('drawer-all').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=all] [data-idea='${id}']`).first().click({button:'right'});
 const [w]=await Promise.all([p.context().waitForEvent('page'),p.getByTestId('drawer-menu-pop-out').click()]);
 await w.locator('[data-testid=main-doc] .cm-content').waitFor({timeout:6000});
 return w;
}
async function relate(p) {
 await boot(p); const before=await call(p,'idea_related',{id:A}); await action(p, 'ideas-relate');
 const look=await p.locator('[data-testid=ideas-pick] .ix-filter').first().evaluate(el=>{const s=getComputedStyle(el);return {radius:s.borderRadius,bg:s.backgroundColor,border:s.borderTopColor,width:el.getBoundingClientRect().width,parent:el.parentElement.getBoundingClientRect().width};});
 assert.equal(look.radius,'5px','the dialog filter is styled in main (acts.css), not a native field');
 assert.notEqual(look.bg,'rgb(255, 255, 255)'); assert.ok(look.width>=look.parent-40,`the filter spans its dialog (${look.width}/${look.parent})`);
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
async function merged(p) {
 await boot(p); const before=await call(p,'idea_read',{id:A});
 await action(p,'ideas-merge'); const other=await p.getByTestId('ideas-pick-row').first().getAttribute('data-idea');
 const into=await call(p,'idea_read',{id:other});
 await p.getByTestId('ideas-pick-row').first().click(); await p.getByTestId('ideas-pick-confirm').click();
 await p.waitForFunction(id=>document.querySelector('[data-testid=main-doc]')?.dataset.doc===id,other);
 await p.getByTestId('ideas-undo').waitFor();
 assert.equal(await live(p,A),false,'A is merged away'); assert.ok((await call(p,'idea_read',{id:other})).content.length>into.content.length);
 return {before,other,into};
}
async function mergeUndo(p) {
 const {before,other,into}=await merged(p);
 await p.getByTestId('ideas-undo').click();
 await p.waitForFunction(()=>!document.querySelector('[data-testid=ideas-undo]'));
 assert.equal((await call(p,'idea_read',{id:A})).content,before.content,'A is back as it was');
 assert.equal((await call(p,'idea_read',{id:other})).content,into.content,'B lost the merged text');
}
async function undoAfterEdit(p) {
 const {other}=await merged(p);
 const d=await call(p,'idea_read',{id:other}); await call(p,'idea_write',{id:other,expectedMtime:d.mtime_ms,content:d.content+'\nA later edit.\n'});
 await p.waitForTimeout(50); await p.getByTestId('ideas-undo').click(); await p.getByTestId('idea-act-notice').waitFor();
 assert.match(await p.getByTestId('idea-act-notice').innerText(),/changed after this action/);
 assert.equal(await live(p,A),false,'Undo wrote nothing');
 assert.ok((await call(p,'idea_read',{id:other})).content.includes('A later edit.'),'the later edit stays');
}
async function undoSourceBack(p) {
 const {other}=await merged(p);
 const v=(await call(p,'idea_versions',{id:A}))[0]; const back=await call(p,'idea_restore',{id:A,version:v.version});
 await call(p,'idea_write',{id:A,expectedMtime:back.mtime_ms,content:back.content+'\nEdited after restoring by hand.\n'});
 await p.getByTestId('ideas-undo').click(); await p.getByTestId('idea-act-notice').waitFor();
 assert.match(await p.getByTestId('idea-act-notice').innerText(),/is back since this action/);
 assert.ok((await call(p,'idea_read',{id:A})).content.includes('Edited after restoring by hand.'),'the hand-restored text is not written over');
 void other;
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
 await boot(p); await action(p,'ideas-combine'); const other=await p.getByTestId('ideas-pick-row').first().getAttribute('data-idea');
 const [a,b]=[await call(p,'idea_read',{id:A}),await call(p,'idea_read',{id:other})];
 await p.getByTestId('ideas-pick-row').first().click();
 await p.getByTestId('ideas-combine-title').fill('Together in main'); await p.getByTestId('ideas-combine-go').click();
 await p.waitForFunction(()=>document.querySelector('[data-testid=idea-title]')?.textContent.includes('Together in main'));
 const made=(await call(p,'ideas_list')).ideas.find(i=>i.title==='Together in main'); assert.ok(made);
 assert.deepEqual([await live(p,A),await live(p,other)],[false,false],'both sources are combined away');
 await p.getByTestId('ideas-undo').click(); await p.waitForFunction(()=>!document.querySelector('[data-testid=ideas-undo]'));
 assert.equal(await live(p,made.id),false,'the combined idea is gone');
 assert.equal((await call(p,'idea_read',{id:A})).content,a.content,'A is back as it was');
 assert.equal((await call(p,'idea_read',{id:other})).content,b.content,'B is back as it was');
}
const cmState=(p)=>p.evaluate(()=>{const el=document.querySelector('[data-testid=main-doc] .cm-content'),sel=getSelection();
 const inside=!!el&&el.contains(document.activeElement)&&!!sel&&sel.rangeCount>0&&el.contains(sel.anchorNode);
 return {focus:!!el&&el.contains(document.activeElement),sel:inside?sel.toString():null,text:el?.textContent??''};});
async function relateKeeps(p) {
 // An act that leaves the text as it was keeps the editor: caret, selection, undo, focus (review of 3e15e502, should-fix 1).
 await boot(p); const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click();
 await p.keyboard.press('Meta+End'); await p.keyboard.type(' kept'); await p.keyboard.press('Shift+ArrowLeft'); await p.keyboard.press('Shift+ArrowLeft');
 await p.waitForTimeout(1500); const before=await cmState(p); assert.equal(before.sel,'pt','a selection to keep');
 const rel=await call(p,'idea_related',{id:A}); await action(p,'ideas-relate');
 const target=(await p.getByTestId('ideas-pick-row').evaluateAll(ns=>ns.map(n=>n.dataset.idea))).find(id=>!rel.some(r=>r.id===id));
 await p.locator(`[data-testid=ideas-pick-row][data-idea='${target}']`).click();
 await p.locator(`[data-testid=ideas-related-chip][data-idea='${target}']`).waitFor(); await p.waitForTimeout(300);
 const after=await cmState(p);
 assert.ok(after.focus,'the editor has the keyboard again');
 assert.equal(after.sel,'pt','the selection survives a Relate');
 await p.keyboard.press('Meta+z'); await p.waitForTimeout(100);
 assert.ok(!(await cmState(p)).text.includes(' kept'),'its undo history survives: Undo takes back what was typed before the act');
}
async function adoptNow(p) {
 // The poll is slow here (5 s): the act's own answer must reach the editor (finding 1).
 await boot(p,'&ideastick=5000'); const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click();
 await p.keyboard.press('Meta+End'); await p.keyboard.press('ArrowUp'); await p.keyboard.press('Home'); await p.keyboard.press('Shift+End');
 await action(p,'ideas-split'); await p.getByTestId('ideas-split-title').fill('Adopted at once'); await p.getByTestId('ideas-split-go').click();
 const t0=Date.now(); await p.waitForFunction(()=>/\[Adopted at once\]\(idea:/.test(document.querySelector('[data-testid=main-doc] .cm-content')?.textContent??''),null,{timeout:1500});
 const ms=Date.now()-t0;
 await cm.click(); await p.keyboard.press('Meta+End'); await p.keyboard.type(' typed right after');
 await p.waitForTimeout(5500);
 const d=await call(p,'idea_read',{id:A});
 assert.ok(/\[Adopted at once\]\(idea:/.test(d.content)&&d.content.includes('typed right after'),`the link and the typing are both on disk (${ms} ms to show)`);
 assert.equal(await p.getByTestId('ideas-conflict').count(),0,'no conflict');
}
async function drainPane(p) {
 // The other idea of a Merge is open in a pane window with text not saved (finding 2).
 await boot(p); const b=(await others(p))[0]; const w=await popOut(p,b);
 await w.evaluate(()=>window.__mock.ideaFailWrites('Read-only disk'));
 const cm=w.locator('[data-testid=main-doc] .cm-content'); await cm.click(); await w.keyboard.press('Meta+End'); await w.keyboard.type(' typed in the pane');
 await p.waitForFunction(id=>document.querySelector('[data-testid=main-doc]')?.dataset.doc===id,A);
 await action(p,'ideas-merge'); await p.locator(`[data-testid=ideas-pick-row][data-idea='${b}']`).click(); await p.getByTestId('ideas-pick-confirm').click();
 await p.getByTestId('idea-act-notice').waitFor({timeout:6000});
 assert.match(await p.getByTestId('idea-act-notice').innerText(),/is open with text that is not saved/,'refused in the pane\'s words');
 assert.equal(await live(p,A),true,'nothing merged');
 await w.evaluate(()=>window.__mock.ideaFailWrites(null));
 await action(p,'ideas-merge'); await p.locator(`[data-testid=ideas-pick-row][data-idea='${b}']`).click(); await p.getByTestId('ideas-pick-confirm').click();
 for(const t0=Date.now();await live(p,A);await p.waitForTimeout(100)) assert.ok(Date.now()-t0<8000,'the merge ran once the pane answered');
 const wb=(await call(w,'idea_read',{id:b})).content; assert.ok(wb.includes('typed in the pane'),'the pane saved its text before the merge ran '+JSON.stringify({tail:wb.slice(-60),ed:(await cm.textContent()).slice(-60),readA:await call(p,'idea_read',{id:A}).then(d=>[d.id,d.merged??null],e=>String(e)),notice:await p.locator('[data-testid=idea-act-notice]').allTextContents(),undo:await p.getByTestId('ideas-undo').count(),mainDoc:await p.getByTestId('main-doc').getAttribute('data-doc').catch(()=>null),ls:await p.evaluate(()=>Object.entries(localStorage).filter(([k])=>k.startsWith('wt.ideas.dra')).map(([k,v])=>k.slice(0,22)+' '+v.slice(0,100)))}));
 await w.getByTestId('ideas-undo').waitFor({timeout:6000}); // …and offers the merge's Undo where B is open
}
async function companionDrain(p) {
 // The Ideas window's own Merge saves the other idea where it is open first (review of 3e15e502, should-fix 3).
 await boot(p); await p.evaluate(()=>window.__mock.ideaFailWrites('Read-only disk'));
 const cm=p.locator('[data-testid=main-doc] .cm-content'); await cm.click(); await p.keyboard.press('Meta+End'); await p.keyboard.type(' typed in main');
 // A page this context may open (one made by browser.newPage cannot open another): the Ideas window.
 const [c]=await Promise.all([p.waitForEvent('popup'),p.evaluate(u=>{window.open(u,'_blank');},`${base}/companion/index.html?ideas=seed`)]);
 c.setDefaultTimeout(4000); await c.waitForSelector('[data-testid=ideas-rows] li');
 const b=(await others(c))[0]; await c.click(`[data-idea='${b}'] button.ix-row-main`); await c.locator('.cm-content').waitFor();
 const merge=async()=>{ await c.locator('[data-testid=ideas-doc] .ix-head button',{hasText:'Merge into…'}).click();
  await c.locator(`[data-testid=ideas-pick-row][data-idea='${A}']`).click(); await c.getByTestId('ideas-pick-confirm').click(); };
 await merge();
 await c.waitForFunction(()=>/is open with text that is not saved/.test(document.querySelector('[data-testid=ideas-notice]')?.textContent??''),null,{timeout:8000});
 assert.equal(await live(c,b),true,'nothing merged while main could not save');
 await p.evaluate(()=>window.__mock.ideaFailWrites(null));
 await merge();
 for(const t0=Date.now();await live(c,b);await c.waitForTimeout(100)) assert.ok(Date.now()-t0<8000,'the merge ran once main answered');
 assert.ok((await call(p,'idea_read',{id:A})).content.includes('typed in main'),'main saved its text before the merge ran');
}
async function undoFromPane(p) {
 // A Merge done in a pane window: Undo is offered where the survivor is (finding 4).
 await boot(p); const b=(await others(p))[0]; const w=await popOut(p,A);
 await w.getByTestId('doc-menu-open').click(); await w.getByTestId('ideas-merge').click();
 await w.locator(`[data-testid=ideas-pick-row][data-idea='${b}']`).click(); await w.getByTestId('ideas-pick-confirm').click();
 await w.getByTestId('pane-gone').waitFor({timeout:6000});
 if(!(await p.$('[data-testid=ideas-drawer]'))) await p.getByTestId('ideas-rail').click();
 await p.getByTestId('drawer-all').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=all] [data-idea='${b}'] [data-testid=drawer-row-open]`).first().click();
 await p.waitForFunction(id=>document.querySelector('[data-testid=main-doc]')?.dataset.doc===id,b);
 await p.getByTestId('ideas-undo').waitFor({timeout:3000});
}
const fails=(p,cmd,why)=>p.evaluate(([cmd,why])=>{const t=window.__TAURI_INTERNALS__,inv=t.invoke.bind(t);t.invoke=(c,a,o)=>c===cmd?Promise.reject(why):inv(c,a,o);},[cmd,why]);
async function mergePopped(p) {
 // Merging into an idea that is out in a pane window: main moves to its card, not left on the removed one.
 await boot(p); const b=(await others(p))[0]; await popOut(p,b);
 await p.waitForFunction(id=>document.querySelector('[data-testid=main-doc]')?.dataset.doc===id,A);
 await action(p,'ideas-merge'); await p.locator(`[data-testid=ideas-pick-row][data-idea='${b}']`).click(); await p.getByTestId('ideas-pick-confirm').click();
 for(const t0=Date.now();await live(p,A);await p.waitForTimeout(100)) assert.ok(Date.now()-t0<8000,'the merge ran');
 await p.getByTestId('popped-card').waitFor({timeout:3000});
 assert.equal(await p.getByTestId('main-doc').count(),0,'main mounts no editor of the popped idea');
 assert.ok(!(await p.getByTestId('idea-act-notice').allTextContents()).some(t=>/no idea has the id/.test(t)),'no notice about the removed idea');
}
async function startError(p) {
 // A Start the engine refuses says the engine's reason in its dialog, not "could not be saved".
 await boot(p); const d=await call(p,'plan_make',{ideas:[A]});
 await call(p,'idea_write',{id:d.id,expectedMtime:d.mtime_ms,content:d.content+'\n## Projects\n- worktrees (registered)\n\n## Work\n### First\nproject: worktrees\nbranch: feat/ideas-start-error\nbrief: Do the first thing.\n'});
 await p.getByTestId('ideas-rail').click(); await p.getByTestId('drawer-all').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=all] [data-idea='${d.id}'] [data-testid=drawer-row-open]`).click();
 await p.getByTestId('plan-panel').waitFor();
 await fails(p,'plan_start','the disk is full');
 await p.getByTestId('plan-review').first().click(); await p.getByTestId('start-brief').fill('Refused.'); await p.getByTestId('start-go').click();
 await p.getByTestId('start-error').waitFor();
 const t=await p.getByTestId('start-error').innerText();
 assert.ok(/the disk is full/.test(t)&&!/could not be saved/.test(t),`the dialog says the engine's reason: ${t}`);
}
async function undoRecordNav(p) {
 // A merge that succeeds goes to the survivor even when its Undo cannot be recorded, and says so there.
 await boot(p); await fails(p,'idea_versions','the versions are not readable');
 await action(p,'ideas-merge'); const other=await p.getByTestId('ideas-pick-row').first().getAttribute('data-idea');
 await p.getByTestId('ideas-pick-row').first().click(); await p.getByTestId('ideas-pick-confirm').click();
 await p.waitForFunction(id=>document.querySelector('[data-testid=main-doc]')?.dataset.doc===id,other,{timeout:3000});
 await p.getByTestId('idea-act-notice').waitFor();
 assert.match(await p.getByTestId('idea-act-notice').innerText(),/versions are not readable/);
 assert.equal(await p.getByTestId('ideas-undo').count(),0);
}
async function drawerPopped(p) {
 // Relate… from the drawer on a popped-out idea opens its picker in that window (finding 9).
 await boot(p); const w=await popOut(p,A);
 if(!(await p.$('[data-testid=ideas-drawer]'))) await p.getByTestId('ideas-rail').click();
 await p.locator(`[data-scope=unlinked] [data-idea='${A}'] [data-testid=drawer-row-menu]`).click();
 await p.getByTestId('drawer-menu-relate').click();
 await w.getByTestId('ideas-pick').waitFor({timeout:4000});
 assert.equal(await p.locator('.ctxmenu').count(),0,'the drawer menu closed');
}
async function paneBetaOff(p) {
 // An idea window with the Ideas beta off offers no act (finding 10).
 await p.addInitScript(()=>sessionStorage.setItem('wt-mock-ui-state',JSON.stringify({settings_rev:5,beta_ideas:false})));
 await p.goto(`${base}/pane.html?ideas=seed#pane=${encodeURIComponent('idea:'+A)}`);
 await p.locator('[data-testid=main-doc] .cm-content').waitFor({timeout:6000});
 await p.getByTestId('doc-menu-open').click(); await p.waitForTimeout(100);
 assert.equal(await p.getByTestId('ideas-merge').count(),0,'no Merge with the beta off');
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
 for(const [label,test] of Object.entries({relate,plan,mergeUndo,undoAfterEdit,undoSourceBack,splitCopy,splitMove,adoptNow,link,work,combine,failedSave,staleSplit,drawerAction,relateKeeps,drainPane,companionDrain,undoFromPane,mergePopped,startError,undoRecordNav,drawerPopped,paneBetaOff}).filter(([label])=>!process.env.IDEAS_CASE || process.env.IDEAS_CASE.split(",").includes(label))) {
  const page=await browser.newPage({viewport:{width:1400,height:900}});
  try{await test(page,name);console.log(`PASS ${name} ${label}`)}catch(e){failures++;console.log(`FAIL ${name} ${label}: ${e.message}`)}finally{await page.close()}
 }
 await browser.close();
}
process.exitCode=failures?1:0;
