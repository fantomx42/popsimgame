use sim_core::{Simulation, MIN_STRUCTURE_SPACING};
use std::time::Instant;

fn main() {
    let mut sim = Simulation::new(42);
    let total_hours = 24 * 365; // 1 full simulated year (8,760 hours)

    let start = Instant::now();
    for _ in 0..total_hours {
        sim.step_hour();
    }
    let elapsed = start.elapsed();

    // Verify minimum structure spacing invariant
    for i in 0..sim.grid.structures.len() {
        for j in (i + 1)..sim.grid.structures.len() {
            let a = &sim.grid.structures[i];
            let b = &sim.grid.structures[j];
            let overlapping = (a.r - b.r).abs() < MIN_STRUCTURE_SPACING
                && (a.c - b.c).abs() < MIN_STRUCTURE_SPACING;
            assert!(
                !overlapping,
                "Spacing violation between structure {} and {}",
                a.id, b.id
            );
        }
    }

    println!(
        "Simulated {} days ({} hours) across 201,600 cells in {:.2?} ({:.0} ticks/sec)",
        sim.day,
        total_hours,
        elapsed,
        total_hours as f64 / elapsed.as_secs_f64()
    );
    println!(
        "Era: {} ({}) | Pop: {} (Births: {}, Marriages: {}, Quarrels: {})",
        sim.culture.current_era.name(),
        sim.culture.current_era.bp(),
        sim.humans.len(),
        sim.humans.births,
        sim.culture.marriages,
        sim.culture.quarrels
    );
    println!(
        "Structures: {} | Footpaths: {} | Tracks: {} | Stone Roads: {}",
        sim.grid.structures.len(),
        sim.grid.footpath_count,
        sim.grid.track_count,
        sim.grid.stone_road_count
    );
}