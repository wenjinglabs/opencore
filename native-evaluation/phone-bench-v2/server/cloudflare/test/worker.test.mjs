import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {DatabaseSync} from 'node:sqlite';
import w from '../src/worker.mjs';
import {strictJSON} from '../src/schema.mjs';
// Actual SQLite engine for migration/statements. This adapter implements the small binding subset used above.
// No Cloudflare account, deployment, binding credentials or Internet traffic are involved.
function setup(){
 const sql=new DatabaseSync(':memory:');sql.exec(readFileSync(new URL('../migrations/0001_initial.sql',import.meta.url),'utf8'));
 const db={prepare(s){function wrapper(params=[]){const stmt=sql.prepare(s);return {bind:(...xs)=>wrapper(xs),
    first:async()=>stmt.get(...params)??null,all:async()=>({results:stmt.all(...params)}),run:async()=>({meta:{changes:stmt.run(...params).changes}})}}return wrapper()}};
 return {env:{DB:db,REPORT_TOKEN:crypto.randomUUID(),ADMIN_TOKEN:crypto.randomUUID()},sql};
}
function call(env,path,body=null,token=env.REPORT_TOKEN,method=body===null?'GET':'POST',more={}){
 const raw=body===null?undefined:typeof body==='string'?body:JSON.stringify(body);
 const headers={...body===null?{}:{'content-type':'application/json'},...token?{authorization:'Bearer '+token}:{},...more};
 return w.fetch(new Request('https://bench.invalid'+path,{method,headers,body:raw}),env);
}
const synthetic=JSON.parse(execFileSync('python3',['-c','import json; from test_receiver import fixture; print(json.dumps(fixture()))'],{
 cwd:fileURLToPath(new URL('../../',import.meta.url)),env:{...process.env,PYTHONDONTWRITEBYTECODE:'1'}}));
const sample=()=>structuredClone(synthetic);
const post=(env,o,token=env.REPORT_TOKEN,headers={})=>call(env,'/v1/reports',o,token,'POST',{'idempotency-key':o.report_id,...headers});
test('Python wire fixture: ACK, canonical repeat, conflict, invalid/private fields',async()=>{
 const {env}=setup(),e=sample();let r=await post(env,e);assert.equal(r.status,201);assert.deepEqual(await r.json(),{report_id:e.report_id,status:'stored'});
 const rev=Object.fromEntries(Object.entries(e).reverse());r=await post(env,rev);assert.equal(r.status,200);assert.deepEqual(await r.json(),{report_id:e.report_id,status:'duplicate'});
 e.report.elapsed_wall_ms++;assert.equal((await post(env,e)).status,409);
 for(const patch of [o=>o.report.device.email='x',o=>o.report.report_valid=false,o=>o.report.interrupted_foreground=true,o=>o.report.benchmark.results[0].samples[0].b_ns=false,
    o=>o.report.benchmark.results[0].samples[0].order='CBA',o=>o.report.benchmark.case_mask=8]){const b=sample();patch(b);assert.equal((await post(env,b)).status,400)}
 assert.equal((await post(env,e,env.REPORT_TOKEN,{'idempotency-key':crypto.randomUUID()})).status,400);
});
test('separate report and admin auth; bounded archive listing and private GET by ID',async()=>{
 const {env}=setup(),e=sample();
 assert.equal((await post(env,e,env.ADMIN_TOKEN)).status,401);assert.equal((await post(env,e,'')).status,401);
 assert.equal((await post(env,e)).status,201);assert.equal((await call(env,'/v1/admin/reports')).status,401);
 assert.equal((await call(env,'/v1/admin/reports/'+e.report_id,null,'')).status,401);
 let r=await call(env,'/v1/admin/reports?limit=1',null,env.ADMIN_TOKEN);assert.equal(r.status,200);const list=await r.json();assert.equal(list.next_cursor,e.report_id);assert.deepEqual(Object.keys(list.reports[0]).sort(),['created_at','id','profile']);
 r=await call(env,'/v1/admin/reports?after='+list.next_cursor,null,env.ADMIN_TOKEN);assert.deepEqual((await r.json()).reports,[]);
 r=await call(env,'/v1/admin/reports/'+e.report_id,null,env.ADMIN_TOKEN);assert.deepEqual(await r.json(),e);
 for(const q of ['?limit=51','?limit=1&limit=2','?limit=1&unknown=x','?after=oops'])assert.equal((await call(env,'/v1/admin/reports'+q,null,env.ADMIN_TOKEN)).status,400);
 env.ADMIN_TOKEN=env.REPORT_TOKEN;assert.equal((await post(env,e)).status,503);
});
test('monotonic admin config updates plus no APK by default; private bucket opt-in only',async()=>{
 const {env}=setup();
 const manifest=async()=>await(await call(env,'/v1/manifest',null,'')).json();
 assert.deepEqual(await manifest(),{schema_version:1,config_version:1,case_mask:511,work_multiplier:1,latest_version_code:2});
 const cfg={config_version:2,case_mask:2,work_multiplier:3};
 for(const [token,expected] of [[env.REPORT_TOKEN,401],[env.ADMIN_TOKEN,200],[env.ADMIN_TOKEN,409]]){
   assert.equal((await call(env,'/v1/admin/config',cfg,token,'PUT')).status,expected)}
 assert.equal((await manifest()).case_mask,2);
 assert.equal((await call(env,'/v1/admin/config',{...cfg,config_version:3,apk_url:'https://other.invalid/'},env.ADMIN_TOKEN,'PUT')).status,400);
 const hash='a'.repeat(64),url='/v1/apk/v3/'+hash+'.apk';
 assert.equal((await call(env,url)).status,404);
 let keys=[];const object={size:3,customMetadata:{sha256:hash,version:'3'}};Object.assign(env,{APK_ENABLED:'true',APK_VERSION:'3',APK_SHA256:hash,APK_SIZE:'3',RELEASES:{head:async key=>{keys.push(['head',key]);return object},get:async key=>{keys.push(['get',key]);return {...object,body:'abc'}}}});
 assert.equal((await manifest()).apk_url,'https://bench.invalid'+url);
 assert.equal((await call(env,url+'/extra')).status,404);const r=await call(env,url);assert.equal(await r.text(),'abc');assert.equal(r.headers.get('cache-control'),'no-store');assert.deepEqual(keys,[['head','opencore-bench/releases/v3/'+hash+'.apk'],['get','opencore-bench/releases/v3/'+hash+'.apk']]);
});
test('stream size/UTF-8/duplicates, strict keys and no compressed body',async()=>{
 const {env}=setup(),e=sample(),h={'idempotency-key':e.report_id};
 for(const [raw,more,expected] of [[' '.repeat(131073),{},413],['not JSON',{},400],['{}',{'content-encoding':'gzip'},400],['{}',{'content-type':'text/html'},415],
   [JSON.stringify(e).replace('"schema_version":1','"schema_version":1,"schema_version":1'),{},400],
   [JSON.stringify(e).replace('"model":"test"','"model":"test","model":"test"'),{},400]]){
   assert.equal((await call(env,'/v1/reports',raw,env.REPORT_TOKEN,'POST',{...h,...more})).status,expected)}
 assert.throws(()=>strictJSON('{"a":{"x":1,"\\u0078":2}}'));assert.deepEqual(strictJSON('{"a":"x:{,}[]","b":[{"a":2},{"a":1}]}').b,[{a:2},{a:1}]);
 for(const nk of ['1.0','1e0','1.0000000000000000001','9007199254740993'])assert.throws(()=>strictJSON('{"v":'+nk+'}'));
 const r=await w.fetch(new Request('https://bench.invalid/v1/reports',{method:'POST',body:new Uint8Array([0xff]),headers:{...h,'content-type':'application/json',authorization:'Bearer '+env.REPORT_TOKEN}}),env);assert.equal(r.status,400);
});
test('row cap, existing ACK still replays at cap, cron removes >30 day old rows',async()=>{
 const {env,sql}=setup(),e=sample();assert.equal((await post(env,e)).status,201);
 const add=sql.prepare("INSERT INTO reports VALUES(?,'synthetic',1,'quick','{}')");
 for(let i=0;i<499;i++)add.run(String(i));
 const other=sample();other.report_id=crypto.randomUUID();assert.equal((await post(env,other)).status,507);assert.equal((await post(env,e)).status,200);
 await w.scheduled(null,env);assert.equal(sql.prepare('SELECT count(*) n FROM reports').get().n,1);assert.equal((await post(env,other)).status,201);
});

test('R2: only the configured release under the fixed namespace, no other object operations',async()=>{
 const {env}=setup(),hash='b'.repeat(64),url='/v1/apk/v9/'+hash+'.apk',keys=[],heads=[];
 const good={size:3,customMetadata:{sha256:hash,version:'9'},body:'abc'};let object=good;
 Object.assign(env,{APK_ENABLED:'true',APK_SIZE:'3',APK_VERSION:'9',APK_SHA256:hash,
   RELEASE_PREFIX:'opencore-bench/',RELEASES:{head:async key=>{heads.push(key);return object},get:async key=>{keys.push(key);return object}}});
 for(const path of [url.replace('/v9/','/v8/'),url.replace(hash,'c'.repeat(64)),url+'/extra',url.replace('/v9/','/v9%2f'),url.replace(hash,'%2e%2e%2f'+hash),'/v1/apk/']){
   assert.equal((await call(env,path)).status,404);
 }
 assert.equal((await call(env,url+'?key=something')).status,400);
 for(const m of ['HEAD','DELETE','PUT','POST'])assert.equal((await call(env,url,null,null,m)).status,404);
 for(const prefix of ['','/','another-app/','opencore-bench/../','opencore-bench/releases/']){
   env.RELEASE_PREFIX=prefix;assert.equal((await call(env,url)).status,503);
 }
 env.RELEASE_PREFIX='opencore-bench/';
 for(const [field,invalid] of Object.entries({APK_SIZE:['0','33554433','03','3e0',3,undefined],APK_VERSION:['2','09','2147483648','9e0'],APK_SHA256:[hash.toUpperCase(),hash+'\n']})){
   const old=env[field];for(const bad of invalid){env[field]=bad;assert.equal((await call(env,url)).status,503)}env[field]=old;
 }
 for(const value of [true,'TRUE','1',undefined]){env.APK_ENABLED=value;assert.equal((await call(env,url)).status,404);assert.equal((await (await call(env,'/v1/manifest')).json()).apk_url,undefined)}
 assert.equal(keys.length,0);assert.equal(heads.length,0);env.APK_ENABLED='true';
 for(const bad of [null,{...good,size:2},{...good,size:0},{...good,size:33554433},{...good,customMetadata:{}},{...good,customMetadata:{sha256:hash,version:'09'}},{...good,customMetadata:{sha256:'0'.repeat(64),version:'9'}}]){
   object=bad;const manifest=await call(env,'/v1/manifest');assert.equal(manifest.status,200);assert.deepEqual(await manifest.json(),{schema_version:1,config_version:1,case_mask:511,work_multiplier:1,latest_version_code:2});const res=await call(env,url);assert.equal(res.status,bad===null?404:503);assert.notEqual(await res.text(),'abc');
 }
 object=good;assert.equal((await (await call(env,'/v1/manifest')).json()).apk_url,'https://bench.invalid'+url);assert.equal(await (await call(env,url)).text(),'abc');assert.ok([...keys,...heads].every(k=>k==='opencore-bench/releases/v9/'+hash+'.apk'));
});

test('R2 manifest discovery does one validated HEAD only when opted in, and preserves hot config on errors',async()=>{
 const {env}=setup(),hash='c'.repeat(64),heads=[];
 const fallback={schema_version:1,config_version:4,case_mask:2,work_multiplier:4,latest_version_code:2};
 assert.equal((await call(env,'/v1/admin/config',{config_version:4,case_mask:2,work_multiplier:4},env.ADMIN_TOKEN,'PUT')).status,200);
 Object.assign(env,{APK_VERSION:'9',APK_SHA256:hash,APK_SIZE:'3',
   RELEASES:{head:async key=>{heads.push(key);throw Error('synthetic R2 outage')},get:async()=>{assert.fail('manifest must not fetch the APK body')}}});
 const manifest=async()=>{const r=await call(env,'/v1/manifest',null,'');assert.equal(r.status,200);return r.json()};
 assert.deepEqual(await manifest(),fallback);assert.equal(heads.length,0);
 env.APK_ENABLED='true';env.RELEASE_PREFIX='bad-prefix';assert.deepEqual(await manifest(),fallback);assert.equal(heads.length,0);
 env.RELEASE_PREFIX='opencore-bench/';assert.deepEqual(await manifest(),fallback);assert.deepEqual(heads,['opencore-bench/releases/v9/'+hash+'.apk']);
});
