// Synthetic local fixtures only; no genuine phone or user report.
import {readFileSync} from 'node:fs';
const root=new URL('../../renderer-bench/verification/',import.meta.url);
export const event=(kind,payload)=>({schema_version:1,event_id:crypto.randomUUID(),kind,app_version:'0.1.0',payload});
export function perf(suite,profile){
 const bench=JSON.parse(readFileSync(new URL((suite==='padding'?'pad':'sides')+'-'+profile+'.json',root),'utf8'));
 // This is intentionally only a wire-shape fixture; not an Android timing claim.
 bench.target_arch='aarch64';bench.target_os='android';
 return event('performance',{suite,profile,thermal_start:null,thermal_end:0,benchmark:bench});
}
export const valid=[event('feedback',{category:'other',message:'Synthetic review feedback.'}),event('crash',{component:'launcher',error_code:'java_uncaught',fatal:true}),event('crash',{component:'diagnostics',error_code:'prior_run_unclean',fatal:false}),...['padding','sides'].flatMap(s=>['quick','full'].map(p=>perf(s,p)))];
export const invalid=[
 ()=>({...valid[0],extra:'x'}),
 ()=>({...valid[0],event_id:'arbitrary'}),
 ()=>({...valid[0],schema_version:true}),
 ()=>({...valid[0],kind:'telemetry'}),
 ()=>({...valid[0],app_version:'unexpected'}),
 ()=>event('feedback',{category:'private',message:'test'}),
 ()=>event('feedback',{category:'bug',message:''}),
 ()=>event('feedback',{category:'bug',message:'a'.repeat(1001)}),
 ()=>event('feedback',{category:'bug',message:'test',email:'not allowed'}),
 ()=>event('crash',{component:'launcher',error_code:'prior_run_unclean',fatal:true}),
 ()=>event('crash',{component:'launcher',error_code:'java_uncaught',fatal:false}),
 ()=>event('crash',{component:'launcher',error_code:'native_signal',fatal:true}),
 ()=>event('crash',{component:'unknown',error_code:'java_uncaught',fatal:true}),
 ()=>event('crash',{component:'launcher',error_code:'java_uncaught',fatal:true,stack:'not allowed'}),
 ...[
  p=>p.thermal_start=7,p=>p.thermal_end=false,p=>p.profile='full',
  p=>p.suite='sides',p=>p.extra='not allowed',p=>p.benchmark.oracle_cases=1,
  p=>p.benchmark.target_arch='x86_64',p=>p.benchmark.status='error',
  p=>p.benchmark.results[0].samples[0].a_ns=0,
  p=>p.benchmark.results[0].samples[0].a_ns=1.25,
  p=>p.benchmark.results[0].samples[0].a_ns=2**53,
  p=>p.benchmark.results[0].output_digest_hex='0'.repeat(16),
  p=>p.benchmark.results.pop(),p=>p.benchmark.results[0].extra='not allowed',
 ].map(fn=>()=>{const x=perf('padding','quick');fn(x.payload);return x})
];
