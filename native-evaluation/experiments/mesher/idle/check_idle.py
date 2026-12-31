#!/usr/bin/env python3
"""Replay the observed off-thread fallback and verify the physical-only hook.
Usage: python3 check_idle.py ORIGINAL_JOBS_RS IDLE_PATCH /path/to/rustc ."""
from pathlib import Path
import hashlib, subprocess, shutil, sys, tempfile
orig, patch, rustc = (Path(p).resolve() for p in sys.argv[1:])
assert hashlib.sha256(orig.read_bytes()).hexdigest() == 'bcf8d0b5fb6063456a525fe7588b46cd39031a251c9b6140760e0d1639c0d6a3'
runner = Path(__file__).with_name('idle_identity.rs').read_text()
with tempfile.TemporaryDirectory() as t:
    t=Path(t)
    src=t/'jobs.rs'
    for v in ['baseline','candidate']:
        shutil.copyfile(orig,src)
        test=runner
        if v=='candidate':
            buf=patch.read_text()
            f=buf.index('--- a/crates/horizon-threads/src/jobs.rs')
            frag=buf[f:]; frag=frag[:frag.index('\n--- a/',1)]
            subprocess.run(['patch','--quiet','--fuzz=0',str(src)],input=frag+'\n',text=True,check=True)
            test=test.replace('struct Quiet(mpsc::Sender<(usize,usize)>);','struct Quiet(mpsc::Sender<(usize,usize)>, mpsc::Sender<usize>);')
            test=test.replace('fn idle(&self,logical:usize){','fn worker_idle_current_thread(&self){self.1.send(thread::current().name().unwrap().strip_prefix("probe-").unwrap().parse().unwrap()).unwrap();}\nfn idle(&self,logical:usize){')
            test=test.replace('let _qr=pool.register(Arc::new(Quiet(it)));','let (pt,pr)=mpsc::channel(); let _qr=pool.register(Arc::new(Quiet(it,pt)));')
            test=test.replace('assert_eq!(&later,&[(0,0),(1,1)]);','''assert_eq!(&later,&[(0,0),(1,1)]);
            let mut phys=[pr.recv_timeout(Duration::from_secs(5)).unwrap(),pr.recv_timeout(Duration::from_secs(5)).unwrap()];
            phys.sort(); assert_eq!(phys,[0,1]);
            assert!(matches!(pr.recv_timeout(delay*3),Err(mpsc::RecvTimeoutError::Timeout)));
            println!("physical hook calls: exactly 1 per owner; none from the quiet-source cleanup");''')
        (t/'main.rs').write_text(test)
        subprocess.run([str(rustc),'--edition=2024','-O',str(t/'main.rs'),'-o',str(t/'probe')],check=True)
        for _ in range(4):
            subprocess.run([str(t/'probe')],check=True)
