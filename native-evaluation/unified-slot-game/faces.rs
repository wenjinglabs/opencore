// SPDX-License-Identifier: Apache-2.0
// Generated from immutable world.rs at 5500eef3f7d2c639d5ecf10d1899c0ead33d00a6 by generate.py.
const PALETTE:[[f32;3];7]=[
    [0.0,0.0,0.0],[0.35,0.65,0.28],[0.48,0.29,0.16],[0.48,0.51,0.54],
    [0.84,0.76,0.49],[0.53,0.34,0.18],[0.19,0.48,0.25],
];
struct Face{normal:[i32;3],corners:[[f32;3];4],brightness:f32}
const FACES:[Face;6]=[
    Face{normal:[1,0,0],corners:[[1.,0.,0.],[1.,1.,0.],[1.,1.,1.],[1.,0.,1.]],brightness:0.79},
    Face{normal:[-1,0,0],corners:[[0.,0.,1.],[0.,1.,1.],[0.,1.,0.],[0.,0.,0.]],brightness:0.66},
    Face{normal:[0,1,0],corners:[[0.,1.,1.],[1.,1.,1.],[1.,1.,0.],[0.,1.,0.]],brightness:1.0},
    Face{normal:[0,-1,0],corners:[[0.,0.,0.],[1.,0.,0.],[1.,0.,1.],[0.,0.,1.]],brightness:0.53},
    Face{normal:[0,0,1],corners:[[1.,0.,1.],[1.,1.,1.],[0.,1.,1.],[0.,0.,1.]],brightness:0.72},
    Face{normal:[0,0,-1],corners:[[0.,0.,0.],[0.,1.,0.],[1.,1.,0.],[1.,0.,0.]],brightness:0.86},
];
