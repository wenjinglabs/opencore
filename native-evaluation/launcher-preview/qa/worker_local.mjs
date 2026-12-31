// Calls actual Worker fetch using local Node Request/Response and SQLite D1 adapter.
// No DNS, sockets, real server, token, or user data.
import assert from "node:assert/strict";
import fs from "node:fs";
import {DatabaseSync} from "node:sqlite";
import {pathToFileURL,fileURLToPath} from "node:url";
import path from "node:path";
const root=path.resolve(process.argv[2]||fileURLToPath(new URL("../server/",import.meta.url)));
const fixtureDir=path.resolve(process.argv[3]||fileURLToPath(new URL("../../renderer-bench/verification/",import.meta.url)));
const {default:worker,ROW_CAP,RETENTION_SECONDS}=await import(pathToFileURL(path.join(root,"src/worker.mjs")).href);
const db=new DatabaseSync(":memory:");
db.exec(fs.readFileSync(path.join(root,"migrations/0001_preview.sql"),"utf8"));
const d1={prepare(sql){let params=[];const st=db.prepare(sql);return {bind(...a){params=a;return this;},async run(){const r=st.run(...params);return {meta:{changes:Number(r.changes)}};},async first(){return st.get(...params)??null;}};}};
const env={PREVIEW_DB:d1,INGEST_ENABLED:"true"};
const url="https://preview.invalid/v1/launcher-preview/events";
const id=n=>`00000000-0000-4000-8000-${n.toString(16).padStart(12,"0")}`;
const feedback=(n,msg="synthetic test only")=>({schema_version:1,event_id:id(n),kind:"feedback",app_version:"0.1.0",payload:{category:"bug",message:msg}});
const crash=(n,code="java_uncaught")=>({schema_version:1,event_id:id(n),kind:"crash",app_version:"0.1.0",payload:{component:"diagnostics",error_code:code,fatal:code==="java_uncaught"}});
const clone=x=>JSON.parse(JSON.stringify(x));
const perf=(n,suite,profile)=>{
  const f=(suite==="padding"?"pad":"sides")+"-"+profile+".json";
  const b=JSON.parse(fs.readFileSync(path.join(fixtureDir,f),"utf8"));
  // Host observations become *synthetic schema fixtures*, not claimed device measurements.
  b.target_arch="aarch64";b.target_os="android";
  return {schema_version:1,event_id:id(n),kind:"performance",app_version:"0.1.0",payload:{suite,profile,thermal_start:null,thermal_end:2,benchmark:b}};
};
let checks=0;
const count=()=>db.prepare("SELECT count(*) n FROM preview_events").get().n;
async function request(payload,code,opts={},use=env){
  let method=opts.method||"POST",body=opts.raw??JSON.stringify(payload);
  const req=new Request(opts.url||url,{method,headers:opts.headers||{"content-type":"application/json","cf-connecting-ip":"192.0.2.8","user-agent":"synthetic-only"},body:method==="GET"||method==="HEAD"?undefined:body});
  const r=await worker.fetch(req,use);
  assert.equal(r.status,code,"unexpected status "+JSON.stringify({opts,body:String(body).slice(0,80)}));
  assert.match(r.headers.get("content-type")||"",/application\/json/);
  assert.equal(r.headers.get("cache-control"),"no-store");
  checks++;
  return await r.json();
}
await request(feedback(1),503,{}, {PREVIEW_DB:d1});
await request(feedback(1),503,{}, {PREVIEW_DB:d1,INGEST_ENABLED:"false"});
await request(feedback(1),503,{}, {INGEST_ENABLED:"true"});
assert.equal(count(),0);
await request(feedback(1),400,{url:url.replace("https:","http:")});
await request(feedback(1),404,{url:url+"?x=1"});
await request(feedback(1),404,{url:url.replace("events","reports")});
await request(feedback(1),405,{method:"GET"});
await request(feedback(1),415,{headers:{"content-type":"text/plain"}});
await request(feedback(1),415,{headers:{"content-type":"application/json","content-encoding":"gzip"}});
await request(feedback(1),413,{headers:{"content-type":"application/json","content-length":"65537"}});
await request(feedback(1),413,{raw:" ".repeat(65537)});
await request(feedback(1),400,{raw:"{"});
await request(feedback(1),400,{raw:new Uint8Array([0xff,0xfe])});
await request(feedback(1),400,{headers:{"content-type":"application/json","content-length":"10"}});
await request(feedback(1),400,{raw:JSON.stringify(feedback(1)).replace('{"schema_version":1,','{"schema_version":1,"schema_version":1,')});
await request(feedback(1),400,{raw:JSON.stringify(feedback(1)).replace('"schema_version":1','"schema_version":1.0')});
await request({...feedback(1),device_id:"fake-id"},400);
await request({...feedback(1),event_id:"bad-id"},400);
for(const m of [""," ","x".repeat(1001),"https://example.invalid","test@example.invalid","password: fake","C:\\synthetic\\secret","/some/path/test","x\u202ey","\ud800"])
  await request(feedback(1,m),400);
await request({...feedback(1),payload:{category:"bogus",message:"synthetic"}},400);
const ok=await request(feedback(1,"世界🌍"),200);assert.deepEqual(ok,{status:"accepted",event_id:id(1)});
assert.equal(count(),1);
let reordered=Object.fromEntries(Object.entries(feedback(1,"世界🌍")).reverse());
assert.deepEqual(await request(reordered,200),{status:"duplicate",event_id:id(1)});
await request(feedback(1,"tampered"),409);
assert.equal(count(),1);
const stored=db.prepare("SELECT * FROM preview_events WHERE event_id=?").get(id(1));
assert.match(stored.body_sha256,/^[0-9a-f]{64}$/);assert.equal(JSON.parse(stored.body).payload.message,"世界🌍");
assert(!stored.body.includes("192.0.2.8")&&!stored.body.includes("synthetic-only"));
await request(crash(2),200);
await request(crash(3,"prior_run_unclean"),200);
await request({...crash(9),payload:{component:"diagnostics",error_code:"prior_run_unclean",fatal:true}},400);
await request({...crash(9),payload:{...crash(9).payload,stack:"fake path"}},400);
await request({...crash(9),payload:{...crash(9).payload,component:"unknown"}},400);
let n=10;
for(const suite of ["padding","sides"])for(const profile of ["quick","full"]){
  const good=perf(n++,suite,profile);
  await request(good,200);
  const badmakers=[
    p=>p.payload.thermal_start=7,p=>p.payload.thermal_end=-1,p=>p.payload.profile=profile==="quick"?"full":"quick",
    p=>p.payload.benchmark.target_os="linux",p=>p.payload.benchmark.elapsed_wall_ms=1,p=>p.payload.benchmark.device_model="fake",
    p=>p.payload.benchmark.clock="wall",p=>p.payload.benchmark.oracle_cases=0
  ];
  if(suite==="padding")badmakers.push(p=>p.payload.benchmark.results[0].samples[0].order="BA",p=>p.payload.benchmark.results[0].samples[0].a_ns=0,p=>p.payload.benchmark.results[0].output_digest_hex="0".repeat(16));
  else badmakers.push(p=>p.payload.benchmark.csv=p.payload.benchmark.csv.replace("CAB,","ABC,"),p=>p.payload.benchmark.csv=p.payload.benchmark.csv.split("\n").slice(0,2).join("\n"),p=>p.payload.benchmark.oracle.mask_triples=0);
  for(const mutate of badmakers){let bad=clone(good);bad.event_id=id(n++);mutate(bad);await request(bad,400);}
}
if(process.argv[4]){
  const actual=path.resolve(process.argv[4]);
  const expected=["feedback","padding-quick","padding-full","sides-quick","sides-full","unclean","fatal"];
  for(const name of expected){const body=fs.readFileSync(path.join(actual,name+".json"),"utf8");const e=JSON.parse(body);assert.deepEqual(await request(e,200,{raw:body}),{status:"accepted",event_id:e.event_id});assert.deepEqual(await request(e,200,{raw:body}),{status:"duplicate",event_id:e.event_id});}
  console.log("PASS 7 actual host Java DiagnosticStore envelope exports accepted and duplicate-acked by real Worker");
}
const concurrent=feedback(100);
const acks=await Promise.all(Array.from({length:12},()=>request(concurrent,200)));
assert.equal(acks.filter(x=>x.status==="accepted").length,1);
assert.equal(acks.filter(x=>x.status==="duplicate").length,11);
// Fill storage with nonprivate synthetic rows directly through the actual schema.
const insert=db.prepare("INSERT INTO preview_events(event_id,body_sha256,created_at,kind,body) VALUES (?,?,?,?,?)");
let t=Math.floor(Date.now()/1000);
for(let i=1000; count()<ROW_CAP; i++)insert.run(id(i),"a".repeat(64),t,"feedback",JSON.stringify(feedback(i)));
assert.equal(count(),ROW_CAP);
await request(feedback(9000),429);
assert.equal(count(),ROW_CAP);
await request(concurrent,200);await request(feedback(100,"tampered at cap"),409);
db.prepare("UPDATE preview_events SET created_at=? WHERE event_id=?").run(t-RETENTION_SECONDS-120,id(1));
db.prepare("UPDATE preview_events SET created_at=? WHERE event_id=?").run(t-RETENTION_SECONDS+120,id(2));
await worker.scheduled({},env);
assert.equal(count(),ROW_CAP-1);
assert(!db.prepare("SELECT event_id FROM preview_events WHERE event_id=?").get(id(1)));
assert(db.prepare("SELECT event_id FROM preview_events WHERE event_id=?").get(id(2)));
await request(feedback(9000),200);
assert.equal(count(),ROW_CAP);
console.log(`PASS ${checks} local Worker request checks, both profile suites, strict payload/UTF8, no public read, disabled-default, dedup/conflict/concurrent retry, row cap and timed retention on actual SQLite migration`);
