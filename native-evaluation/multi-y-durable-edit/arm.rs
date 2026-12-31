// SPDX-License-Identifier: Apache-2.0
// Link-only probe, no public Android ABI, no APK. Retain real durable edit/store.
#[unsafe(no_mangle)]pub unsafe extern "C" fn multi_y_durable_probe(fd:i32)->i32{
 use std::{fs::File,os::fd::FromRawFd};
 if fd<0{return -1}
 let mut lines=crate::adapter::ORIGINAL.to_vec();lines.push(crate::materials::UNSUPPORTED);
 let Ok(reg)=crate::owner::Registry::new(&lines)else{return -1};
 let b=crate::owner::BudgetLimits{bytes:36*crate::owner::HOT_BYTES+3*crate::owner::WIRE_BYTES,slots:39,jobs:2};
 let Ok(l)=crate::generator::limits(128)else{return -1};
 let p=unsafe{File::from_raw_fd(fd)};
 let Ok(mut s)=crate::durable::Durable::open(p,&reg,crate::original::Center{x:0,layer:0,z:0},[19.2,14.001,28.],b,l,41,[3;16])else{return -2};
 let i=s.info();let Ok(r)=s.edit_ray(i.scene_revision,i.live,1)else{return -3};let i=s.info();
 if r.is_some()&&s.save(i.live,i.prior_digest).is_err(){return -4}0
}
