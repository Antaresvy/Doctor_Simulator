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
        const denied = await context.newPage();
        denied.setDefaultTimeout(4000);
        const disk = await save();
        await denied.addInitScript(() => {
            if (!sessionStorage.getItem('retry')) {
                sessionStorage.setItem('retry','1');
                Storage.prototype.getItem = () => { throw new DOMException('denied','SecurityError'); };
            }
        });
        await denied.goto(url);
        await denied.waitForSelector('#btnRetryLoad, .modal-panel');
        assert.equal(await denied.locator('#appRoot #btnRetryLoad').count(),1);
        assert.deepEqual(await save(),disk);
        await denied.click('#btnRetryLoad');
        await denied.waitForSelector('#btnContinue:enabled');
        assert.deepEqual(await save(),disk);
        await denied.close();
        const load = async game => {
            await p.evaluate(([k,v]) => localStorage.setItem(k,JSON.stringify(v)),[key,game]);
            await p.reload();
            await p.click('#btnContinue');
            await p.waitForSelector('#btnDoctor');
        };
        const click = async selector => {
            await p.click(selector);
            await p.evaluate(async () => { await sequence; });
        };
        const cases = (await act(p,{kind:'view'})).cases;
        await p.evaluate(([k,v]) => localStorage.setItem(k,JSON.stringify(v)),
            [key,{...base,settings:{...base.settings,language:'en'}}]);
        await p.reload();
        await click('#btnCampaign');
        assert.equal(await p.locator('#btnDiffNext').innerText(),'Next');
        assert.match(await p.evaluate(() => t('settings.languageNote')), /partial/i);
        const scoring = await p.evaluate(() => {
            gameState.department = 'cardiology';
            gameState.mode = 'endless';
            return buildTutorialScoringHtml();
        });
        assert.match(scoring,/查体\s*10/);
        assert.match(scoring,/无尽累计死亡\s*≥\s*3/);
        const wardIndex = cases.findIndex(c => c.wardPlan);
        await load({...base,patients:[{...base.patients[0],case:wardIndex,
            diagnosis:cases[wardIndex].correctDiagnosisId,correct:true}]});
        await p.evaluate(() => openWardPlanModal(gameState.patients[0]));
        assert.match(await p.locator('#wardPlanForm').innerText(),/仅选一种.*多选.*0 分/);
        await p.reload();
        await click('#btnCampaign');
        await click('#btnDiffNext');
        await p.focus('[data-dept="psychiatry"]');
        await p.keyboard.press('ArrowRight');
        const focused = await p.evaluate(() => document.activeElement.dataset.dept);
        assert.notEqual(focused,'psychiatry');
        await p.keyboard.press('Enter');
        assert.equal(await p.evaluate(() => gameState.department),focused);
        const patient = base.patients[0];
        const beds = Array.from({length:6},(_,i) => ({
            ...patient,slot:'wd-0'+(i+1),ward_plan_due_at:i===0 ? 530 : 0,
            surgery_until:i===1 ? 540 : 0
        }));
        await load({...base,patients:[patient,...beds]});
        await click('[data-slot="op-01"]');
        await click('#btnTransfer');
        await p.getByRole('button',{name:'加急腾床'}).click();
        assert.equal(await p.locator('[data-urgent-discharge-uid]').count(),4);
        await load({...base,patients:[beds[2]]});
        await click('[data-slot="wd-03"]');
        await click('#btnTransfer');
        assert.equal(await p.getByRole('button',{name:'申请转科'}).count(),1);
        await load({...base,settings:{...base.settings,hintsEnabled:false}});
        await click('[data-slot="op-01"]');
        for (const expected of [1,0]) {
            await click('#btnHudSettings');
            await click('[data-settings-tab=general]');
            await click('[data-setting=hintsEnabled]');
            await click('#settingsClose');
            await click('#btnDiag');
            assert.equal(await p.locator('.diag-option.hint-highlight').count(),expected);
            assert.equal(await p.evaluate(() => snapshot.used_hints),true);
            assert.equal(await p.evaluate(() => snapshot.score),(await save()).score);
            await click('#diagClose');
        }
        const idx = cases.findIndex(c => c.id === 'exp_psy_old_ledger');
        const seed = {...base,next_arrival:0,now:1019,patients:[{
            ...base.patients[0],case:idx,slot:'wd-01',admitted:true,correct:true,
            diagnosis:cases[idx].correctDiagnosisId,stabilized:true,outcome:'improved',
            treatment_tier:'referral',settled_score:45,name:'交接实验'
        }]};
        for (const route of ['campaign','manual','endless','switch']) {
            await load({...seed,mode:route === 'endless' ? 'endless' : 'campaign'});
            await click('#btnWait');
            assert.equal((await save()).phase,'handoff');
            await click('#btnNextAction');
            if (route === 'manual') await click('[data-stage="1"]');
            if (route === 'switch') {
                await click('#btnBriefBack');
                await click('[data-dept="cardiology"]');
            }
            if (route === 'switch' || route === 'endless') await click('#btnDeptNext');
            await click('#btnStartShift');
            await p.waitForSelector('#btnDoctor');
            const next = await save();
            assert.equal(next.level,route === 'manual' ? 1 : 2);
            assert.equal(next.department,route === 'switch' ? 'cardiology' : 'psychiatry');
            assert.equal(next.patients.filter(x => x.carried).length,
                ['campaign','endless'].includes(route) ? 1 : 0,route);
        }
        console.log('Handoff, manual selection and department changes passed');
        console.log('Concurrent and stale saves protected');
    } finally {
        await browser.close();
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
