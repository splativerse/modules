//! Whole-planet priority flood. A tile edge is never a drainage outlet.
use super::*;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub const N: usize = 192;
const CELLS: usize = 6 * N * N;
pub struct Drainage {
    pub rock: Vec<f32>,
    pub receiver: Vec<i32>,
    pub area: Vec<f64>,
    #[cfg(test)]
    pub change: Vec<f32>,
    pub erosion: cube::Grid,
    pub exposure: cube::Grid,
    pub depression: cube::Grid,
}
pub fn center(i: usize) -> V {
    cube::direction(
        i / (N * N),
        ((i % N) as f64 + 0.5) / N as f64,
        ((i / N % N) as f64 + 0.5) / N as f64,
    )
}
fn adjacent(i: usize, dx: i32, dz: i32) -> Option<usize> {
    cube::neighbor(i / (N * N), (i % N) as i32 + dx, (i / N % N) as i32 + dz, N)
}
// A monotone integer rank keeps equal-height flood ties in cell ID order.
fn rank(x: f32) -> u32 {
    let b = x.to_bits();
    if x < 0. {
        !b
    } else {
        b ^ (1 << 31)
    }
}

impl Drainage {
    pub fn new(radius: f64, bed: impl Fn(V) -> f64) -> Result<Self, Invalid> {
        let rock: Vec<_> = (0..CELLS).map(|i| bed(center(i)) as f32).collect();
        let mut area = vec![0.; CELLS];
        let slopes: Vec<_> = (0..=N)
            .map(|i| ((i as f64 / N as f64 - 0.5) * PI / 2.).tan())
            .collect();
        let corner = |x: usize, z: usize| {
            let (u, v) = (slopes[x], slopes[z]);
            (u * v).atan2((1. + u * u + v * v).sqrt())
        };
        let mut spill = vec![0f32; CELLS];
        let mut receiver = vec![-2; CELLS];
        let mut heap = BinaryHeap::new();
        let mut exposure = Vec::with_capacity(CELLS);
        for (i, &h) in rock.iter().enumerate() {
            let mut count = 0;
            for dx in -1..=1 {
                for dz in -1..=1 {
                    count += usize::from(rock[adjacent(i, dx, dz).unwrap_or(i)] <= 0.);
                }
            }
            exposure.push(count as f32 / 9.);
            if h <= 0. {
                receiver[i] = -1;
                heap.push(Reverse((rank(0.), rank(h), i)));
            } else {
                let x = i % N;
                let z = i / N % N;
                area[i] = radius
                    * radius
                    * (corner(x + 1, z + 1) - corner(x, z + 1) - corner(x + 1, z) + corner(x, z));
            }
        }
        if heap.is_empty() {
            return Err(Invalid("no ocean sink"));
        }
        let mut order = Vec::with_capacity(CELLS);
        while let Some(Reverse((_, _, i))) = heap.pop() {
            order.push(i);
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let Some(j) = adjacent(i, dx, dz) else {
                        continue;
                    };
                    if receiver[j] != -2 {
                        continue;
                    }
                    receiver[j] = i as i32;
                    spill[j] = rock[j].max(spill[i]);
                    heap.push(Reverse((rank(spill[j]), rank(rock[j]), j)));
                }
            }
        }
        for &i in order.iter().rev() {
            if receiver[i] >= 0 {
                area[receiver[i] as usize] += area[i];
            }
        }
        let change = transport(&rock, &spill, &receiver, &area, radius);
        // Depth below the lowest outlet on emerged bedrock. This describes
        // a closed basin independently of the presence of liquid or salts.
        for (level, &bed) in spill.iter_mut().zip(&rock) {
            *level = (*level - bed.max(0.)).max(0.);
        }
        Ok(Self {
            depression: cube::Grid::centered(N, &spill),
            erosion: cube::Grid::centered(N, &change),
            exposure: cube::Grid::centered(N, &exposure),
            rock,
            receiver,
            area,
            #[cfg(test)]
            change,
        })
    }
}

fn transport(rock: &[f32], spill: &[f32], receiver: &[i32], area: &[f64], radius: f64) -> Vec<f32> {
    // Accumulate tributaries before estimating each reach's cut and fill.
    let mut own = area.to_vec();
    let mut pending = vec![0u8; CELLS];
    for (i, &j) in receiver.iter().enumerate() {
        if j >= 0 {
            own[j as usize] -= area[i];
            pending[j as usize] += 1;
        }
    }
    let mut queue: Vec<_> = (0..CELLS).filter(|&i| pending[i] == 0).collect();
    let mut load = vec![0.; CELLS];
    let mut change = vec![0f32; CELLS];
    let cell = 4. * PI * radius.powi(2) / CELLS as f64;
    for k in 0..CELLS {
        let i = queue[k];
        let j = receiver[i];
        if j < 0 {
            change[i] = (load[i] / cell * 0.65).clamp(0., 140.) as f32;
            continue;
        }
        let j = j as usize;
        let slope = (spill[i] as f64 - spill[j] as f64) / own[i].sqrt();
        let flow = sat((area[i] / own[i]).log2() / 8.);
        let cut = (rock[i] as f64 * 0.5).min((18. + 670. * flow) * sat(slope * 100.).sqrt());
        let fill = ((spill[i] as f64 - rock[i] as f64).max(0.) + 55.)
            .min((load[i] / own[i] * 0.35) / (1. + 600. * slope));
        change[i] = (fill - cut) as f32;
        load[j] += load[i] + (cut - fill) * own[i];
        pending[j] -= 1;
        if pending[j] == 0 {
            queue.push(j);
        }
    }
    change
}
