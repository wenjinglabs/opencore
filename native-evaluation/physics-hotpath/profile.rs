// SPDX-License-Identifier: Apache-2.0
#[path="../voxel-opt/native/world.rs"]mod world;
mod profile_game;
mod routes;
use world::World;
use profile_game::{Game,take_counts};
fn main(){
    println!("case,steps,collides,wall_bound_exit,collision_cell_probes,solid_hit_collision,ray_calls,ray_cells,ray_hits,nonzero_axis_moves,bisection_moves,bisection_probes,jumps,accepted_edits");
    for case in routes::CASES{
        let fixture=routes::fixture(case);let mut g=Game::new(1);g.replace_world(World::load(&fixture.save).unwrap());
        if let Some((p,yaw,pitch))=fixture.pose{g.position=p;g.yaw=yaw;g.pitch=pitch;}
        take_counts();
        let before=g.world.revision();
        for c in routes::route(case,100_000){g.step(c.dt,c.s,c.f,c.x,c.y,c.action)}
        let c=take_counts();let edit=g.world.revision().wrapping_sub(before);
        print!("{case},100000");for n in c{print!(",{n}")}println!(",{edit}");
    }
}
