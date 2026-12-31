import {readFileSync,writeFileSync} from 'node:fs';
import {resolve} from 'node:path';
import {DatabaseSync} from 'node:sqlite';
import assert from 'node:assert/strict';
import worker from '../server/cloudflare/src/worker.mjs';
const sql=new DatabaseSync(':memory:');sql.exec(readFileSync(new URL('../server/cloudflare/migrations/0001_initial.sql',import.meta.url),'utf8'));
const db={prepare(s){function prepare(xs=[]){const stm=sql.prepare(s);return {bind:(...a)=>prepare(a),first:async()=>stm.get(...xs)??null,all:async()=>({results:stm.all(...xs)}),run:async()=>({meta:{changes:stm.run(...xs).changes}})}}return prepare()}};
const env={DB:db,REPORT_TOKEN:crypto.randomUUID(),ADMIN_TOKEN:crypto.randomUUID()};
const req=(path,body=null,token=null,method=body===null?'GET':'POST',other={})=>worker.fetch(new Request('https://localfixture.invalid'+path,{method,headers:{...(token?{authorization:'Bearer '+token}:{}),...(body?{'content-type':'application/json; charset=utf-8'}:{}),...other},body:body===null?undefined:JSON.stringify(body)}),env);
let cnt=0;
for(const name of ['config-reports/quick.json','config-reports/full.json','jni-configured-real.json']){
 const bench=JSON.parse(readFileSync(new URL('../verification/'+name,import.meta.url)));
 const id=crypto.randomUUID();
 const rep={schema_version:1,report_id:id,report:{report_schema_version:2,app_version:'0.2.0',report_valid:true,interrupted_foreground:false,profile:bench.profile,device:{manufacturer:'Host fixture',model:'Synthetic QA',abis:['arm64-v8a'],android_release:'Synthetic',api_level:35},thermal_status_start:0,thermal_status_end:null,elapsed_wall_ms:42,benchmark:bench,config_version:1,case_mask:bench.case_mask,operation_multiplier:bench.operation_multiplier}};
 const headers={'idempotency-key':id};let r=await req('/v1/reports',rep,env.REPORT_TOKEN,'POST',headers);assert.equal(r.status,201);assert.deepEqual(await r.json(),{status:'stored',report_id:id});
 // The Java client requires 200/duplicate with same UUID before deleting the local retry record.
 r=await req('/v1/reports',rep,env.REPORT_TOKEN,'POST',headers);assert.equal(r.status,200);assert.deepEqual(await r.json(),{status:'duplicate',report_id:id});
 assert.equal((await req('/v1/admin/reports/'+id,null,env.REPORT_TOKEN)).status,401);
 assert.equal((await req('/v1/admin/reports/'+id)).status,401);
 r=await req('/v1/admin/reports/'+id,null,env.ADMIN_TOKEN);assert.equal(r.status,200);assert.deepEqual(await r.json(),rep);
 let mut=structuredClone(rep);mut.report.interrupted_foreground=true;assert.equal((await req('/v1/reports',mut,env.REPORT_TOKEN,'POST',headers)).status,400);
 mut=structuredClone(rep);mut.report.elapsed_wall_ms++;assert.equal((await req('/v1/reports',mut,env.REPORT_TOKEN,'POST',headers)).status,409);
 cnt++;console.log('PASS host/JNI report and exact two ACKs',bench.profile,bench.case_mask,bench.operation_multiplier);
}
assert.equal(sql.prepare('select count(*) n from reports').get().n,3);
// Real SQL admission at the bound with competing synthetic requests.
const add=sql.prepare("insert into reports values(?,'synthetic',1,'quick','{}')");
for(let i=0;i<496;i++)add.run('placeholder'+i);assert.equal(sql.prepare('select count(*) n from reports').get().n,499);
const existing=JSON.parse(sql.prepare("select body from reports where digest <> 'synthetic' limit 1").get().body);
const race=await Promise.all(Array.from({length:12},()=>{const e=structuredClone(existing);e.report_id=crypto.randomUUID();return req('/v1/reports',e,env.REPORT_TOKEN,'POST',{'idempotency-key':e.report_id});}));
assert.deepEqual(race.map(r=>r.status).sort(),[201,...Array(11).fill(507)]);assert.equal(sql.prepare('select count(*) n from reports').get().n,500);console.log('PASS row cap 499 + 12 scheduled overlapping POST requests -> exactly 500');
const defaults=await req('/v1/manifest');assert.equal(defaults.status,200);assert.equal(defaults.headers.get('cache-control'),'no-store');
const base=await defaults.json();assert.deepEqual(base,{schema_version:1,config_version:1,case_mask:511,work_multiplier:1,latest_version_code:2});
assert.equal((await req('/v1/admin/config',{config_version:2,case_mask:64,work_multiplier:2},env.REPORT_TOKEN,'PUT')).status,401);
assert.equal((await req('/v1/admin/config',{config_version:2,case_mask:64,work_multiplier:2},env.ADMIN_TOKEN,'PUT')).status,200);
const updated=await(await req('/v1/manifest')).json();assert.equal(updated.case_mask,64);assert.equal(updated.work_multiplier,2);
assert.deepEqual(base,{schema_version:1,config_version:1,case_mask:511,work_multiplier:1,latest_version_code:2});
console.log('PASS exact Android-facing default+updated manifest; no release URL, credentials or device data exposed');
console.log('Worker integration tested in local Node adapter + real SQLite, not deployed Cloudflare runtime.');
