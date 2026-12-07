use sim_core::{WorldGrid, COLS, ROWS};

fn main() {
    for seed in [42u64, 7, 1337] {
        let g = WorldGrid::generate(seed, 5);
        let mut water = 0usize;
        let mut high = 0usize;
        let mut mid = 0usize;
        let mut reed = 0usize;
        let mut timber = 0usize;
        let mut clay = 0usize;
        let mut stone = 0usize;
        let mut fertile_hi = 0usize;
        for i in 0..(COLS * ROWS) {
            let el = g.elevation[i];
            if el < 0.22 {
                water += 1;
            }
            if el > 0.56 {
                high += 1;
            } else if el > 0.36 {
                mid += 1;
            }
            if g.reed[i] > 0.3 {
                reed += 1;
            }
            if g.timber[i] > 0.3 {
                timber += 1;
            }
            if g.clay[i] > 0.3 {
                clay += 1;
            }
            if g.stone[i] > 0.3 {
                stone += 1;
            }
            if g.fertility[i] > 0.75 {
                fertile_hi += 1;
            }
        }
        let n = (COLS * ROWS) as f32;
        println!(
            "seed {}: water {:.1}% | high {:.1}% | mid {:.1}% | reed {:.1}% | timber {:.1}% | clay {:.1}% | stone {:.1}% | fertile>0.75 {:.1}%",
            seed,
            water as f32 / n * 100.0, high as f32 / n * 100.0, mid as f32 / n * 100.0, reed as f32 / n * 100.0,
            timber as f32 / n * 100.0, clay as f32 / n * 100.0, stone as f32 / n * 100.0, fertile_hi as f32 / n * 100.0
        );
    }

    let g = WorldGrid::generate(42, 5);
    let rgba = g.bake_topography_rgba();
    let w = COLS * 2;
    let h = ROWS * 2;
    let mut out = std::fs::File::create("/root/.hermes/cache/scratch/terrain_preview.ppm").unwrap();
    use std::io::Write;
    write!(out, "P6\n{} {}\n255\n", w, h).unwrap();
    for py in 0..h {
        for px in 0..w {
            let i = (py * w + px) * 4;
            out.write_all(&rgba[i..i + 3]).unwrap();
        }
    }
    println!("wrote /root/.hermes/cache/scratch/terrain_preview.ppm");
}
