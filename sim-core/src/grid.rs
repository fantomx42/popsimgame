use rayon::prelude::*;

pub const ROWS: usize = 360;
pub const COLS: usize = 560;
pub const TOTAL_CELLS: usize = ROWS * COLS; // 201,600 macro-cells (12,902,400 1m micro-cells)
pub const MAX_STRUCTURES_PER_CAMP: usize = 10;
pub const MIN_STRUCTURE_SPACING: i32 = 4; // 4 macro-cells (32m) minimum clearance

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RoadLevel {
    None = 0,
    Footpath = 1,
    Track = 2,
    StoneRoad = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum StructureKind {
    Hearth = 0,
    Shelter = 1,
    Cistern = 2,
    MilletPlot = 3,
    StandingStone = 4,
    Kiln = 5,
}

impl StructureKind {
    pub const ALL: [StructureKind; 6] = [
        Self::Hearth,
        Self::Shelter,
        Self::Cistern,
        Self::MilletPlot,
        Self::StandingStone,
        Self::Kiln,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Hearth => "Cob & Hearth Pit",
            Self::Shelter => "Wattle & Daub Shelter",
            Self::Cistern => "Lined Water Cistern",
            Self::MilletPlot => "Terraced Millet Plot",
            Self::StandingStone => "Ancestral Standing Stone",
            Self::Kiln => "Updraft Pottery & Ore Kiln",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Structure {
    pub id: u32,
    pub kind: StructureKind,
    pub r: i32,
    pub c: i32,
    pub camp_id: usize,
    pub builder_name: String,
}

/// A physical remnant of a collapsed camp's structure. Ruins occupy their cell
/// (blocking new construction) and decay over time; once fully decayed the cell
/// is free again.
#[derive(Clone, Debug)]
pub struct Ruin {
    pub id: u32,
    pub kind: StructureKind,
    pub r: i32,
    pub c: i32,
    pub camp_id: usize,
    pub collapsed_day: u32,
    pub collapsed_hour: u32,
    /// 1.0 at collapse → 0.0 when fully decayed (removed).
    pub integrity: f32,
}

/// Ruins fade over ~2 years (2 * 365 * 24 hours); after that they are removed.
pub const RUIN_DECAY_HOURS: u32 = 2 * 365 * 24;

#[derive(Clone, Copy, Debug, Default)]
pub struct ResourceTotals {
    pub timber: u64,
    pub reed: u64,
    pub clay: u64,
    pub stone: u64,
    pub water: u64,
}

/// Deterministic SplitMix64 PRNG (zero external crate overhead, reproducible seeds).
#[derive(Clone, Debug)]
pub struct FastRng(u64);

impl FastRng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_add(0x9E37_79B9_7F4A_7C15))
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    #[inline]
    pub fn f32(&mut self) -> f32 {
        ((self.next_u64() >> 40) as f32) * (1.0 / 16_777_216.0)
    }

    #[inline]
    pub fn range_i32(&mut self, lo: i32, hi_exclusive: i32) -> i32 {
        if hi_exclusive <= lo {
            return lo;
        }
        let span = (hi_exclusive - lo) as u64;
        lo + (self.next_u64() % span) as i32
    }

    #[inline]
    pub fn range_usize(&mut self, lo: usize, hi_exclusive: usize) -> usize {
        if hi_exclusive <= lo {
            return lo;
        }
        lo + (self.next_u64() as usize % (hi_exclusive - lo))
    }
}

pub struct WorldGrid {
    // Topography & Atmosphere (SoA)
    pub elevation: Vec<f32>,
    pub slope_deg: Vec<f32>,
    pub moisture: Vec<f32>,
    pub fertility: Vec<f32>,
    pub temp_field: Vec<f32>,
    pub effective_temp: Vec<f32>,
    pub precip_field: Vec<f32>,

    // 5 Geological & Botanical Resource Fields
    pub timber: Vec<f32>,
    pub reed: Vec<f32>,
    pub clay: Vec<f32>,
    pub stone: Vec<f32>,
    pub freshwater: Vec<f32>,

    // 8x8 Sub-Cell Bitmask Wear & Road Tiers
    pub traffic: Vec<u16>,
    pub road_level: Vec<RoadLevel>,
    pub footpath_mask64: Vec<u64>,
    pub road_paving_mask64: Vec<u64>,
    pub dirty_road_cells: Vec<u32>,

    pub footpath_count: usize,
    pub track_count: usize,
    pub stone_road_count: usize,

    // Structures & O(1) Spatial Occupancy
    pub structures: Vec<Structure>,
    pub structure_grid: Vec<i32>,
    pub camp_structure_counts: Vec<usize>,

    // Ruins left by collapsed camps (physical remnants)
    pub ruins: Vec<Ruin>,
    pub ruin_grid: Vec<i32>, // cell → ruin index, or -1

    pub wind_u: f32,
    pub wind_v: f32,
    pub mean_slope: f32,
}

impl WorldGrid {
    pub fn generate(seed: u64, camp_capacity: usize) -> Self {
        let mut rng = FastRng::new(seed);
        let river_phase = rng.f32() * std::f32::consts::TAU;

        let mut grid = Self {
            elevation: vec![0.0; TOTAL_CELLS],
            slope_deg: vec![0.0; TOTAL_CELLS],
            moisture: vec![0.0; TOTAL_CELLS],
            fertility: vec![0.0; TOTAL_CELLS],
            temp_field: vec![18.0; TOTAL_CELLS],
            effective_temp: vec![16.5; TOTAL_CELLS],
            precip_field: vec![0.0; TOTAL_CELLS],
            timber: vec![0.0; TOTAL_CELLS],
            reed: vec![0.0; TOTAL_CELLS],
            clay: vec![0.0; TOTAL_CELLS],
            stone: vec![0.0; TOTAL_CELLS],
            freshwater: vec![0.0; TOTAL_CELLS],
            traffic: vec![0; TOTAL_CELLS],
            road_level: vec![RoadLevel::None; TOTAL_CELLS],
            footpath_mask64: vec![0; TOTAL_CELLS],
            road_paving_mask64: vec![0; TOTAL_CELLS],
            dirty_road_cells: Vec::with_capacity(2048),
            footpath_count: 0,
            track_count: 0,
            stone_road_count: 0,
            structures: Vec::with_capacity(camp_capacity * MAX_STRUCTURES_PER_CAMP),
            structure_grid: vec![-1; TOTAL_CELLS],
            camp_structure_counts: vec![0; camp_capacity],
            ruins: Vec::with_capacity(camp_capacity * MAX_STRUCTURES_PER_CAMP),
            ruin_grid: vec![-1; TOTAL_CELLS],
            wind_u: 1.4,
            wind_v: 0.6,
            mean_slope: 0.0,
        };

        // --- River path: main channel + one branch, meandering downstream ---
        let mut river_center = COLS as f32 * 0.5 + (rng.f32() - 0.5) * 80.0;
        let mut river_centers = vec![0.0f32; ROWS];
        let mut river_half = vec![0.0f32; ROWS];
        for r in 0..ROWS {
            let step = (Self::value_noise(r as f32 * 0.045 + river_phase * 7.3, 3.7) - 0.5) * 16.0;
            river_center = (river_center + step).clamp(COLS as f32 * 0.16, COLS as f32 * 0.84);
            river_centers[r] = river_center;
            river_half[r] = 4.5 + (r as f32 / ROWS as f32) * 6.5;
        }
        let branch_start = (ROWS as f32 * (0.35 + rng.f32() * 0.25)) as i32;
        let branch_side = if rng.f32() < 0.5 { -1.0 } else { 1.0 };
        let mut branch_center = river_centers[branch_start as usize];
        let mut branch_cells: Vec<(usize, f32, f32)> = Vec::new();
        for r in branch_start..ROWS as i32 {
            let drift = branch_side * (1.1 + Self::value_noise(r as f32 * 0.07, 4.4) * 2.4);
            let meander = (Self::value_noise(r as f32 * 0.05 + river_phase * 3.1, 9.1) - 0.5) * 5.0;
            branch_center =
                (branch_center + drift + meander).clamp(COLS as f32 * 0.05, COLS as f32 * 0.95);
            branch_cells.push((
                r as usize,
                branch_center,
                2.6 + (r - branch_start) as f32 * 0.022,
            ));
        }

        // Rasterize river + branch, then a multi-source BFS distance-to-river field
        let mut river_cells = vec![false; TOTAL_CELLS];
        for r in 0..ROWS {
            let (center, half) = (river_centers[r], river_half[r]);
            let c0 = (center - half).max(0.0) as i32;
            let c1 = (center + half).min(COLS as f32 - 1.0) as i32;
            for c in c0..c1 {
                river_cells[r * COLS + c as usize] = true;
            }
        }
        for &(r, center, half) in &branch_cells {
            let c0 = (center - half).max(0.0) as i32;
            let c1 = (center + half).min(COLS as f32 - 1.0) as i32;
            for c in c0..c1 {
                river_cells[r * COLS + c as usize] = true;
            }
        }
        let mut river_dist = vec![i32::MAX; TOTAL_CELLS];
        let mut bfs_queue = std::collections::VecDeque::new();
        for (i, &is_river) in river_cells.iter().enumerate() {
            if is_river {
                river_dist[i] = 0;
                bfs_queue.push_back(i);
            }
        }
        while let Some(i) = bfs_queue.pop_front() {
            let r = (i / COLS) as i32;
            let c = (i % COLS) as i32;
            let d = river_dist[i] + 1;
            for (dr, dc) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (nr, nc) = (r + dr, c + dc);
                if nr < 0 || nr >= ROWS as i32 || nc < 0 || nc >= COLS as i32 {
                    continue;
                }
                let ni = nr as usize * COLS + nc as usize;
                if river_dist[ni] > d {
                    river_dist[ni] = d;
                    bfs_queue.push_back(ni);
                }
            }
        }

        for (r, &river_half_w) in river_half.iter().enumerate() {
            let ny = (r as f32 / ROWS as f32) * 2.0 - 1.0;

            for c in 0..COLS {
                let idx = r * COLS + c;
                let nx = (c as f32 / COLS as f32) * 2.0 - 1.0;
                let edge_dist = (nx * 0.92).hypot(ny * 0.95);

                // Large-scale continent + ridged-noise highlands (masked by continent height)
                let continent = Self::fbm(c as f32 * 0.0045 + 11.3, r as f32 * 0.0045 + 5.2);
                let ridged = Self::ridged_fbm(c as f32 * 0.0062 + 2.7, r as f32 * 0.0062 + 8.9);
                let highland = ((continent - 0.45) / 0.30).clamp(0.0, 1.0);

                let mut el = Self::fbm(c as f32 * 0.014 + 3.1, r as f32 * 0.014 + 7.4) * 0.90
                    + continent * 0.18
                    + ridged * 0.10 * highland
                    - edge_dist * 0.28
                    + 0.12;

                let dist_river = river_dist[idx] as f32;
                let valley_width = river_half_w + 9.0;
                let carve = (1.0 - dist_river / valley_width).max(0.0);
                el -= carve * 0.55;
                el = el.clamp(0.02, 0.98);
                grid.elevation[idx] = el;

                let is_water = el < 0.22;
                let near_water = dist_river < 24.0 || el < 0.30;
                let alluvium = (1.0 - dist_river / 10.0).clamp(0.0, 1.0);
                let moist = if is_water {
                    1.0
                } else {
                    (0.32
                        + if near_water { 0.36 } else { 0.0 }
                        + Self::fbm(c as f32 * 0.02, r as f32 * 0.02) * 0.35
                        + alluvium * 0.18)
                        .clamp(0.08, 1.0)
                };
                grid.moisture[idx] = moist;
                grid.fertility[idx] = if is_water {
                    0.0
                } else {
                    let mut f = (moist * 0.72 + (1.0 - (el - 0.42).abs()) * 0.35).clamp(0.05, 1.0);
                    if dist_river < 10.0 {
                        f = f.max((0.90 - dist_river * 0.055).clamp(0.0, 1.0));
                    }
                    f
                };

                grid.temp_field[idx] = 18.0 - el * 11.0;
                grid.effective_temp[idx] = grid.temp_field[idx] - 1.5;

                // Low-frequency cluster field: resources appear in blobs, not uniform scatter
                let cluster = Self::fbm(c as f32 * 0.026 + 13.7, r as f32 * 0.026 + 2.1);
                let cluster_gate = ((cluster - 0.40) / 0.35).clamp(0.0, 1.0);

                if is_water {
                    grid.freshwater[idx] = 1.0;
                } else {
                    grid.timber[idx] = if (0.28..=0.68).contains(&el) && moist > 0.42 {
                        (moist * 0.95 * cluster_gate).clamp(0.0, 1.0)
                    } else {
                        0.08
                    };
                    let reed_gate = (0.22 + cluster_gate * 0.68).clamp(0.0, 1.0);
                    grid.reed[idx] = if near_water && (0.22..=0.38).contains(&el) {
                        (moist * 1.1 * reed_gate).clamp(0.0, 1.0)
                    } else {
                        0.05
                    };
                    grid.clay[idx] = if (0.22..=0.48).contains(&el) && moist > 0.48 {
                        (0.4 + Self::hash2(c as f32, r as f32) * 0.5) * cluster_gate
                    } else {
                        0.12
                    };
                    grid.stone[idx] = if el > 0.58 {
                        ((el - 0.55) * 2.2).clamp(0.0, 1.0)
                    } else {
                        0.10
                    };
                }
            }
        }

        // Compute terrain slope degrees
        let mut slope_sum = 0.0_f64;
        for r in 1..(ROWS - 1) {
            for c in 1..(COLS - 1) {
                let idx = r * COLS + c;
                let dzdx = (grid.elevation[idx + 1] - grid.elevation[idx - 1]) * 18.0;
                let dzdy = (grid.elevation[idx + COLS] - grid.elevation[idx - COLS]) * 18.0;
                let deg = dzdx.hypot(dzdy).atan().to_degrees();
                grid.slope_deg[idx] = deg;
                slope_sum += deg as f64;
            }
        }
        grid.mean_slope = (slope_sum / TOTAL_CELLS as f64) as f32;
        grid
    }

    #[inline]
    fn hash2(x: f32, y: f32) -> f32 {
        let n = (x * 127.1 + y * 311.7).sin() * 43_758.547;
        n - n.floor()
    }

    fn value_noise(x: f32, y: f32) -> f32 {
        let ix = x.floor();
        let iy = y.floor();
        let fx = x - ix;
        let fy = y - iy;
        let ux = fx * fx * (3.0 - 2.0 * fx);
        let uy = fy * fy * (3.0 - 2.0 * fy);

        let a = Self::hash2(ix, iy);
        let b = Self::hash2(ix + 1.0, iy);
        let c = Self::hash2(ix, iy + 1.0);
        let d = Self::hash2(ix + 1.0, iy + 1.0);

        let ab = a + (b - a) * ux;
        let cd = c + (d - c) * ux;
        ab + (cd - ab) * uy
    }

    fn fbm(x: f32, y: f32) -> f32 {
        let mut val = 0.0;
        let mut amp = 0.5;
        let mut freq = 1.0;
        for _ in 0..4 {
            val += amp * Self::value_noise(x * freq, y * freq);
            freq *= 2.02;
            amp *= 0.5;
        }
        val
    }

    #[inline]
    fn ridged(x: f32, y: f32) -> f32 {
        let n = Self::value_noise(x, y) * 2.0 - 1.0;
        1.0 - n.abs()
    }

    fn ridged_fbm(x: f32, y: f32) -> f32 {
        let mut val = 0.0;
        let mut amp = 0.5;
        let mut freq = 1.0;
        for _ in 0..4 {
            val += amp * Self::ridged(x * freq, y * freq);
            freq *= 2.03;
            amp *= 0.5;
        }
        val
    }

    /// Parallel in-place atmosphere & hydrology step across all 201,600 cells (zero buffer copies).
    pub fn step_atmosphere(&mut self, hour: u32) {
        let diurnal = (((hour as f32 - 6.0) / 24.0) * std::f32::consts::TAU).sin();
        let base_temp = 17.5 + diurnal * 6.5;
        let storm_pulse = 0.5 + 0.5 * (hour as f32 * 0.27).sin();
        let wind_speed = self.wind_u.hypot(self.wind_v);

        let elev = &self.elevation;
        let moisture = &mut self.moisture;
        let temp = &mut self.temp_field;
        let eff_temp = &mut self.effective_temp;
        let precip = &mut self.precip_field;

        moisture
            .par_chunks_mut(COLS)
            .zip(temp.par_chunks_mut(COLS))
            .zip(eff_temp.par_chunks_mut(COLS))
            .zip(precip.par_chunks_mut(COLS))
            .enumerate()
            .for_each(|(r, (((m_row, t_row), e_row), p_row))| {
                let row_off = r * COLS;
                let band = (r as f32 * 0.045 + hour as f32 * 0.12).sin() * 0.5 + 0.5;
                for c in 0..COLS {
                    let el = elev[row_off + c];
                    let t = base_temp - el * 11.5;
                    t_row[c] = t;
                    e_row[c] = t - wind_speed * (1.2 + el * 1.8);

                    if el > 0.14 {
                        let p = ((band * storm_pulse - 0.52) * 4.2).max(0.0);
                        p_row[c] = p;
                        m_row[c] = (m_row[c] + p * 0.018 - 0.0025).clamp(0.05, 1.0);
                    } else {
                        p_row[c] = 0.0;
                    }
                }
            });
    }

    #[inline]
    pub fn idx(r: i32, c: i32) -> usize {
        (r as usize) * COLS + (c as usize)
    }

    #[inline]
    pub fn is_passable(&self, r: i32, c: i32) -> bool {
        if r < 2 || r >= (ROWS as i32 - 2) || c < 2 || c >= (COLS as i32 - 2) {
            return false;
        }
        let el = self.elevation[Self::idx(r, c)];
        (0.22..=0.82).contains(&el)
    }

    pub fn record_step(&mut self, r: i32, c: i32, sub_x: u8, sub_y: u8, has_stone_tech: bool) {
        if r < 0 || r >= ROWS as i32 || c < 0 || c >= COLS as i32 {
            return;
        }
        let idx = Self::idx(r, c);
        let bit_pos = (((sub_y & 7) << 3) | (sub_x & 7)) as u32;
        self.footpath_mask64[idx] |= 1_u64 << bit_pos;

        if self.traffic[idx] < u16::MAX - 1 {
            self.traffic[idx] += 1;
        }
        let tr = self.traffic[idx];
        let prev = self.road_level[idx];

        match prev {
            RoadLevel::None if tr >= 4 => {
                self.road_level[idx] = RoadLevel::Footpath;
                self.footpath_count += 1;
                self.dirty_road_cells.push(idx as u32);
            }
            RoadLevel::Footpath if tr >= 16 => {
                self.road_level[idx] = RoadLevel::Track;
                self.footpath_count = self.footpath_count.saturating_sub(1);
                self.track_count += 1;
                self.dirty_road_cells.push(idx as u32);
            }
            RoadLevel::Track if tr >= 38 && has_stone_tech => {
                self.road_level[idx] = RoadLevel::StoneRoad;
                self.track_count = self.track_count.saturating_sub(1);
                self.stone_road_count += 1;
                self.road_paving_mask64[idx] |= 0x003C_3C3C_3C3C_3C00;
                self.dirty_road_cells.push(idx as u32);
            }
            _ => {}
        }
    }

    #[inline]
    pub fn road_speed_multiplier(&self, r: i32, c: i32) -> f32 {
        if r < 0 || r >= ROWS as i32 || c < 0 || c >= COLS as i32 {
            return 1.0;
        }
        match self.road_level[Self::idx(r, c)] {
            RoadLevel::StoneRoad => 1.65,
            RoadLevel::Track => 1.35,
            RoadLevel::Footpath => 1.15,
            RoadLevel::None => 1.0,
        }
    }

    /// O(1) spatial grid neighborhood check instead of scanning all structures.
    pub fn can_place_structure_at(&self, r: i32, c: i32, camp_id: usize) -> bool {
        if !self.is_passable(r, c) {
            return false;
        }
        if self
            .camp_structure_counts
            .get(camp_id)
            .copied()
            .unwrap_or(usize::MAX)
            >= MAX_STRUCTURES_PER_CAMP
        {
            return false;
        }
        self.spacing_clear(r, c)
    }

    /// No structure or ruin within [`MIN_STRUCTURE_SPACING`] of `(r, c)`.
    fn spacing_clear(&self, r: i32, c: i32) -> bool {
        let r_min = (r - (MIN_STRUCTURE_SPACING - 1)).max(0);
        let r_max = (r + (MIN_STRUCTURE_SPACING - 1)).min(ROWS as i32 - 1);
        let c_min = (c - (MIN_STRUCTURE_SPACING - 1)).max(0);
        let c_max = (c + (MIN_STRUCTURE_SPACING - 1)).min(COLS as i32 - 1);

        for rr in r_min..=r_max {
            for cc in c_min..=c_max {
                if self.structure_grid[Self::idx(rr, cc)] != -1 {
                    return false;
                }
                if self.ruin_grid[Self::idx(rr, cc)] != -1 {
                    return false;
                }
            }
        }
        true
    }

    /// Place a structure exempt from the per-camp structure cap. The covenant
    /// stone is a sign of faith, not a dwelling: a camp's hut cap must not bar
    /// the faithful from raising it. Passability and spacing still apply.
    pub fn place_structure_uncapped(
        &mut self,
        kind: StructureKind,
        r: i32,
        c: i32,
        camp_id: usize,
        builder_name: &str,
    ) -> Option<u32> {
        if !self.is_passable(r, c) || !self.spacing_clear(r, c) {
            return None;
        }
        let id = self.structures.len() as u32;
        self.structures.push(Structure {
            id,
            kind,
            r,
            c,
            camp_id,
            builder_name: builder_name.to_string(),
        });
        self.structure_grid[Self::idx(r, c)] = id as i32;
        if let Some(cnt) = self.camp_structure_counts.get_mut(camp_id) {
            *cnt += 1;
        }
        Some(id)
    }

    pub fn place_structure(
        &mut self,
        kind: StructureKind,
        r: i32,
        c: i32,
        camp_id: usize,
        builder_name: &str,
    ) -> Option<u32> {
        if !self.can_place_structure_at(r, c, camp_id) {
            return None;
        }
        let id = self.structures.len() as u32;
        self.structures.push(Structure {
            id,
            kind,
            r,
            c,
            camp_id,
            builder_name: builder_name.to_string(),
        });
        self.structure_grid[Self::idx(r, c)] = id as i32;
        if let Some(cnt) = self.camp_structure_counts.get_mut(camp_id) {
            *cnt += 1;
        }
        Some(id)
    }

    /// Convert every structure of the given camp into a ruin (physical remnant).
    /// The camp's buildings are removed from `structures` and `structure_grid`;
    /// each becomes a `Ruin` that occupies its cell and decays over time.
    pub fn place_ruins_for_camp(&mut self, camp_id: usize, day: u32, hour: u32) {
        let mut i = 0;
        while i < self.structures.len() {
            let st = self.structures[i].clone();
            if st.camp_id == camp_id {
                // free the structure cell
                self.structure_grid[Self::idx(st.r, st.c)] = -1;
                // free the ruin slot and push a new ruin
                let ruin_id = self.ruins.len() as u32;
                self.ruins.push(Ruin {
                    id: ruin_id,
                    kind: st.kind,
                    r: st.r,
                    c: st.c,
                    camp_id: st.camp_id,
                    collapsed_day: day,
                    collapsed_hour: hour,
                    integrity: 1.0,
                });
                self.ruin_grid[Self::idx(st.r, st.c)] = self.ruins.len() as i32 - 1;
                // remove the structure and fix up indices of remaining structures
                self.structures.remove(i);
                // decrement the camp's structure count
                if let Some(cnt) = self.camp_structure_counts.get_mut(camp_id) {
                    *cnt = cnt.saturating_sub(1);
                }
                // rewrite structure_grid entries for the shifted ids
                for (idx, st2) in self.structures.iter().enumerate() {
                    self.structure_grid[Self::idx(st2.r, st2.c)] = idx as i32;
                }
                // do not advance i — the element that shifted into position i
                // might be another collapsed-camp structure.
                continue;
            }
            i += 1;
        }
    }

    /// Fade all ruins by one hour's worth of decay. Removes fully-decayed ruins
    /// and frees their cells.
    pub fn decay_ruins(&mut self) {
        if self.ruins.is_empty() {
            return;
        }
        let mut i = 0;
        while i < self.ruins.len() {
            self.ruins[i].integrity -= 1.0 / RUIN_DECAY_HOURS as f32;
            if self.ruins[i].integrity <= 0.0 {
                let ruin = self.ruins.remove(i);
                self.ruin_grid[Self::idx(ruin.r, ruin.c)] = -1;
                // rewrite ruin_grid entries for the shifted indices
                for (idx, r2) in self.ruins.iter().enumerate() {
                    self.ruin_grid[Self::idx(r2.r, r2.c)] = idx as i32;
                }
                // do not advance — the element that shifted into position i is new.
                continue;
            }
            i += 1;
        }
    }

    /// Number of currently-standing ruins.
    pub fn ruins_count(&self) -> usize {
        self.ruins.len()
    }

    /// True if the ruin at the given cell exists (and blocks construction).
    pub fn has_ruin_at(&self, r: i32, c: i32) -> bool {
        self.ruin_grid[Self::idx(r, c)] != -1
    }

    pub fn totals(&self) -> ResourceTotals {
        let mut t = 0.0_f64;
        let mut rd = 0.0_f64;
        let mut cl = 0.0_f64;
        let mut st = 0.0_f64;
        let mut wt = 0.0_f64;
        for i in (0..TOTAL_CELLS).step_by(8) {
            t += self.timber[i] as f64;
            rd += self.reed[i] as f64;
            cl += self.clay[i] as f64;
            st += self.stone[i] as f64;
            wt += self.freshwater[i] as f64;
        }
        ResourceTotals {
            timber: (t * 8.0).round() as u64,
            reed: (rd * 8.0).round() as u64,
            clay: (cl * 8.0).round() as u64,
            stone: (st * 8.0).round() as u64,
            water: (wt * 8.0).round() as u64,
        }
    }

    /// Bakes a 2x (1120x720) RGBA8 topography texture with hillshading for Vulkan upload.
    pub fn bake_topography_rgba(&self) -> Vec<u8> {
        let w = COLS * 2;
        let h = ROWS * 2;
        let mut rgba = vec![0_u8; w * h * 4];

        for py in 0..h {
            let r = py >> 1;
            for px in 0..w {
                let c = px >> 1;
                let idx = r * COLS + c;
                let el = self.elevation[idx];
                let moist = self.moisture[idx];
                let shade = if c > 0 && r > 0 {
                    (1.0 + (el - self.elevation[idx - COLS - 1]) * 5.5).clamp(0.72, 1.28)
                } else {
                    1.0
                };

                let (base_r, base_g, base_b) = if el < 0.16 {
                    (14.0, 58.0, 118.0) // Deep water
                } else if el < 0.22 {
                    (26.0, 104.0, 168.0) // River / shallow water
                } else if el < 0.26 {
                    (142.0, 132.0, 96.0) // Alluvial bank
                } else if el > 0.72 {
                    (128.0, 124.0, 122.0) // Alpine stone ridge
                } else if el > 0.56 {
                    (96.0, 98.0, 84.0) // Highland scrub
                } else if moist > 0.62 {
                    (26.0, 88.0, 48.0) // Dense woodland
                } else {
                    (54.0, 112.0, 58.0) // Fertile grassland
                };

                let p_idx = (py * w + px) * 4;
                rgba[p_idx] = (base_r * shade).clamp(0.0, 255.0) as u8;
                rgba[p_idx + 1] = (base_g * shade).clamp(0.0, 255.0) as u8;
                rgba[p_idx + 2] = (base_b * shade).clamp(0.0, 255.0) as u8;
                rgba[p_idx + 3] = 255;
            }
        }
        rgba
    }
}
