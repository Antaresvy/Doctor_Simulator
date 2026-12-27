// Real game actions in isolated offline Chrome; seed only a single initial case
// and the random value for the existing discharge recurrence.
'use strict';
const assert = require('node:assert/strict');
const path = require('node:path');
const {pathToFileURL} = require('node:url');
const {launchClinicBrowser,createClinicContext,settleAction} = require('./support/browser.cjs');
const url = pathToFileURL(path.resolve(__dirname,'../index.html')).href;
const key = 'com.antares.clinic-in-session.web.demo-v1';

async function run(browser,width,height) {
    const touch = width < 1024;
    const context = await createClinicContext(browser,{viewport:{width,height}, isMobile:touch,
        hasTouch:touch, offline:true, reducedMotion:'reduce'});
    try {
        const page=await context.newPage();
        page.setDefaultTimeout(10000);
        const errors=[];
        page.on('pageerror', e=>errors.push(e.message));
        const click=s=>page.locator(s).first()[touch?'tap':'click']();
        const settle=()=>settleAction(page);
        const state=()=>page.evaluate(()=>snapshot.patients[0]);
        const ledger=()=>page.evaluate(()=>({score:snapshot.score,coins:snapshot.coins,rating:snapshot.rating,
            stats:snapshot.stats,report:snapshot.patients[0].report}));
        const load=async () => {
            await page.reload();
            await click('#btnContinue');
            await page.waitForSelector('#btnDoctor');
        };
        const pick=async () => {
            await click('[data-slot="op-01"]');
            await page.waitForSelector('#btnDrug');
            if(touch) await page.waitForSelector('#leftNarrative.drawer-open');
        };
        const diagnose=async (id,correct) => {
            await click('#btnDiag'); await click('[data-diag-id="'+id+'"]'); await click('#diagConfirm'); await settle();
            assert.equal((await state()).correct,correct);
        };
        const order=async (kind,ids) => {
            await click(kind==='drug'?'#btnDrug':'#btnDevice');
            for(const id of ids) await click('[data-'+kind+'-choice="'+id+'"]');
            await click(kind==='drug'?'#drugConfirm':'#devConfirm'); await settle();
        };
        const closeDrawer=async()=>{
            if(touch && await page.locator('#btnCloseDrawer').isVisible()) await click('#btnCloseDrawer');
        };
        const wait=async()=>{
            await closeDrawer();
            if(touch) await click('#btnMobileMore');
            await click('#btnWait'); await settle();
        };
        const finish=async()=>{
            await closeDrawer();
            if(touch) await click('#btnMobileMore');
            await click('#btnMenuLeave');
            await page.getByRole('button',{name:'提前离岗',exact:true})[touch?'tap':'click']();
            await settle();
            const before=await ledger();
            await click('#btnShiftReview');
            await page.waitForSelector('#reviewPatientChart');
            assert.deepEqual(await ledger(),before,'review must not settle or score a visit');
        };
        await page.goto(url);
        for(const sel of ['#btnCampaign','[data-diff=hard]','#btnDiffNext','[data-dept=psychiatry]',
            '#btnDeptNext','#btnTutorialDecline','#btnStartShift']) await click(sel);
        await page.waitForSelector('#btnDoctor'); await settle();
        const c=await page.evaluate(key=>{
            const idx=snapshot.cases.findIndex(c=>c.id==='psy_nms_01'), c=snapshot.cases[idx];
            const g=JSON.parse(localStorage.getItem(key)), base=g.patients.find(p=>p.status==='active');
            g.patients=[{...base,case:idx,variant:0,slot:'op-01',status:'active',critical:true,
                countdown:55,critical_rescue_extension_used:false,stabilized:false,unstable:false,
                spawn:1020,visit:1020,progression:0,deterioration:25,complexity:c.initialComplexity,
                severity:5,admitted:false,needs_admission:true,outcome:'',diagnosis:'',correct:null,
                drugs:[],devices:[],drugs_confirmed:false,devices_confirmed:false}];
            Object.assign(g,{mode:'endless',level:2,now:1020,end:1920,next_arrival:0,
                tutorial:false,critical_enabled:true,notices:[],notice_log:[],next_notice_id:0});
            g.settings.hintsEnabled=false;
            localStorage.setItem(key,JSON.stringify(g));
            return c;
        },key);
        await load(); await pick(); await diagnose(c.correctDiagnosisId,true);
        // A wrong surgery followed by successful treatment makes the actual discharge
        // monitor eligible for automatic same-record return.
        await click('#btnSurgery'); await click('[data-surgery-id="craniotomy_hematoma"]');
        await click('#surgeryConfirm'); await settle();
        for(let n=0;(await state()).surgery_until>0;n++) {
            assert(n<10,'operation did not complete');
            await wait();
        }
        await pick();
        await order('drug',c.correctDrugIds); await order('device',c.correctDeviceIds);
        await click('#btnFinishDiagnosis'); await settle();
        const prior=(await state()).report;
        assert.equal(prior.diagnosisReview.isCorrect,true);
        assert.equal(prior.finalDrugs.length,3);
        assert.equal((await state()).monitor.shouldDeteriorate,true);
        // Choose the actual recurrence branch without waiting for a lucky draw.
        await page.evaluate(key=>{
            const g=JSON.parse(localStorage.getItem(key));
            g.patients[0].monitor.returnRoll=0;
            localStorage.setItem(key,JSON.stringify(g));
        },key);
        await load(); await wait(); await pick();
        assert.equal((await state()).returns,1);
        assert.equal((await state()).status,'active');
        await diagnose('heat_stroke',false);
        await order('drug',['ns_iv','lorazepam']); await order('device',c.correctDeviceIds);
        const active=(await state());
        assert.deepEqual(active.report,prior);
        assert.deepEqual(active.settled_drugs.sort(),['lorazepam','ns_iv']);
        const before=await page.evaluate(key=>localStorage.getItem(key),key);
        await finish();
        const diag=page.locator('.review-detail .diagnosis-picked');
        assert.match(await diag.innerText(),/中暑（有误）/);
        assert.match(await diag.getAttribute('class'),/diagnosis-missed/);
        assert.equal(await page.locator('.review-score-pill').innerText(),'本次未结算');
        assert.match(await page.locator('.review-list-sub').innerText(),new RegExp('本次未结算.*上次离院 '+prior.totalScore));
        assert.equal(await page.getByRole('heading',{name:'上次离院加减分明细'}).count(),1);
        assert.match(await page.locator('.review-detail').innerText(),new RegExp('以下为上次离院.*'+prior.totalScore+' 分'));
        assert(await page.evaluate(()=>document.documentElement.scrollWidth <= innerWidth));
        const drugRow=page.locator('.review-detail .review-kv').filter({has:page.locator('strong',{hasText:'治疗用药'})});
        assert.match(await drugRow.innerText(),/劳拉西泮/);
        assert.doesNotMatch(await drugRow.innerText(),/地西泮/);
        assert.deepEqual((await state()).report,prior);
        // Explicit historical detail uses the original discharge report.
        const historicalLedger=await ledger();
        await page.evaluate(()=>openCompletenessDetailModal(snapshot.patients[0].report,gameState.patients[0]));
        const modal=page.locator('.completeness-panel');
        assert.match(await modal.locator('.diagnosis-picked').innerText(),/抗精神病药恶性综合征.*（正确）/);
        await click('#completenessDetailClose');
        assert.deepEqual(await ledger(),historicalLedger);
        // Replay exactly the same current treatment, but really discharge before handoff.
        await page.evaluate(({key,before})=>localStorage.setItem(key,before),{key,before});
        await load(); await pick(); await click('#btnFinishDiagnosis'); await settle();
        const second=(await state()).report;
        assert.equal(second.repeatFinish,true);
        assert.equal(second.diagnosisReview.selected,'中暑');
        assert.equal(second.diagnosisReview.isCorrect,false);
        assert.deepEqual([...second.finalDrugs].sort(),['lorazepam','ns_iv']);
        await finish();
        assert.match(await diag.innerText(),/中暑（有误）/);
        assert.match(await page.locator('.review-score-pill').innerText(),new RegExp('^'+second.totalScore+' 分'));
        assert.equal(await page.getByRole('heading',{name:'上次离院加减分明细'}).count(),0);
        assert.doesNotMatch(await page.locator('.review-list-sub').innerText(),/上次离院/);
        assert.match(await page.locator('.review-detail').innerText(),/返院重结：仅更新评分/);
        assert.deepEqual((await state()).report,second);
        assert.deepEqual(errors,[]);
        console.log(width+'x'+height+': active returned diagnosis, actual current orders, historical receipt, explicit prior detail and second discharge OK');
    } finally {await context.close();}
}
(async()=>{
    const browser=await launchClinicBrowser();
    try{for(const [w,h] of [[390,844],[1366,768]]) await run(browser,w,h);}
    finally{await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1;});
