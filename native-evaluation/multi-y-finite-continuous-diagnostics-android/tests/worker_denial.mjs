// Offline current exact released Worker. No network/deployment.
import assert from 'node:assert/strict';
import {DatabaseSync} from 'node:sqlite';
import {readFileSync,readdirSync} from 'node:fs';
import {pathToFileURL} from 'node:url';
import {join} from 'node:path';
const [root,dir]=process.argv.slice(2);
const {strictJSON,validate}=await import(pathToFileURL(join(root,'src/schema.mjs')).href);
const worker=(await import(pathToFileURL(join(root,'src/worker.mjs')).href)).default;
const db=new DatabaseSync(':memory:');db.exec(readFileSync(join(root,'migrations/0001_native_preview.sql'),'utf8'));
const env={INGEST_ENABLED:'true',NATIVE_PREVIEW_DB:{prepare(sql){const stmt=db.prepare(sql);return{bind(...a){return{async run(){return{meta:{changes:Number(stmt.run(...a).changes)}}},async first(){return stmt.get(...a)??null}}}}}}};
let n=0;
async function deny(e){
 assert.throws(()=>validate(e));
 const r=await worker.fetch(new Request('https://native-preview.invalid/v1/native-preview/events',{method:'POST',headers:{'content-type':'application/json'},body:JSON.stringify(e)}),env);
 assert.equal(r.status,400);assert.deepEqual(await r.json(),{status:'rejected'});n++;
}
for(const f of readdirSync(dir).filter(n=>n.endsWith('.json'))){
 const p=strictJSON(readFileSync(join(dir,f),'utf8'));assert.equal(p.app_version,'0.26.0');
 await deny(p);
 for(const version of ['0.26.0','0.24.0'])for(const kind of [p.kind,'streaming_preview_snapshot','streaming_plan_replay','feedback','crash']){
  await deny({schema_version:1,event_id:crypto.randomUUID(),kind,app_version:version,payload:{...p,app_version:version,kind}});
 }
}
assert.equal(db.prepare('SELECT COUNT(*) n FROM native_preview_events').get().n,0);
console.log('PASS '+n+' actual emitted local reports + wrapper/relabel hostile tests denied HTTP400 / zero SQLite rows by unchanged current Worker (in-process only)');
