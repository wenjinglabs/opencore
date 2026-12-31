import test from 'node:test';
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync,existsSync,readdirSync} from 'node:fs';
import {join} from 'node:path';
import worker,{ROW_CAP,RETENTION_SECONDS} from '../src/worker.mjs';
import {MAX_BYTES,strictJSON,canonical,validate,validateSnapshot,validateReplay} from '../src/schema.mjs';
const dir=process.env.NATIVE_PREVIEW_SYNTHETIC_FIXTURES;
assert(dir,'run test/run-local.sh to generate actual Java synthetic encoder outputs');
const fixture=name=>readFileSync(join(dir,name),'utf8');
const uri='https://native-preview.invalid/v1/native-preview/events';
const migration=readFileSync(new URL('../migrations/0001_native_preview.sql',import.meta.url),'utf8');
function dbEnv(){
 const db=new DatabaseSync(':memory:');db.exec(migration);
 const NATIVE_PREVIEW_DB={prepare(sql){
  const stmt=db.prepare(sql);
  return {bind(...args){return {
   async run(){return {meta:{changes:Number(stmt.run(...args).changes)}}},
   async first(){return stmt.get(...args)??null}
  };}};
 }};
 return {db,env:{NATIVE_PREVIEW_DB,INGEST_ENABLED:'true'}};
}
const snapshot=()=>JSON.parse(fixture('snapshot.json'));
const replay=(name='plan-valid.json')=>{
 const r=JSON.parse(fixture(name));assert.equal(r.app_version,'0.17.0');
 // Explicit protocol-only version transformation, never device evidence.
 r.app_version='0.18.0';return r;
};
const event=(kind,payload,version=payload.app_version??'0.17.0')=>({schema_version:1,event_id:crypto.randomUUID(),kind,app_version:version,payload});
const wrap=p=>event(p.kind,p);
const feedback=()=>event('feedback',{category:'performance',code:'stutter'});
const crash=()=>event('crash',{component:'streaming_preview',error_code:'java_uncaught',fatal:true});
const post=(env,e,opts={})=>worker.fetch(new Request(opts.uri??uri,{method:opts.method??'POST',headers:{'content-type':'application/json',...opts.headers},body:typeof e==='string'||e instanceof Uint8Array?e:JSON.stringify(e)}),env);
const rows=db=>db.prepare('SELECT COUNT(*) n FROM native_preview_events').get().n;
const requestBody=(e)=>canonical(e);
test('Java snapshot and replay encoders exact; Python verdict oracle; only explicit versions',async()=>{
 const {db,env}=dbEnv();
 const a=snapshot();validateSnapshot(a);
 let count=0,yes=0;
 for(const line of fixture('snapshot-cases.ndjson').trim().split('\n')){
  const {input,accepted}=JSON.parse(line);let got;
  try{validateSnapshot(strictJSON(input));got=true;}catch{got=false;}
  assert.equal(got,accepted,`Python parity case ${count}`);count++;yes+=got?1:0;
 }
 assert(count>1000);assert(yes>0);
 console.log(`exact Python snapshot parity: ${count} synthetic cases, ${yes} accepted`);
 assert.equal((await post(env,wrap(a))).status,200);
 const released=JSON.parse(fixture('snapshot018.json'));assert.equal(released.app_version,'0.18.0');
 validateSnapshot(released);assert.equal((await post(env,wrap(released))).status,200);
 assert.equal((await post(env,{...wrap(released),app_version:'0.17.0'})).status,400);
 const released19=JSON.parse(fixture('snapshot019.json'));assert.equal(released19.app_version,'0.19.0');
 validateSnapshot(released19);assert.equal((await post(env,wrap(released19))).status,200);
 assert.equal((await post(env,{...wrap(released19),app_version:'0.18.0'})).status,400);
 const released20=JSON.parse(fixture('snapshot020.json'));assert.equal(released20.app_version,'0.20.0');
 validateSnapshot(released20);assert.equal((await post(env,wrap(released20))).status,200);
 assert.equal((await post(env,{...wrap(released20),app_version:'0.19.0'})).status,400);
 const released21=JSON.parse(fixture('snapshot021.json'));assert.equal(released21.app_version,'0.21.0');
 validateSnapshot(released21);assert.equal((await post(env,wrap(released21))).status,200);
 assert.equal((await post(env,{...wrap(released21),app_version:'0.20.0'})).status,400);
 const released22=JSON.parse(fixture('snapshot022.json'));assert.equal(released22.app_version,'0.22.0');
 validateSnapshot(released22);assert.equal((await post(env,wrap(released22))).status,200);
 assert.equal((await post(env,{...wrap(released22),app_version:'0.21.0'})).status,400);
 const released23=JSON.parse(fixture('snapshot023.json'));assert.equal(released23.app_version,'0.23.0');
 validateSnapshot(released23);assert.equal((await post(env,wrap(released23))).status,200);
 assert.equal((await post(env,{...wrap(released23),app_version:'0.22.0'})).status,400);
 const released24=JSON.parse(fixture('snapshot024.json'));assert.equal(released24.app_version,'0.24.0');
 validateSnapshot(released24);assert.equal((await post(env,wrap(released24))).status,200);
 assert.equal((await post(env,{...wrap(released24),app_version:'0.23.0'})).status,400);
 for(const version of ['unknown','0.25.0','0.24','0.24.0-beta','0.24.0\n','9.9.9']){
  const bad={...a,app_version:version};assert.equal((await post(env,wrap(bad))).status,400);
 }
 const filenames=['plan-valid.json','plan-invalid.json','plan-max.json','plan-prescope.json'];
 if(existsSync(join(dir,'plan-host.json')))filenames.push('plan-host.json');
 for(const name of filenames){
  const raw=JSON.parse(fixture(name));
  assert.equal((await post(env,wrap(raw))).status,400,'0.17 replay not admitted');
  const converted=replay(name);validateReplay(converted);
  const res=await post(env,wrap(converted));assert.equal(res.status,200,name);
  if(name==='plan-max.json'){
   assert.equal(converted.planned_steps,128);assert.equal(converted.planned_ticks,6000);assert.equal(converted.planned_window_calls,32);
   assert(Buffer.byteLength(fixture(name))<MAX_BYTES);
   console.log(`actual Java max synthetic replay body ${Buffer.byteLength(fixture(name))} bytes (128/6000/32)`);
  }
 }
 assert.equal(rows(db),8+filenames.length);
 db.close();
});
test('exact 0.18/0.19/0.20/0.21/0.22/0.23/0.24 encoder and independent Python replay parity',async()=>{
 const {db,env}=dbEnv();
 const modes=['valid','partial','max','prescope-start_proof','prescope-clock','prescope-interrupted','prescope-deadline','prescope-native_status'];
 for(const version of ['018','019','020','021','022','023','024'])for(const mode of modes){
  const r=JSON.parse(fixture('replay'+version+(['021','022','023','024'].includes(version)?'-local':'')+'-'+mode+'.json'));
  assert.equal(r.app_version,'0.'+Number(version)+'.0');
  if(mode.startsWith('prescope-')){
   assert.equal(r.reason,mode.slice(9));assert.equal(r.observed_ok_frame_calls,0);assert.equal(r.verified_steps,0);
   for(const k of ['callback_target_hz','clock','elapsed_wall_ns','steps'])assert(!Object.hasOwn(r,k));
  }
  if(mode==='max')assert.equal(r.planned_steps,128);
  validateReplay(r);assert.equal((await post(env,wrap(r))).status,200,mode);
 }
 let n=0,yes=0;
 for(const line of fixture('replay-cases.ndjson').trim().split('\n')){
  const {input,accepted}=JSON.parse(line);let got;
  try{validateReplay(strictJSON(input));got=true;}catch{got=false;}
  assert.equal(got,accepted,'Python replay case '+n);n++;yes+=got?1:0;
 }
 assert(n>1500&&yes>0);console.log('exact Python replay parity: '+n+' synthetic cases, '+yes+' accepted');
 let nativeReports=0;
 for(const [folder,version] of [['corpus-reports','0.22.0'],['corpus-reports-023','0.23.0'],['corpus-reports-024','0.24.0']])if(existsSync(join(dir,folder))){
  for(const f of readdirSync(join(dir,folder)).filter(x=>x.endsWith('.json'))){
   const p=JSON.parse(fixture(folder+'/'+f));assert.equal(p.app_version,version);assert.equal(p.report_valid,true);
   validateReplay(p);assert.equal((await post(env,wrap(p))).status,200);
   assert.equal((await post(env,wrap({...p,app_version:'0.25.0'}))).status,400);
   assert.equal((await post(env,{...wrap(p),app_version:"0.21.0"})).status,400);
   for(const v of ["0.24","0.24.0-beta","0.24.0\n"])assert.equal((await post(env,wrap({...p,app_version:v}))).status,400);
   nativeReports++;
  }
 }
 if(existsSync(join(dir,'corpus-reports'))){assert.equal(nativeReports,18);console.log('exact actual combined prior .22/.23 + released .24 host corpus terminal reports accepted: '+nativeReports);}
 assert.equal(rows(db),7*modes.length+nativeReports);db.close();
});
test('exact canonical idempotency, high-i64 distinct values, no raw transport metadata',async()=>{
 const {db,env}=dbEnv();const e=wrap(snapshot());
 let raw=JSON.stringify(e).replace('"window_revision":1','"window_revision":9223372036854775807').replace('"session_completed_native_draws":1','"session_completed_native_draws":9007199254740993');
 const parsed=validate(strictJSON(raw));assert.equal(parsed.payload.window_revision,9223372036854775807n);
 const rev=canonical(parsed);assert(rev.includes('9007199254740993')&&rev.includes('9223372036854775807'));
 const [r1,r2]=await Promise.all([post(env,raw,{headers:{'authorization':'Bearer synthetic-not-stored','x-forwarded-for':'192.0.2.1'}}),post(env,rev)]);
 const out=await Promise.all([r1.json(),r2.json()]);assert.deepEqual(out.map(x=>x.status).sort(),['accepted','duplicate']);
 assert(out.every(x=>x.event_id===e.event_id));
 assert.equal((await post(env,raw.replace('9007199254740993','9007199254740992'))).status,409);
 const stored=db.prepare('SELECT body,body_sha256 FROM native_preview_events').get();
 assert.equal(stored.body,rev);assert(!stored.body.includes('synthetic-not-stored')&&!stored.body.includes('192.0.2.1'));
 // Exact stored-body equality required even when stored digest is unchanged.
 db.prepare('UPDATE native_preview_events SET body=?').run('{}');
 assert.equal((await post(env,raw)).status,409);
 assert.equal(rows(db),1);db.close();
});
test('invalid replay has no timing/partial metrics; valid exact step, tick, move and timing sums',async()=>{
 const {db,env}=dbEnv();
 const bads=[];
 const add=(fn,name='plan-valid.json')=>{const r=replay(name);fn(r);bads.push(r);};
 for(const k of ['elapsed_wall_ns','clock','steps','last_verified_draw','frame_dispatch_wall_ns','device','session','position','path'])add(r=>r[k]=k==='steps'?[]:1,'plan-invalid.json');
 add(r=>r.report_valid=true,'plan-invalid.json');add(r=>r.status='pass','plan-invalid.json');
 add(r=>r.reason='none','plan-invalid.json');add(r=>r.verified_steps=r.planned_steps,'plan-invalid.json');
 add(r=>{r.planned_ticks=5;r.planned_steps=5;r.observed_ok_frame_calls=5;},'plan-invalid.json');
 add(r=>{r.planned_ticks=1000;r.planned_steps=2;r.verified_steps=1;r.observed_ok_frame_calls=1;},'plan-invalid.json');
 add(r=>r.callback_target_hz=30,'plan-prescope.json');
 add(r=>r.observed_ok_frame_calls=1,'plan-prescope.json');
 add(r=>delete r.callback_target_hz);add(r=>r.elapsed_wall_ns=120000000001);
 add(r=>r.elapsed_wall_ns++);add(r=>r.planned_ticks=6001);add(r=>r.planned_steps=129);
 add(r=>r.planned_window_calls=33);add(r=>r.planned_window_calls=0);
 add(r=>r.plan_sha256='A'.repeat(64));add(r=>r.plan_sha256='0'.repeat(63));add(r=>r.plan_sha256+='\n');
 add(r=>r.observed_ok_frame_calls--);add(r=>r.verified_steps--);
 add(r=>r.steps[0].index=1);add(r=>r.steps[0].ticks=501);add(r=>r.steps[0].native_frame_calls++);
 add(r=>r.steps[0].native_move_calls=1);add(r=>r.steps[0].native_move_status=0);
 add(r=>r.steps[0].move_dispatch_wall_ns=1);add(r=>r.steps[0].frame_dispatch_wall_ns=0);
 add(r=>r.steps[0].verify_dispatch_wall_ns=r.steps[0].step_wall_ns);
 add(r=>r.steps[0].action='execute');add(r=>r.steps[0].expected_move='moved');
 add(r=>r.steps[1].native_move_status=-5);add(r=>r.steps[1].expected_move='none');add(r=>r.steps[1].move_dispatch_wall_ns=0);
 add(r=>delete r.steps[1].native_move_status);
 add(r=>r.steps[0].last_verified_draw.resident_section_payload_bytes=73729);
 add(r=>r.steps[0].last_verified_draw.cached_logical_gpu_payload_bytes=1);
 add(r=>r.steps[0].last_verified_draw.scratch_vertex_backing_bytes=25);
 add(r=>r.steps[0].last_verified_draw.cache_hits=1);
 add(r=>r.steps[0].last_verified_draw.unsupported_cells=36864);
 add(r=>r.steps[0].last_verified_draw.upload_bytes=0);
 for(const r of bads)assert.equal((await post(env,wrap(r))).status,400);
 assert.equal(rows(db),0);
 assert.equal((await post(env,wrap(replay('plan-invalid.json')))).status,200);
 assert.equal((await post(env,wrap(replay('plan-prescope.json')))).status,200);
 const p=JSON.parse(db.prepare('SELECT body FROM native_preview_events LIMIT 1').get().body).payload;
 assert(!Object.hasOwn(p,'elapsed_wall_ns')&&!Object.hasOwn(p,'steps')&&!Object.hasOwn(p,'clock'));
 db.close();console.log(`invalid replay mutations: ${bads.length} refused`);
});
test('hostile bodies, UTF8, UUID, fields, route and method, coded reports',async()=>{
 const {db,env}=dbEnv(),e=wrap(snapshot()),j=JSON.stringify(e);
 for(const raw of [
  j.replace('"schema_version":1','"schema_version":1,"schema_\\u0076ersion":1'),
  j.replace('"known_faces":200','"known_faces":200,"known_f\\u0061ces":200'),
  j.replace('"schema_version":1','"schema_version":1.0'),j.replace('"schema_version":1','"schema_version":1e0'),
  j.replace('"layer":0','"layer":-0'),j.replace('"window_revision":1','"window_revision":9223372036854775808'),
  j.replace('"window_revision":1','"window_revision":-9223372036854775809'),
  j.replace('"scope":','"__proto__":'),j+'{}','\ufeff'+j,' '.repeat(30)+'[', '['.repeat(12)+'0'+']'.repeat(12),
  '['+Array(129).fill('0').join(',')+']',
  new Uint8Array([0xc0,0x80]),new Uint8Array([0xff]),'', 'x'.repeat(MAX_BYTES+1)
 ])assert.equal((await post(env,raw)).status,typeof raw==='string'&&raw.length>MAX_BYTES?413:400,String(raw).slice(0,60));
 for(const id of ['bad',e.event_id.toUpperCase(),e.event_id+'\n','00000000-0000-0000-8000-000000000000','00000000-0000-4000-7000-000000000000']){
  assert.equal((await post(env,{...e,event_id:id})).status,400);
 }
 for(const key of ['device','installation_id','session_id','pose','path','account','x','z','ip','user_id','token']){
  const p={...e.payload,[key]:'no'};assert.equal((await post(env,wrap(p))).status,400);
 }
 assert.equal((await post(env,{...e,app_version:'0.18.0'})).status,400);
 assert.equal((await post(env,{...e,kind:'streaming_plan_replay'})).status,400);
 assert.equal((await post(env,e,{headers:{'content-type':'text/plain'}})).status,415);
 assert.equal((await post(env,e,{headers:{'content-encoding':'gzip'}})).status,415);
 assert.equal((await post(env,j,{headers:{'content-length':'1'}})).status,400);
 assert.equal((await post(env,j,{headers:{'content-length':String(MAX_BYTES+1)}})).status,413);
 assert.equal((await post(env,e,{uri:uri+'?device=x'})).status,404);
 assert.equal((await post(env,e,{uri:'https://native-preview.invalid/v1/admin/reports'})).status,404);
 assert.equal((await post(env,e,{uri:'http://native-preview.invalid/v1/native-preview/events'})).status,400);
 assert.equal((await worker.fetch(new Request(uri),env)).status,405);
 assert.equal((await post({...env,INGEST_ENABLED:'false'},e)).status,503);
 assert.equal((await post({INGEST_ENABLED:'true'},e)).status,503);
 for(const p of [{category:'bug',code:'stutter'},{category:'other',code:'private free text'},{category:'performance',code:'stutter',message:'free text'}]){
  assert.equal((await post(env,event('feedback',p))).status,400);
 }
 assert.equal((await post(env,event('crash',{component:'launcher',error_code:'prior_run_unclean',fatal:true}))).status,400);
 assert.equal(rows(db),0);
 assert.equal((await post(env,feedback())).status,200);
 assert.equal((await post(env,crash())).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.19.0'))).status,200);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.19.0'))).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.20.0'))).status,200);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.20.0'))).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.21.0'))).status,200);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.21.0'))).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.22.0'))).status,200);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.22.0'))).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.23.0'))).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.24.0'))).status,200);
 assert.equal((await post(env,event('feedback',{category:'other',code:'other'},'0.25.0'))).status,400);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.23.0'))).status,200);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.24.0'))).status,200);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false},'0.25.0'))).status,400);
 assert.equal((await post(env,event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false}))).status,200);
 db.close();
});
test('body bound on chunked requests, exact cap whitespace and stable error shape',async()=>{
 const {db,env}=dbEnv();const j=JSON.stringify(feedback());
 const raw=j+' '.repeat(MAX_BYTES-j.length);
 const chunked=s=>new Request(uri,{method:'POST',headers:{'content-type':'application/json'},duplex:'half',body:new ReadableStream({start(c){const b=new TextEncoder().encode(s);for(let i=0;i<b.length;i+=4096)c.enqueue(b.subarray(i,i+4096));c.close();}})});
 let res=await worker.fetch(chunked(raw),env);assert.equal(res.status,200);
 res=await worker.fetch(chunked(raw+' '),env);assert.equal(res.status,413);assert.deepEqual(await res.json(),{status:'rejected'});
 assert.equal(res.headers.get('cache-control'),'no-store');assert.equal(rows(db),1);db.close();
});
test('atomic row ceiling, exact repeated retries, expiry and invalid input not stored',async()=>{
 const {db,env}=dbEnv(),e=feedback(),clock=Math.floor(Date.now()/1000);
 const ins=db.prepare('INSERT INTO native_preview_events VALUES (?,?,?,?,?)');
 for(let i=0;i<ROW_CAP-1;i++)ins.run(crypto.randomUUID(),'a'.repeat(64),i===0?clock-RETENTION_SECONDS-10:clock,'feedback','{}');
 const result=await Promise.all([post(env,e),post(env,e)]);assert.deepEqual((await Promise.all(result.map(r=>r.json()))).map(x=>x.status).sort(),['accepted','duplicate']);
 assert.equal(rows(db),ROW_CAP);assert.equal((await post(env,feedback())).status,429);
 assert.equal((await post(env,e)).status,200);
 await worker.scheduled({},env);assert.equal(rows(db),ROW_CAP-1);
 assert.equal((await post(env,feedback())).status,200);assert.equal(rows(db),ROW_CAP);
 db.close();
});

test('actual eight released versions accepted, future .25 and owned EGL refused',async()=>{
 const {db,env}=dbEnv(),counts=new Map();
 for(const line of fixture('coded.jsonl').trim().split('\n')){
  const e=strictJSON(line);
  validate(e);
  assert(['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'].includes(e.app_version));
  counts.set(e.app_version,(counts.get(e.app_version)??0)+1);
  let r=await post(env,line);assert.equal(r.status,200);assert.deepEqual(await r.json(),{status:'accepted',event_id:e.event_id});
  r=await post(env,line);assert.equal(r.status,200);assert.deepEqual(await r.json(),{status:'duplicate',event_id:e.event_id});
  for(const version of ['0.25.0','0.24','0.24.0-beta','0.24.0\n','0.21.0-beta']){
   const future={...JSON.parse(line),app_version:version,event_id:crypto.randomUUID()};assert.equal((await post(env,future)).status,400);
  }
 }
 assert.deepEqual([...counts.entries()],[['0.17.0',14],['0.18.0',14],['0.19.0',14],['0.20.0',14],['0.21.0',14],['0.22.0',14],['0.23.0',14],['0.24.0',14]]);
 // This separate source-only report codec is NOT approved for ingestion.
 // Reject actual retained synthetic host-report shape, not merely empty payload.
 const ownedFile=new URL('../../original-scene-owned-perf-report/results/results.jsonl',import.meta.url);
 const owned=readFileSync(ownedFile,'utf8').trim().split('\n').map(JSON.parse).filter(x=>x.report?.kind==='owned_egl_operation_window');
 assert(owned.some(x=>x.report.status==='ok')&&owned.some(x=>x.report.status==='invalid'));
 for(const x of owned)for(const version of ['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0','0.25.0']){
  const e=event('owned_egl_operation_window',x.report,version);assert.throws(()=>validate(strictJSON(JSON.stringify(e))));
  assert.equal((await post(env,e)).status,400);
 }
 assert.equal(rows(db),112);db.close();
 console.log('112 actual canonical Java coded envelopes incl14 exact 0.24, exact duplicate ACKs; '+owned.length*9+' owned EGL report envelope refusals; no network');
});
