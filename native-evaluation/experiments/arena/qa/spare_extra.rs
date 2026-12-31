// This pressure-only probe subjects the exact policy and actual Graveyard to
// handle lifetime tests. No automatic connection to Android OS callbacks is assumed.
fn run_extra(){
 let mut w=World::new(2,false);
 assert_eq!(w.a.bytes(),0);assert_eq!(w.a.spare_bytes(),2*M);
 let mut yard=Graveyard::default();
 let released=w.a.set_spare_pressure(true).unwrap();assert_eq!(released.size(),2*M);
 assert_eq!(w.a.spare_bytes(),0);assert!(w.a.set_spare_pressure(true).is_none());
 yard.add([released]);assert_eq!(w.d.stats.bytes.get(),2*M);
 // No new frame: no physical or even virtual reference reclamation claim is warranted.
 for _ in 0..4{w.a.prewarm(&w.d);assert_eq!(w.a.spare_bytes(),0);assert_eq!(w.d.stats.made.get(),1);}
 for _ in 0..3{assert!(yard.advance().is_empty());assert_eq!(w.d.stats.bytes.get(),2*M);}
 let retired=yard.advance();assert_eq!(retired.len(),1);assert_eq!(w.d.stats.bytes.get(),2*M);drop(retired);
 assert_eq!(w.d.stats.bytes.get(),0);w.report("pressure_retire_four_advances");
 w.alloc(10,GRAIN);w.end();assert_eq!(w.d.stats.made.get(),2);assert_eq!(w.a.bytes(),2*M);
 assert!(w.a.set_spare_pressure(false).is_none());assert_eq!(w.d.stats.made.get(),2);
 assert!(w.a.set_spare_pressure(true).is_none());w.verify();assert_eq!(w.a.bytes(),2*M);
 w.free(10);w.end();assert_eq!(w.a.spare_bytes(),0);assert_eq!(w.a.bytes(),0); // simulated retired geometry, still held
 w.report("pressure_after_reactivation");
 assert!(w.a.set_spare_pressure(false).is_none());assert_eq!(w.d.stats.made.get(),2);
 w.a.prewarm(&w.d);assert_eq!(w.a.spare_bytes(),2*M);assert_eq!(w.d.stats.made.get(),3);
 w.alloc(11,1);assert_eq!(w.a.spare_bytes(),0);assert_eq!(w.d.stats.made.get(),3);w.end();
 w.free(11);w.end();assert_eq!(w.a.spare_bytes(),2*M);assert_eq!(w.a.bytes(),0);
 w.report("pressure_cleared_future_reuse");
 // Originally ineligible arena: releasing pressure does not enable spare retention/prewarm.
 let mut e=World::new(2,false);e.a.keeps_spare=false;let old=e.a.set_spare_pressure(true).unwrap();drop(old);
 assert!(e.a.set_spare_pressure(false).is_none());e.a.prewarm(&e.d);assert_eq!(e.a.spare_bytes(),0);
 e.alloc(1,GRAIN);e.free(1);e.end();assert_eq!(e.a.spare_bytes(),0);e.report("ineligible_stays_ineligible");
}
