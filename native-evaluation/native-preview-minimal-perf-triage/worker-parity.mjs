// Actual existing strict schema parser only. No Worker request, SQLite,
// endpoint, HTTP, upload/deployment or raw fixture output.
import assert from'node:assert/strict';
import{readFileSync}from'node:fs';import{resolve}from'node:path';import{pathToFileURL}from'node:url';import{createHash}from'node:crypto';
const schemaPath=resolve(process.argv[2]),cases=resolve(process.argv[3]);
const h=createHash('sha256').update(readFileSync(schemaPath)).digest('hex');assert.equal(h,'6745e999e62511ddfec046bf3f1deb8d35c270b85d19853f2624b9577fd48cb1');
const s=await import(pathToFileURL(schemaPath).href);let n=0,yes=0;
for(const line of readFileSync(cases,'utf8').trim().split('\n')){
 const {input_b64,accepted}=JSON.parse(line);let got;
 try{const b=Buffer.from(input_b64,'base64');assert(b.length<=s.MAX_BYTES);const x=s.strictJSON(new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(b));
  if(x.kind==='streaming_preview_snapshot')s.validateSnapshot(x);else if(x.kind==='streaming_plan_replay')s.validateReplay(x);else throw new Error('unsupported');
  got=true;
 }catch{got=false;}
 assert.equal(got,accepted,'released schema verdict mismatch at synthetic case '+n);n++;yes+=got?1:0;
}
console.log(JSON.stringify({scope:'existing_released_024_schema_parser_only_exact_python_verdict_parity',cases:n,accepted:yes,rejected:n-yes,network:false,deployed:false,queue_extension:false}));
