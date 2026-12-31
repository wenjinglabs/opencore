import {MAX_BYTES,Fault,check,strictJSON,canonical,validate} from './schema.mjs';
export const RETENTION_SECONDS=14*86400;
export const ROW_CAP=512;
const enc=new TextEncoder();
const headers={'content-type':'application/json; charset=utf-8','cache-control':'no-store','x-content-type-options':'nosniff'};
const reply=(status,data)=>new Response(JSON.stringify(data),{status,headers});
const now=()=>Math.floor(Date.now()/1000);
const sha=async s=>Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256',enc.encode(s))),x=>x.toString(16).padStart(2,'0')).join('');
async function readJSON(req){
 check(req.headers.get('content-type')?.split(';')[0].trim().toLowerCase()==='application/json',415);
 check(!req.headers.has('content-encoding'),415);
 const len=req.headers.get('content-length');if(len!==null){
  check(/^\d{1,9}$/.test(len));check(+len>0&&+len<=MAX_BYTES,413);
 }
 check(req.body);
 const reader=req.body.getReader(),out=new Uint8Array(MAX_BYTES);
 let used=0,timer;
 const timeout=new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Fault(408)),8000);});
 try{
  while(true){
   const {done,value}=await Promise.race([reader.read(),timeout]);if(done)break;
   check(value.byteLength<=MAX_BYTES-used,413);out.set(value,used);used+=value.byteLength;
  }
  check(used>0&&(len===null||+len===used));
  let text;try{text=new TextDecoder('utf-8',{fatal:true,ignoreBOM:true}).decode(out.subarray(0,used));}catch{throw new Fault(400);}
  return strictJSON(text);
 }finally{
  clearTimeout(timer);
  reader.cancel().catch(()=>{});
 }
}
async function receive(req,env){
 const url=new URL(req.url);
 check(url.pathname==='/v1/launcher-preview/events'&&!url.search,404);
 check(req.method==='POST',405);
 check(url.protocol==='https:',400);
 // Example config is intentionally disabled. Public ingestion requires
 // separate edge abuse/rate limiting and explicit operator enablement.
 check(env.INGEST_ENABLED==='true'&&env.PREVIEW_DB,503);
 const e=validate(await readJSON(req));
 const body=canonical(e);check(enc.encode(body).length<=MAX_BYTES,413);
 const digest=await sha(body);
 // No request headers, IP, authentication credentials, or device identifiers
 // are inserted. One conditional INSERT statement enforces storage cap and
 // PK uniqueness atomically, including concurrent repeated requests.
 const inserted=await env.PREVIEW_DB.prepare(
  'INSERT OR IGNORE INTO preview_events(event_id,body_sha256,created_at,kind,body) SELECT ?,?,?,?,? WHERE (SELECT COUNT(*) FROM preview_events)< ?'
 ).bind(e.event_id,digest,now(),e.kind,body,ROW_CAP).run();
 if(inserted.meta.changes===1)return reply(200,{status:'accepted',event_id:e.event_id});
 const prev=await env.PREVIEW_DB.prepare('SELECT body_sha256 FROM preview_events WHERE event_id=?').bind(e.event_id).first();
 check(prev,429);check(prev.body_sha256===digest,409);
 return reply(200,{status:'duplicate',event_id:e.event_id});
}
export default {
 async fetch(req,env){
  try{return await receive(req,env);}
  catch(e){return reply(e instanceof Fault?e.code:503,{status:'rejected'});}
 },
 async scheduled(_event,env){
  await env.PREVIEW_DB.prepare('DELETE FROM preview_events WHERE created_at <= ?').bind(now()-RETENTION_SECONDS).run();
 }
};
