import {MAX,UUID,Fault,check,exact,integer,strictJSON,canonical,validate} from './schema.mjs';
const enc=new TextEncoder();
const headers={'content-type':'application/json; charset=utf-8','cache-control':'no-store','x-content-type-options':'nosniff'};
const reply=(n,data)=>new Response(JSON.stringify(data),{status:n,headers});
const sha=async text=>new Uint8Array(await crypto.subtle.digest('SHA-256',enc.encode(text)));
const hex=a=>Array.from(a,b=>b.toString(16).padStart(2,'0')).join('');
const validToken=t=>typeof t==='string'&&/^[A-Za-z0-9._~+/=-]{24,1024}$/.test(t);
async function auth(req,env,admin){
 const expected=admin?env.ADMIN_TOKEN:env.REPORT_TOKEN;check(validToken(env.REPORT_TOKEN)&&validToken(env.ADMIN_TOKEN)&&env.ADMIN_TOKEN!==env.REPORT_TOKEN,503);
 const h=req.headers.get('authorization')||'';check(h.length<=1031&&h.startsWith('Bearer '),401);
 const [a,b]=await Promise.all([sha(h.slice(7)),sha(expected)]);let diff=0;for(let i=0;i<32;i++)diff|=a[i]^b[i];check(!diff,401);
}
async function body(req,limit){
 check(req.headers.get('content-type')?.split(';')[0].trim().toLowerCase()==='application/json',415);
 check(!req.headers.has('content-encoding')&&!req.headers.has('transfer-encoding'),400);
 const len=req.headers.get('content-length');if(len!==null){check(/^\d{1,12}$/.test(len));check(+len>0&&+len<=limit,413)}
 check(req.body);const rd=req.body.getReader(),buf=new Uint8Array(limit);let used=0,timer;
 const timeout=new Promise((_,reject)=>{timer=setTimeout(()=>reject(new Fault(408)),8000)});
 try{while(true){const {done,value}=await Promise.race([rd.read(),timeout]);if(done)break;check(value.length<=limit-used,413);buf.set(value,used);used+=value.length}
  check(used>0&&(len===null||+len===used));let txt;try{txt=new TextDecoder('utf-8',{fatal:true}).decode(buf.subarray(0,used))}catch{throw new Fault(400)}return strictJSON(txt);
 }finally{clearTimeout(timer);rd.cancel().catch(()=>{})}
}
const now=()=>Math.floor(Date.now()/1000);
const baseManifest=r=>({schema_version:1,config_version:r.version,case_mask:r.mask,work_multiplier:r.mult,latest_version_code:2});
// Private bucket can be shared with unrelated apps; never accept an object key,
// URL or other bucket prefix from a request (or from the release configuration).
const RELEASE_PREFIX='opencore-bench/';
const MAX_APK=32*1024*1024;
const decimal=(s,max)=>typeof s==='string'&&/^[1-9][0-9]{0,9}$/.test(s)&&String(Number(s))===s&&Number(s)<=max;
function apk(env){
 if(env.APK_ENABLED!=='true')return null;
 const v=env.APK_VERSION,hash=env.APK_SHA256,size=env.APK_SIZE;
 check((env.RELEASE_PREFIX===undefined||env.RELEASE_PREFIX===RELEASE_PREFIX)&&
   decimal(v,2147483647)&&Number(v)>2&&decimal(size,MAX_APK)&&
   typeof hash==='string'&&hash.length===64&&/^[a-f0-9]+$/.test(hash)&&env.RELEASES,503);
 return {v:Number(v),hash,size:Number(size),key:RELEASE_PREFIX+'releases/v'+v+'/'+hash+'.apk',path:'/v1/apk/v'+v+'/'+hash+'.apk'};
}
// Publisher-declared identity and R2-reported length, not a cryptographic proof
// of the body. Android independently verifies the bytes, signer and package.
function matchingApkObject(a,f){return !!f&&f.size===a.size&&f.customMetadata?.sha256===a.hash&&f.customMetadata?.version===String(a.v)}
async function availableApk(env){
 // Cold-update misconfiguration, a missing object or a transient R2 issue
 // must not prevent fetching the independent hot configuration.
 try{
   const a=apk(env);return a&&matchingApkObject(a,await env.RELEASES.head(a.key))?a:null;
 }catch{return null}
}
async function route(req,env){
 const u=new URL(req.url),path=u.pathname,m=req.method;check(u.protocol==='https:',400);
 if(!(m==='GET'&&path==='/v1/admin/reports'))check(!u.search);
 if(m==='GET'&&path==='/v1/manifest'){
   const r=await env.DB.prepare('SELECT version,mask,mult FROM config WHERE singleton=1').first();check(r,503);
   const man=baseManifest(r),a=await availableApk(env);if(a){man.latest_version_code=a.v;man.apk_url=u.origin+a.path;man.apk_sha256=a.hash}return reply(200,man);
 }
 if(m==='GET'&&path.startsWith('/v1/apk/')){
   const a=apk(env);check(a&&path===a.path,404);const f=await env.RELEASES.get(a.key);check(f,404);
   check(matchingApkObject(a,f),503);
   return new Response(f.body,{headers:{'content-type':'application/vnd.android.package-archive','content-length':String(f.size),'x-content-type-options':'nosniff','cache-control':'no-store'}});
 }
 if(m==='POST'&&path==='/v1/reports'){
   await auth(req,env,false);const id=req.headers.get('idempotency-key');check(typeof id==='string'&&UUID.test(id));
   const e=await body(req,MAX);validate(e,id);const payload=canonical(e);check(enc.encode(payload).length<=MAX,413);
   const digest=hex(await sha(payload));
   // Atomic conditional insert + PK protects the 500-row budget even under simultaneous requests.
   const inserted=await env.DB.prepare('INSERT OR IGNORE INTO reports(id,digest,created_at,profile,body) SELECT ?,?,?,?,? WHERE (SELECT COUNT(*) FROM reports)<500').bind(id,digest,now(),e.report.profile,payload).run();
   if(inserted.meta.changes===1)return reply(201,{status:'stored',report_id:id});
   const existing=await env.DB.prepare('SELECT digest FROM reports WHERE id=?').bind(id).first();check(existing,507);check(existing.digest===digest,409);return reply(200,{status:'duplicate',report_id:id});
 }
 if(m==='GET'&&path==='/v1/admin/reports'){
   await auth(req,env,true);check([...u.searchParams.keys()].every(k=>['limit','after'].includes(k))&&u.searchParams.getAll('limit').length<=1&&u.searchParams.getAll('after').length<=1);
   const l=u.searchParams.get('limit')??'20',before=u.searchParams.get('after')??null;check(/^(?:[1-9]|[1-4][0-9]|50)$/.test(l));check(before===null||UUID.test(before));
   const rows=before===null?await env.DB.prepare('SELECT id,created_at,profile FROM reports ORDER BY id LIMIT ?').bind(+l).all():await env.DB.prepare('SELECT id,created_at,profile FROM reports WHERE id>? ORDER BY id LIMIT ?').bind(before,+l).all();
   return reply(200,{reports:rows.results,next_cursor:rows.results.length===+l?rows.results.at(-1).id:null});
 }
 if(m==='GET'&&path.startsWith('/v1/admin/reports/')){
   await auth(req,env,true);const id=path.slice('/v1/admin/reports/'.length);check(UUID.test(id),404);const row=await env.DB.prepare('SELECT body FROM reports WHERE id=?').bind(id).first();check(row,404);return new Response(row.body,{headers});
 }
 if(m==='PUT'&&path==='/v1/admin/config'){
   await auth(req,env,true);const o=await body(req,2048);exact(o,'config_version case_mask work_multiplier');const v=integer(o,'config_version',1,2147483647),mask=integer(o,'case_mask',1,511),mult=integer(o,'work_multiplier',1,4);
   const update=await env.DB.prepare('UPDATE config SET version=?,mask=?,mult=? WHERE singleton=1 AND version<?').bind(v,mask,mult,v).run();check(update.meta.changes===1,409);return reply(200,{status:'updated',config_version:v});
 }
 throw new Fault(404);
}
export default {async fetch(req,env){try{return await route(req,env)}catch(e){return reply(e instanceof Fault?e.code:503,{status:'rejected'})}},
 async scheduled(_,env){await env.DB.prepare('DELETE FROM reports WHERE created_at < ?').bind(now()-30*86400).run()}};
