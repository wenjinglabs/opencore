/** Native original streaming preview manual export ingress, schema 1.
 * Exact bounded structure, not client/device attestation.
 */
export const MAX_BYTES=160*1024;
export const UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const SHA=/^[a-f0-9]{64}$/;
const I64_MIN=-(1n<<63n),I64_MAX=(1n<<63n)-1n;
export class Fault extends Error{constructor(code){super('rejected');this.code=code;}}
export function check(v,code=400){if(!v)throw new Fault(code);}
function exact(o,fields){
 const names=fields.split(' ');
 check(o!==null&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).length===names.length&&names.every(k=>Object.hasOwn(o,k)));
}
function integer(v,lo,hi){check(Number.isSafeInteger(v)&&v>=lo&&v<=hi);return v;}
function counter(v){
 // The Java snapshot emits signed positive long counters. JS Number alone
 // would alias different high values and break idempotency. Preserve exact.
 if(typeof v==='bigint')check(v>=1n&&v<=I64_MAX);
 else integer(v,1,Number.MAX_SAFE_INTEGER);
}
function one(v,choices){check(choices.includes(v));}
const target=v=>one(v,[0,30,60]);

/** Bounded strict JSON subset preserving long integers exactly. All string
 * escapes decoded before duplicate-key checks. No negative-zero, fraction,
 * exponent, BOM, duplicate, trailing, prototype-bearing objects. */
export function strictJSON(text){
 check(typeof text==='string'&&text.length>0&&text.length<=MAX_BYTES);
 let p=0,nodes=0;
 const ws=()=>{while(p<text.length&&' \t\r\n'.includes(text[p]))p++;};
 const eat=c=>{ws();if(text[p]===c){p++;return true;}return false;};
 const need=c=>check(eat(c));
 function string(){
  ws();check(text[p]==='"');const start=p++;let ended=false;
  while(p<text.length){
   const c=text[p++];
   if(c==='"'){ended=true;break;}
   if(c==='\\'){check(p<text.length);p++;}
   else check(c.charCodeAt(0)>=32);
   // Largest admitted string is a 64-digit SHA; keys shorter. Bound even
   // escaped lexical input before JSON.parse, without arbitrary allocation.
   check(p-start<=1024);
  }
  check(ended);let s;try{s=JSON.parse(text.slice(start,p));}catch{throw new Fault(400);}
  check(typeof s==='string'&&s.length<=128&&!/[\uD800-\uDFFF]/u.test(s));return s;
 }
 function number(){
  const start=p;if(text[p]==='-')p++;
  check(p<text.length&&text[p]>='0'&&text[p]<='9');
  while(p<text.length&&text[p]>='0'&&text[p]<='9'){p++;check(p-start<=20);}
  const raw=text.slice(start,p);check(/^(?:0|-?[1-9][0-9]*)$/.test(raw));
  const b=BigInt(raw);check(b>=I64_MIN&&b<=I64_MAX);
  const n=Number(b);return Number.isSafeInteger(n)?n:b;
 }
 function value(depth){
  ws();check(depth<=10&&++nodes<=16000&&p<text.length);
  const c=text[p];
  if(c==='{'){
   p++;const o=Object.create(null);if(eat('}'))return o;let count=0;
   do{
    check(++count<=32&&++nodes<=16000);const k=string();
    check(!Object.hasOwn(o,k));need(':');o[k]=value(depth+1);
   }while(eat(','));need('}');return o;
  }
  if(c==='['){
   p++;const a=[];if(eat(']'))return a;
   do{check(a.length<128);a.push(value(depth+1));}while(eat(','));need(']');return a;
  }
  if(c==='"')return string();
  for(const [word,v] of [['true',true],['false',false],['null',null]])if(text.startsWith(word,p)){p+=word.length;return v;}
  return number();
 }
 const v=value(0);ws();check(p===text.length);return v;
}
export function canonical(v){
 if(typeof v==='bigint')return v.toString();
 if(Array.isArray(v))return '['+v.map(canonical).join(',')+']';
 if(v!==null&&typeof v==='object')return '{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';
 return JSON.stringify(v);
}
const SECTIONS=9,CELLS=SECTIONS*4096,RESIDENT=SECTIONS*8192;
const MAX_OWNER=18*8192+8252,MAX_ENCODED=9*8252,MAX_GPU=12288*24,MAX_CACHED=2*1024*1024,MAX_META=1024*1024;
const DRAW='known_faces deferred_faces unsupported_cells draw_calls rebuilt_sections cache_hits upload_bytes cache_entries';
const MEM='resident_section_payload peak_reserved_owner_payload peak_retained_owner_payload peak_encoded_input preflight_peak owner_metadata_backing cached_gpu_payload transient_gpu_payload scratch_vertex_backing cache_metadata_backing';
const SNAP='schema_version kind app_version scope renderer metric_scope frame_valid callback_target_hz radius layer resident_sections window_revision session_completed_native_draws last_draw logical_bytes';
const VARIANT='streaming_section_cache_gles3';
const MAX_WALL_NS=120_000_000_000;
function drawCheck(d){
 for(const [i,k] of DRAW.split(' ').entries())integer(d[k],0,[CELLS*6,CELLS*6,CELLS,SECTIONS,SECTIONS,SECTIONS,MAX_GPU*SECTIONS,SECTIONS][i]);
 const {known_faces:f,deferred_faces:z,unsupported_cells:u,draw_calls:c,rebuilt_sections:r,cache_hits:h,upload_bytes:b}=d;
 check(f+z<=(CELLS-u)*6&&c<=f&&(f===0?c===0&&b===0:c>0)&&r+h===SECTIONS&&b<=MAX_GPU*r&&b<=f*144&&(h!==0||b===f*144)&&b%144===0);
}
function gpuCheck(cached,scratch,faces){
 integer(cached,0,Math.min(MAX_CACHED,faces*144));integer(scratch,0,MAX_GPU);
 check(cached%144===0&&scratch%24===0);
}
export function validateSnapshot(r){
 exact(r,SNAP);check(r.schema_version===1&&r.kind==='streaming_preview_snapshot'&&['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'].includes(r.app_version)&&r.scope==='original_generated_read_only'&&r.renderer===VARIANT&&r.metric_scope==='last_completed_native_draw_at_user_request'&&r.frame_valid===true);
 target(r.callback_target_hz);check(r.radius===1&&r.layer===0&&r.resident_sections===SECTIONS);
 counter(r.window_revision);counter(r.session_completed_native_draws);
 const d=r.last_draw,m=r.logical_bytes;exact(d,DRAW);exact(m,MEM);drawCheck(d);
 check(m.resident_section_payload===RESIDENT);
 integer(m.peak_reserved_owner_payload,RESIDENT,MAX_OWNER);
 integer(m.peak_retained_owner_payload,RESIDENT,18*8192);
 integer(m.peak_encoded_input,0,MAX_ENCODED);integer(m.preflight_peak,0,MAX_OWNER);integer(m.owner_metadata_backing,0,MAX_META);
 gpuCheck(m.cached_gpu_payload,m.scratch_vertex_backing,d.known_faces);
 integer(m.transient_gpu_payload,0,MAX_GPU);integer(m.cache_metadata_backing,0,MAX_META);
 check(m.transient_gpu_payload%144===0);
 return r;
}
const PLAN_BASE='schema_version kind app_version native_variant native_contract scope plan_sha256 tick_ms planned_ticks planned_steps planned_window_calls observed_ok_frame_calls verified_steps report_valid status reason';
const STEP='index action ticks expected_move native_frame_calls native_move_calls step_wall_ns frame_dispatch_wall_ns move_dispatch_wall_ns verify_dispatch_wall_ns last_verified_draw';
const PLAN_DRAW=DRAW+' resident_section_payload_bytes cached_logical_gpu_payload_bytes scratch_vertex_backing_bytes';
const FAIL=['start_proof','interrupted','deadline','clock','target_bound','native_status','state_proof','receipt'];
// The prospective 0.18 schema is explicitly pinned. 0.17 Java encoder
// output is exercised only in local synthetic parity tests after a known
// version transformation; never ingest it as a released 0.18 device run.
export function validateReplay(r){
 const valid=r?.report_valid===true,hasTarget=r!==null&&typeof r==='object'&&Object.hasOwn(r,'callback_target_hz');
 exact(r,PLAN_BASE+(hasTarget?' callback_target_hz':'')+(valid?' clock elapsed_wall_ns steps':''));
 check(r.schema_version===1&&r.kind==='streaming_plan_replay'&&['0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'].includes(r.app_version)&&r.native_variant===VARIANT&&r.native_contract===1&&r.scope==='original_generated_read_only_fixed_tick'&&typeof r.plan_sha256==='string'&&r.plan_sha256.length===64&&SHA.test(r.plan_sha256)&&r.tick_ms===20);
 const ticks=integer(r.planned_ticks,1,6000),steps=integer(r.planned_steps,1,128),moves=integer(r.planned_window_calls,0,Math.min(32,steps));
 check(ticks>=steps&&ticks<=steps*500);
 const frames=integer(r.observed_ok_frame_calls,0,ticks),verified=integer(r.verified_steps,0,steps);
 check(verified<=frames&&frames<=Math.min(ticks,(verified+1)*500)&&
       frames<=ticks-Math.max(0,steps-verified-1)&&ticks-frames<=(steps-verified)*500);
 if(hasTarget)target(r.callback_target_hz);
 if(!valid){
  check(r.report_valid===false&&r.status==='invalid'&&FAIL.includes(r.reason)&&verified<steps);
  // Scope never started => no native frames or verified steps. The
  // prospective Android adapter abortSetup may also interrupt, time out
  // or fail native status before runner.start; preserve exact reasons.
  if(!hasTarget)check(frames===0&&verified===0&&['clock','start_proof','interrupted','deadline','native_status'].includes(r.reason));
  if(r.reason==='start_proof')check(!hasTarget);
  return r;
 }
 check(hasTarget&&r.status==='pass'&&r.reason==='none'&&r.clock==='monotonic_wall_ns'&&frames===ticks&&verified===steps);
 integer(r.elapsed_wall_ns,1,MAX_WALL_NS);check(Array.isArray(r.steps)&&r.steps.length===steps);
 let tickSum=0,moveSum=0,wallSum=0;
 for(const [i,s] of r.steps.entries()){
  const isMove=s?.action==='shift'||s?.action==='teleport';
  exact(s,STEP+(isMove?' native_move_status':''));
  check(s.index===i);one(s.action,['idle','walk','look','shift','teleport']);
  const t=integer(s.ticks,1,500);check(s.native_frame_calls===t&&s.native_move_calls===(isMove?1:0));
  if(isMove){one(s.expected_move,['moved','refused']);check(s.native_move_status===(s.expected_move==='moved'?0:-5));}
  else check(s.expected_move==='none');
  const wall=integer(s.step_wall_ns,1,MAX_WALL_NS),f=integer(s.frame_dispatch_wall_ns,t,MAX_WALL_NS),m=integer(s.move_dispatch_wall_ns,isMove?1:0,isMove?MAX_WALL_NS:0),v=integer(s.verify_dispatch_wall_ns,1,MAX_WALL_NS);
  check(f+m+v<=wall);
  tickSum+=t;moveSum+=isMove?1:0;wallSum+=wall;
  check(tickSum<=ticks&&moveSum<=moves&&wallSum<=r.elapsed_wall_ns);
  const d=s.last_verified_draw;exact(d,PLAN_DRAW);drawCheck(d);
  check(d.resident_section_payload_bytes===RESIDENT);gpuCheck(d.cached_logical_gpu_payload_bytes,d.scratch_vertex_backing_bytes,d.known_faces);
 }
 check(tickSum===ticks&&moveSum===moves&&wallSum===r.elapsed_wall_ns);
 return r;
}
export function validate(e){
 exact(e,'schema_version event_id kind app_version payload');
 check(e.schema_version===1&&typeof e.event_id==='string'&&e.event_id.length===36&&UUID.test(e.event_id));
 const p=e.payload;
 switch(e.kind){
 case 'streaming_preview_snapshot':validateSnapshot(p);break;
 case 'streaming_plan_replay':validateReplay(p);break;
 case 'feedback':
  // Deliberately coded only: no free-text or attachments in this ingress.
  check(['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'].includes(e.app_version));exact(p,'category code');
  one(p.category,['bug','performance','other']);
  one(p.code,({bug:['render_incorrect','controls_issue','window_move_failed'],performance:['slow_render','stutter','memory_pressure','startup_slow'],other:['other']})[p.category]);
  return e;
 case 'crash':
  check(['0.17.0','0.18.0','0.19.0','0.20.0','0.21.0','0.22.0','0.23.0','0.24.0'].includes(e.app_version));exact(p,'component error_code fatal');
  one(p.component,['launcher','diagnostics','streaming_preview']);
  one(p.error_code,['java_uncaught','prior_run_unclean']);
  check(p.fatal===(p.error_code==='java_uncaught'));return e;
 default:throw new Fault(400);
 }
 check(e.app_version===p.app_version&&e.kind===p.kind);
 return e;
}
