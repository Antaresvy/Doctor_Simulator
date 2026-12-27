// Regression contracts for the actual shipped bundle, fixed RNG for the original audit replay.
'use strict';
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');
const assert = require('node:assert/strict');

const packed = fs.readFileSync(path.join(__dirname, '../engine.js'), 'utf8');
const mod = new WebAssembly.Module(zlib.gunzipSync(Buffer.from(packed.match(/const data = "([^"]+)"/)[1], 'base64')));
function boot() {
    let e, result, save;
    const bytes = (p, l) => Buffer.from(e.memory.buffer, p, l);
    e = new WebAssembly.Instance(mod, {browser: {
        random_bytes(p, l) { bytes(p, l).fill(21); },
        persist(p, l) { save = bytes(p, l).toString(); return true; },
        reply(p, l) { result = JSON.parse(bytes(p, l).toString()); },
    }}).exports;
    function input(json) {
        const b = Buffer.from(json);
        const p = e.input(b.length);
        b.copy(bytes(p, b.length));
    }
    const act = (kind, i=0, choices=[], extra={}) => {
        input(JSON.stringify({kind, i, choices, ...extra}));
        e.action();
        assert(!result.error, result.error);
        return result;
    };
    const start = (difficulty, level=1) => act('start', 0, [], {
        mode: 'campaign', department: 'psychiatry', difficulty, level
    });
    const restore = () => {
        input(save);
        assert(e.restore(), result.error);
        return act('view');
    };
    return {act, start, restore, get save() {return JSON.parse(save);}};
}

function auditReplay() {
    const e = boot();
    e.act('view');
    e.start('normal');
    e.act('exam', 0, ['tsh']);
    e.act('finish');
    e.restore();
    return e;
}
{
    const e = auditReplay();
    let before = e.start('easy');
    for (let k=0; k<8; k++) before=e.act('standby_until_event');
    assert.deepEqual([before.now,before.rating,before.score,before.patients.findIndex(p=>p.slot==='op-01'),before.patients.filter(p=>p.status==='waiting').length],[950,59,847,0,1]);
    const final=e.act('discharge',0);
    assert.deepEqual([final.now,final.rating,final.score,final.patients.findIndex(p=>p.slot==='op-01'),final.patients.filter(p=>p.status==='waiting').length],[950,48,782,9,0]);
    const receipt=final.patients[0].report.receipt;
    assert.deepEqual([receipt.ratingBefore,receipt.scoreBefore,receipt.ratingAfter,receipt.scoreAfter,receipt.ratingNet,receipt.scoreNet],[59,847,48,782,-11,-65],'direct discharge receipt must settle after the same-time bed is assigned');
    const notice=final.notice_log.find(n=>n.patient===0 && n.kind==='followup');
    assert(notice.text.endsWith('当班净变化 -11 · 总分 -65'),notice.text);
    assert(e.save.notices.some(n=>n.endsWith('当班净变化 -11 · 总分 -65')));
    assert.deepEqual(e.restore().patients[0].report.receipt,receipt);
    console.log('PASS same-time bed assignment receipt agrees with final rating/score: 48 / 782');
}
