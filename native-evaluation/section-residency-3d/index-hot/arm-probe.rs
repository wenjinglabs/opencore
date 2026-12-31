// SPDX-License-Identifier: Apache-2.0
#[unsafe(no_mangle)]
pub fn hot_index_old(w:&Window,k:Key)->u64{w.get_inline_baseline(k).map_or(0,|e|e.generation^u64::from(e.payload_tag))}
#[unsafe(no_mangle)]
pub fn hot_index_new(w:&HotLookup<'_>,k:Key)->u64{w.get(k).map_or(0,|e|e.generation^u64::from(e.payload_tag))}
