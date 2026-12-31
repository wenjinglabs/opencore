use crate::paletted::PalettedContainer;
use std::sync::Arc;
pub const MIN_Y: i32 = -64;
pub enum Light {
    Uniform(u8),
    /// Sky light per block, as nibbles (block `i` in byte `i / 2`, the even
    /// one in the low nibble, as a vanilla DataLayer), and one block light.
    Sky(Box<[u8; 2048]>, u8),
    /// Block light per block, as nibbles, and one sky light.
    Block(Box<[u8; 2048]>, u8),
    Full(Box<[u8; 4096]>),
}
#[inline]
fn nibble(layer: &[u8; 2048], i: usize) -> u8 {
    layer[i >> 1] >> ((i & 1) << 2) & 15
}
impl Light {
#[inline]
pub fn get(&self, i: usize) -> u8 {
        match self {
            Self::Uniform(v) => *v,
            Self::Sky(layer, block) => nibble(layer, i) << 4 | block,
            Self::Block(layer, sky) => sky << 4 | nibble(layer, i),
            Self::Full(a) => a[i],
        }
    }
#[inline]
pub fn copy_run(&self, at: usize, out: &mut [u8]) {
        match self {
            Self::Uniform(v) => out.fill(*v),
            Self::Full(a) => out.copy_from_slice(&a[at..at + out.len()]),
            Self::Sky(layer, block) => {
                for (k, o) in out.iter_mut().enumerate() {
                    *o = nibble(layer, at + k) << 4 | block;
                }
            }
            Self::Block(layer, sky) => {
                for (k, o) in out.iter_mut().enumerate() {
                    *o = sky << 4 | nibble(layer, at + k);
                }
            }
        }
    }
}
#[inline]
pub fn index(x: i32, y: i32, z: i32) -> usize {
    ((y & 15) << 8 | (z & 15) << 4 | (x & 15)) as usize
}
pub struct Section { pub blocks: PalettedContainer, pub light: Light }
impl Section {
#[inline]
pub fn get(&self, i: usize) -> u32 {
        self.blocks.get(i)
    }
#[inline]
pub fn unpack(&self, out: &mut [u32; 4096]) {
        self.blocks.unpack(out);
    }
#[inline]
pub fn light(&self, i: usize) -> u8 {
        self.light.get(i)
    }
}
pub struct Chunk { pub min_y:i32, pub sections:Vec<Arc<Section>> }
impl Chunk {
#[inline]
pub fn min_y(&self) -> i32 {
        self.min_y
    }
#[inline]
pub fn section_index(&self, y: i32) -> Option<usize> {
        usize::try_from((i64::from(y) - i64::from(self.min_y)) >> 4)
            .ok()
            .filter(|&s| s < self.sections.len())
    }
#[inline]
pub fn get(&self, x: i32, y: i32, z: i32) -> u32 {
        match self.section_index(y) {
            Some(s) => self.sections[s].get(index(x, y, z)),
            None => 0,
        }
    }
#[inline]
pub fn light(&self, x: i32, y: i32, z: i32) -> u8 {
        match self.section_at(y) {
            Ok(section) => section.light(index(x, y, z)),
            Err(light) => light,
        }
    }
#[inline]
pub fn section_at(&self, y: i32) -> Result<&Section, u8> {
        match self.section_index(y) {
            Some(s) => Ok(&self.sections[s]),
            None if y < self.min_y => Err(0),
            None => Err(0xF0),
        }
    }
}
