#![allow(dead_code)]
mod a {
const BUCKETS: [Bucket; 7] = [
    Bucket::Side(0, true),
    Bucket::Side(2, true),
    Bucket::Other,
    Bucket::Side(1, true),
    Bucket::Side(2, false),
    Bucket::Side(0, false),
    Bucket::Side(1, false),
];
const OTHER: usize = 2;
/// How far, in blocks, the eye must be behind a bucket's planes before the
/// bucket is left out. The renderer computes both the eye and the section
/// origins in `f32`, with errors far below this.
const MARGIN: f32 = 1.0 / 16.0;

#[derive(Clone, Copy)]
enum Bucket {
    /// Quads in a plane across `axis` facing its positive (`true`) or
    /// negative direction.
    Side(usize, bool),
    Other,
}

fn slot(grouped: bool, n: usize) -> (usize, bool) {
    if grouped {
        (n % 7, n >= 7)
    } else {
        (n / 2, n % 2 == 1)
    }
}

/// Where each part of each bucket of a mesh's solid quads ends, and the
/// planes that tell whether a bucket can face the eye.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    /// The solid quads up to the end of each part of each bucket, in mesh
    /// order (`slot`).
    ends: [u32; 14],
    /// Whether all the opaque parts come first (`group_parts`).
    grouped: bool,
    /// Whether opaque and cutout quads are apart; else either part is every
    /// quad.
    split: bool,
    /// Per bucket facing a positive direction, its lowest plane; facing a
    /// negative one, its highest (unused for the other bucket).
    planes: [f32; 7],
}

impl Sides {
    /// `quads` solid quads in one bucket drawn from everywhere: for meshes
    /// that were not sorted.
    pub fn unsorted(quads: u32) -> Self {
        let mut ends = [0; 14];
        ends[OTHER * 2..].fill(quads);
        Self {
            ends,
            grouped: false,
            split: false,
            planes: [0.0; 7],
        }
    }

    /// A sort with these parts' `ends` and `planes`, for tests.
    #[cfg(test)]
    pub(crate) fn from_parts(
        ends: [u32; 14],
        grouped: bool,
        split: bool,
        planes: [f32; 7],
    ) -> Self {
        Self {
            ends,
            grouped,
            split,
            planes,
        }
    }

    /// The number of solid quads the buckets hold.
    pub fn quads(&self) -> u32 {
        self.ends[13]
    }

    /// Calls `draw(first, count)` for each run of quads an eye at `eye`
    /// (relative to the mesh's origin) can see the front of, nearest the
    /// start first. Empty buckets do not break a run.
    pub fn visible(&self, eye: [f32; 3], draw: impl FnMut(u32, u32)) {
        self.visible_from(eye, eye[1], Part::All, draw);
    }

    /// `visible` for every eye from `eye` straight down to the height `low`: the camera and
    /// its water mirror's eye below the plane, which differ only in y. Only the quads of
    /// `part`, but every quad of a mesh whose parts are not split.
    pub fn visible_from(&self, eye: [f32; 3], low: f32, part: Part, draw: impl FnMut(u32, u32)) {
        let seen = |i: usize| match BUCKETS[i] {
            Bucket::Side(axis, true) => eye[axis] > self.planes[i] - MARGIN,
            Bucket::Side(1, false) => low < self.planes[i] + MARGIN,
            Bucket::Side(axis, false) => eye[axis] < self.planes[i] + MARGIN,
            Bucket::Other => true,
        };
        self.runs(seen, part, draw);
    }

    /// For GPU culling's copy of `visible_from` with every part (`gfx::gpu_culling`),
    /// which then only compares: where each bucket of a mesh sorted for one pass ends,
    /// in `BUCKETS` order, and what `visible_from` compares the eye with for each. That
    /// is the lowest plane less `MARGIN` for a bucket facing a positive direction, the
    /// highest plus `MARGIN` for one facing a negative direction, and 0 for the other
    /// bucket, which it never compares. `None` for a mesh sorted for two passes
    /// (`group_parts`), whose buckets lie in two stretches each.
    pub fn thresholds(&self) -> Option<([u32; 7], [f32; 7])> {
        if self.grouped {
            return None;
        }
        let t: [f32; 7] = std::array::from_fn(|i| match BUCKETS[i] {
            Bucket::Side(_, true) => self.planes[i] - MARGIN,
            Bucket::Side(_, false) => self.planes[i] + MARGIN,
            Bucket::Other => 0.0,
        });
        // A bucket's cutout quads end it (`slot`).
        Some((std::array::from_fn(|b| self.ends[b * 2 + 1]), t))
    }

    /// The runs of `part`'s quads facing every way.
    pub fn every(&self, part: Part, draw: impl FnMut(u32, u32)) {
        self.runs(|_| true, part, draw);
    }

    /// Calls `draw` for each run of `part`'s quads in the buckets `seen` keeps.
    fn runs(&self, seen: impl Fn(usize) -> bool, part: Part, mut draw: impl FnMut(u32, u32)) {
        let mut start = 0;
        let mut run: Option<u32> = None;
        for (n, &end) in self.ends.iter().enumerate() {
            if end == start {
                continue;
            }
            let (bucket, cutout) = slot(self.grouped, n);
            let wanted = match part {
                Part::All => true,
                _ if !self.split => true,
                Part::Opaque => !cutout,
                Part::Cutout => cutout,
            };
            match (wanted && seen(bucket), run) {
                (true, None) => run = Some(start),
                (false, Some(first)) => {
                    draw(first, start - first);
                    run = None;
                }
                _ => {}
            }
            start = end;
        }
        if let Some(first) = run {
            draw(first, start - first);
        }
    }
}

/// The quads `Sides::visible_from` draws: all of them, or those of one of
/// Metal's two solid passes (terrain.wgsl's `opaque_quad`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    Opaque,
    Cutout,
}


pub fn make(e: [u32;14], g: bool, s: bool, p: [f32;7]) -> Sides { Sides{ends:e, grouped:g, split:s, planes:p} }
fn part(p: u8) -> Part { match p { 0 => Part::All, 1 => Part::Opaque, 2 => Part::Cutout, _ => unreachable!() } }
pub fn trace(s: &Sides, mask: u8, p: u8, f: impl FnMut(u32,u32)) { s.runs(|b| mask & (1<<b) != 0, part(p), f); }
pub fn visible(s: &Sides, eye: [f32;3], low: f32, p:u8, f: impl FnMut(u32,u32)) { s.visible_from(eye,low,part(p),f); }
pub fn every(s: &Sides, p:u8, f: impl FnMut(u32,u32)) { s.every(part(p), f); }
}
mod b {
const BUCKETS: [Bucket; 7] = [
    Bucket::Side(0, true),
    Bucket::Side(2, true),
    Bucket::Other,
    Bucket::Side(1, true),
    Bucket::Side(2, false),
    Bucket::Side(0, false),
    Bucket::Side(1, false),
];
const OTHER: usize = 2;
/// How far, in blocks, the eye must be behind a bucket's planes before the
/// bucket is left out. The renderer computes both the eye and the section
/// origins in `f32`, with errors far below this.
const MARGIN: f32 = 1.0 / 16.0;

#[derive(Clone, Copy)]
enum Bucket {
    /// Quads in a plane across `axis` facing its positive (`true`) or
    /// negative direction.
    Side(usize, bool),
    Other,
}

fn slot(grouped: bool, n: usize) -> (usize, bool) {
    if grouped {
        (n % 7, n >= 7)
    } else {
        (n / 2, n % 2 == 1)
    }
}

/// Where each part of each bucket of a mesh's solid quads ends, and the
/// planes that tell whether a bucket can face the eye.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    /// The solid quads up to the end of each part of each bucket, in mesh
    /// order (`slot`).
    ends: [u32; 14],
    /// Whether all the opaque parts come first (`group_parts`).
    grouped: bool,
    /// Whether opaque and cutout quads are apart; else either part is every
    /// quad.
    split: bool,
    /// Per bucket facing a positive direction, its lowest plane; facing a
    /// negative one, its highest (unused for the other bucket).
    planes: [f32; 7],
}

impl Sides {
    /// `quads` solid quads in one bucket drawn from everywhere: for meshes
    /// that were not sorted.
    pub fn unsorted(quads: u32) -> Self {
        let mut ends = [0; 14];
        ends[OTHER * 2..].fill(quads);
        Self {
            ends,
            grouped: false,
            split: false,
            planes: [0.0; 7],
        }
    }

    /// A sort with these parts' `ends` and `planes`, for tests.
    #[cfg(test)]
    pub(crate) fn from_parts(
        ends: [u32; 14],
        grouped: bool,
        split: bool,
        planes: [f32; 7],
    ) -> Self {
        Self {
            ends,
            grouped,
            split,
            planes,
        }
    }

    /// The number of solid quads the buckets hold.
    pub fn quads(&self) -> u32 {
        self.ends[13]
    }

    /// Calls `draw(first, count)` for each run of quads an eye at `eye`
    /// (relative to the mesh's origin) can see the front of, nearest the
    /// start first. Empty buckets do not break a run.
    pub fn visible(&self, eye: [f32; 3], draw: impl FnMut(u32, u32)) {
        self.visible_from(eye, eye[1], Part::All, draw);
    }

    /// `visible` for every eye from `eye` straight down to the height `low`: the camera and
    /// its water mirror's eye below the plane, which differ only in y. Only the quads of
    /// `part`, but every quad of a mesh whose parts are not split.
    pub fn visible_from(&self, eye: [f32; 3], low: f32, part: Part, draw: impl FnMut(u32, u32)) {
        let seen = |i: usize| match BUCKETS[i] {
            Bucket::Side(axis, true) => eye[axis] > self.planes[i] - MARGIN,
            Bucket::Side(1, false) => low < self.planes[i] + MARGIN,
            Bucket::Side(axis, false) => eye[axis] < self.planes[i] + MARGIN,
            Bucket::Other => true,
        };
        self.runs(seen, part, draw);
    }

    /// For GPU culling's copy of `visible_from` with every part (`gfx::gpu_culling`),
    /// which then only compares: where each bucket of a mesh sorted for one pass ends,
    /// in `BUCKETS` order, and what `visible_from` compares the eye with for each. That
    /// is the lowest plane less `MARGIN` for a bucket facing a positive direction, the
    /// highest plus `MARGIN` for one facing a negative direction, and 0 for the other
    /// bucket, which it never compares. `None` for a mesh sorted for two passes
    /// (`group_parts`), whose buckets lie in two stretches each.
    pub fn thresholds(&self) -> Option<([u32; 7], [f32; 7])> {
        if self.grouped {
            return None;
        }
        let t: [f32; 7] = std::array::from_fn(|i| match BUCKETS[i] {
            Bucket::Side(_, true) => self.planes[i] - MARGIN,
            Bucket::Side(_, false) => self.planes[i] + MARGIN,
            Bucket::Other => 0.0,
        });
        // A bucket's cutout quads end it (`slot`).
        Some((std::array::from_fn(|b| self.ends[b * 2 + 1]), t))
    }

    /// The runs of `part`'s quads facing every way.
    pub fn every(&self, part: Part, draw: impl FnMut(u32, u32)) {
        self.runs(|_| true, part, draw);
    }

    /// Calls `draw` for each run of `part`'s quads in the buckets `seen` keeps.
    fn runs(&self, seen: impl Fn(usize) -> bool, part: Part, mut draw: impl FnMut(u32, u32)) {
        if !self.grouped && (part == Part::All || !self.split) {
            let mut start = 0;
            let mut run = None;
            // Both material slots of a bucket agree on visibility. Concrete bucket
            // indices also let `visible_from` select an eye component without a lookup.
            let mut bucket = |i: usize| {
                let end = self.ends[2 * i + 1];
                if end == start && self.ends[2 * i] == start {
                    return;
                }
                match (seen(i), run) {
                    (true, None) => run = Some(start),
                    (false, Some(first)) => {
                        draw(first, start - first);
                        run = None;
                    }
                    _ => {}
                }
                start = end;
            };
            bucket(0); bucket(1); bucket(2); bucket(3); bucket(4); bucket(5); bucket(6);
            if let Some(first) = run {
                draw(first, start - first);
            }
            return;
        }
        let mut start = 0;
        let mut run: Option<u32> = None;
        for (n, &end) in self.ends.iter().enumerate() {
            if end == start {
                continue;
            }
            let (bucket, cutout) = slot(self.grouped, n);
            let wanted = match part {
                Part::All => true,
                _ if !self.split => true,
                Part::Opaque => !cutout,
                Part::Cutout => cutout,
            };
            match (wanted && seen(bucket), run) {
                (true, None) => run = Some(start),
                (false, Some(first)) => {
                    draw(first, start - first);
                    run = None;
                }
                _ => {}
            }
            start = end;
        }
        if let Some(first) = run {
            draw(first, start - first);
        }
    }
}

/// The quads `Sides::visible_from` draws: all of them, or those of one of
/// Metal's two solid passes (terrain.wgsl's `opaque_quad`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    Opaque,
    Cutout,
}


pub fn make(e: [u32;14], g: bool, s: bool, p: [f32;7]) -> Sides { Sides{ends:e, grouped:g, split:s, planes:p} }
fn part(p: u8) -> Part { match p { 0 => Part::All, 1 => Part::Opaque, 2 => Part::Cutout, _ => unreachable!() } }
pub fn trace(s: &Sides, mask: u8, p: u8, f: impl FnMut(u32,u32)) { s.runs(|b| mask & (1<<b) != 0, part(p), f); }
pub fn visible(s: &Sides, eye: [f32;3], low: f32, p:u8, f: impl FnMut(u32,u32)) { s.visible_from(eye,low,part(p),f); }
pub fn every(s: &Sides, p:u8, f: impl FnMut(u32,u32)) { s.every(part(p), f); }
}
mod c {
const BUCKETS: [Bucket; 7] = [
    Bucket::Side(0, true),
    Bucket::Side(2, true),
    Bucket::Other,
    Bucket::Side(1, true),
    Bucket::Side(2, false),
    Bucket::Side(0, false),
    Bucket::Side(1, false),
];
const OTHER: usize = 2;
/// How far, in blocks, the eye must be behind a bucket's planes before the
/// bucket is left out. The renderer computes both the eye and the section
/// origins in `f32`, with errors far below this.
const MARGIN: f32 = 1.0 / 16.0;

#[derive(Clone, Copy)]
enum Bucket {
    /// Quads in a plane across `axis` facing its positive (`true`) or
    /// negative direction.
    Side(usize, bool),
    Other,
}

fn slot(grouped: bool, n: usize) -> (usize, bool) {
    if grouped {
        (n % 7, n >= 7)
    } else {
        (n / 2, n % 2 == 1)
    }
}

/// Where each part of each bucket of a mesh's solid quads ends, and the
/// planes that tell whether a bucket can face the eye.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    /// The solid quads up to the end of each part of each bucket, in mesh
    /// order (`slot`).
    ends: [u32; 14],
    /// Whether all the opaque parts come first (`group_parts`).
    grouped: bool,
    /// Whether opaque and cutout quads are apart; else either part is every
    /// quad.
    split: bool,
    /// Per bucket facing a positive direction, its lowest plane; facing a
    /// negative one, its highest (unused for the other bucket).
    planes: [f32; 7],
}

impl Sides {
    /// `quads` solid quads in one bucket drawn from everywhere: for meshes
    /// that were not sorted.
    pub fn unsorted(quads: u32) -> Self {
        let mut ends = [0; 14];
        ends[OTHER * 2..].fill(quads);
        Self {
            ends,
            grouped: false,
            split: false,
            planes: [0.0; 7],
        }
    }

    /// A sort with these parts' `ends` and `planes`, for tests.
    #[cfg(test)]
    pub(crate) fn from_parts(
        ends: [u32; 14],
        grouped: bool,
        split: bool,
        planes: [f32; 7],
    ) -> Self {
        Self {
            ends,
            grouped,
            split,
            planes,
        }
    }

    /// The number of solid quads the buckets hold.
    pub fn quads(&self) -> u32 {
        self.ends[13]
    }

    /// Calls `draw(first, count)` for each run of quads an eye at `eye`
    /// (relative to the mesh's origin) can see the front of, nearest the
    /// start first. Empty buckets do not break a run.
    pub fn visible(&self, eye: [f32; 3], draw: impl FnMut(u32, u32)) {
        self.visible_from(eye, eye[1], Part::All, draw);
    }

    /// `visible` for every eye from `eye` straight down to the height `low`: the camera and
    /// its water mirror's eye below the plane, which differ only in y. Only the quads of
    /// `part`, but every quad of a mesh whose parts are not split.
    pub fn visible_from(&self, eye: [f32; 3], low: f32, part: Part, draw: impl FnMut(u32, u32)) {
        let seen = |i: usize| match BUCKETS[i] {
            Bucket::Side(axis, true) => eye[axis] > self.planes[i] - MARGIN,
            Bucket::Side(1, false) => low < self.planes[i] + MARGIN,
            Bucket::Side(axis, false) => eye[axis] < self.planes[i] + MARGIN,
            Bucket::Other => true,
        };
        self.runs(seen, part, draw);
    }

    /// For GPU culling's copy of `visible_from` with every part (`gfx::gpu_culling`),
    /// which then only compares: where each bucket of a mesh sorted for one pass ends,
    /// in `BUCKETS` order, and what `visible_from` compares the eye with for each. That
    /// is the lowest plane less `MARGIN` for a bucket facing a positive direction, the
    /// highest plus `MARGIN` for one facing a negative direction, and 0 for the other
    /// bucket, which it never compares. `None` for a mesh sorted for two passes
    /// (`group_parts`), whose buckets lie in two stretches each.
    pub fn thresholds(&self) -> Option<([u32; 7], [f32; 7])> {
        if self.grouped {
            return None;
        }
        let t: [f32; 7] = std::array::from_fn(|i| match BUCKETS[i] {
            Bucket::Side(_, true) => self.planes[i] - MARGIN,
            Bucket::Side(_, false) => self.planes[i] + MARGIN,
            Bucket::Other => 0.0,
        });
        // A bucket's cutout quads end it (`slot`).
        Some((std::array::from_fn(|b| self.ends[b * 2 + 1]), t))
    }

    /// The runs of `part`'s quads facing every way.
    pub fn every(&self, part: Part, draw: impl FnMut(u32, u32)) {
        self.runs(|_| true, part, draw);
    }

    /// Calls `draw` for each run of `part`'s quads in the buckets `seen` keeps.
    fn runs(&self, seen: impl Fn(usize) -> bool, part: Part, mut draw: impl FnMut(u32, u32)) {
        // Empty slots neither draw nor break a run. A nonempty rejected slot
        // closes a run, even if intervening slots were empty.
        let occupied = u32::from(self.ends[0] != 0)
            | self.ends.windows(2).enumerate().fold(0u32, |bits, (n, pair)| {
                bits | u32::from(pair[0] != pair[1]) << (n + 1)
            });
        if occupied == 0 {
            return;
        }
        if occupied.is_power_of_two() {
            let n = occupied.trailing_zeros() as usize;
            let (bucket, cutout) = slot(self.grouped, n);
            let wanted = match part {
                Part::All => true,
                _ if !self.split => true,
                Part::Opaque => !cutout,
                Part::Cutout => cutout,
            };
            if wanted && seen(bucket) {
                // All earlier and later slots are empty. The one nonempty
                // slot's count is the last endpoint.
                draw(0, self.ends[n]);
            }
            return;
        }
        // A slot can be selected or rejected without looking at its neighbours.
        // Evaluate each face once; the concrete indices preserve compile-time
        // direction/axis selection in the caller.
        let sides = u32::from(seen(0))
            | u32::from(seen(1)) << 1
            | u32::from(seen(2)) << 2
            | u32::from(seen(3)) << 3
            | u32::from(seen(4)) << 4
            | u32::from(seen(5)) << 5
            | u32::from(seen(6)) << 6;
        let (sides, opaque) = if self.grouped {
            (sides | sides << 7, 0x007f)
        } else {
            // Spread seven bits to the even slots, then duplicate each.
            let v = (sides | sides << 4) & 0x0f0f;
            let v = (v | v << 2) & 0x3333;
            let v = (v | v << 1) & 0x5555;
            (v | v << 1, 0x5555)
        };
        let selected = sides & match part {
            Part::All => u32::MAX,
            _ if !self.split => u32::MAX,
            Part::Opaque => opaque,
            Part::Cutout => !opaque,
        };
        let mut drawn = selected & occupied;
        let hidden = occupied & !selected;
        while drawn != 0 {
            let first = drawn.trailing_zeros();
            let stop = (hidden & (u32::MAX << first)).trailing_zeros().min(14);
            let start = if first == 0 { 0 } else { self.ends[first as usize - 1] };
            draw(start, self.ends[stop as usize - 1] - start);
            drawn &= u32::MAX << stop;
        }
    }
}

/// The quads `Sides::visible_from` draws: all of them, or those of one of
/// Metal's two solid passes (terrain.wgsl's `opaque_quad`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    All,
    Opaque,
    Cutout,
}


pub fn make(e: [u32;14], g: bool, s: bool, p: [f32;7]) -> Sides { Sides{ends:e, grouped:g, split:s, planes:p} }
fn part(p: u8) -> Part { match p { 0 => Part::All, 1 => Part::Opaque, 2 => Part::Cutout, _ => unreachable!() } }
pub fn trace(s: &Sides, mask: u8, p: u8, f: impl FnMut(u32,u32)) { s.runs(|b| mask & (1<<b) != 0, part(p), f); }
pub fn visible(s: &Sides, eye: [f32;3], low: f32, p:u8, f: impl FnMut(u32,u32)) { s.visible_from(eye,low,part(p),f); }
pub fn every(s: &Sides, p:u8, f: impl FnMut(u32,u32)) { s.every(part(p), f); }
}
// Harness only. No assets, full renderer dependencies, or GPU calls.
use std::hint::black_box;
type Ends = [u32; 14];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Trace { pairs: [(u32,u32);14], len: usize }
impl Trace { fn push(&mut self, start: u32, count: u32) { assert!(count>0);self.pairs[self.len]=(start,count);self.len+=1; } }
// Independent specification: select each nonempty material slot, coalescing consecutive *indices*.
fn spec(ends: Ends, grouped: bool, split: bool, mask:u8, part:u8) -> Trace {
    let mut out = Trace::default(); let mut start=0;
    for (n,end) in ends.into_iter().enumerate() {
        let (bucket,mat) = if grouped {(n%7, n/7+1)} else {(n/2,n%2+1)};
        if start!=end && mask&(1<<bucket)!=0 && (!split || part==0 || usize::from(part)==mat) {
            if out.len>0 && {let (s,c)=out.pairs[out.len-1];s+c==start} {out.pairs[out.len-1].1+=end-start;}
            else {out.push(start,end-start);}
        }
        start=end;
    } out
}
fn check(ends:Ends,g:bool,s:bool,mask:u8,p:u8) {
    let q = a::make(ends,g,s,[0.;7]);let r=b::make(ends,g,s,[0.;7]);let z=c::make(ends,g,s,[0.;7]);
    let want=spec(ends,g,s,mask,p);
    let(mut t,mut u,mut v)=(Trace::default(),Trace::default(),Trace::default());
    a::trace(&q,mask,p,|i,n|t.push(i,n));b::trace(&r,mask,p,|i,n|u.push(i,n));c::trace(&z,mask,p,|i,n|v.push(i,n));
    assert_eq!(want,t,"old g={g} s={s} m={mask} p={p} {ends:?}");
    assert_eq!(want,u,"inline g={g} s={s} m={mask} p={p} {ends:?}");
    assert_eq!(want,v,"bitset g={g} s={s} m={mask} p={p} {ends:?}");
}
fn rng(x:&mut u64) -> u32 {*x ^= *x<<13;*x^=*x>>7;*x ^= *x<<17;(*x>>16) as u32}
fn prefix(mut sizes: Ends) -> Ends {let mut total=0; for s in &mut sizes {total+=*s;*s=total;} sizes}
fn geometric_mask(eye:[f32;3],low:f32,planes:[f32;7])->u8 {let d=1./16.;
    let seen=[eye[0]>planes[0]-d,eye[2]>planes[1]-d,true,eye[1]>planes[3]-d,eye[2]<planes[4]+d,eye[0]<planes[5]+d,low<planes[6]+d];
    seen.into_iter().enumerate().fold(0,|m,(i,b)|m|((b as u8)<<i))
}
fn oracle()->(u64,u64){
  let mut seed=0x57312dd227u64;let mut count=0u64;
  // Every occupancy pattern, exhaustive view masks on target path; other modes sampled and randomized.
  for occupancy in 0u32..1<<14 {
    let ends=prefix(std::array::from_fn(|n| ((occupancy>>n)&1)*(1+n as u32)));
    for mask in 0..128 {check(ends,false,true,mask,0);count+=1;}
    for g in [false,true] {for s in [false,true] {for p in 0..3 {check(ends,g,s,rng(&mut seed) as u8,p);count+=1;}}}
  }
  // Empty set and all possible single large slot indices up to u32::MAX.
  for n in 0..14 {let ends=std::array::from_fn(|i|if i>=n {u32::MAX} else {0});
    for g in [false,true] {for s in [false,true] {for p in 0..3 {for mask in 0..128 {check(ends,g,s,mask,p);count+=1;}}}}}
  let edges=[0.,-0.,-1./16.,1./16.,f32::from_bits(0x3d7fffff),f32::from_bits(0x3d800001),f32::NAN,f32::INFINITY,f32::NEG_INFINITY,1e8,-1e8];
  let mut geometric=0;
  for _ in 0..4096 {
    let ends = prefix(std::array::from_fn(|_|rng(&mut seed)%4));
    let mut coord=||edges[rng(&mut seed) as usize%edges.len()];
    let eye=std::array::from_fn(|_|coord()); let low=coord();let planes=std::array::from_fn(|i| if i%2==0 {coord()} else {0.});
    let mask=geometric_mask(eye,low,planes);
    for g in [false,true] {for s in [false,true] {let a=a::make(ends,g,s,planes);let b=b::make(ends,g,s,planes);let c=c::make(ends,g,s,planes);
      for p in 0..3 {for all in [false,true] {
        let expected=spec(ends,g,s,if all {127} else {mask},p);let(mut t,mut u,mut v)=(Trace::default(),Trace::default(),Trace::default());
        if all {a::every(&a,p,|i,n| t.push(i,n));b::every(&b,p,|i,n| u.push(i,n));c::every(&c,p,|i,n| v.push(i,n));}
        else {a::visible(&a,eye,low,p,|i,n|t.push(i,n));b::visible(&b,eye,low,p,|i,n|u.push(i,n));c::visible(&c,eye,low,p,|i,n|v.push(i,n));}
        assert_eq!(expected,t);assert_eq!(expected,u);assert_eq!(expected,v);geometric+=1;
      }} }}
  }
  (count,geometric)
}

#[repr(C)] struct Timespec {sec:i64,ns:i64}
unsafe extern "C" {fn clock_gettime(clock:i32,t:*mut Timespec)->i32;}
fn now()->u64 {let mut t=Timespec{sec:0,ns:0};assert_eq!(unsafe{clock_gettime(3,&mut t)},0);assert!(t.sec>=0&&(0..1_000_000_000).contains(&t.ns)); (t.sec as u64).checked_mul(1_000_000_000).and_then(|s|s.checked_add(t.ns as u64)).expect("thread clock range")}
struct Sample<S>{mesh:S, eye:[f32;3], low:f32, p:u8, every:bool}
// All percentages are invented stress profiles, not measured telemetry.
// Kinds: dense, opaque-only, sparse, unsorted, empty, ungrouped part,
// grouped all, grouped part. Every-mode queries still use the chosen kind.
struct Profile { name: &'static str, weights: [usize;8], every:usize, coherent:bool }
const PROFILES:[Profile;7]=[
    Profile{name:"single_pass_only",weights:[50,35,15,0,0,0,0,0],every:0,coherent:false},
    Profile{name:"mostly_single_pass",weights:[35,30,10,5,5,5,5,5],every:10,coherent:false},
    Profile{name:"mixed_uniform",weights:[13,13,13,13,12,12,12,12],every:15,coherent:false},
    Profile{name:"grouped_material_heavy",weights:[5,5,5,5,5,15,20,40],every:10,coherent:false},
    Profile{name:"sparse_empty_heavy",weights:[5,5,30,20,30,5,2,3],every:25,coherent:false},
    Profile{name:"coherent_mixed",weights:[20,20,15,10,5,10,10,10],every:20,coherent:true},
    Profile{name:"every_heavy",weights:[20,15,10,10,5,10,15,15],every:90,coherent:false},
];
const RECORDS:usize=2000;
type Fixtures=(Vec<Sample<a::Sides>>,Vec<Sample<b::Sides>>,Vec<Sample<c::Sides>>,u64,u64);
fn fixture(p:&Profile)->Fixtures {
    assert_eq!(p.weights.iter().sum::<usize>(),100);
    let mut classes=Vec::with_capacity(RECORDS);
    for (kind,&w) in p.weights.iter().enumerate(){classes.extend(std::iter::repeat_n(kind,w*RECORDS/100));}
    assert_eq!(classes.len(),RECORDS);
    let mut seed=0xfacebedad06u64;
    // Random order changes data and branch patterns; coherent keeps batch mode runs.
    if !p.coherent { for i in (1..classes.len()).rev(){let j=rng(&mut seed) as usize%(i+1);classes.swap(i,j);} }
    let mut every_mode:Vec<bool>=(0..RECORDS).map(|i|i<p.every*RECORDS/100).collect();
    if p.coherent {every_mode.rotate_left(RECORDS/3);} else {
        for i in (1..every_mode.len()).rev(){let j=rng(&mut seed) as usize%(i+1);every_mode.swap(i,j);}
    }
    let(mut aa,mut bb,mut cc)=(Vec::with_capacity(RECORDS),Vec::with_capacity(RECORDS),Vec::with_capacity(RECORDS));
    let (mut digest,mut calls)=(0u64,0u64);
    for (j,kind) in classes.into_iter().enumerate(){
        let sizes=std::array::from_fn(|i|{let n=rng(&mut seed)%16+1;match kind {
            4=>0, 2 if (i+j)%5!=0=>0, 1 if i%2==1=>0, 3 if i!=4=>0,_=>n}});
        let ends=prefix(sizes);
        let grouped=kind>=6;let split=kind!=3;
        let part=match kind {3|5|7=>1+(j%2)as u8,_=>0};
        let planes=std::array::from_fn(|_|(rng(&mut seed)%17)as f32);
        let mut v=||((rng(&mut seed)%121)as i32-48) as f32/2.;
        let eye=if p.coherent {let k=(j/64)as f32;[-24.+k,31.-k*0.25,45.-k*1.5]}else{[v(),v(),v()]};
        let low=if p.coherent {eye[1]-8.}else{eye[1]-v().abs()};
        let every=every_mode[j];
        let mesh_a=a::make(ends,grouped,split,planes);
        let mesh_b=b::make(ends,grouped,split,planes);
        let mesh_c=c::make(ends,grouped,split,planes);
        let want=spec(ends,grouped,split,if every{127}else{geometric_mask(eye,low,planes)},part);
        let(mut t,mut u,mut z)=(Trace::default(),Trace::default(),Trace::default());
        if every{
            a::every(&mesh_a,part,|i,n|t.push(i,n));b::every(&mesh_b,part,|i,n|u.push(i,n));c::every(&mesh_c,part,|i,n|z.push(i,n));
        }else{
            a::visible(&mesh_a,eye,low,part,|i,n|t.push(i,n));b::visible(&mesh_b,eye,low,part,|i,n|u.push(i,n));c::visible(&mesh_c,eye,low,part,|i,n|z.push(i,n));
        }
        for x in [t,u,z]{assert_eq!(want,x);}
        for &(i,n) in &want.pairs[..want.len]{digest=digest.wrapping_mul(0x100000001b3)^((i as u64)<<32|n as u64);calls+=1;}
        aa.push(Sample{mesh:mesh_a,eye,low,p:part,every});
        bb.push(Sample{mesh:mesh_b,eye,low,p:part,every});
        cc.push(Sample{mesh:mesh_c,eye,low,p:part,every});
    }(aa,bb,cc,digest,calls)
}
macro_rules! timed {($name:ident,$module:ident)=>{
    #[inline(never)] fn $name(x:&[Sample<$module::Sides>], cycles:usize)->(u64,u64){
        let start=now();let mut sum=0u64;
        for _ in 0..cycles {for v in black_box(x) {
            let draw=|i,n|{sum=sum.wrapping_mul(0x100000001b3)^((i as u64)<<32|n as u64);};
            if v.every {$module::every(&v.mesh,v.p,draw);}else{$module::visible(&v.mesh,v.eye,v.low,v.p,draw);}
        }}black_box(sum);(now().checked_sub(start).filter(|&n|n>0).expect("thread clock duration"),sum)
    }
}}
timed!(time_a,a);timed!(time_b,b);timed!(time_c,c);
fn bench(cycles:usize,triples:usize)->String {
    assert!(cycles>0&&triples>0&&triples%6==0);
    use std::fmt::Write; let mut csv=String::new();
    let orders=[[0,1,2],[0,2,1],[1,0,2],[1,2,0],[2,0,1],[2,1,0]];
    csv.push_str("case,round,order,queries,a_thread_ns,b_thread_ns,c_thread_ns,trace_checksum,callbacks_per_cycle,fixture_checksum\n");
    // Each order appears once in each six-round block; the order itself is shuffled.
    for p in PROFILES {
        let (a,b,c,fixture_checksum,calls)=fixture(&p);
        assert_eq!(time_a(&a,1).1,fixture_checksum);assert_eq!(time_b(&b,1).1,fixture_checksum);assert_eq!(time_c(&c,1).1,fixture_checksum);
        let mut seed=0x5135732012u64;
        let mut schedule=orders;
        for round in 0..triples {
            if round%6==0 {for i in (1..6).rev(){let j=(rng(&mut seed) as usize)%(i+1);schedule.swap(i,j);}}
            let ord=schedule[round%6];
            let mut result=[(0,0);3];
            for i in ord {
                result[i]=match i{0=>time_a(&a,cycles),1=>time_b(&b,cycles),_=>time_c(&c,cycles)};
            }
            assert_eq!(result[0].1,result[1].1);assert_eq!(result[0].1,result[2].1);
            let name:String=ord.into_iter().map(|i|b"ABC"[i] as char).collect();
            assert!(result.iter().all(|&(ns,_)| ns>0));
            writeln!(csv,"{},{round},{name},{},{},{},{},{:016x},{calls},{fixture_checksum:016x}",p.name,RECORDS*cycles,result[0].0,result[1].0,result[2].0,result[0].1).unwrap();
        }
    }
    csv
}

pub fn report(profile:&str)->String {
    let (cycles,rounds)=match profile {"quick"=>(16,6),"full"=>(256,24),_=>unreachable!()};
    let started=std::time::Instant::now();
    let (mask,view)=oracle();
    let csv=bench(cycles,rounds);
    assert!(csv.bytes().all(|c| c.is_ascii_alphanumeric() || b"_,\n".contains(&c)));
    let (mixed,elapsed)=(PROFILES.len()*RECORDS, started.elapsed().as_millis());
    let escaped=csv.replace('\n',"\\n");
    format!("{{\"schema_version\":1,\"status\":\"ok\",\"kind\":\"standalone_sides_cpu\",\"target_arch\":\"{}\",\"target_os\":\"{}\",\"profile\":\"{profile}\",\"clock\":\"thread_cpu_ns\",\"upstream\":\"97dd36553a67cbd7af3038603464f7725b9efaa0\",\"harness_sha256\":\"c2b9cd15ad27ff8f969a50ddf0ed942f1a9edeaecebd28deeee01f1e8c6f20cf\",\"elapsed_wall_ms\":{elapsed},\"oracle\":{{\"mask_triples\":{mask},\"view_and_every_triples\":{view},\"mixed_fixture_triples\":{mixed}}},\"csv\":\"{escaped}\"}}",std::env::consts::ARCH,std::env::consts::OS)
}
