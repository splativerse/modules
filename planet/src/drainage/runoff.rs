//! One absolute weather interval on the immutable potential-overflow mesh.
//! Budget rapid runoff from an initially dry catchment. Keep the potential
//! receivers intact for the next query, including across a dry or frozen spell.
use super::*;
use hydros::runoff::{fill, Weather};
use std::collections::BTreeMap;

#[derive(Clone, Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    pub cell: u32,
    pub receiver: Option<u32>,
    pub outlet: u32,
    pub basin: Option<u32>,
    pub area_m2: f64,
    pub local_m3: f64,
    pub inflow_m3: f64,
    pub discharge_m3_s: f64,
    pub lake_depth_m: f64,
    pub air_c: f32,
}

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub rain_m3: f64,
    pub snow_m3: f64,
    pub melt_m3: f64,
    pub snow_end_m3: f64,
    pub infiltration_m3: f64,
    pub evaporation_m3: f64,
    pub stored_m3: f64,
    pub channel_storage_m3: f64,
    pub sea_m3: f64,
}
impl Balance {
    fn residual(&self) -> f64 {
        self.rain_m3 + self.snow_m3
            - self.snow_end_m3
            - self.infiltration_m3
            - self.evaporation_m3
            - self.stored_m3
            - self.channel_storage_m3
            - self.sea_m3
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Basin {
    floor: u32,
    spill_m: Option<f64>,
    level_m: f64,
    storage_m3: f64,
    evaporation_m3: f64,
    excess_m3: f64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Impoundment {
    #[serde(skip)]
    bed: Arc<channel::Bed>,
    #[serde(skip)]
    drainage: String,
    #[serde(skip)]
    surface: Option<Current>,
    samples: usize,
    rise_m: f32,
    width_m: f64,
    capacity_m3: f64,
    stored_m3: f64,
}

/// Ordered surface knots in body coordinates. The water level is a
/// steady through-flow estimate on top of the event's filled depressions.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Current {
    pub from: u32,
    pub to: u32,
    pub width_m: f64,
    pub discharge_m3_s: f64,
    pub directions: Vec<[f64; 3]>,
    pub bed_m: Vec<f32>,
    pub level_m: Vec<f64>,
    pub speed_m_s: Vec<f64>,
    pub ice_fraction: Vec<f32>,
}

// At a confluence take the highest required stage across *all* incident
// links before walking upstream. This keeps levels independent of sibling
// order and prevents a downstream sill from being drawn as an uphill flow.
fn currents(
    channels: &mut BTreeMap<u32, Impoundment>,
    reaches: &[Reach],
    sorted: &[usize],
    gravity: f64,
) -> Result<(), Invalid> {
    let mut stage = BTreeMap::<u32, f64>::new();
    let mut depths = BTreeMap::new();
    for (&id, section) in channels.iter() {
        let r = &reaches[id as usize];
        let Some(to) = r.receiver else { continue };
        let b = &section.bed;
        let end = b.heights.len() - 1;
        let grade = (b.heights[0] as f64 - b.heights[end] as f64) / b.length_m;
        // No meaningful normal depth for dry or flat links.
        if r.discharge_m3_s <= 0. || grade <= 0. {
            continue;
        }
        let d = hydros::runoff::normal_depth(r.discharge_m3_s, section.width_m, grade, gravity)
            .ok_or(Invalid("invalid channel depth"))?;
        depths.insert(id, d);
        for (cell, k) in [(id, 0), (to, end)] {
            let z =
                b.heights[k] as f64 + (b.clearance[k] + d).max(reaches[cell as usize].lake_depth_m);
            stage.entry(cell).and_modify(|s| *s = s.max(z)).or_insert(z);
        }
    }
    for &i in sorted.iter().rev() {
        let r = &reaches[i];
        let Some(&depth) = depths.get(&r.cell) else {
            continue;
        };
        let to = r.receiver.unwrap();
        let section = channels.get_mut(&r.cell).unwrap();
        let b = &section.bed;
        let mut level = stage[&to];
        let mut levels = vec![level; b.heights.len()];
        for k in (0..levels.len() - 1).rev() {
            level = level.max(b.heights[k] as f64 + b.clearance[k] + depth);
            levels[k] = level;
        }
        levels[0] = level.max(stage[&r.cell]);
        stage.insert(r.cell, levels[0]);
        let mut speed = Vec::new();
        let mut ice = Vec::new();
        let mut distance = 0.;
        let direction = |k| V::from_array(b.directions[k]);
        let length: f64 = (1..levels.len())
            .map(|k| direction(k).distance(direction(k - 1)))
            .sum();
        for (k, &z) in levels.iter().enumerate() {
            let h = z - b.heights[k] as f64;
            let v = r.discharge_m3_s / (section.width_m * h);
            if !v.is_finite() || v <= 0. {
                return Err(Invalid("invalid channel speed"));
            }
            speed.push(v);
            if k > 0 {
                distance += direction(k).distance(direction(k - 1));
            }
            let air = mix(
                r.air_c as f64,
                reaches[to as usize].air_c as f64,
                distance / length,
            );
            ice.push(hydros::runoff::ice_cover(air as f32));
        }
        section.surface = Some(Current {
            from: r.cell,
            to,
            width_m: section.width_m,
            discharge_m3_s: r.discharge_m3_s,
            directions: b.directions.clone(),
            bed_m: b.heights.clone(),
            level_m: levels,
            speed_m_s: speed,
            ice_fraction: ice,
        });
    }
    Ok(())
}

pub struct RunoffMap {
    impoundments: BTreeMap<u32, Impoundment>,
    reaches: Vec<Reach>,
    basins: BTreeMap<u32, Basin>,
    pub balance: Balance,
    seconds: f64,
}

impl RunoffMap {
    pub(super) fn section_inputs(
        &self,
        network: &SurfaceRoutes,
        drainage: &str,
    ) -> Result<Vec<banks::SectionInput<'_>>, Invalid> {
        self.impoundments
            .iter()
            .map(|(&id, s)| {
                if s.drainage != drainage {
                    return Err(Invalid("bank and runoff revisions differ"));
                }
                let to = network.receiver[id as usize] as usize;
                Ok(banks::SectionInput {
                    from: id,
                    to: to as u32,
                    sea_outlet: network.height[to] <= 0. && network.spill[to] <= 0.,
                    bed: &s.bed,
                    width_m: s.width_m,
                    current: s.surface.as_ref(),
                })
            })
            .collect()
    }

    pub(super) fn course_current(&mut self, id: u32) -> Option<&mut Current> {
        self.impoundments.get_mut(&id)?.surface.as_mut()
    }
    pub fn current(&self, id: u32) -> Option<&Current> {
        self.impoundments.get(&id)?.surface.as_ref()
    }
    pub fn reach(&self, id: u32) -> Option<&Reach> {
        self.reaches.get(id as usize)
    }
    pub fn inspect(&self, up: [f64; 3]) -> Result<serde_json::Value, Invalid> {
        let r = &self.reaches[cell(up)?];
        let upstream: Vec<_> = self
            .reaches
            .iter()
            .filter(|a| a.receiver == Some(r.cell))
            .map(|a| a.cell)
            .collect();
        let outlet = &self.reaches[r.outlet as usize];
        let terminal = if let Some(section) = self.impoundments.get(&r.outlet) {
            if section.stored_m3 > 0. {
                "channel pool"
            } else {
                "dry"
            }
        } else if outlet.basin.is_none() {
            "sea"
        } else if outlet.lake_depth_m > 0. {
            "lake"
        } else {
            "dry"
        };
        let path: Vec<_> =
            std::iter::successors(Some(r), |a| a.receiver.and_then(|i| self.reach(i)))
                .take(128)
                .map(|a| a.cell)
                .collect();
        Ok(serde_json::json!({
            "terminal":terminal,"path":path,"truncated":path.last()!=Some(&r.outlet),
            "outletCenter":center(r.outlet as usize).to_array(),
            "channelStorage": self.impoundments.get(&r.cell),
            "current": self.current(r.cell),
            "reach": r, "upstream": upstream,
            "basin": r.basin.and_then(|id| self.basins.get(&id)),
            "seconds": self.seconds, "balance": self.balance,
            "residualM3": self.balance.residual(), "model": "water-event-v2"
        }))
    }
}

impl Terrain {
    pub fn runoff(
        &self,
        weather: &conditions::Conditions,
        charts: Option<(&WatershedMap, &[SurveyCell])>,
    ) -> Result<RunoffMap, Invalid> {
        self.refined_runoff(weather, charts, &BTreeMap::new())
    }

    /// Widths are explicit scenario inputs. A reach is charged once even
    /// if its upstream catchment spans multiple visible surveys.
    pub fn refined_runoff(
        &self,
        weather: &conditions::Conditions,
        charts: Option<(&WatershedMap, &[SurveyCell])>,
        widths_m: &BTreeMap<u32, f64>,
    ) -> Result<RunoffMap, Invalid> {
        self.water_event(weather, charts, widths_m, None)
    }

    pub(super) fn water_event(
        &self,
        weather: &conditions::Conditions,
        charts: Option<(&WatershedMap, &[SurveyCell])>,
        widths_m: &BTreeMap<u32, f64>,
        graded: Option<(&BankField, &[Channel])>,
    ) -> Result<RunoffMap, Invalid> {
        if self.id() != weather.terrain_id {
            return Err(Invalid("weather and runoff terrain differ"));
        }
        let network = if let Some((map, members)) = charts {
            if self.watershed_revision(members)? != map.revision() {
                return Err(Invalid("runoff catchment mismatch"));
            }
            &map.network
        } else {
            self.surface_network()?
        };
        if widths_m.len() > 64 {
            return Err(Invalid("too many channel profiles"));
        }
        let mut channels = BTreeMap::new();
        let mut beds = network.beds.lock().map_err(|_| Invalid("channel cache"))?;
        beds.retain(|id, _| widths_m.contains_key(id));
        for (&id, &width_m) in widths_m {
            let i = id as usize;
            if i >= CELLS
                || network.height[i] <= 0.
                || !width_m.is_finite()
                || width_m <= 0.
                || network.receiver[i] < 0
                || network.height[i] < network.spill[i]
            {
                return Err(Invalid(
                    "expected a positive width for an open drainage link",
                ));
            }
            // The control cache belongs to the uncut survey only.
            let bed = if let Some((field, links)) = graded {
                let link = links
                    .iter()
                    .find(|link| link.from == id)
                    .ok_or(Invalid("missing fitted reach"))?;
                Arc::new(self.bed(link, Some(field), None)?)
            } else {
                match beds.entry(id) {
                    std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                    std::collections::btree_map::Entry::Vacant(e) => {
                        let c = self
                            .channel(center(i).to_array(), charts)?
                            .ok_or(Invalid("missing channel"))?;
                        e.insert(Arc::new(self.bed(&c, None, charts)?))
                    }
                }
                .clone()
            };
            let capacity_m3 = width_m * bed.area_m2;
            if !capacity_m3.is_finite() {
                return Err(Invalid("channel capacity"));
            }
            channels.insert(
                id,
                Impoundment {
                    bed: bed.clone(),
                    drainage: charts.map_or(self.id(), |(map, _)| map.revision()).into(),
                    surface: None,
                    samples: bed.samples,
                    rise_m: bed.rise_m,
                    width_m,
                    capacity_m3,
                    stored_m3: 0.,
                },
            );
        }
        drop(beds);
        let precipitation = weather.precipitation();
        network.event(
            |i| precipitation(center(i)),
            conditions::TICK_SECONDS,
            channels,
            weather.gravity(),
        )
    }
}

// Stable source-to-sink ordering as in Planet Lab rivers.js. Reuse it
// backwards to group connected depression cells with a common spill.
fn order(receiver: &[i32]) -> Result<Vec<usize>, Invalid> {
    let mut pending = vec![0usize; receiver.len()];
    for &j in receiver {
        if j >= 0 {
            pending[j as usize] += 1;
        }
    }
    let mut queue: Vec<_> = (0..pending.len()).filter(|&i| pending[i] == 0).collect();
    for k in 0..receiver.len() {
        let &i = queue.get(k).ok_or(Invalid("cyclic water network"))?;
        if let Ok(j) = usize::try_from(receiver[i]) {
            pending[j] -= 1;
            if pending[j] == 0 {
                queue.push(j);
            }
        }
    }
    Ok(queue)
}

impl SurfaceRoutes {
    #[cfg(test)]
    fn route(
        &self,
        weather: impl Fn(usize) -> Weather,
        seconds: f64,
    ) -> Result<RunoffMap, Invalid> {
        self.event(weather, seconds, BTreeMap::new(), 9.81)
    }

    fn event(
        &self,
        weather: impl Fn(usize) -> Weather,
        seconds: f64,
        mut impoundments: BTreeMap<u32, Impoundment>,
        gravity: f64,
    ) -> Result<RunoffMap, Invalid> {
        let days = seconds / 86400.;
        let mut down = self.receiver.clone();
        let sorted = order(&down)?;
        // Subtract each complete tributary exactly once. Variable cell area
        // matters most at cube corners. Ocean cells receive flow only.
        let mut own = self.area.clone();
        for (i, &j) in down.iter().enumerate() {
            if j >= 0 {
                own[j as usize] -= self.area[i];
            }
        }
        let mut reaches = vec![Reach::default(); down.len()];
        let mut pools: BTreeMap<u32, Vec<usize>> = BTreeMap::new();
        for &i in sorted.iter().rev() {
            if self.height[i] <= 0. {
                continue;
            }
            if self.spill[i] > self.height[i] || down[i] < 0 {
                let root = usize::try_from(down[i])
                    .ok()
                    .filter(|&j| self.spill[i] == self.spill[j])
                    .and_then(|j| reaches[j].basin)
                    .unwrap_or(i as u32);
                reaches[i].basin = Some(root);
                pools.entry(root).or_default().push(i);
            }
        }
        let mut balance = Balance::default();
        let mut basins = BTreeMap::new();
        for &i in &sorted {
            reaches[i].cell = i as u32;
            let w = weather(i);
            reaches[i].air_c = w.temp_c as f32;
            if self.height[i] <= 0. {
                continue;
            }
            let water = w.runoff(own[i], days, 0.);
            reaches[i].local_m3 = water.runoff_m3;
            balance.rain_m3 += water.rain_m3;
            balance.snow_m3 += water.snow_m3;
            balance.melt_m3 += water.melt_m3;
            balance.snow_end_m3 += water.snow_end_m3;
            balance.infiltration_m3 += water.infiltration_m3;
            let mut volume = water.runoff_m3 + reaches[i].inflow_m3;
            if let Some(mut cells) = pools.remove(&(i as u32)) {
                cells.sort_unstable_by_key(|&k| (rank(self.height[k]), k));
                let floor = cells[0];
                let spill = (down[i] >= 0).then_some(self.spill[i] as f64);
                let beds: Vec<_> = cells
                    .iter()
                    .map(|&k| (self.height[k] as f64, own[k]))
                    .collect();
                // Nominal water loss in mm/day at reference illumination.
                let evaporation = if w.temp_c <= 0. {
                    0.
                } else {
                    0.6 + 2.6 * sat((w.temp_c + 16.) / 40.)
                };
                let lake = fill(&beds, spill, volume, evaporation * days / 1000.)
                    .ok_or(Invalid("invalid basin storage"))?;
                balance.evaporation_m3 += lake.evaporation_m3;
                balance.stored_m3 += lake.storage_m3;
                for &k in &cells {
                    reaches[k].lake_depth_m = (lake.level_m - self.height[k] as f64).max(0.);
                }
                basins.insert(
                    i as u32,
                    Basin {
                        floor: floor as u32,
                        spill_m: spill,
                        level_m: lake.level_m,
                        storage_m3: lake.storage_m3,
                        evaporation_m3: lake.evaporation_m3,
                        excess_m3: lake.excess_m3,
                    },
                );
                volume = lake.excess_m3;
                if volume == 0. {
                    // Close the pass and reverse just the path to the floor.
                    let (mut k, mut prev) = (floor, -1);
                    loop {
                        let next = down[k];
                        down[k] = prev;
                        if k == i {
                            break;
                        }
                        prev = k as i32;
                        k = next as usize;
                    }
                    continue;
                }
            }
            if let Some(section) = impoundments.get_mut(&(i as u32)) {
                section.stored_m3 = volume.min(section.capacity_m3);
                balance.channel_storage_m3 += section.stored_m3;
                volume -= section.stored_m3;
                if volume == 0. && section.capacity_m3 > 0. {
                    down[i] = -1;
                }
            }
            if down[i] >= 0 {
                reaches[down[i] as usize].inflow_m3 += volume;
            }
        }
        // Re-accumulate once on the actual graph. A closed basin can no
        // longer contribute to downstream catchment area or discharge.
        let sorted = order(&down)?;
        for (i, r) in reaches.iter_mut().enumerate() {
            r.inflow_m3 = 0.;
            r.area_m2 = if self.height[i] > 0. { own[i] } else { 0. };
            r.receiver = u32::try_from(down[i]).ok();
        }
        for &i in &sorted {
            let r = &reaches[i];
            if self.height[i] <= 0. {
                balance.sea_m3 += r.inflow_m3;
                continue;
            }
            if let Some(j) = r.receiver {
                let volume = basins
                    .get(&r.cell)
                    .filter(|b| b.excess_m3 > 0.)
                    .map_or(r.local_m3 + r.inflow_m3, |b| b.excess_m3);
                let volume =
                    (volume - impoundments.get(&r.cell).map_or(0., |s| s.stored_m3)).max(0.);
                let area = r.area_m2;
                reaches[i].discharge_m3_s = volume / seconds;
                reaches[j as usize].inflow_m3 += volume;
                reaches[j as usize].area_m2 += area;
            }
        }
        for &i in sorted.iter().rev() {
            reaches[i].outlet = reaches[i]
                .receiver
                .map_or(i as u32, |j| reaches[j as usize].outlet);
        }
        if !balance.residual().is_finite()
            || balance.residual().abs() > 1e-10 * (balance.rain_m3 + balance.snow_m3).max(1.)
        {
            return Err(Invalid("unbalanced runoff"));
        }
        if !impoundments.is_empty() {
            currents(&mut impoundments, &reaches, &sorted, gravity)?;
        }
        Ok(RunoffMap {
            impoundments,
            reaches,
            basins,
            balance,
            seconds,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tributaries_stop_at_a_closed_basin_and_rejoin_after_spill() {
        // Two 1000 m² tributaries drain into the floor of a two-cell basin.
        // The escape path crosses a higher cell before the sill and the sea.
        let net = SurfaceRoutes {
            beds: Default::default(),
            height: vec![8., 9., 1., 2., 3., -1.],
            spill: vec![8., 9., 3., 3., 3., 0.],
            receiver: vec![2, 2, 3, 4, 5, -1],
            area: vec![1000., 1000., 3000., 4000., 5000., 5000.],
            outlet: vec![5; 6],
        };
        let event = |rain| {
            net.route(
                |i| Weather {
                    rain_kg_m2_day: if i < 2 { rain } else { 0. },
                    temp_c: 24.,
                    ..Weather::default()
                },
                86400.,
            )
            .unwrap()
        };
        let dry = event(0.);
        assert_eq!(dry.balance.sea_m3, 0.);
        assert_eq!(dry.reaches[0].outlet, 2);
        let lake = event(1000.);
        assert_eq!(lake.reaches[2].inflow_m3, 640.);
        assert_eq!(lake.reaches[2].receiver, None);
        assert_eq!(lake.reaches[3].receiver, Some(2));
        assert_eq!(lake.reaches[2].area_m2, 4000.);
        assert_eq!(lake.reaches[5].area_m2, 1000.);
        assert_eq!(lake.balance.sea_m3, 0.);
        assert!((lake.balance.stored_m3 - 636.8).abs() < 1e-9);
        let overflow = event(5000.);
        assert_eq!(overflow.reaches[0].outlet, 5);
        assert_eq!(overflow.reaches[5].area_m2, 5000.);
        assert!((overflow.balance.sea_m3 - 193.6).abs() < 1e-9);
        assert_eq!(overflow.reaches[2].lake_depth_m, 2.);
        assert_eq!(overflow.reaches[3].lake_depth_m, 1.);
        assert_eq!(overflow.reaches[3].basin, lake.reaches[3].basin);
        let ice = net
            .route(
                |_| Weather {
                    snow_kg_m2_day: 5.,
                    temp_c: -2.,
                    ..Weather::default()
                },
                86400.,
            )
            .unwrap();
        assert_eq!(ice.balance.snow_end_m3, 25.);
        assert_eq!(ice.balance.sea_m3, 0.);
        assert!(ice.reaches.iter().all(|r| r.discharge_m3_s == 0.));
        assert!(order(&[1, 0]).is_err());
    }

    #[test]
    fn sea_free_mesh_holds_water_at_the_terminal_floor() {
        let mut height = vec![3.; CELLS];
        height[115] = 1.;
        let net = SurfaceRoutes::new(10_000., height).unwrap();
        let flow = net
            .route(
                |_| Weather {
                    temp_c: 10.,
                    rain_kg_m2_day: 1.,
                    ..Weather::default()
                },
                10800.,
            )
            .unwrap();
        assert!(flow.reaches.iter().all(|r| r.outlet == 115));
        assert_eq!(flow.balance.sea_m3, 0.);
        assert!(flow.balance.stored_m3 > 0.);
    }

    #[test]
    fn tributaries_share_stage_and_transfer_their_combined_volume() {
        let net = SurfaceRoutes {
            beds: Default::default(),
            height: vec![8., 10., 3., -1.],
            spill: vec![8., 10., 3., 0.],
            receiver: vec![2, 2, 3, -1],
            area: vec![1000., 1000., 3000., 3000.],
            outlet: vec![3; 4],
        };
        let mut sections = BTreeMap::new();
        for (i, width_m) in [2., 3., 5.].into_iter().enumerate() {
            let to = net.receiver[i] as usize;
            sections.insert(
                i as u32,
                Impoundment {
                    drainage: String::new(),
                    bed: Arc::new(channel::Bed {
                        directions: vec![center(i).to_array(), center(to).to_array()],
                        heights: vec![net.height[i], net.height[to]],
                        length_m: 500.,
                        samples: 2,
                        rise_m: 0.,
                        area_m2: 0.,
                        clearance: if i == 1 { vec![0.25; 2] } else { vec![0.; 2] },
                    }),
                    samples: 2,
                    rise_m: 0.,
                    width_m,
                    capacity_m3: 0.,
                    stored_m3: 0.,
                    surface: None,
                },
            );
        }
        let result = net
            .event(
                |i| Weather {
                    rain_kg_m2_day: if i < 2 { 50. } else { 0. },
                    temp_c: 5.,
                    ..Weather::default()
                },
                10800.,
                sections,
                9.81,
            )
            .unwrap();
        let [a, b, c] = [0, 1, 2].map(|i| result.current(i).unwrap());
        assert!(a.level_m[1] > 3.25);
        assert_eq!(a.level_m[1], b.level_m[1]);
        assert_eq!(b.level_m[1], c.level_m[0]);
        assert_eq!(a.discharge_m3_s + b.discharge_m3_s, c.discharge_m3_s);
        assert_eq!(result.balance.sea_m3, c.discharge_m3_s * result.seconds);
    }

    #[test]
    fn mixed_coast_weather_and_flow() {
        let recipe = Recipe {
            detail_pct: 0,
            ..crate::checks::mixed()
        };
        let terrain = Planet::generate(7, Source::local(recipe).unwrap()).unwrap();
        let climate = conditions::Climate {
            seed: 1729,
            gravity: 9.81,
            pressure_hpa: 1000.,
            temperature_c: 21.,
            humidity: 74.,
            eddies: 14,
            projection_pct: 7.,
            jet: 1.,
            bands: 1.,
            spin: 1.,
        };
        let sky = conditions::Conditions::generate(&terrain, climate, 64).unwrap();
        let flow = terrain.runoff(&sky, None).unwrap();
        let mut crossings = 0;
        let mut confluences = 0;
        let mut upstream = vec![0.; CELLS];
        let mut counts = vec![0; CELLS];
        for r in &flow.reaches {
            if let Some(j) = r.receiver {
                let volume = r.discharge_m3_s * flow.seconds;
                upstream[j as usize] += volume;
                counts[j as usize] += usize::from(volume > 0.);
                assert_eq!(r.outlet, flow.reaches[j as usize].outlet);
                if volume > 0. && r.cell as usize / (N * N) != j as usize / (N * N) {
                    crossings += 1;
                }
            }
        }
        for (i, r) in flow.reaches.iter().enumerate() {
            assert!((upstream[i] - r.inflow_m3).abs() < 1e-9 * r.inflow_m3.max(1.));
            if counts[i] >= 2 && r.discharge_m3_s > 0. {
                confluences += 1;
            }
        }
        eprintln!("Mixed coast {crossings} wet cross-face links, {confluences} confluences, {:?}, residual {}",flow.balance,flow.balance.residual());
        assert!(crossings > 0 && confluences > 0 && flow.balance.sea_m3 > 0.);
        let r = flow
            .reaches
            .iter()
            .find(|r| r.basin.is_none() && r.discharge_m3_s > 0.)
            .unwrap();
        let widths = BTreeMap::from([(r.cell, 4.)]);
        let wet = terrain.refined_runoff(&sky, None, &widths).unwrap();
        let bed = &wet.impoundments[&r.cell].bed;
        let clear = terrain
            .refined_runoff(&sky.without_clouds(), None, &widths)
            .unwrap();
        assert!(Arc::ptr_eq(bed, &clear.impoundments[&r.cell].bed));
        assert!(clear.current(r.cell).is_none());
        assert_eq!(clear.balance.rain_m3, 0.);
        assert_eq!(clear.balance.sea_m3, 0.);
        assert!(clear.reaches.iter().all(|r| r.discharge_m3_s == 0.));
    }
}
