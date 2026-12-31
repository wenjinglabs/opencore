// Offline exact released Worker exercise with actual candidate Java JSON.
// No fetch to network: Request handed directly to imported Worker.
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync,readdirSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
const [root,dir]=process.argv.slice(2);
const {strictJSON,validate,validateSnapshot,validateReplay}=await import(pathToFileURL(join(root,'src/schema.mjs')).href);
const worker=(await import(pathToFileURL(join(root,'src/worker.mjs')).href)).default;
const db=new DatabaseSync(':memory:');db.exec(readFileSync(join(root,'migrations/0001_native_preview.sql'),'utf8'));
const env={INGEST_ENABLED:'true',NATIVE_PREVIEW_DB:{prepare(sql){const stmt=db.prepare(sql);return{bind(...a){return{async run(){return{meta:{changes:Number(stmt.run(...a).changes)}}},async first(){return stmt.get(...a)??null}}}}}}};
const count=()=>db.prepare('SELECT COUNT(*) n FROM native_preview_events').get().n;
const req=e=>worker.fetch(new Request('https://native-preview.invalid/v1/native-preview/events',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(e)}),env);
const wrap=p=>({schema_version:1,event_id:crypto.randomUUID(),kind:p.kind,app_version:p.app_version,payload:p});
function read(f){return strictJSON(readFileSync(join(dir,f),'utf8'))}
let old=0,next25=0,next26=0,next27=0,host=0;
async function verify(e,raw,native=false){
    if(e.app_version==='0.24.0'){
        validate(e);if(raw) (raw.kind==='streaming_preview_snapshot'?validateSnapshot:validateReplay)(raw);
        const before=count(),r=await req(e);assert.equal(r.status,200);assert.deepEqual(await r.json(),{status:'accepted',event_id:e.event_id});
        const retry=await req(e);assert.equal(retry.status,200);assert.deepEqual(await retry.json(),{status:'duplicate',event_id:e.event_id});
        assert.equal(count(),before+1);old++;
    }else{
        assert(['0.25.0','0.26.0','0.27.0'].includes(e.app_version));assert.throws(()=>validate(e));
        if(raw)assert.throws(()=>(raw.kind==='streaming_preview_snapshot'?validateSnapshot:validateReplay)(raw));
        const before=count(),r=await req(e);assert.equal(r.status,400);assert.deepEqual(await r.json(),{status:'rejected'});assert.equal(count(),before);
        if(native){assert.equal(e.app_version,'0.27.0');host++;}else if(e.app_version==='0.25.0')next25++;else if(e.app_version==='0.26.0')next26++;else next27++;
    }
}
for(const f of ['coded.jsonl','ui.jsonl'])for(const raw of readFileSync(join(dir,f),'utf8').trim().split('\n')){
 const e=strictJSON(raw);if(['0.24.0','0.25.0','0.26.0','0.27.0'].includes(e.app_version))await verify(e,null);
}
for(const f of readdirSync(dir).filter(n=>/^snapshot02[4567]\.json$|^replay02[4567]-.*\.json$/.test(n))){
 const raw=read(f);await verify(wrap(raw),raw);
}
for(const f of readdirSync(join(dir,'corpus-reports')).filter(n=>n.endsWith('.json'))){const raw=read('corpus-reports/'+f);await verify(wrap(raw),raw,true);}
assert.equal(old,32);assert.equal(next25,32);assert.equal(next26,32);assert.equal(next27,32);assert.equal(host,6);assert.equal(count(),old);
console.log('PASS '+old+' genuine emitted .24 payloads accepted/duplicate ACK; '+next25+' actual .25 + '+next26+' actual .26 + '+next27+' actual .27 Java local coded/snapshot/replay + '+host+' actual host .27 corpus denied with zero extra SQLite rows. No relabel/no network.');
