'use strict';
const fs = require('node:fs');
const assert = require('node:assert/strict');
const path = require('node:path');
const zlib = require('node:zlib');
const root = path.join(__dirname, '..');
const bytes = zlib.gunzipSync(Buffer.from(
    fs.readFileSync(path.join(root, 'web/generated/engine.js'), 'utf8').match(/const data = "([^"]+)"/)[1], 'base64'));
const mod = new WebAssembly.Module(bytes);

function boot() {
    let e, reply, save;
    let seed = 0x66656564;
    const buf = (p, l) => Buffer.from(e.memory.buffer, p, l);
    e = new WebAssembly.Instance(mod, {browser: {
        random_bytes(p, l) {
            const bytes = buf(p, l);
            for (let i = 0; i < l; i++) {
                seed ^= seed << 13; seed ^= seed >>> 17; seed ^= seed << 5;
                bytes[i] = seed & 255;
            }
        },
        persist(p, l) { save = buf(p, l).toString(); return true; },
        reply(p, l) { reply = JSON.parse(buf(p, l).toString()); }
    }}).exports;
    function act(command) {
        const b = Buffer.from(JSON.stringify(command));
        const ptr = e.input(b.length);
        b.copy(buf(ptr, b.length));
        e.action();
        assert.ok(!reply.error, reply.error);
        return reply;
    }
    return { act, saved: () => JSON.parse(save) };
}

function rectalCase() {
    const engine = boot();
    const catalog = engine.act({kind:'view'}).cases;
    for (let j = 0; j < 200; j++) {
        const g = engine.act({kind:'start',mode:'campaign',department:'oncology',difficulty:'normal',level:1});
        const i = g.patients.findIndex(p => catalog[p.case].id === 'onc_rectal_01' && p.status === 'active');
        if (i >= 0) {
            const c = catalog[g.patients[i].case];
            const before = engine.act({kind:'diagnosis',i,choices:[c.correctDiagnosisId]});
            return {engine, i, before};
        }
    }
    throw new Error('deterministic rectal fixture did not arrive');
}

for (const [choices, points, coins, correct, harmful, reasons] of [
    [['no_drug'],45,29,1,0,[['治疗好转 · 70 分',20],['有效处置',9]]],
    [['loperamide'],0,0,0,0,[]],
    [['no_drug','loperamide'],35,26,1,1,[['治疗好转 · 60 分',20],['有效处置',9],['多余治疗 × 1',-3]]]
]) {
    const {engine, i, before} = rectalCase();
    const after = engine.act({kind:'drug',i,choices});
    const p = after.patients[i];
    assert.deepEqual([p.settled_score, after.coins - before.coins, after.stats.correct_treatments,
        p.harmful], [points,coins,correct,harmful], choices.join('+'));
    if (correct) {
        const notice = after.notice_log.at(-1).text;
        assert.match(notice, /暂不开药方案已选/);
        assert.equal(notice.includes('处方包含不适用或存在风险'), harmful > 0);
    }
    const added = after.doctor.entries.slice(before.doctor.entries.length);
    assert.deepEqual(engine.saved().doctor.entries, after.doctor.entries);
    assert.deepEqual(added.map(e => [e.reason,e.delta]), reasons, choices.join('+'));
}
// A mistaken diagnosis retains all existing amounts, including the historically
// paid five-coin entry for the mixed submission. The label alone follows the
// matched disposition rather than the extra medication.
for (const [choices, points, harmful, reasons] of [
    [['no_drug'],30,0,[['治疗好转 · 30 分',6]]],
    [['no_drug','loperamide'],20,1,[['治疗好转 · 20 分',4],['有效处置',5],['多余治疗 × 1',-3]]]
]) {
    const {engine,i} = rectalCase();
    const b = engine.act({kind:'view'});
    const wrong = b.options[i].diagnosis.find(x => x.id !== b.patients[i].diagnosis).id;
    const before = engine.act({kind:'diagnosis',i,choices:[wrong]});
    const after = engine.act({kind:'drug',i,choices});
    assert.deepEqual([after.patients[i].settled_score, after.coins-before.coins,
        after.stats.correct_treatments, after.patients[i].harmful], [points,6,0,harmful]);
    assert.deepEqual(after.doctor.entries.slice(before.doctor.entries.length).map(e=>[e.reason,e.delta]), reasons);
}
console.log('Treatment ledger: matched no-drug disposition, points, risk and coin controls passed.');
