use crate::chunk::{Chunk,MIN_Y};
const B: i32 = 2;
const P: usize = 16 + 2 * B as usize;
#[inline]
fn pi(x: i32, y: i32, z: i32) -> usize {
    ((y + B) as usize * P + (z + B) as usize) * P + (x + B) as usize
}
#[derive(Default)]
struct Padded {
    blocks: Vec<u32>,
    light: Vec<u8>,
}
impl Padded {
    #[cfg(test)]
    fn new(region: &[[Option<&Chunk>; 3]; 3], sy: i32) -> Self {
        let mut pad = Self::default();
        pad.fill(region, sy, &mut Box::new([0; 4096]));
        pad
    }
    fn fill(&mut self, region: &[[Option<&Chunk>; 3]; 3], sy: i32, own: &mut [u32; 4096]) {
        self.blocks.resize(P * P * P, 0);
        self.light.resize(P * P * P, 0);
        let (blocks, light) = (&mut self.blocks, &mut self.light);
        let base_y = region[1][1].map_or(MIN_Y, Chunk::min_y) + sy * 16;
        // The section itself is unpacked in one pass and copied row by row;
        // the border cells of the neighbouring sections are read in runs, from
        // sections found once per layer.
        let center = region[1][1];
        if let Some(c) = center {
            c.sections[sy as usize].unpack(own);
        } else {
            own.fill(0);
        }
        for y in -B..16 + B {
            let wy = base_y + y;
            // Where each chunk column's cells of this layer come from, found once.
            let sources: [[Source; 3]; 3] = std::array::from_fn(|rz| {
                std::array::from_fn(|rx| match region[rz][rx] {
                    None => Source::Missing,
                    Some(c) => match c.section_at(wy) {
                        Ok(section) => Source::Section(section),
                        Err(light) => Source::Outside(light),
                    },
                })
            });
            for z in -B..16 + B {
                let row = pi(-B, y, z);
                let rz = ((z + 16) >> 4) as usize;
                let (west, rest) = blocks[row..row + P].split_at_mut(B as usize);
                let (middle, east) = rest.split_at_mut(16);
                let (west_light, rest) = light[row..row + P].split_at_mut(B as usize);
                let (middle_light, east_light) = rest.split_at_mut(16);
                let own_row = (rz == 1 && (0..16).contains(&y))
                    .then(|| &own[(y << 8 | z << 4) as usize..][..16]);
                let at = |x: i32| crate::chunk::index(x, wy, z);
                let [w, m, e] = &sources[rz];
                let edge = (&sources[1][1], wy, z);
                fill_run(west, west_light, w, None, at(-B), -B, edge);
                fill_run(middle, middle_light, m, own_row, at(0), 0, edge);
                fill_run(east, east_light, e, None, at(16), 16, edge);
            }
        }
    }
}
/// Where the cells of one chunk column at one height come from (`Padded::fill`).
enum Source<'a> {
    /// A neighbour not loaded.
    Missing,
    /// Above or below the column's sections: air with this light.
    Outside(u8),
    Section(&'a crate::chunk::Section),
}
/// Fills one run of a padded row, `blocks.len()` cells from x = `x0`, starting
/// at section index `at`; `own` is the centre section's row, already unpacked.
#[inline(always)]
fn fill_run(
    blocks: &mut [u32],
    light: &mut [u8],
    source: &Source,
    own: Option<&[u32]>,
    at: usize,
    x0: i32,
    (center, wy, z): (&Source, i32, i32),
) {
    match source {
        Source::Section(section) => {
            match own {
                Some(own) => blocks.copy_from_slice(own),
                None => section.blocks.get_run(at, blocks),
            }
            section.light.copy_run(at, light);
        }
        Source::Outside(v) => {
            blocks.fill(0);
            light.fill(*v);
        }
        // A neighbour not loaded continues this chunk's edge column. As lit
        // air, the outermost chunks' water drew a wall toward it (fluids show
        // both sides), a light sheet in the water where far terrain carries
        // on. Vanilla draws no chunk without its neighbours.
        Source::Missing => match center {
            Source::Section(section) => {
                let at = crate::chunk::index(x0.clamp(0, 15), wy, z.clamp(0, 15));
                if x0 == 0 {
                    // The middle run is exactly the whole clamped edge row.
                    section.blocks.get_run(at, blocks);
                    section.light.copy_run(at, light);
                } else {
                    // The entire west/east run clamps to a single centre cell.
                    blocks.fill(section.get(at));
                    light.fill(section.light(at));
                }
            }
            Source::Outside(v) => {
                blocks.fill(0);
                light.fill(*v);
            }
            Source::Missing => {
                blocks.fill(0);
                light.fill(0xF0);
            }
        },
    }
}

#[derive(Default)] pub struct Harness(Padded);
impl Harness {
    #[inline(never)] pub fn fill(&mut self, reg: &[[Option<&Chunk>;3];3], sy:i32, own:&mut [u32;4096]){
        self.0.fill(reg,sy,own);
    }
    pub fn data(&self)->(&[u32],&[u8]) { (&self.0.blocks,&self.0.light) }
}
