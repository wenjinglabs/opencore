        // Each exactly equal 16-cell block needs one already-equivalent
        // domain and duplicate-membership check, no sampled shortcut. OR of
        // every lane's XOR with lane0 is zero iff all 16 values are equal.
        // Mixed blocks execute exactly the original full per-cell checks.
        let (blocks,tail)=cells.as_chunks::<16>();debug_assert!(tail.is_empty());
        for block in blocks{
            let first=block[0];
            if block.iter().fold(0u16,|acc,&v|acc|(v^first))==0{
                if reg.from_raw(first).is_none(){return Err(Error::UnknownCode)}
                count+=usize::from(insert(&mut seen,first));
            }else{
                for &raw in block{
                    if reg.from_raw(raw).is_none(){return Err(Error::UnknownCode)}
                    count+=usize::from(insert(&mut seen,raw));
                }
            }
        }
