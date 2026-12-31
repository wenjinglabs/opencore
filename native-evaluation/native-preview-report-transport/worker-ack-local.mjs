// Pure in-process Worker invocation on ephemeral SQLite. No global fetch,
// actual endpoint, deployment, credentials or real report.
import {readFileSync,writeFileSync} from 'node:fs';
import {DatabaseSync} from 'node:sqlite';
import assert from 'node:assert/strict';
import worker from '../native-preview-telemetry/src/worker.mjs';

const ENDPOINT='https://native-preview.invalid/v1/native-preview/events';
const rows=readFileSync(process.argv[2],'utf8').trim().split('\n');
assert.equal(rows.length,16);
const db=new DatabaseSync(':memory:');
db.exec(readFileSync(new URL('../native-preview-telemetry/migrations/0001_native_preview.sql',import.meta.url),'utf8'));
let dbOps=0;const binding={prepare(sql){dbOps++;const stmt=db.prepare(sql);return {bind(...args){return {
    async run(){return {meta:{changes:Number(stmt.run(...args).changes)}}},
    async first(){return stmt.get(...args)??null}
};}};}};
const enabled={INGEST_ENABLED:'true',NATIVE_PREVIEW_DB:binding},disabled={INGEST_ENABLED:'false',NATIVE_PREVIEW_DB:binding};
const out=[];
async function local(body,env,uuid,status,expected){
    const request=new Request(ENDPOINT,{method:'POST',headers:{'content-type':'application/json; charset=utf-8'},body});
    const before=dbOps;const r=await worker.fetch(request,env); // direct local function, not global network fetch
    assert.equal(r.status,status);if(status===400||status===503)assert.equal(dbOps,before);
    const text=await r.text();
    assert(Buffer.byteLength(text)<=256);
    const payload=JSON.parse(text);
    if(status===200)assert.deepEqual(payload,{status:expected.toLowerCase(),event_id:uuid});
    else assert.deepEqual(payload,{status:'rejected'});
    out.push([uuid,r.status,expected,r.headers.get('content-type'),r.headers.get('content-encoding')??'',text].join('\t'));
}
for(const line of rows){
    const e=JSON.parse(line);
    assert(['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'].includes(e.app_version));
    await local(line,disabled,e.event_id,503,'RETRYABLE');
    await local(line,enabled,e.event_id,200,'ACCEPTED');
    await local(line,enabled,e.event_id,200,'DUPLICATE');
    const changed=JSON.parse(line);
    if(changed.kind==='feedback')changed.payload.code='controls_issue';
    else changed.payload.component='launcher';
    await local(JSON.stringify(changed),enabled,e.event_id,409,'CONFLICT');
}
const future=JSON.parse(rows[0]);future.app_version='0.25.0';future.event_id=crypto.randomUUID();
await local(JSON.stringify(future),enabled,future.event_id,400,'REJECTED');
const report=readFileSync(new URL('../original-scene-owned-perf-report/results/results.jsonl',import.meta.url),'utf8').trim().split('\n').map(x=>JSON.parse(x)).find(x=>x.report?.kind==='owned_egl_operation_window'&&x.report.status==='ok').report;
const unreviewed={schema_version:1,event_id:crypto.randomUUID(),kind:'owned_egl_operation_window',app_version:'0.24.0',payload:report};
await local(JSON.stringify(unreviewed),enabled,unreviewed.event_id,400,'REJECTED');
assert.equal(db.prepare('SELECT COUNT(*) AS n FROM native_preview_events').get().n,16);
db.close();
writeFileSync(process.argv[3],out.join('\n')+'\n');
