// Source-only local Worker schema/ingress deny gate. Synthetic Java fixtures
// and prior controlled owner report; no network, credentials or deployment.
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {join} from 'node:path';
import {DatabaseSync} from 'node:sqlite';
import worker from '../native-preview-telemetry/src/worker.mjs';
import {strictJSON,canonical,validate,validateSnapshot,validateReplay} from '../native-preview-telemetry/src/schema.mjs';
const dir=process.argv[2],repo=process.argv[3];assert(dir&&repo);
const files=readdirSync(dir).filter(s=>s.endsWith('.json')).sort();assert.equal(files.length,9);
const db=new DatabaseSync(':memory:');db.exec(readFileSync(new URL('../native-preview-telemetry/migrations/0001_native_preview.sql',import.meta.url),'utf8'));
let calls=0;const env={INGEST_ENABLED:'true',NATIVE_PREVIEW_DB:{prepare(sql){calls++;const stmt=db.prepare(sql);return{bind(...args){return{async run(){return{meta:{changes:Number(stmt.run(...args).changes)}}},async first(){return stmt.get(...args)??null}}}};}}};
const count=()=>Number(db.prepare('SELECT COUNT(*) n FROM native_preview_events').get().n);
const uri='https://native-preview.invalid/v1/native-preview/events';
const event=(kind,version,payload)=>({schema_version:1,event_id:crypto.randomUUID(),kind,app_version:version,payload});
async function post(e,enabled=env){const req=new Request(uri,{method:'POST',headers:{'content-type':'application/json'},body:typeof e==='string'?e:canonical(e)});return await worker.fetch(req,enabled);}
let accepted=0,denied=0;
async function reject(e){assert.throws(()=>validate(e));const before=calls,n=count();const r=await post(e);assert.equal(r.status,400);assert.equal(calls,before,'no rejected event reaches DB adapter');assert.equal(count(),n);denied++;}
for(const f of files){
 const b=strictJSON(readFileSync(join(dir,f),'utf8'));assert.equal(b.app_version,'0.22.0');const checker=b.kind==='streaming_preview_snapshot'?validateSnapshot:validateReplay;checker(b);
 const v=event(b.kind,'0.22.0',b);validate(v);assert.equal((await post(v)).status,200);accepted++;
 // Only the version transformed; exact previously accepted payload fields.
 // This is a hypothetical protocol candidate, not a real device run.
 const c={...b,app_version:'0.23.0'};assert.throws(()=>checker(c));
 await reject(event(b.kind,'0.23.0',c));await reject(event(b.kind,'0.22.0',c));await reject(event(b.kind,'0.23.0',b));
}
for(const [kind,payload] of [['feedback',{category:'performance',code:'stutter'}],['crash',{component:'streaming_preview',error_code:'java_uncaught',fatal:true}]]){
 const v=event(kind,'0.22.0',payload);validate(v);assert.equal((await post(v)).status,200);accepted++;await reject(event(kind,'0.23.0',payload));
}
// The reviewed owned EGL report schema deliberately has no transport
// authorization, identity or app_version envelope. Neither raw report nor
// explicit attempted wrapper or relabelled old kinds may enter Worker.
const owned=strictJSON(readFileSync(join(repo,'native-evaluation/original-scene-owner-diagnostics-observer/results/report.jsonl'),'utf8').split('\n')[0]).report;
assert.equal(owned.kind,'owned_egl_operation_window');assert.equal(owned.status,'ok');
await reject(owned);
for(const version of ['0.22.0','0.23.0']){
 await reject(event(owned.kind,version,owned));await reject(event(owned.kind,version,{...owned,app_version:version}));
 for(const kind of ['streaming_preview_snapshot','streaming_plan_replay','feedback','crash'])await reject(event(kind,version,{...owned,kind,app_version:version}));
}
assert.equal(accepted,11);assert.equal(denied,42);assert.equal(count(),11);
const n=count(),before=calls;assert.equal((await post(event('feedback','0.22.0',{category:'performance',code:'stutter'}),{...env,INGEST_ENABLED:'false'})).status,503);assert.equal(count(),n);assert.equal(calls,before);
db.close();console.log(JSON.stringify({status:'ok',scope:'local_worker_synthetic_only_no_deployment',prior022_accepted:accepted,candidate_or_owned_denied:denied,denied_db_operations:0,default_disabled_status:503,raw_reports_published:0}));
