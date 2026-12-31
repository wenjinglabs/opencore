// Actual old/new local Worker requests, ephemeral SQLite only. No network
// fetch, deploy, endpoint config, account, credentials, user/device identity.
import assert from 'node:assert/strict';
import {readFileSync,readdirSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {DatabaseSync} from 'node:sqlite';
const [stage,fixtures,ownedPath]=process.argv.slice(2).map(x=>resolve(x));
const h=b=>createHash('sha256').update(b).digest('hex');
const a=readFileSync(join(stage,'candidate/schema.mjs'),'utf8'),b=readFileSync(join(stage,'released/schema.mjs'),'utf8');
assert.equal(h(a),'7ca24eec8032aeaf59233c95130785e2acb39c9491f0be1c442f1e5880911597');assert.equal(h(b),'4734a5c30cef987cf57a198cfc25f5b41116ee04f70597cfb9780240e7faf1dd');
const literal="'0.22.0'].includes(";assert.equal(a.split(literal).length-1,4);assert.equal(b,a.replaceAll(literal,"'0.22.0','0.23.0'].includes("));
const worker=readFileSync(join(stage,'candidate/worker.mjs'));assert.equal(h(worker),'c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc');assert.deepEqual(worker,readFileSync(join(stage,'released/worker.mjs')));
const migration=readFileSync(join(stage,'candidate/migration.sql'),'utf8');assert.equal(migration,readFileSync(join(stage,'released/migration.sql'),'utf8'));assert.equal(h(migration),'91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3');
const prior=await import(pathToFileURL(join(stage,'candidate/schema.mjs')).href);
const parse=s=>prior.strictJSON(s);const readable=f=>parse(readFileSync(join(fixtures,f),'utf8'));
const uuid=()=>crypto.randomUUID();const event=(kind,version,payload)=>({schema_version:1,event_id:uuid(),kind,app_version:version,payload});
const rows={};const actual={};
for(const ver of ['022','023']){
 const version=`0.${Number(ver)}.0`, list=[];
 const snap=readable(`snapshot-${ver}.json`);assert.equal(snap.app_version,version);list.push(event(snap.kind,version,snap));
 const replay=readdirSync(fixtures).filter(f=>f.startsWith(`replay-${ver}-`)&&f.endsWith('.json')).sort();assert.equal(replay.length,8);
 for(const f of replay){const p=readable(f);assert.equal(p.app_version,version);list.push(event(p.kind,version,p));}
 const folder=`corpus-reports-${ver}`,corpus=readdirSync(join(fixtures,folder)).filter(f=>f.endsWith('.json')).sort();assert.equal(corpus.length,6);
 for(const f of corpus){const p=readable(folder+'/'+f);assert.equal(p.app_version,version);assert.equal(p.report_valid,true);list.push(event(p.kind,version,p));}
 const coded=readFileSync(join(fixtures,'coded.jsonl'),'utf8').trim().split('\n').map(parse).filter(e=>e.app_version===version);assert.equal(coded.length,14);assert(coded.every(e=>['feedback','crash'].includes(e.kind)));list.push(...coded);
 rows[ver]=list;actual[ver]={snapshot:1,java_replay:8,host_replay:6,coded:14,total:29};assert.equal(list.length,29);
}
const owned=readFileSync(ownedPath,'utf8').trim().split('\n').map(parse).filter(x=>x.report?.kind==='owned_egl_operation_window').map(x=>x.report);
assert(owned.some(p=>p.status==='ok')&&owned.some(p=>p.status==='invalid'));
const endpoint='https://native-preview.invalid/v1/native-preview/events';
async function state(name){
 const s=await import(pathToFileURL(join(stage,name,'schema.mjs')).href);const w=(await import(pathToFileURL(join(stage,name,'worker.mjs')).href)).default;
 const db=new DatabaseSync(':memory:');db.exec(migration);let dbOps=0;
 const binding={prepare(sql){dbOps++;const stmt=db.prepare(sql);return {bind(...args){return {async run(){return{meta:{changes:Number(stmt.run(...args).changes)}}},async first(){return stmt.get(...args)??null}}}};}};
 const enabled={INGEST_ENABLED:'true',NATIVE_PREVIEW_DB:binding};const count=()=>Number(db.prepare('SELECT COUNT(*) n FROM native_preview_events').get().n);
 let accepted=0,duplicate=0,denied=0,denied23=0,denied24=0,deniedOwned=0,deniedMismatch=0,payloadDenials=0;
 async function post(e,env=enabled){return await w.fetch(new Request(endpoint,{method:'POST',headers:{'content-type':'application/json'},body:s.canonical(e)}),env);}
 function payload(e){if(e.kind==='streaming_preview_snapshot')return s.validateSnapshot(e.payload);if(e.kind==='streaming_plan_replay')return s.validateReplay(e.payload);return null;}
 async function accept(e){payload(e);s.validate(e);const n=count();let r=await post(e);assert.equal(r.status,200);assert.deepEqual(await r.json(),{status:'accepted',event_id:e.event_id});assert.equal(count(),n+1);accepted++;
  r=await post(e);assert.equal(r.status,200);assert.deepEqual(await r.json(),{status:'duplicate',event_id:e.event_id});assert.equal(count(),n+1);duplicate++;
 }
 async function reject(e,category,checkPayload=false){
  if(checkPayload&&['streaming_preview_snapshot','streaming_plan_replay'].includes(e.kind)){assert.throws(()=>payload(e));payloadDenials++;}
  assert.throws(()=>s.validate(e));const prev=dbOps,n=count();const r=await post(e);assert.equal(r.status,400);assert.deepEqual(await r.json(),{status:'rejected'});assert.equal(dbOps,prev,'denied never calls binding.prepare');assert.equal(count(),n);denied++;
  if(category==='23')denied23++;else if(category==='24')denied24++;else if(category==='owned')deniedOwned++;else if(category==='mismatch')deniedMismatch++;
 }
 for(const e of rows['022'])await accept(e);
 for(const e of rows['023']){
  if(name==='candidate')await reject(e,'23',true);else await accept(e);
  const future={...e,event_id:uuid(),app_version:'0.24.0',payload:('app_version'in e.payload)?{...e.payload,app_version:'0.24.0'}:e.payload};await reject(future,'24',true);
  // Mixed payload/envelope versions must still refuse, even when both prior
  // and newly released literal versions are individually admitted.
  if('app_version'in e.payload){await reject({...e,event_id:uuid(),app_version:'0.22.0'},'mismatch');await reject({...e,event_id:uuid(),payload:{...e.payload,app_version:'0.22.0'}},'mismatch');}
  for(const version of ['0.23','0.23.0-beta','0.23.0\n'])await reject({...e,event_id:uuid(),app_version:version,payload:('app_version'in e.payload)?{...e.payload,app_version:version}:e.payload},'mismatch',true);
 }
 for(const q of owned){
  for(const ver of ['0.22.0','0.23.0','0.24.0'])await reject(event(q.kind,ver,q),'owned');
  // Trying to hide this unrelated report shape under each approved kind
  // is rejected before any read/write, even on the released Worker.
  for(const kind of ['streaming_preview_snapshot','streaming_plan_replay','feedback','crash'])await reject(event(kind,'0.23.0',{...q,kind,app_version:'0.23.0'}),'owned');
 }
 const pre=dbOps,n=count();const disabled=await post(rows['022'][0],{...enabled,INGEST_ENABLED:'false'});assert.equal(disabled.status,503);assert.equal(dbOps,pre);assert.equal(count(),n);
 assert.equal(accepted,name==='candidate'?29:58);assert.equal(duplicate,accepted);assert.equal(denied23,name==='candidate'?29:0);assert.equal(denied24,29);assert.equal(deniedOwned,7*owned.length);assert.equal(deniedMismatch,15*2+29*3);assert.equal(count(),accepted);db.close();
 return {state:name,accepted,duplicate,denied,denied023:denied23,denied024:denied24,denied_owned:deniedOwned,denied_version_mismatch_or_malformed:deniedMismatch,payload_denials:payloadDenials,denied_db_operations:0,disabled_status:503};
}
const results=[await state('candidate'),await state('released')];console.log(JSON.stringify({status:'ok',scope:'actual_signed_023_encoder_and_host_corpus_local_worker_dual_schema',exact_schema_literal_additions:4,worker_unchanged:true,fixtures:actual,states:results,host_profile:'actual_pbuffer_JNI_not_phone',network:false,deployed:false},null,2));
