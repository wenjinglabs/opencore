export const MAX=128*1024;
export const UUID=/^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
export class Fault extends Error {constructor(code){super();this.code=code}}
export function check(v,code=400){if(!v) throw new Fault(code)}
export function exact(o,fields){const k=fields.split(' ');check(o!==null&&typeof o==='object'&&!Array.isArray(o)&&Object.keys(o).length===k.length&&k.every(s=>Object.hasOwn(o,s)))}
export function integer(o,k,lo,hi=Number.MAX_SAFE_INTEGER){const v=o[k];check(Number.isSafeInteger(v)&&v>=lo&&v<=hi);return v}
function str(o,k,limit,re){const v=o[k];check(typeof v==='string'&&v.length>0&&v.length<=limit&&!/[\u0000-\u001f\u007f-\u009f]/u.test(v)&&(!re||re.test(v)));return v}
const ids='topk_shuffled topk_descending topk_ascending topk_late_break topk_runs topk_early_break topk_small_random topk_wide_shuffled topk_wide_descending'.split(' ');
const orders='ABC ACB BAC BCA CAB CBA'.split(' ');
export function strictJSON(text){
  // JSON.parse enforces syntax; a structural token walk checks repeated decoded keys and maximum nesting.
  let out; try{out=JSON.parse(text)}catch{throw new Fault(400)}
  let stack=[],tokens=0;
  for(const m of text.matchAll(/"(?:\\[\s\S]|[^"\\])*"|[{}\[\]]|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?/g)){
    check(++tokens<=20000);
    const t=m[0]; if(t==='{'||t==='['){check(stack.length<16);stack.push(t==='{'?new Set():null)}
    else if(t==='}'||t===']')stack.pop();
    else if(t[0]!=='"')check(/^-?(?:0|[1-9][0-9]*)$/.test(t)&&Number.isSafeInteger(Number(t)));
    else if(stack.at(-1) instanceof Set){
      let i=m.index+t.length;while(i<text.length&&' \t\r\n'.includes(text[i]))i++;
      if(text[i]===':'){const key=JSON.parse(t),keys=stack.at(-1);check(!keys.has(key));keys.add(key)}
    }
  }
  return out;
}
export function canonical(v){if(Array.isArray(v))return '['+v.map(canonical).join(',')+']';if(v&&typeof v==='object')return '{'+Object.keys(v).sort().map(k=>JSON.stringify(k)+':'+canonical(v[k])).join(',')+'}';return JSON.stringify(v)}
export function validate(e,id){
  exact(e,'schema_version report_id report');integer(e,'schema_version',1,1);check(typeof id==='string'&&UUID.test(id)&&e.report_id===id);
  const r=e.report;exact(r,'report_schema_version app_version report_valid interrupted_foreground profile device thermal_status_start thermal_status_end benchmark elapsed_wall_ms config_version case_mask operation_multiplier');
  integer(r,'report_schema_version',2,2);check(r.report_valid===true&&r.interrupted_foreground===false);str(r,'app_version',32,/^[0-9A-Za-z._-]+$/);
  integer(r,'elapsed_wall_ms',0,86400000);integer(r,'config_version',0);
  const mask=integer(r,'case_mask',1,511),mult=integer(r,'operation_multiplier',1,4);
  check(['quick','full'].includes(r.profile));const per=r.profile==='full'?2:1;
  for(const k of ['thermal_status_start','thermal_status_end'])if(r[k]!==null)integer(r,k,0,6);
  const d=r.device;exact(d,'manufacturer model abis android_release api_level');str(d,'manufacturer',128);str(d,'model',128);str(d,'android_release',64);integer(d,'api_level',26,1000);
  check(Array.isArray(d.abis)&&d.abis.length&&d.abis.length<=16&&d.abis.every(a=>typeof a==='string'&&/^[A-Za-z0-9._-]{1,32}$/.test(a)));
  const b=r.benchmark;exact(b,'schema_version status profile clock upstream old_candidate adaptive_candidate results case_mask operation_multiplier');
  integer(b,'schema_version',2,2);check(b.status==='ok'&&b.clock==='thread_cpu_ns'&&b.profile===r.profile);integer(b,'case_mask',mask,mask);integer(b,'operation_multiplier',mult,mult);
  for(const k of ['upstream','old_candidate'])str(b,k,40,/^[0-9a-f]{40}$/);str(b,'adaptive_candidate',80,/^[0-9A-Za-z._-]+$/);
  check(Array.isArray(b.results)&&b.results.length>=1&&b.results.length<=9);let seen=0;
  for(const c of b.results){
    exact(c,'id oracle_ok output_digest_hex input_size operations room key_size_bytes samples a_scratch_capacity_bytes b_scratch_capacity_bytes c_scratch_capacity_bytes');
    const i=ids.indexOf(c.id),bit=1<<i;check(i>=0&&(mask&bit)&&!(seen&bit)&&c.oracle_ok===true);seen|=bit;str(c,'output_digest_hex',16,/^[0-9a-f]{16}$/);
    for(const [k,v] of Object.entries({input_size:i===6?256:8192,operations:12*per*mult,room:i===6?32:64,key_size_bytes:i>=7?48:24}))integer(c,k,v,v);
    for(const k of ['a_scratch_capacity_bytes','b_scratch_capacity_bytes','c_scratch_capacity_bytes'])integer(c,k,0);
    check(Array.isArray(c.samples)&&c.samples.length===6*per);const counts=Array(6).fill(0);
    for(const s of c.samples){exact(s,'order a_ns b_ns c_ns');const o=orders.indexOf(s.order);check(o>=0);counts[o]++;for(const k of ['a_ns','b_ns','c_ns'])integer(s,k,1)}
    check(counts.every(n=>n===per));
  }
  check(seen===mask);
}
