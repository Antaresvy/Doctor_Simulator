const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {chromium} = require('playwright');

const url = pathToFileURL(path.join(__dirname, '..', 'index.html')).href;
const key = 'com.antares.clinic-in-session.web.demo-v1';
const settle = page => page.evaluate(async () => { await sequence; await sequence; });
async function click(page, selector) { await page.click(selector); await settle(page); }
async function close(page) {
    if (await page.locator('#modalClose:visible').count()) await click(page, '#modalClose');
}
async function state(page) {
    return page.evaluate(k => {
        const save = JSON.parse(localStorage.getItem(k));
        return {ui:{...gameState.settings}, engine:snapshot.settings, disk:save?.settings,
            used:snapshot.used_hints, diskUsed:save?.used_hints, now:snapshot.now,
            banner:!!document.querySelector('#clinicalHintBanner'), zoom:Number(getComputedStyle(document.documentElement).zoom),
            dialog:document.querySelector('.modal-panel h2')?.textContent};
    }, key);
}
async function assertSetting(page, name, value) {
    const s = await state(page);
    assert.deepEqual([s.ui[name],s.engine[name],s.disk[name]],[value,value,value],name+' must be committed in all three views');
    const toggle=page.locator(`[data-setting="${name}"]:visible`);
    if (await toggle.count()) assert.equal(await toggle.evaluate(e=>e.classList.contains('on')),Boolean(value),name+' toggle');
    return s;
}
async function settings(page, tab='general') {
    await click(page, await page.locator('#btnHudSettings:visible').count() ? '#btnHudSettings' : '#btnSettings');
    await click(page, '[data-settings-tab="'+tab+'"]');
}
async function start(page) {
    await page.evaluate(async()=>await dispatch({kind:'start',mode:'campaign',difficulty:'normal',department:'psychiatry',level:1}));
    await page.waitForSelector('#btnHudSettings');
}
async function failOnce(page) {
    await page.evaluate(k=>{
        const orig=Storage.prototype.setItem;
        Storage.prototype.setItem=function(name,value) {
            if(name===k){Storage.prototype.setItem=orig;throw new DOMException('test quota','QuotaExceededError');}
            return orig.call(this,name,value);
        };
    },key);
}
async function boot(context) {
    const page=await context.newPage();
    page.setDefaultTimeout(12000);
    await page.goto(url);
    await page.waitForSelector('#btnCampaign');
    return page;
}
async function zoomTest(context) {
    const p=await boot(context);await settings(p,'display');
    for(const val of [125,125,100,125]){
        await click(p,`[data-seg-key=fontScale][data-seg-val="${val}"]`);
        await p.waitForTimeout(150);
        const s=await assertSetting(p,'fontScale',val);
        console.log('zoom',val,s.zoom);
        assert.equal(s.zoom,val/100,'CSS zoom must match confirmed scale, including same value');
    }
    await p.reload();await p.waitForSelector('#btnCampaign');await settle(p);
    assert.equal((await state(p)).zoom,1.25,'reload uses saved zoom');
    await p.close();
}
(async()=>{
    const browser=await chromium.launch();
    try {
        const context=await browser.newContext({offline:true,reducedMotion:'reduce',viewport:{width:1366,height:850}});
        try { await zoomTest(context); console.log('zoom PASS'); } finally { await context.close(); }
    } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
