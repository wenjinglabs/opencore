// Original logical WGPU substitute for a pinned-source allocator probe, NOT a renderer.
#![allow(dead_code)]
extern crate self as bytemuck;
extern crate self as log;
extern crate self as pollster;
extern crate self as wgpu;
use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
    ops::{BitOr, RangeTo},
};

#[derive(Clone, Copy)]
pub struct BufferUsages(u16);
impl BufferUsages {
    pub const VERTEX: Self = Self(1);
    pub const INDEX: Self = Self(2);
    pub const STORAGE: Self = Self(4);
    pub const BLAS_INPUT: Self = Self(8);
    pub const COPY_SRC: Self = Self(16);
    pub const COPY_DST: Self = Self(32);
    pub const MAP_WRITE: Self = Self(64);
    fn contains(self, x: Self) -> bool {
        self.0 & x.0 == x.0
    }
}
impl BitOr for BufferUsages {
    type Output = Self;
    fn bitor(self, b: Self) -> Self {
        Self(self.0 | b.0)
    }
}
pub struct Features(bool);
impl Features {
    pub const MAPPABLE_PRIMARY_BUFFERS: Self = Self(true);
    fn contains(&self, x: Self) -> bool {
        !x.0 || self.0
    }
}
pub struct Limits {
    max_buffer_size: u64,
    max_storage_buffer_binding_size: u64,
}
pub enum ErrorFilter {
    OutOfMemory,
}
pub struct BufferDescriptor<'a> {
    label: Option<&'a str>,
    size: u64,
    usage: BufferUsages,
    mapped_at_creation: bool,
}
pub struct Device {
    denied: RefCell<BTreeSet<(bool, u64)>>, // (sidecar,size); reject both host and device
    spill_only: Cell<bool>,
    can_spill: Cell<bool>,
    scopes: RefCell<Vec<bool>>,
    made: Cell<u64>,
    calls: Cell<u64>,
    failures: Cell<u64>,
    source_made: Cell<u64>,
    limit: Cell<u64>,
}
impl Default for Device {
    fn default() -> Self {
        Self {
            denied: Default::default(),
            spill_only: Cell::new(false),
            can_spill: Cell::new(true),
            scopes: Default::default(),
            made: Cell::new(0),
            calls: Cell::new(0),
            failures: Cell::new(0),
            source_made: Cell::new(0),
            limit: Cell::new(256 << 20),
        }
    }
}
impl Device {
    fn limits(&self) -> Limits {
        Limits {
            max_buffer_size: self.limit.get(),
            max_storage_buffer_binding_size: self.limit.get(),
        }
    }
    fn features(&self) -> Features {
        Features(self.can_spill.get())
    }
    fn push_error_scope(&self, _: ErrorFilter) -> Scope<'_> {
        self.scopes.borrow_mut().push(false);
        Scope(self)
    }
    fn create_buffer(&self, b: &BufferDescriptor<'_>) -> Buffer {
        let source = b.label == Some("Terrain quad sources");
        let bad = b.size > self.limit.get()
            || self.denied.borrow().contains(&(source, b.size))
            || (self.spill_only.get() && !b.usage.contains(BufferUsages::MAP_WRITE));
        self.calls.set(self.calls.get() + 1);
        if bad {
            *self.scopes.borrow_mut().last_mut().unwrap() = true;
            self.failures.set(self.failures.get() + 1);
        } else if source {
            self.source_made.set(self.source_made.get() + b.size)
        } else {
            self.made.set(self.made.get() + b.size)
        }
        Buffer {
            size: b.size,
            source,
            words: RefCell::new(BTreeMap::new()),
        }
    }
}
pub struct Scope<'a>(&'a Device);
impl Scope<'_> {
    fn pop(self) -> Option<()> {
        self.0.scopes.borrow_mut().pop().unwrap().then_some(())
    }
}
pub fn block_on<T>(v: T) -> T {
    v
}
pub struct Buffer {
    size: u64,
    source: bool,
    words: RefCell<BTreeMap<u64, u32>>,
}
impl Buffer {
    fn size(&self) -> u64 {
        self.size
    }
    fn slice(&self, r: RangeTo<u64>) -> BufferSlice<'_> {
        assert!(r.end <= self.size);
        BufferSlice(PhantomData)
    }
    fn put(&self, byte: u64, val: u32) {
        assert!(byte % 4 == 0 && byte + 4 <= self.size);
        self.words.borrow_mut().insert(byte, val);
    }
    fn read(&self, byte: u64) -> u32 {
        assert!(byte % 4 == 0 && byte + 4 <= self.size);
        *self.words.borrow().get(&byte).unwrap_or(&0)
    }
}
pub struct BufferSlice<'a>(PhantomData<&'a Buffer>);
#[derive(Default)]
pub struct CommandEncoder {
    geom_copy: u64,
    side_copy: u64,
    copy_ops: u64,
}
impl CommandEncoder {
    fn copy_buffer_to_buffer(&mut self, src: &Buffer, so: u64, dst: &Buffer, to: u64, n: u64) {
        assert!(so + n <= src.size && to + n <= dst.size);
        assert!(std::ptr::eq(src, dst) == false && src.source == dst.source);
        let mut out = dst.words.borrow_mut();
        out.retain(|&k, _| !(to..to + n).contains(&k));
        for (&k, &v) in src.words.borrow().range(so..so + n) {
            out.insert(k - so + to, v);
        }
        if src.source {
            self.side_copy += n
        } else {
            self.geom_copy += n
        };
        self.copy_ops += 1;
    }
    fn clear_buffer(&mut self, b: &Buffer, at: u64, n: Option<u64>) {
        let end = n.map_or(b.size, |n| at + n);
        assert!(end <= b.size);
        b.words.borrow_mut().retain(|&k, _| !(at..end).contains(&k));
    }
}
#[macro_export]
macro_rules! warn {
    ($($t:tt)*) => {
        ()
    };
}
pub fn cast_slice<T>(_: &[T]) -> &[u8] {
    panic!("unexercised upload path")
}
mod spans {
    pub fn time<T>(_: &str, f: impl FnOnce() -> T) -> T {
        f()
    }
}
mod surface_setup {
    pub mod ray_query {
        pub fn blas_input(_: &crate::Device) -> crate::BufferUsages {
            crate::BufferUsages::BLAS_INPUT
        }
    }
}
mod mesher {
    pub struct TerrainSource;
}
mod upload {
    pub struct Uploads;
    impl Uploads {
        pub fn buffer(
            &mut self,
            _: &mut crate::CommandEncoder,
            _: &crate::Buffer,
            _: u64,
            _: &[u8],
        ) {
            panic!("unexercised upload path")
        }
    }
}

#[path = "arena_with_tests.rs"]
mod arena;
fn main() {
    arena::probe_main();
}
