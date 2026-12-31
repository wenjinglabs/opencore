/** Local, real workerd entrypoint + Miniflare's local D1/R2. No cloud resources or deploy. */
import assert from 'node:assert/strict';
import { randomUUID, createHash } from 'node:crypto';
import { readFile, mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { resolve, join } from 'node:path';
import { execFileSync } from 'node:child_process';
import { Miniflare, convertV4MiniflareOptions } from 'miniflare';

const server = resolve(process.argv[2] ?? '..'); // phone-bench-v2/server/cloudflare
const state = await mkdtemp(join(tmpdir(), 'opencore-worker-smoke-'));
const reportToken = randomUUID(), adminToken = randomUUID();
const url = 'https://bench.invalid';
const bytes = new TextEncoder().encode('local synthetic object, not an Android package');
const hash = createHash('sha256').update(bytes).digest('hex');
const apkPath = '/v1/apk/v3/'+hash+'.apk';
let mf;
let checks = 0;
const checked = name => {console.log('PASS '+name); ++checks;};
const opts = enable => convertV4MiniflareOptions({
  host:'127.0.0.1', port:0, inspectorPort:0, cf:false,
  compatibilityDate:'2026-06-01',
  modules:['worker.mjs','schema.mjs'].map(name=>({type:'ESModule',path:join(server,'src',name)})), modulesRoot:join(server,'src'),
  bindings:{REPORT_TOKEN:reportToken, ADMIN_TOKEN:adminToken,
    ...(enable ? {APK_ENABLED:'true',APK_VERSION:'3',APK_SHA256:hash,APK_SIZE:String(bytes.length),RELEASE_PREFIX:'opencore-bench/'} : {})},
  outboundService: () => { throw new Error('Worker outbound access disabled in local smoke test'); },
  d1Databases:{DB:'opencore-local-test'}, resourcePersistencePath:state,
  ...(enable ? {r2Buckets:{RELEASES:'opencore-local-test-releases'}} : {})
});
const base = JSON.parse(execFileSync('python3',['-B','-c','import json; from test_receiver import fixture; print(json.dumps(fixture()))'],
   {cwd:resolve(server,'..'),env:{PATH:process.env.PATH,PYTHONDONTWRITEBYTECODE:'1'}}));
const run=(path,opts={})=>mf.dispatchFetch(url+path,opts);
const headers=(t,extra={})=>({...t&&{authorization:'Bearer '+t},...extra});
const post=(e,t=reportToken)=>run('/v1/reports',{method:'POST',headers:headers(t,{'content-type':'application/json','idempotency-key':e.report_id}),body:JSON.stringify(e)});
const admin=(path,t=adminToken)=>run(path,{headers:headers(t)});
const cfg=(obj,t=adminToken)=>run('/v1/admin/config',{method:'PUT',headers:headers(t,{'content-type':'application/json'}),body:JSON.stringify(obj)});
const status=async(req,expected)=>{let r=await req;assert.equal(r.status,expected);return r};
const json=async(req,n=200)=>await(await status(req,n)).json();
const fresh=()=>({...base,report_id:randomUUID()});
const count=async(db)=>(await db.prepare('SELECT count(*) AS n FROM reports').first()).n;
try {
  mf=new Miniflare(opts(false)); await mf.ready;
  const db=await mf.getD1Database('DB');
  const migration=await readFile(join(server,'migrations/0001_initial.sql'),'utf8');
  // This exact DDL file has no SQL strings/triggers containing semicolons.
  // Apply its four statements atomically; not a general-purpose migration parser.
  const stmts=migration.trim().split(';').map(x=>x.trim()).filter(Boolean);
  await db.batch(stmts.map(s=>db.prepare(s)));
  assert.deepEqual(await json(run('/v1/manifest')),{schema_version:1,config_version:1,case_mask:511,work_multiplier:1,latest_version_code:2});
  await status(run(apkPath),404); checked('D1 migration, default manifest and disabled cold-download route');
  await status(post(base,null),401); await status(post(base,adminToken),401);
  await status(admin('/v1/admin/reports',reportToken),401); await status(admin('/v1/admin/reports/'+base.report_id,null),401);
  assert.equal(await count(db),0); checked('report/admin credentials separated');
  assert.deepEqual(await json(post(base),201),{report_id:base.report_id,status:'stored'});
  assert.deepEqual(await json(post(Object.fromEntries(Object.entries(base).reverse())),200),{report_id:base.report_id,status:'duplicate'});
  await status(post({...base,report:{...base.report,elapsed_wall_ms:2}}),409);
  const privateReport=fresh(); privateReport.report=structuredClone(privateReport.report); privateReport.report.device.serial='not-a-real-serial';
  await status(post(privateReport),400); checked('store, canonical repeat, payload conflict and private-field rejection');
  assert.deepEqual(await json(admin('/v1/admin/reports/'+base.report_id)),base);
  const listing=await json(admin('/v1/admin/reports?limit=1'));
  assert.deepEqual(Object.keys(listing.reports[0]).sort(),['created_at','id','profile']);
  assert.equal(listing.next_cursor,base.report_id); assert.deepEqual((await json(admin('/v1/admin/reports?after='+listing.next_cursor))).reports,[]);
  await status(admin('/v1/admin/reports?limit=51'),400); checked('private archive read, bounded list, stable pagination');
  const repeat=fresh(); const parallel=await Promise.all(Array.from({length:6},()=>post(repeat)));
  assert.deepEqual(parallel.map(r=>r.status).sort(),[200,200,200,200,200,201]); assert.equal(await count(db),2);
  checked('six concurrent POSTs for one report: 1 stored and 5 duplicate');
  const config={config_version:2,case_mask:2,work_multiplier:3};
  await status(cfg(config,reportToken),401); await status(cfg(config),200); await status(cfg(config),409);
  await status(cfg({...config,config_version:3,apk_url:'https://invalid.test/'}),400);
  assert.equal((await json(run('/v1/manifest'))).case_mask,2);checked('hot config monotonicity, authorization and unknown field rejection');
  // Two real validated rows already exist. Seed 497 old synthetic bookkeeping rows, leaving one slot.
  await db.prepare("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<497) INSERT INTO reports SELECT 'fixture-'||i,'fixture',1,'quick','{}' FROM n").run();
  assert.equal(await count(db),499);
  const last=await Promise.all(Array.from({length:6},()=>post(fresh())));
  assert.deepEqual(last.map(r=>r.status).sort(),[201,507,507,507,507,507]);assert.equal(await count(db),500);
  await status(post(base),200);checked('six concurrent new IDs at 499 rows: exactly one stored, duplicate allowed at cap');
  const worker=await mf.getWorker(); const scheduled=await worker.scheduled({cron:'13 3 * * *'});
  assert.equal(scheduled.outcome,'ok'); assert.equal(await count(db),3);
  await status(post(fresh()),201); checked('scheduled event prunes old rows, preserves recent rows, reopens capacity');
  await mf.dispose();mf=undefined;
  mf=new Miniflare(opts(true)); await mf.ready;
  const hotOnly={schema_version:1,config_version:2,case_mask:2,work_multiplier:3,latest_version_code:2};
  const assertHotOnly=async()=>assert.deepEqual(await json(run('/v1/manifest')),hotOnly);
  await assertHotOnly();
  checked('manifest keeps hot config and advertises no cold update while the exact R2 key is absent');
  assert.deepEqual(await json(admin('/v1/admin/reports/'+base.report_id)),base); checked('D1 reports and hot config survive a local workerd restart');
  await status(run(apkPath),404); const bucket=await mf.getR2Bucket('RELEASES');
  const suffix='releases/v3/'+hash+'.apk', objectKey='opencore-bench/'+suffix;
  const customMetadata={sha256:hash,version:'3'};
  await bucket.put(suffix,bytes,{customMetadata}); await status(run(apkPath),404); await assertHotOnly();
  checked('R2 unprefixed lookalike object never exposed');
  await bucket.put(objectKey,bytes); await status(run(apkPath),503); await assertHotOnly();
  await bucket.put(objectKey,bytes,{customMetadata:{...customMetadata,version:'4'}}); await status(run(apkPath),503); await assertHotOnly();
  await bucket.put(objectKey,bytes,{customMetadata:{...customMetadata,sha256:'b'.repeat(64)}}); await status(run(apkPath),503); await assertHotOnly();
  await bucket.put(objectKey,bytes.subarray(1),{customMetadata}); await status(run(apkPath),503); await assertHotOnly();
  checked('R2 missing/wrong identity metadata and unexpected length suppress the manifest and fail downloads closed');
  await bucket.put(objectKey,bytes,{customMetadata});
  assert.deepEqual(await json(run('/v1/manifest')),{...hotOnly,latest_version_code:3,apk_url:url+apkPath,apk_sha256:hash});
  checked('manifest adds only the validated exact R2 object, preserving hot config');
  const download=await status(run(apkPath),200);assert.equal(download.headers.get('content-type'),'application/vnd.android.package-archive');
  assert.equal(Number(download.headers.get('content-length')),bytes.length);assert.equal(download.headers.get('cache-control'),'no-store');
  assert.equal(createHash('sha256').update(new Uint8Array(await download.arrayBuffer())).digest('hex'),hash);
  await status(run('/v1/apk/v3/'+('0'.repeat(64))+'.apk'),404);await status(run('/v1/apk/'),404);await status(run(apkPath+'?list=1'),400);
  checked('local R2 binding: pinned fixture fetched byte-for-byte, missing/wrong key and listing denied');
  await bucket.delete(objectKey); await assertHotOnly(); await status(run(apkPath),404);
  checked('deleted object disappears from manifest and cannot be downloaded');
  await mf.dispose();mf=undefined;
  mf=new Miniflare(opts(false));await mf.ready;
  await assertHotOnly(); await status(run(apkPath),404);
  checked('cold option explicitly disabled: R2 entirely unbound, hot config remains readable');
  console.log('SUMMARY '+checks+' scenario groups passed (synthetic only)');
} finally {
  try { if(mf) await mf.dispose(); } finally { await rm(state,{force:true,recursive:true}); }
}
