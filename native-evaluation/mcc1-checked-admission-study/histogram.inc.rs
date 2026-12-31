// One bounded histogram pass also validates used palette slots. For packed
// width w every possible byte has an exact finite set of local lane indices.
// Expanding each present byte exactly once preserves both invalid-index and
// all-used palette checks; no hash or sampled validation.
fn histogram(data:&[u8])->[u16;256]{
    let mut counts=[0u16;256];
    for &b in data{counts[b as usize]+=1}
    counts
}
fn validate_used(w:u8,n:usize,counts:&[u16;256])->R<()>{
    let mask=(1u16<<w)-1;
    let mut used=[0u64;4];
    for (byte,&count) in counts.iter().enumerate(){
        if count==0{continue}
        for lane in 0..8/w{
            let i=((byte as u16>>(lane*w))&mask)as usize;
            if i>=n{return Err(Error::Index)}
            used[i/64]|=1u64<<(i%64);
        }
    }
    if used.iter().map(|v|v.count_ones()as usize).sum::<usize>()!=n{return Err(Error::NonCanonical)}
    Ok(())
}
fn dominant_counts(w:u8,data:&[u8],counts:&[u16;256])->Option<u8>{
    let lanes=8/w;
    for i in 0..(1usize<<w){
        let mut b=0u8;for k in 0..lanes{b|=(i as u8)<<(w*k);}
        if usize::from(counts[b as usize])*8>=data.len()*7{
            let same=u64::from_ne_bytes([b;8]);
            let words=data.chunks_exact(8).filter(|p|u64::from_ne_bytes((*p).try_into().unwrap())==same).count();
            if words*8>=data.len()/8*7{return Some(b)}
        }
    }
    None
}
fn dominant(w:u8,data:&[u8])->Option<u8>{
    if !matches!(w,1|2|4|8){return None}
    dominant_counts(w,data,&histogram(data))
}
