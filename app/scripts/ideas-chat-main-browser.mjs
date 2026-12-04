// Conversations hosted in main: exact workspace targets, history, document
// identity, starts/refusals and edits through the real idea chat door.
import assert from 'node:assert/strict';
const {chromium,webkit}=await import(process.env.PLAYWRIGHT_MODULE??'playwright');
const base=process.env.IDEAS_MOCK_URL??'http://localhost:1478';
const A='01JC8Z4K3M9QX2T7VB00000901', C1='01JC8Z4K3M9QX2T7VB0000C001', C2='01JC8Z4K3M9QX2T7VB0000C002';
const call=(p,c,a={})=>p.evaluate(([cmd,args])=>window.__TAURI_INTERNALS__.invoke(cmd,args),[c,a]);
async function boot(p,seed=false,side='right') {
 p.setDefaultTimeout(4000);
 await p.addInitScript((side)=>sessionStorage.setItem('wt-mock-ui-state',JSON.stringify({settings_rev:5,nav_pinned:true,nav_view:'workspaces',beta_ideas:true,beta_workspace_chats:true,restore_last:false,dock_side:side})),side);
 await p.goto(`${base}/?ideas=seed&workspaces=1&folding=0&ideareply=150&ideastick=100${seed?'&ideaconvs=1':''}`);
 await p.getByTestId('ws-name').first().waitFor();
}
async function alone(p) {
 await p.getByTestId('ideas-rail').click();
 await p.locator(`[data-testid=ideas-drawer] [data-scope=unlinked] [data-idea='${A}'] [data-testid=drawer-row-open]`).click();
 await p.getByTestId('idea-view').waitFor();
 await p.locator('[data-testid=main-doc] .cm-content').waitFor();
}
async function cur(p,id) { await p.waitForFunction((id)=>document.querySelector('[data-testid=idea-chat]')?.dataset.conv===id,id); }
async function workspaceExact(p) {
 await boot(p,true);
 await p.locator(`[data-testid=ws-idea-conv-row][data-conv='${C2}']`).first().click();
 await p.getByTestId('idea-view').waitFor(); await cur(p,C2);
 assert.equal(p.context().pages().length,1,'workspace pick stays in main');
 await p.getByTestId('idea-conv-ended').waitFor();
 await p.waitForTimeout(700); // history intentionally coalesces visits within 600ms
 await p.getByTestId('idea-conv-menu').click();
 await p.locator(`[data-testid=idea-conv-list] [data-conv='${C1}']`).click(); await cur(p,C1);
 await p.keyboard.press('Meta+['); await cur(p,C2);
 await p.keyboard.press('Meta+]'); await cur(p,C1);
}
async function startAndEdit(p,name) {
 await boot(p); await alone(p);
 assert.equal(await p.getByTestId('idea-chat').count(),0,'document fills room before a conversation opens');
 await p.evaluate(()=>window.__heldDoc=document.querySelector('[data-testid=main-doc]'));
 await p.getByTestId('idea-conversation-new').click();
 await p.getByTestId('chat-field').waitFor();
 await p.getByTestId('chat-field').fill('please add a line about GPU transcoding'); await p.getByTestId('chat-field').press('Enter');
 await p.getByTestId('chat-prompt').waitFor();
 await p.getByTestId('chat-choice-1').click(); await p.getByTestId('chat-send-answer').click();
 await p.waitForFunction(()=>document.querySelector('[data-testid=main-doc] .cm-content')?.textContent.includes('please add a line about GPU transcoding'));
 assert.ok(await p.evaluate(()=>window.__heldDoc===document.querySelector('[data-testid=main-doc]')),'conversation did not remount document');
 const box=await p.getByTestId('idea-chat').boundingBox(), doc=await p.getByTestId('main-doc').boundingBox();
 assert.ok(box.width>260 && doc.width>200 && doc.x>=box.x+box.width-1,JSON.stringify({box,doc}));
 if(process.env.IDEAS_SCREENSHOTS) await p.screenshot({path:`${process.env.IDEAS_SCREENSHOTS}/idea-chat-main-${name}.png`});
 console.log(`${name} chat/document geometry ${JSON.stringify({box,doc})}`);
 await p.waitForTimeout(700);
 await p.getByTestId('ideas-chat-toggle').click(); assert.equal(await p.getByTestId('idea-chat').count(),0);
 await p.keyboard.press('Meta+['); await p.getByTestId('idea-chat').waitFor();
}
async function startRefused(p) {
 await boot(p); await alone(p);
 await p.evaluate(()=>window.__mock.refuseStarts(1));
 await p.getByTestId('idea-conversation-new').click();
 await p.getByTestId('idea-conv-error').waitFor();
 assert.match(await p.getByTestId('idea-conv-error-short').textContent(),/Could not start: 4 agents/);
 await p.getByTestId('idea-conv-first').click(); await p.getByTestId('chat-field').waitFor();
 assert.equal(await p.getByTestId('idea-conv-error').count(),0);
}
async function quoteSelection(p) {
 await boot(p); await alone(p);
 await p.getByTestId('idea-conversation-new').click(); await p.getByTestId('chat-field').waitFor();
 await p.locator('[data-testid=main-doc] .cm-content').click();
 await p.keyboard.press('Meta+Home'); await p.keyboard.press('ArrowDown'); await p.keyboard.press('Home'); await p.keyboard.press('Shift+End');
 await p.getByTestId('chat-quote').waitFor();
 const quoted=await p.getByTestId('chat-quote').innerText(); assert.ok(quoted.includes('Quoting line'));
 await p.getByTestId('chat-field').fill('What does this mean?'); await p.getByTestId('chat-field').press('Enter');
 await p.waitForFunction(()=>window.__mock.ideaSends().length===1);
 const sent=await p.evaluate(()=>window.__mock.ideaSends()[0]);
 assert.ok(sent.text.startsWith('> from *Jellyfin on the home server*, line '),sent.text);
 assert.ok(sent.text.includes('What does this mean?'));
 await p.getByTestId('chat-quote-offer').waitFor();
}
async function railActions(p) {
 await boot(p,true);
 await p.locator(`[data-testid=ws-idea-conv-row][data-conv='${C2}']`).first().click(); await cur(p,C2);
 await p.locator(`[data-testid=idea-rail-resume][data-conv='${C2}']`).click(); await p.getByTestId('chat-field').waitFor();
 await p.locator(`[data-testid=idea-rail-rename][data-conv='${C2}']`).click();
 await p.getByTestId('idea-conv-rename-input').fill('Renamed from rail'); await p.getByTestId('idea-conv-rename-input').press('Enter');
 await p.waitForFunction(()=>document.querySelector('[data-testid=idea-conv-menu]')?.textContent.includes('Renamed from rail'));
 await p.locator(`[data-testid=idea-rail-remove][data-conv='${C2}']`).click();
 await p.getByTestId('idea-conv-remove').click(); assert.match(await p.getByTestId('idea-conv-remove').innerText(),/Remove this conversation/);
 await p.getByTestId('idea-conv-remove').click();
 await p.waitForFunction((id)=>!window.__mock.ideaConvs('01JC8Z4K3M9QX2T7VB00000901').some(c=>c.id===id),C2);
}
async function mirroredTerminal(p) {
 await boot(p,true,'left');
 await p.locator(`[data-testid=ws-idea-conv-row][data-conv='${C1}']`).first().click(); await cur(p,C1);
 const before=await p.getByTestId('main-doc').boundingBox(), chat=await p.getByTestId('idea-chat').boundingBox();
 assert.ok(before.x+before.width<=chat.x+1,JSON.stringify({before,chat}));
 await p.getByTestId('idea-conv-terminal').click(); await p.getByTestId('idea-term').waitFor();
 const term=await p.getByTestId('idea-term').boundingBox(); assert.ok(term.width>250&&term.height>100,JSON.stringify(term));
 assert.deepEqual(await p.getByTestId('main-doc').boundingBox(),before,'terminal opening does not move the document');
 await p.getByTestId('idea-term-bar').press('ArrowUp');
 assert.ok((await p.getByTestId('idea-term').boundingBox()).height>term.height);
 await p.getByTestId('idea-term-hide').click(); assert.equal(await p.getByTestId('idea-term').count(),0);
}
async function removeLast(p) {
 await boot(p); await alone(p); await p.waitForTimeout(700); await p.getByTestId('idea-conversation-new').click(); await p.getByTestId('chat-field').waitFor();
 await p.getByTestId('idea-conv-menu').click();
 await p.getByTestId('idea-conv-remove').click(); await p.getByTestId('idea-conv-remove').click();
 await p.waitForFunction(()=>!document.querySelector('[data-testid=idea-chat]'));
 assert.equal((await call(p,'idea_conversations',{id:A})).conversations.length,0);
 const targets=await p.locator('[data-testid=nav-back]:visible, [data-testid=nav-forward]:visible').evaluateAll(nodes=>nodes.map(n=>n.title));
 assert.ok(targets.every(t=>!t.includes('a conversation')),JSON.stringify(targets));
 await p.getByTestId('main-doc').waitFor();
}
let failed=0;
for(const [name,engine] of Object.entries({chromium,webkit})) {
 const browser=await engine.launch();
 for(const fn of [workspaceExact,startAndEdit,startRefused,quoteSelection,railActions,mirroredTerminal,removeLast]) {
  if(process.env.CHAT_CASES&&!process.env.CHAT_CASES.split(',').includes(fn.name))continue;
  const p=await browser.newPage({viewport:{width:1600,height:900}});
  try {await fn(p,name);console.log(`PASS ${name} ${fn.name}`);}catch(e){failed++;console.error(`FAIL ${name} ${fn.name}: ${e.stack}`);}finally{await p.close();}
 }
 await browser.close();
}
process.exitCode=failed?1:0;
