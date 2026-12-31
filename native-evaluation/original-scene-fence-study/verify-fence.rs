// Actual Mesa independent completion/old-front/color+depth/receipt gates.
include!("modules-copy.rs");include!("egl_helpers.rs");include!("fixture-copy.rs");include!("capture-copy.rs");include!("pbuffer.rs");
use presenter::{FenceError,FencePoll,FencePhase,FenceTicket,MAX_FENCE_WAIT_NS,Receipt,RenderMode,SwapReceipt};
use service::{FenceScene,FenceSceneError};use std::time::{Instant,Duration};
unsafe extern "C"{fn glBindBuffer(t:u32,b:u32);}
fn create_fence<'r>(r:&'r Registry,ctx:&CopyContext,sz:Surface,cache:usize)->FenceScene<'r>{FenceScene::new(r,41,Center{x:0,layer:0,z:0},initial(),PAYLOAD,sz,budget(sz,cache),ctx).unwrap()}
fn complete(s:&mut FenceScene<'_>,ctx:&CopyContext,t:FenceTicket)->(FencePoll,u64){let deadline=Instant::now()+Duration::from_secs(10);let mut timed_out=0;let prior=s.front().map(|f|f.receipt);let seq=s.render_counters().complete;let swaps=s.swap_counters().completed;
 loop{assert!(Instant::now()<deadline,"actual fence did not signal");match s.poll(ctx,t,MAX_FENCE_WAIT_NS).unwrap(){FencePoll::Pending=>{timed_out+=1;assert_gate(s,prior,seq,swaps);assert!(matches!(s.phase(),FencePhase::Submitted{..}));std::thread::sleep(Duration::from_micros(100));},v=>return(v,timed_out)}}
}
fn assert_receipt(a:Receipt,b:Receipt){assert_eq!(a.sequence,b.sequence);assert_eq!(a.owner_epoch,b.owner_epoch);assert_eq!(a.scene_revision,b.scene_revision);assert_eq!(a.mode,b.mode);assert_eq!(a.sections,b.sections);assert_eq!(a.draws,b.draws);assert_eq!(a.hits,b.hits);assert_eq!(a.rebuilds,b.rebuilds);assert_eq!(a.upload_bytes,b.upload_bytes);}
fn assert_gate(s:&FenceScene<'_>,old:Option<Receipt>,seq:u64,swaps:u64){
 assert_eq!(s.front().map(|f|f.receipt),old);assert_eq!(s.render_counters().complete,seq);assert_eq!(s.swap_counters().completed,swaps);
}
fn present_complete(a:&mut SceneService<'_>,ar:&mut presenter::DefaultSurface,b:&mut FenceScene<'_>,ctx:&CopyContext,cap:&Capture)->(SwapReceipt,SwapReceipt){
 let x=cap.read(a.front_handles().unwrap());let y=cap.read(b.front_handles().unwrap());same(&x,&y);assert!(x.depth.chunks_exact(4).any(|v|v!=[255;4]));
 ar.capture_color_for_test();b.capture_color_for_test();let t=ar.token();let f=a.front_copy_token(ctx).unwrap();let sa=a.present_default(ctx,f,ar,t).unwrap();let sb=b.present(ctx).unwrap();
 assert_receipt(sa.source,sb.source);assert_eq!(sa.source.owner_id,a.session().unwrap().owner_id());assert_eq!(sb.source.owner_id,b.session().unwrap().owner_id());assert_ne!(sa.source.owner_id,sb.source.owner_id);assert_eq!(sa.surface,sb.surface);assert_eq!(sa.copy_color_read_write_bytes,sb.copy_color_read_write_bytes);assert_eq!(ar.take_preswap_color().unwrap(),x.color);assert_eq!(b.take_preswap_color().unwrap(),y.color);
 same(&x,&cap.read(a.front_handles().unwrap()));same(&y,&cap.read(b.front_handles().unwrap()));assert!(b.present_status(ctx).unwrap().current);(sa,sb)
}
fn main(){
 let r=fixtures::registry(false);let mut completed=0usize;let mut swaps=0usize;let mut pixels=0usize;let mut timeouts=0u64;let mut refused=0usize;let mut discarded=0usize;
 for (sz,cache)in[(Surface{width:160,height:120},0),(Surface{width:257,height:193},1024*1024),(Surface{width:512,height:512},1024*1024)]{
    let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let cap=Capture::new(sz);
    let mut a=create(&r,&ctx,sz,cache);let mut ar=a.acquire_default_surface(&ctx,sz).unwrap();let mut b=create_fence(&r,&ctx,sz,cache);
    assert_eq!(b.memory().attachment_logical_bytes,a.memory().attachment_logical_bytes);assert_eq!(b.phase(),FencePhase::Idle);
    // First submission: no front prior and no substitute receipt.
    let a1=a.draw().unwrap();assert_eq!(a1.mode,if cache==0{RenderMode::Diagnostic}else{RenderMode::FloatCache});let t=b.submit(&ctx).unwrap();assert!(matches!(b.phase(),FencePhase::Submitted{..}));assert_gate(&b,None,0,0);assert!(b.present(&ctx).is_err());assert!(b.submit(&ctx).is_err());assert!(b.close(&ctx).is_err());assert!(b.reset_renderer().is_err());assert!(b.begin_shift(Shift{dx:1,dy:0,dz:0}).is_err());refused+=5;
    assert_eq!(b.poll(&ctx,t,MAX_FENCE_WAIT_NS+1),Err(FenceSceneError::Fence(FenceError::WaitLimit)));refused+=1;assert_gate(&b,None,0,0);
    // Real zero timeout if available, never assert it had to time out
    // (already-signalled is legal on software implementations).
    let got=b.poll(&ctx,t,0).unwrap();let got=if got==FencePoll::Pending{timeouts+=1;assert_gate(&b,None,0,0);let(v,n)=complete(&mut b,&ctx,t);timeouts+=n;v}else{got};
    let FencePoll::Complete(b1)=got else{panic!()};assert_receipt(a1,b1);completed+=1;present_complete(&mut a,&mut ar,&mut b,&ctx,&cap);swaps+=1;pixels+=(sz.width*sz.height)as usize;
    // Submit next same-scope render but hold polling. Previous actual front
    // remains complete/authoritative; no repeated back acquisition.
    let old=b.front().unwrap().receipt;let before=cap.read(b.front_handles().unwrap());let t2=b.submit(&ctx).unwrap();assert_ne!(t,t2);assert_gate(&b,Some(old),1,1);
    assert_eq!(b.poll(&ctx,t,0),Err(FenceSceneError::Fence(FenceError::Stale)));refused+=1;
    let other=CopyContext::new().unwrap();assert!(b.poll(&other,t2,0).is_err());refused+=1;assert_gate(&b,Some(old),1,1);
    let other_s=p.surface(sz);p.make(other_s,other_s,p.c);assert!(b.poll(&ctx,t2,0).is_err());assert!(b.close(&ctx).is_err());refused+=2;p.restore();p.destroy_surface(other_s);
    let resized=p.surface(Surface{width:sz.width+1,height:sz.height+1});p.make(resized,resized,p.c);assert!(b.poll(&ctx,t2,0).is_err());refused+=1;p.restore();p.destroy_surface(resized);
    let other_c=p.other_context();p.make(p.s,p.s,other_c);assert!(b.poll(&ctx,t2,0).is_err());refused+=1;p.restore();p.destroy_context(other_c);
    assert_gate(&b,Some(old),1,1);same(&before,&cap.read(b.front_handles().unwrap()));
    // Explicit cancellation/pause holds the in-flight backs until actual
    // signal+delete; old same-scope complete front preserved.
    b.discard(t2).unwrap();assert!(matches!(b.phase(),FencePhase::Submitted{discard_requested:true,..}));assert!(b.submit(&ctx).is_err());refused+=1;
    let(v,n)=complete(&mut b,&ctx,t2);timeouts+=n;assert_eq!(v,FencePoll::Discarded);discarded+=1;assert_gate(&b,Some(old),1,1);same(&before,&cap.read(b.front_handles().unwrap()));assert_eq!(b.poll(&ctx,t2,0),Err(FenceSceneError::Fence(FenceError::Stale)));refused+=1;
    // Actual CPU-only scene revision changes before signal: submitted
    // prior work is stale even though the fence becomes signaled.
    let t3=b.submit(&ctx).unwrap();b.look(0.23,-0.11).unwrap();a.look(0.23,-0.11).unwrap();assert!(!b.front().unwrap().current);let(v,n)=complete(&mut b,&ctx,t3);timeouts+=n;assert_eq!(v,FencePoll::Discarded);discarded+=1;assert_gate(&b,Some(old),1,1);assert!(b.present(&ctx).is_err());refused+=1;same(&before,&cap.read(b.front_handles().unwrap()));
    // Fresh current frame reuses back only after retirement proof; exact
    // sequence and actual complete RGBA+D24 + preswap color equal baseline.
    let aa=a.draw().unwrap();let t4=b.submit(&ctx).unwrap();assert_ne!(t3,t4);let(v,n)=complete(&mut b,&ctx,t4);timeouts+=n;let FencePoll::Complete(bb)=v else{panic!()};assert_receipt(aa,bb);completed+=1;present_complete(&mut a,&mut ar,&mut b,&ctx,&cap);swaps+=1;pixels+=(sz.width*sz.height)as usize;
    assert_eq!(b.counters().submitted,4);assert_eq!(b.counters().completed,2);assert_eq!(b.counters().discarded,2);assert_eq!(b.swap_counters().completed,2);assert_eq!(b.render_counters().complete,2);assert_eq!(b.counters().failed,0);
    ar.retire(&ctx,ar.token()).unwrap();a.close().unwrap();b.close(&ctx).unwrap();cap.destroy();p.destroy();
 }
 // Actual GL error before polling: pending back/fence uncertain, no
 // deletion retry, renderer/surface takeover or new front/transfer.
 let sz=Surface{width:160,height:120};let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let cap=Capture::new(sz);let mut b=create_fence(&r,&ctx,sz,0);
 let t=b.submit(&ctx).unwrap();let(v,n)=complete(&mut b,&ctx,t);timeouts+=n;let FencePoll::Complete(old)=v else{panic!()};completed+=1;
 let before=cap.read(b.front_handles().unwrap());let t=b.submit(&ctx).unwrap();unsafe{glBindBuffer(0xdead,0)};
 assert_eq!(b.poll(&ctx,t,0),Err(FenceSceneError::Fence(FenceError::Uncertain)));assert!(matches!(b.phase(),FencePhase::Uncertain{..}));assert_gate(&b,Some(old),1,0);assert_eq!(b.counters().failed,1);assert!(b.submit(&ctx).is_err());assert!(b.reset_renderer().is_err());assert!(b.close(&ctx).is_err());assert!(b.present(&ctx).is_err());assert!(b.poll(&ctx,t,0).is_err());assert!(b.discard(t).is_err());refused+=7;same(&before,&cap.read(b.front_handles().unwrap()));cap.destroy();
 // Actual caller-known destruction, no automatic takeover by old
 // pending wrapper. A NEW explicit owner in NEW known context may work.
 p.destroy();let p2=Pbuffer::new(sz,RGBA8).unwrap();let c2=CopyContext::new().unwrap();assert!(b.poll(&c2,t,0).is_err());assert!(b.submit(&c2).is_err());assert!(b.close(&c2).is_err());refused+=3;drop(b);
 let mut new=create_fence(&r,&c2,sz,1024*1024);let t2=new.submit(&c2).unwrap();let(v,n)=complete(&mut new,&c2,t2);timeouts+=n;assert!(matches!(v,FencePoll::Complete(_)));completed+=1;new.present(&c2).unwrap();swaps+=1;new.close(&c2).unwrap();p2.destroy();
 // Real EGL error at entry before any successful getter can erase
 // it. Exact-owned submit latches copy fault, exact-owned pending
 // poll latches uncertainty without deleting/publishing the fence.
 let sz=Surface{width:160,height:120};let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let mut q=create_fence(&r,&ctx,sz,0);let mut val=0;
 assert_eq!(unsafe{eglQuerySurface(p.d,ptr::null_mut(),0x3057,&mut val)},0);
 assert!(matches!(q.submit(&ctx),Err(FenceSceneError::Fence(FenceError::Swap(presenter::SwapError::Egl(_))))));assert_eq!(q.phase(),FencePhase::Idle);assert_eq!(q.render_counters().attempts,0);assert_eq!(q.counters().submitted,0);assert!(q.submit(&ctx).is_err());assert!(q.close(&ctx).is_err());refused+=3;p.destroy();drop(q);
 let p=Pbuffer::new(sz,RGBA8).unwrap();let ctx=CopyContext::new().unwrap();let mut q=create_fence(&r,&ctx,sz,0);let t=q.submit(&ctx).unwrap();
 assert_eq!(unsafe{eglQuerySurface(p.d,ptr::null_mut(),0x3057,&mut val)},0);
 assert_eq!(q.poll(&ctx,t,0),Err(FenceSceneError::Fence(FenceError::Uncertain)));assert!(matches!(q.phase(),FencePhase::Uncertain{..}));assert_eq!(q.counters().polls,0);assert_eq!(q.counters().completed,0);assert!(q.front().is_none());assert!(q.close(&ctx).is_err());assert!(q.submit(&ctx).is_err());refused+=3;p.destroy();drop(q);
 println!("PASS actual fence completed={completed} successful_swaps={swaps} paired_equal_rgba_depth_preswap_pixels={pixels} discarded_after_signal={discarded} actual_timeouts={timeouts} refused={refused}, actual uncertain GL/EGL error/no takeover; pbuffer only");
}
