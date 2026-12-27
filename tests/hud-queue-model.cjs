// The HUD must derive one presentation model without reordering the engine's
// patient array or losing awaiting/exam/referral records.
'use strict';
const {test}=require('node:test');
const assert=require('node:assert/strict');
const vm=require('node:vm'), fs=require('node:fs'), path=require('node:path');
const queue=path.join(__dirname,'../web/ui/hud-queue.js');
const context=vm.createContext({});
vm.runInContext(fs.readFileSync(queue,'utf8'),context,{filename:queue});
const build=context.buildHudQueueModel;
const normalized=x=>JSON.parse(JSON.stringify(x));

test('full beds and both off-bed services use a stable read-only projection',()=>{
    const patients=[
        {uid:'0',slotKey:'op-02',status:'active'},
        {uid:'1',slotKey:'',status:'waiting',exam_returning:true},
        {uid:'2',slotKey:'op-01',status:'active'},
        {uid:'3',slotKey:'',status:'examining',pending_exams:[{due_at:620}]},
        {uid:'4',slotKey:'',status:'referring',pending_referral:{due_at:630}},
        {uid:'5',slotKey:'wd-01',status:'active'},
        {uid:'6',slotKey:'',status:'waiting',referral_returning:true},
        {uid:'7',slotKey:'wd-02',status:'deceased'},
    ];
    const before=JSON.stringify(patients);
    const model=build({outpatientCapacity:2},patients);
    assert.equal(JSON.stringify(patients),before);
    assert.deepEqual(normalized(model.outpatients.map(row=>[row.slotKey,row.patient?.uid])),[['op-01','2'],['op-02','0']]);
    assert.deepEqual(normalized(model.wards.map(row=>row.patient?.uid??null)),['5',null,null,null,null,null]);
    assert.equal(model.occupiedOutpatients,2);assert.equal(model.occupiedWards,1);
    assert.deepEqual(normalized(model.examining.map(row=>row.uid)),['3']);
    assert.deepEqual(normalized(model.referring.map(row=>row.uid)),['4']);
});

test('variable outpatient capacity and filtering stay consistent',()=>{
    const model=build({outpatientCapacity:9},[]);
    assert.equal(model.outpatients.length,9);assert.equal(model.wards.length,6);
    assert.equal(model.occupiedOutpatients,0);assert.equal(model.occupiedWards,0);
    assert.equal(model.examining.length,0);assert.equal(model.referring.length,0);
});
