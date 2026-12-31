// Independent synthetic Worker verification. No network, cloud account, or phone data.
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import worker from '../server/cloudflare/src/worker.mjs';
import {strictJSON} from '../server/cloudflare/src/schema.mjs';
const env={REPORT_TOKEN:crypto.randomUUID(),ADMIN_TOKEN:crypto.randomUUID()};
const db=new DatabaseSync(':memory:');
db.exec(readFileSync(new URL('../server/cloudflare/migrations/0001_initial.sql',import.meta.url),'utf8'));
env.DB={prepare(sql){const stmt=db.prepare(sql); const wrap=(values=[])=>({
 bind:(...p)=>wrap(p),first:async()=>stmt.get(...values)??null,all:async()=>({results:stmt.all(...values)}),run:async()=>({meta:{changes:stmt.run(...values).changes}})
});return wrap()}};
const raw = execFileSync('python3',['-c','import json; from test_receiver import fixture; print(json.dumps(fixture()))'],{cwd:new URL('../server/',import.meta.url),encoding:'utf8'}).trim();
const fixture=JSON.parse(raw);
let count=0;
async function request(path,{method='GET',body,token,reportID,origin="https://local.invalid"}={}){
 const headers={};
 if(body!==undefined)headers['content-type']='application/json';
 if(token!==undefined)headers.authorization='Bearer '+token;
 if(reportID!==undefined)headers['idempotency-key']=reportID;
 return worker.fetch(new Request(origin+path,{method,headers,body}),env)
}
const POST=(body,tok=env.REPORT_TOKEN)=>request('/v1/reports',{method:'POST',body,token:tok,reportID:fixture.report_id});
for(const bad of ['{"n":2.0}','{"n":2e0}','{"n":1.00000000000000000001}','{"n":9007199254740992}','{"a":1,"\\u0061":2}','{"n":1,"x":{"n":2,"n":3}}']){
 assert.throws(()=>strictJSON(bad));count++;
}
// UUIDv4 is generated only for a fixture, not retained as handset ID.
const results=await Promise.all(Array.from({length:10},()=>POST(raw)));
assert.equal(results.filter(r=>r.status===201).length,1);assert.equal(results.filter(r=>r.status===200).length,9);count+=2;
assert.equal(db.prepare('SELECT count(*) n FROM reports').get().n,1);count++;
const stored=db.prepare('SELECT body FROM reports').get().body;
assert.ok(!stored.includes(env.REPORT_TOKEN)&&!stored.includes(env.ADMIN_TOKEN));count++;
for(const path of ['/v1/reports','/v1/admin/reports','/v1/admin/reports/'+fixture.report_id]){
 assert.notEqual((await request(path,{token:env.REPORT_TOKEN})).status,200);count++;}
assert.equal((await POST(raw,env.ADMIN_TOKEN)).status,401);count++;
assert.equal((await request('/v1/manifest',{origin:'http://local.invalid'})).status,400);count++;
const m=await(await request('/v1/manifest')).json();
assert.deepEqual(m,{schema_version:1,config_version:1,case_mask:511,work_multiplier:1,latest_version_code:2});count++;
for(const b of ['{"config_version":2.0,"case_mask":1,"work_multiplier":1}','{"config_version":2,"case_mask":512,"work_multiplier":1}','{"config_version":2,"case_mask":1,"work_multiplier":5}']){
 assert.equal((await request('/v1/admin/config',{method:'PUT',body:b,token:env.ADMIN_TOKEN})).status,400);count++;}
const wrong={...fixture,report:{...fixture.report,elapsed_wall_ms:99}};
assert.equal((await POST(JSON.stringify(wrong))).status,409);assert.equal(db.prepare('SELECT body FROM reports').get().body,stored);count+=2;
const hold=env.ADMIN_TOKEN;delete env.ADMIN_TOKEN;
assert.equal((await POST(raw)).status,503);count++;env.ADMIN_TOKEN=hold;
const h='0'.repeat(64);Object.assign(env,{APK_ENABLED:'true',APK_VERSION:'3',APK_SHA256:h,RELEASES:{get:async()=>({size:33554433,body:'a'})}});
const next=await(await request('/v1/manifest')).json();
assert.equal(next.apk_url,'https://local.invalid/v1/apk/v3/'+h+'.apk');count++;
assert.equal((await request('/v1/apk/v3/'+h+'.apk')).status,503);count++;
assert.equal((await request('/v1/apk/v3/'+'1'.repeat(64)+'.apk')).status,404);count++;
console.log('independent Worker/SQLite assertions',count);
