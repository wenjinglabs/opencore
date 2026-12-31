// Actual existing Worker function invoked LOCALLY on ephemeral in-memory
// SQLite. No global fetch, endpoint configuration, credentials, deployment,
// actual report/device or network. The outbox has no HTTP adapter.
import assert from 'node:assert/strict';
import {readFileSync,mkdtempSync,chmodSync,rmSync} from 'node:fs';
import {join,resolve} from 'node:path';
import {tmpdir} from 'node:os';
import {pathToFileURL} from 'node:url';
import {createHash} from 'node:crypto';
import {spawn,spawnSync} from 'node:child_process';
import {DatabaseSync} from 'node:sqlite';
const [classdir,workerRoot]=process.argv.slice(2).map(x=>resolve(x));assert(classdir&&workerRoot);
const h=b=>createHash('sha256').update(b).digest('hex');
assert.equal(h(readFileSync(join(workerRoot,'src/schema.mjs'))),'6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1');
assert.equal(h(readFileSync(join(workerRoot,'src/worker.mjs'))),'c19f2c2fda18906c4a5d9ff08676f34f0a34f5c94eb90f67b3ace9af563d84dc');
const migration=readFileSync(join(workerRoot,'migrations/0001_native_preview.sql'),'utf8');assert.equal(h(migration),'91980b1815290c4ac585e70fdecacd3d398b72f4fb1b3709bb6210cb9cad26f3');
const schema=await import(pathToFileURL(join(workerRoot,'src/schema.mjs')).href);
const worker=(await import(pathToFileURL(join(workerRoot,'src/worker.mjs')).href)).default;
const db=new DatabaseSync(':memory:');db.exec(migration);
const env={INGEST_ENABLED:'true',NATIVE_PREVIEW_DB:{prepare(sql){const s=db.prepare(sql);return{bind(...args){return{async run(){return{meta:{changes:Number(s.run(...args).changes)}}},async first(){return s.get(...args)??null}}}};}}};
const dir=mkdtempSync(join(tmpdir(),'outbox-worker-fixture-'));chmodSync(dir,0o700);
const base=['-XX:ActiveProcessorCount=2','-XX:+UseSerialGC','-XX:-UsePerfData','-cp',classdir,'io.opencore.voxelpreview.OutboxWorkerFixture'];
const invoke=(mode,...args)=>spawnSync('java',[...base,mode,dir,...args],{encoding:'utf8',timeout:20000,maxBuffer:8192});
const post=body=>worker.fetch(new Request('https://native-preview.invalid/v1/native-preview/events',{method:'POST',headers:{'content-type':'application/json'},body}),env);
try{
 const first=invoke('first');assert.equal(first.status,0);const lines=first.stdout.trim().split('\n');assert.equal(lines.length,1);const body=lines[0],event=schema.validate(schema.strictJSON(body));assert.equal(event.app_version,'0.24.0');
 let res=await post(body);assert.equal(res.status,200);assert.deepEqual(await res.json(),{status:'accepted',event_id:event.event_id});
 // The first JVM ended before receiving this ACK. Second JVM must
 // explicitly retry with exact UUID/body, actual Worker detects duplicate.
 const child=spawn('java',[...base,'retry',dir],{stdio:['pipe','pipe','pipe']});
 const output=await new Promise((resolve,reject)=>{
   let buf='',done=false,responded=false;const timer=setTimeout(()=>{child.kill();reject(Error('fixture timeout'));},20000);
   const fail=err=>{if(done)return;done=true;clearTimeout(timer);child.kill();reject(err);};
   child.on('error',fail);child.stderr.on('data',()=>{/* no private output */});
   child.stdout.on('data',async chunk=>{
    if(done)return;buf+=chunk.toString('utf8');if(buf.length>8192){fail(Error('fixture output cap'));return;}
    const i=buf.indexOf('\n');if(i>=0&&!responded){responded=true;
     try{assert.equal(buf.slice(0,i),body,'exact durable same body and UUID');
      const r=await post(body);assert.equal(r.status,200);const raw=await r.text();
      assert.deepEqual(JSON.parse(raw),{status:'duplicate',event_id:event.event_id});
      child.stdin.end('200\n'+Buffer.from(raw,'utf8').toString('base64')+'\n');
     }catch(err){fail(err);}
    }
   });
   child.on('close',code=>{if(done)return;done=true;clearTimeout(timer);if(code!==0||!responded)reject(Error('fixture child failed'));else resolve(buf);});
 });
 assert.deepEqual(output.trim().split('\n'),[body,'RECEIPT_STORED']);
 assert.equal(Number(db.prepare('SELECT COUNT(*) n FROM native_preview_events').get().n),1);
 const last=invoke('verify',event.event_id);assert.equal(last.status,0);assert.equal(last.stdout.trim(),'RECEIPT_REOPENED_WITHOUT_BODY');
 console.log(JSON.stringify({status:'ok',scope:'actual_existing_local_worker_ephemeral_sqlite_restart_fixture_no_network',first_process_accepted:1,lost_ack_simulated_by_process_exit:true,second_process_same_exact_body_uuid_duplicate:1,stored_rows:1,third_process_terminal_receipt_without_body:1,physical_device:false,network:false,deployed:false}));
}finally{db.close();rmSync(dir,{recursive:true,force:true});}
