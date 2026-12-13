import test from "node:test";
import assert from "node:assert/strict";
import {history,parsePaste} from "../../templates/dispatch/web/cells.js";

const rows = [
  {id:"A",version:1,units:1,cents:3000},
  {id:"B",version:3,units:2,cents:2200},
];
const range={top:0,bottom:1,left:1,right:2,columns:["id","units","charge"]};

test("Paste respects visible order, cell boundaries and integer cents",()=>{
  assert.deepEqual(parsePaste("45\t$31.1\r\n27\t0.05\r\n",range,rows),[
    {id:"A",units:45,cents:3110}, {id:"B",units:27,cents:5},
  ]);
  assert.deepEqual(parsePaste("19",{...range,right:1},rows).map(r=>r.units),[19,19]);
  const swapped={...range,columns:["id","charge","units"]};
  assert.deepEqual(parsePaste("1.05\t5",swapped,rows),[{id:"A",units:5,cents:105}]);
  for(const sample of ["0","10000","1\t0.005","1\t20000000.01","7\n8\n9","1\t2\t3","1\t2\n3"]){
    assert.throws(()=>parsePaste(sample,range,rows));
  }
  assert.throws(()=>parsePaste("1",{...range,left:0},rows));
  assert.equal(rows[0].units,1);
});

test("Undo and redo keep the version chain across overlapping pastes",async()=>{
  const stack=history(), current=structuredClone(rows);
  async function send(changes){
    const versions={};
    for(const {id,units,cents,version} of changes){
      const row=current.find(r=>r.id===id);
      assert.equal(row.version,version,"version conflict");
      Object.assign(row,{units,cents});
      versions[id]=++row.version;
    }
    return {versions};
  }
  const paste=text=>stack.run("paste",stack.entry(current,parsePaste(text,range,current)),send);
  const undo=()=>stack.run("undo",null,send);
  const redo=()=>stack.run("redo",null,send);
  await paste("4\n5");
  await paste("7\t2.55");
  await undo();
  assert.deepEqual(current.map(r=>r.units),[4,5]);
  await undo();
  assert.deepEqual(current.map(r=>r.units),[1,2]);
  await redo();
  await redo();
  assert.equal(current[0].cents,255);
  await undo();
  await paste("3\t1.42");
  assert.deepEqual(stack.flags(),{undo:true,redo:false});
  current[0].version++;
  await assert.rejects(undo,/version conflict/);
  assert.equal(current[0].cents,142);
  stack.clear();
  assert.deepEqual(stack.flags(),{undo:false,redo:false});
});
