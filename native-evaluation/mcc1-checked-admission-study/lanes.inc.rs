                // Exact fixed-width lane order; local indices already bounded
                // by the checked canonical unique-code count.
                match w {
                    1=>for c in cells.chunks_exact(8){
                        b.push(local[c[0]as usize]|(local[c[1]as usize]<<1)|(local[c[2]as usize]<<2)|(local[c[3]as usize]<<3)|(local[c[4]as usize]<<4)|(local[c[5]as usize]<<5)|(local[c[6]as usize]<<6)|(local[c[7]as usize]<<7));
                    },
                    2=>for c in cells.chunks_exact(4){b.push(local[c[0]as usize]|(local[c[1]as usize]<<2)|(local[c[2]as usize]<<4)|(local[c[3]as usize]<<6));},
                    4=>for c in cells.chunks_exact(2){b.push(local[c[0]as usize]|(local[c[1]as usize]<<4));},
                    8=>for &c in cells{b.push(local[c as usize]);},
                    _=>unreachable!()
                }
