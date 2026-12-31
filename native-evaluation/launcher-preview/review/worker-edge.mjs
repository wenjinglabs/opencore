import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import worker from '../server/src/worker.mjs';
import {validate,strictJSON} from '../server/src/schema.mjs';
import {valid,invalid,event} from './event-fixtures.mjs';
const db=new DatabaseSync(':memory:');
db.exec(readFileSync(new URL('../server/migrations/0001_preview.sql',import.meta.url),'utf8'));
const env={INGEST_ENABLED:'false',PREVIEW_DB:{prepare(sql){const stmt=db.prepare(sql); const wrap=(values=[])=>({bind:(...p)=>wrap(p),first:async()=>stmt.get(...values)??null,run:async()=>({meta:{changes:stmt.run(...values).changes}})});return wrap()}}};
let count=0;
const path='/v1/launcher-preview/events';
async function req(body,{method='POST',url='https://local.invalid'+path,headers={}}={}){
 return worker.fetch(new Request(url,{method,headers:{'content-type':'application/json',...headers},body:method==='GET'?undefined:typeof body==='string'?body:JSON.stringify(body)}),env);
}
assert.equal((await req(valid[0])).status,503);count++;
assert.equal(db.prepare('SELECT COUNT(*) n FROM preview_events').get().n,0);count++;
env.INGEST_ENABLED='true';
for(const x of valid){assert.equal(validate(x),x);const r=await req(x);assert.equal(r.status,200,JSON.stringify(await r.clone().json()));assert.deepEqual(await r.json(),{status:'accepted',event_id:x.event_id});count++;}
for(const f of invalid){const x=f();assert.equal((await req(x)).status,400);count++;}
for(const s of ['{"x":1.0}','{"x":1e0}','{"x":9007199254740992}','{"x":1,"\\u0078":2}']){assert.throws(()=>strictJSON(s));count++;}
for(const s of ['test@example.com','https://example.com/path','password=secret','x'.repeat(40),'13812345678']){assert.equal((await req(event('feedback',{category:'other',message:s}))).status,400);count++;}
const fresh=event('feedback',{category:'other',message:'Synthetic parallel review only.'});
const simultaneous=await Promise.all(Array.from({length:8},()=>req(fresh)));
const statuses=[];for(const r of simultaneous){assert.equal(r.status,200);statuses.push((await r.json()).status);}
assert.equal(statuses.filter(x=>x==='accepted').length,1);assert.equal(statuses.filter(x=>x==='duplicate').length,7);count+=2;
const original=db.prepare('SELECT body FROM preview_events WHERE event_id=?').get(fresh.event_id).body;
const collision=structuredClone(fresh);collision.payload.message='Different diagnostic';
assert.equal((await req(collision)).status,409);assert.equal(db.prepare('SELECT body FROM preview_events WHERE event_id=?').get(fresh.event_id).body,original);count+=2;
assert.equal((await req(valid[0],{method:'GET'})).status,405);count++;
assert.equal((await req(valid[0],{url:'http://local.invalid'+path})).status,400);count++;
assert.equal((await req(valid[0],{url:'https://local.invalid'+path+'?key=something'})).status,404);count++;
assert.equal((await req(' '.repeat(65537))).status,413);count++;
assert.equal((await req(valid[0],{headers:{'content-type':'text/plain'}})).status,415);count++;
assert.equal((await req(valid[0],{headers:{'content-encoding':'gzip'}})).status,415);count++;
// Synthetic retention check: old records removed, live untouched.
db.prepare('UPDATE preview_events SET created_at=1 WHERE event_id=?').run(fresh.event_id);
await worker.scheduled(null,env);
assert.equal(db.prepare('SELECT body FROM preview_events WHERE event_id=?').get(fresh.event_id),undefined);count++;
console.log('independent preview worker assertions',count);
