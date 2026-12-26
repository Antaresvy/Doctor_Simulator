const {chromium} = require('playwright');
const assert = require('node:assert/strict');
const url = require('node:url').pathToFileURL(__dirname+'/../index.html').href;
const key = 'com.antares.clinic-in-session.web.demo-v1';

(async () => {
    const browser = await chromium.launch();
    try {
        const context = await browser.newContext({offline:true, reducedMotion:'reduce'});
        async function open() {
            const tab = await context.newPage();
            tab.setDefaultTimeout(10000);
            await tab.goto(url);
            await tab.waitForSelector('#btnCampaign');
            return tab;
        }
        const p = await open();
        const q = await open();
        const act = (tab, a) => tab.evaluate(a => window.__TAURI__.core.invoke('action',{a}), a);
        const save = () => p.evaluate(k => JSON.parse(localStorage.getItem(k)), key);
        const start = {kind:'start',mode:'campaign',difficulty:'normal',department:'psychiatry',level:1};
        const race = await Promise.allSettled([act(p,start), act(q,{...start,level:2,mode:'endless'})]);
        assert.equal(race.filter(x => x.status === 'fulfilled').length,1);
        assert.match(race.find(x => x.status === 'rejected').reason.message,/其他页面/);
        await q.close();
        await p.reload();
        await p.waitForSelector('#btnCampaign');
        await act(p,start);
        const base = await save();
        const stale = await open();
        await act(p,{kind:'standby_until_event'});
        const newer = await save();
        assert(newer.now > base.now);
        await assert.rejects(act(stale,{kind:'physical',i:0}), /其他页面/);
        assert.deepEqual(await save(),newer);
        await stale.close();
        console.log('Concurrent and stale saves protected');
    } finally {
        await browser.close();
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
