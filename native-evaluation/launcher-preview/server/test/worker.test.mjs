import test from 'node:test';
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync} from 'node:fs';
import worker,{ROW_CAP,RETENTION_SECONDS} from '../src/worker.mjs';
import {MAX_BYTES} from '../src/schema.mjs';
const uri='https://preview.invalid/v1/launcher-preview/events';
const migration=readFileSync(new URL('../migrations/0001_preview.sql',import.meta.url),'utf8');
function dbEnv(){
 const db=new DatabaseSync(':memory:');db.exec(migration);
 const PREVIEW_DB={prepare(sql){
  const stmt=db.prepare(sql);
  return {bind(...args){return {
   async run(){return {meta:{changes:Number(stmt.run(...args).changes)}}},
   async first(){return stmt.get(...args)??null}
  };}};
 }};
 return {db,env:{PREVIEW_DB,INGEST_ENABLED:'true'}};
}
const event=(kind,payload)=>({schema_version:1,event_id:crypto.randomUUID(),kind,app_version:'0.1.0',payload});
const feedback=()=>event('feedback',{category:'performance',message:'加载区块有点卡'});
const crash=()=>event('crash',{component:'launcher',error_code:'java_uncaught',fatal:true});
const post=(env,e,opts={})=>worker.fetch(new Request(opts.uri??uri,{method:'POST',headers:{'content-type':'application/json',...opts.headers},body:typeof e==='string'||e instanceof Uint8Array?e:JSON.stringify(e)}),env);
test('accepts, dedupes canonical field order, rejects id conflict and leaves body unchanged',async()=>{
 const {db,env}=dbEnv(),e=feedback();
 const [r1,r2]=await Promise.all([post(env,e),post(env,{payload:{message:e.payload.message,category:e.payload.category},app_version:e.app_version,kind:e.kind,event_id:e.event_id,schema_version:1})]);
 const out=await Promise.all([r1.json(),r2.json()]);
 assert.deepEqual(out.map(x=>x.status).sort(),['accepted','duplicate']);
 assert(out.every(x=>x.event_id===e.event_id));
 const copy=structuredClone(e);copy.payload.message='different';
 assert.equal((await post(env,copy)).status,409);
 assert.equal(JSON.parse(db.prepare('SELECT body FROM preview_events').get().body).payload.message,e.payload.message);
 assert.equal(db.prepare('SELECT COUNT(*) n FROM preview_events').get().n,1);
 assert.equal((await post(env,crash())).status,200);
 db.close();
});
test('rejects malformed/private data, unknown keys, duplicate keys, invalid schema, and wrong methods/routes',async()=>{
 const {db,env}=dbEnv();
 const reject=async (e,status=400,opts)=>assert.equal((await post(env,e,opts)).status,status);
 for(const msg of ['', ' ', 'x'.repeat(1001), 'me@example.com','https://example.invalid/secret','https://secret.invalid','/home/user/secret','C:\\Users\\test','token: secret','password=abcdef','123456789011','x'.repeat(40),'\u0000','\ud800']){
  const e=feedback();e.payload.message=msg;await reject(e);
 }
 const z=feedback();z.payload.device='x';await reject(z);
 const e=feedback();e.event_id='bad';await reject(e);
 const c=crash();c.payload.fatal=false;await reject(c);
 const v=feedback();v.app_version='9.9.9';await reject(v);
 const a=feedback();await reject(JSON.stringify(a).replace('"schema_version":1','"schema_version":1,"schema_\\u0076ersion":1'));
 await reject(JSON.stringify(a).replace('"schema_version":1','"schema_version":1.0'));
 await reject(new Uint8Array([0xc0,0x80]));
 await reject('x'.repeat(MAX_BYTES+1),413);
 await reject(feedback(),415,{headers:{'content-type':'text/plain'}});
 await reject(feedback(),415,{headers:{'content-encoding':'gzip'}});
 await reject(feedback(),404,{uri:uri+'?x=y'});
 await reject(feedback(),404,{uri:'https://preview.invalid/v1/admin/reports'});
 assert.equal((await worker.fetch(new Request(uri),env)).status,405);
 assert.equal((await post({...env,INGEST_ENABLED:'false'},feedback())).status,503);
 assert.equal(db.prepare('SELECT COUNT(*) n FROM preview_events').get().n,0);
 db.close();
});
test('enforces exact pinned renderer shapes; all fixture tests are synthetic protocol objects, not phone measurements',async()=>{
 const {db,env}=dbEnv();
 // Existing Linux-generated fixture reports reused as schema examples only:
 // alter platform string in memory to exercise Android acceptance, not a real report.
 const candidates=[
  '../../../launcher-core/native-evaluation/renderer-bench/verification/pad-quick.json',
  '../../../launcher-core/native-evaluation/renderer-bench/verification/pad-full.json',
  '../../../launcher-core/native-evaluation/renderer-bench/verification/sides-quick.json',
  '../../../launcher-core/native-evaluation/renderer-bench/verification/sides-full.json',
  '../../../renderer-bench/verification/pad-quick.json',
  '../../../renderer-bench/verification/pad-full.json',
  '../../../renderer-bench/verification/sides-quick.json',
  '../../../renderer-bench/verification/sides-full.json'
 ];
 let done=0;
 for(const path of candidates){
  let b;try{b=JSON.parse(readFileSync(new URL(path,import.meta.url),'utf8'));}catch{continue}
  const suite=b.kind==='standalone_padding_cpu'?'padding':'sides';
  const p={suite,profile:b.profile,thermal_start:0,thermal_end:null,benchmark:b};
  assert.equal((await post(env,event('performance',p))).status,400,'host report must be rejected');
  b.target_arch='aarch64';b.target_os='android';
  assert.equal((await post(env,event('performance',p))).status,200,path);done++;
  const invalid=structuredClone(p);invalid.benchmark.upstream='0'.repeat(40);assert.equal((await post(env,event('performance',invalid))).status,400);
  const leaked=structuredClone(p);leaked.device='not allowed';assert.equal((await post(env,event('performance',leaked))).status,400);
  const bad=structuredClone(p);
  if(suite==='padding')bad.benchmark.results[0].output_digest_hex='0'.repeat(16);else bad.benchmark.csv=bad.benchmark.csv.replace('trace_checksum','trace_corrupt');
  assert.equal((await post(env,event('performance',bad))).status,400);
  const thermal=structuredClone(p);thermal.thermal_start=7;assert.equal((await post(env,event('performance',thermal))).status,400);
 }
 assert.equal(done,4,'four historical fixture shapes must be exercised, no actual phone data stored');
 db.close();
});
test('atomic cap bounds D1; duplicate remains idempotent at cap; scheduled retention removes expired rows only',async()=>{
 const {env,db}=dbEnv(),e=feedback(),clock=Math.floor(Date.now()/1000);
 const ins=db.prepare('INSERT INTO preview_events VALUES (?,?,?,?,?)');
 for(let i=0;i<ROW_CAP-1;i++)ins.run(crypto.randomUUID(),'a'.repeat(64),i===0?clock-RETENTION_SECONDS-10:clock,'feedback','{}');
 assert.equal((await post(env,e)).status,200);
 assert.equal((await post(env,feedback())).status,429);
 assert.equal((await post(env,e)).status,200);
 await worker.scheduled({},env);
 assert.equal(db.prepare('SELECT COUNT(*) n FROM preview_events').get().n,ROW_CAP-1);
 assert.equal((await post(env,feedback())).status,200);
 db.close();
});
