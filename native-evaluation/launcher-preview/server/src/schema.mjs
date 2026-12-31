/** Launcher preview ingest schema v1. Do not widen the benchmark pins implicitly. */
export const MAX_BYTES=64*1024;
export const UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
export class Fault extends Error { constructor(code){super('rejected');this.code=code;} }
export function check(v,code=400){if(!v)throw new Fault(code);}
function exact(o,fields){
 const names=fields.split(' ');
 check(o!==null&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).length===names.length&&names.every(k=>Object.hasOwn(o,k)));
}
function integer(v,lo,hi){check(Number.isSafeInteger(v)&&v>=lo&&v<=hi);return v;}
function literal(o,k,v){check(o[k]===v);}
const DAY_MS=86400000;
const UPSTREAM='97dd36553a67cbd7af3038603464f7725b9efaa0';
const PADDING_IDS="f4_all_loaded f4_mixed_75pct_full f4_isolated f4_one_west_missing f0_all_loaded f0_mixed_75pct_full f0_isolated f0_one_west_missing f3_all_loaded f3_mixed_75pct_full f3_isolated f3_one_west_missing".split(" ");
const PADDING_DIGEST="d03f3cb1833d06a5 4ba3f60c7ba747b5 4b59845c19d3f125 04a126474a2e26a5 d535bb2d450a7725 4346702f448ac0e5 dba59829d4cd0325 653ab4fcd0e61725 7e11e2185e9dfd25 d9cbaf0d7ac76499 468529f4e4a11025 3b429fb849a02d25".split(" ");
const SIDE_IDS="single_pass_only mostly_single_pass mixed_uniform grouped_material_heavy sparse_empty_heavy coherent_mixed every_heavy".split(" ");
const SIDE_FIXTURE="4f91a2754f4bc858 ae9aff1f1d6ca139 70b39c91407ffad9 bce2b73dd39bf012 839fd22b570aea55 f5252d937864570f e75223e01d1a5806".split(" ");
const SIDE_TRACE_QUICK="59370b408b6d7300 025aea4708cd9cc0 1e6044ba29bbe830 d1fc13b2c06fd080 d28efe271f55c670 3cfe156b0b4f64c0 0c2956b4c49bd5a0".split(" ");
const SIDE_TRACE_FULL="18ce84f4b69b3000 d5ca6ed7d9476c00 4abd196f1cac0900 27d6ce13594df800 c25bc570fb213f00 6fd41beaffe37c00 db6b6db701b4da00".split(" ");
const SIDE_CALLBACKS=[3978,3954,4011,5032,2147,4108,3237];
const SIDE_ORDER="CAB ABC BCA ACB BAC CBA CBA BCA ABC ACB BAC CAB ABC BCA ACB CAB BAC CBA CAB ACB BAC BCA ABC CBA".split(" ");
const SIDE_HEADER="case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum";
export function strictJSON(text){
 // Validate syntax and then examine lexical key identities and numeric forms.
 // Size is limited before this function; no recursion through untrusted input.
 let out;try{out=JSON.parse(text);}catch{throw new Fault(400);}
 const stack=[];let count=0;
 for(const m of text.matchAll(/"(?:\\[\s\S]|[^"\\])*"|[{}\[\]]|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g)){
  check(++count<=25000);const t=m[0];
  if(t==='{'||t==='['){check(stack.length<16);stack.push(t==='{'?new Set():null);}
  else if(t==='}'||t===']'){stack.pop();}
  else if(t[0]!=='"'){check(/^-?(?:0|[1-9][0-9]*)$/.test(t)&&Number.isSafeInteger(Number(t)));}
  else if(stack.at(-1) instanceof Set){
   let i=m.index+t.length;while(i<text.length&&' \t\r\n'.includes(text[i]))i++;
   if(text[i]===':'){const key=JSON.parse(t),keys=stack.at(-1);check(!keys.has(key));keys.add(key);}
  }
 }
 return out;
}
export function canonical(v){
 if(Array.isArray(v))return '['+v.map(canonical).join(',')+']';
 if(v!==null&&typeof v==='object')return '{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';
 return JSON.stringify(v);
}
function validatePadding(b,p){
 exact(b,'schema_version status kind target_arch target_os profile upstream a_blob b_blob clock oracle_cases oracle_cells_per_variant elapsed_wall_ms results');
 literal(b,'kind','standalone_padding_cpu');
 literal(b,'a_blob','9c87aecdaed8b44b4f7e5f913294019a64f7a120');
 literal(b,'b_blob','caeadad09079723b769e2595a7cfe124b92679ec');
 literal(b,'oracle_cases',7680);literal(b,'oracle_cells_per_variant',61440000);
 check(Array.isArray(b.results)&&b.results.length===12);
 const n=p==='quick'?6:12, fills=p==='quick'?192:1024;
 const seen=new Set();let sum=0;
 for(const row of b.results){
  exact(row,'id oracle_ok output_digest_hex padded_cells section_fills samples');
  const i=PADDING_IDS.indexOf(row.id);check(i>=0&&!seen.has(i));seen.add(i);
  literal(row,'oracle_ok',true);literal(row,'output_digest_hex',PADDING_DIGEST[i]);
  literal(row,'padded_cells',8000);literal(row,'section_fills',fills);check(Array.isArray(row.samples)&&row.samples.length===n);
  for(const [j,s] of row.samples.entries()){
   exact(s,'order a_ns b_ns');literal(s,'order',j%2===0?'AB':'BA');
   sum+=integer(s.a_ns,1,DAY_MS*1e6)+integer(s.b_ns,1,DAY_MS*1e6);
   check(sum<=(b.elapsed_wall_ms+1)*1e6);
  }
 }
}
function validateSides(b,p){
 exact(b,'schema_version status kind target_arch target_os profile clock upstream harness_sha256 elapsed_wall_ms oracle csv');
 literal(b,'kind','standalone_sides_cpu');literal(b,'harness_sha256','c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf');
 exact(b.oracle,'mask_triples view_and_every_triples mixed_fixture_triples');
 literal(b.oracle,'mask_triples',2315264);literal(b.oracle,'view_and_every_triples',98304);literal(b.oracle,'mixed_fixture_triples',14000);
 check(typeof b.csv==='string'&&b.csv.length<=MAX_BYTES);
 const rows=b.csv.replace(/\n$/,'').split('\n'),n=p==='quick'?6:24,queries=p==='quick'?'32000':'512000';
 const traces=p==='quick'?SIDE_TRACE_QUICK:SIDE_TRACE_FULL;
 check(rows.length===1+7*n&&rows[0]===SIDE_HEADER);
 let sum=0;for(let i=0;i<7;i++)for(let j=0;j<n;j++){
  const f=rows[1+i*n+j].split(',');
  check(f.length===10&&f[0]===SIDE_IDS[i]&&f[1]===String(j)&&f[2]===SIDE_ORDER[j]&&f[3]===queries);
  check(f[7]===traces[i]&&f[8]===String(SIDE_CALLBACKS[i])&&f[9]===SIDE_FIXTURE[i]);
  for(let col=4;col<=6;col++){check(/^[1-9][0-9]{0,13}$/.test(f[col]));sum+=integer(+f[col],1,DAY_MS*1e6);}
  check(sum<=(b.elapsed_wall_ms+1)*1e6);
 }
}
export function validate(e){
 exact(e,'schema_version event_id kind app_version payload');
 check(e.schema_version===1&&e.app_version==='0.1.0'&&typeof e.event_id==='string'&&UUID.test(e.event_id));
 const p=e.payload;
 switch(e.kind){
 case 'feedback': {
  exact(p,'category message');check(['bug','performance','other'].includes(p.category));
  const v=p.message;
  // Defense in depth, NOT reliable PII anonymization: no free-text attachments,
  // identifiable links/email/path/token patterns, invisible/bidi controls or
  // unpaired surrogates. User still reviews the exact message before submission.
  check(typeof v==='string'&&v.trim().length>0&&[...v].length<=1000);
  check(!/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\p{Cf}\uD800-\uDFFF]/u.test(v));
  check(!/(?:[\w.%+-]+@[\w.-]+\.[a-z]{2,}|\b(?:https?|ftp|file):\/\/|\bwww\.|[a-z]:[\\/]|(?:^|[\s("'"'])\/(?:[^\s\/]+\/)+[^\s]*|\b(?:bearer|token|password|api[_ -]?key|private[_ -]?key)\s*[:=]\s*\S|[A-Za-z0-9_+/=-]{40,}|(?:\+?\d[ -]?){11,})/iu.test(v));
  break;
 }
 case 'crash':
  exact(p,'component error_code fatal');
  check(['launcher','diagnostics'].includes(p.component)&&['java_uncaught','prior_run_unclean'].includes(p.error_code));
  check(p.fatal===(p.error_code==='java_uncaught')); break;
 case 'performance': {
  exact(p,'suite profile thermal_start thermal_end benchmark');
  check(['padding','sides'].includes(p.suite)&&['quick','full'].includes(p.profile));
  for(const k of ['thermal_start','thermal_end'])if(p[k]!==null)integer(p[k],0,6);
  const b=p.benchmark;check(b!==null&&typeof b==='object'&&!Array.isArray(b));
  literal(b,'schema_version',1);literal(b,'status','ok');literal(b,'profile',p.profile);
  literal(b,'target_arch','aarch64');literal(b,'target_os','android');literal(b,'clock','thread_cpu_ns');literal(b,'upstream',UPSTREAM);
  integer(b.elapsed_wall_ms,1,DAY_MS);
  if(p.suite==='padding')validatePadding(b,p.profile);else validateSides(b,p.profile);
  break;
 }
 default: throw new Fault(400);
 }
 return e;
}
