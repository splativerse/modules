//! Only crowns accepted by the regional survey may shed material.
//! Use the same owner cell for draw and inspection, including borrowed plots.
use super::*;
use botanist::understory::{Claim, ForestFloor, ForestSite};
use plantae::provider::{Cohort, GroundForm, Shedding};
use splat_provider::seed::keyed;

#[derive(Deserialize)]
pub(super) struct Cell {
    crowns: Vec<Crown>,
    moisture: f64,
    #[serde(default)]
    shelter: f64,
    #[serde(default)]
    density: f64,
}

#[derive(Deserialize)]
struct Crown {
    id: String,
    lineage: String,
    foliage: plantae::foliage::Name,
    body_m: [f64; 3],
    radius_m: f64,
    height_m: f64,
}

pub(super) struct Source {
    pub(super) id: String,
    lineage: String,
    foliage: plantae::foliage::Name,
    distance: f64,
    shade: f64,
    cohort: Cohort,
}

impl Source {
    pub fn describe(&self, out: &mut Value, kind: &str) {
        out["source_distance_m"] = json!(self.distance);
        if matches!(kind, "shrub" | "fern") {
            out["shade"] = json!(self.shade);
            out["sheltered_by"] = json!(self.id);
        } else {
            out["parent_id"] = json!(self.id);
            out["parent_lineage"] = json!(self.lineage);
            out["parent_foliage"] = json!(self.foliage);
            out["parent_stage"] = json!(self.cohort.stage);
            out["parent_development"] = json!(self.cohort.development);
        }
    }
}

impl Cell {
    pub fn trials(&self) -> usize {
        if self.crowns.is_empty() {
            1
        } else {
            ForestFloor::CLAIMS.len()
        }
    }

    pub fn append(
        &self,
        window: &Window,
        plot: &Plot,
        rows: &mut Vec<Candidate>,
    ) -> Result<(), Invalid> {
        let seed = plot.seed.parse().map_err(|_| Invalid("seed"))?;
        let canopy = plot.canopy.ok_or(Invalid("canopy"))?;
        let site = ForestSite {
            canopy,
            moisture: self.moisture,
        };
        let wash = site.wash_probability(self.shelter, self.density)?;
        if self.crowns.is_empty() && self.shelter == 0. {
            return Err(Invalid("empty crown survey"));
        }
        for p in ForestFloor::generate(seed, site)? {
            if self.crowns.is_empty() && p.claim != Claim::Shrub {
                continue;
            }
            let point = plot.point(window.side, window.sphere, p.uv);
            let nearest = self
                .crowns
                .iter()
                .map(|tree| (squared(point, tree.body_m), tree))
                .min_by(|(a, x), (b, y)| a.total_cmp(b).then_with(|| x.id.cmp(&y.id)))
                .map(|(d2, t)| (d2.sqrt(), t));
            let mut source = if let Some((distance, tree)) = nearest {
                Some(Box::new(Source {
                    id: tree.id.clone(),
                    lineage: tree.lineage.clone(),
                    foliage: tree.foliage,
                    distance,
                    shade: 0.,
                    cohort: Shedding::generate(keyed(1, tree.id.as_bytes()), tree.foliage)?,
                }))
            } else {
                None
            };
            let GroundForm {
                kind,
                radius,
                height,
                variant,
            } = match p.claim {
                Claim::Shrub => GroundForm::sheltered_shrub(p.id, self.shelter, canopy),
                Claim::Fern => GroundForm::fern(p.id),
                Claim::Stick => GroundForm::stick(p.id),
                Claim::Litter => GroundForm::litter(
                    p.id,
                    source.as_ref().ok_or(Invalid("litter parent"))?.cohort,
                ),
            };
            let (mut probability, mut reason) = (0., "beyond_crown");
            if let (Some((distance, tree)), Some(parent)) = (nearest, source.as_mut()) {
                (probability, parent.shade, reason) = p.resolve(
                    distance,
                    tree.radius_m,
                    tree.height_m,
                    radius,
                    parent.cohort.damage,
                );
            }
            // One trial and one stable ID even where both niches overlap.
            // Shelter never overrides physical trunk contact.
            if p.claim == Claim::Shrub
                && reason != "trunk_contact"
                && (source.is_none()
                    || wash > 0. && (reason == "beyond_crown" || wash > probability))
            {
                probability = wash;
                reason = if p.draw < wash {
                    "admitted"
                } else {
                    "wash_draw"
                };
                source = None;
            }
            // Recruits keep their identity when the shelter changes. A
            // detached organ belongs to its source even after it lands.
            let id = if matches!(p.claim, Claim::Shrub | Claim::Fern) {
                p.id
            } else {
                keyed(
                    p.id,
                    source
                        .as_ref()
                        .ok_or(Invalid("deposit parent"))?
                        .id
                        .as_bytes(),
                )
            };
            let [face, x, z] = plot.owner;
            rows.push(Candidate {
                id: format!("ground-1/{face}/{x}/{z}/{seed}/{kind}/{id}"),
                owner: plot.owner,
                uv: p.uv,
                point,
                kind,
                radius,
                height,
                draw: p.draw,
                probability,
                reason,
                blocker: None,
                extra: layers::Evidence {
                    canopy,
                    variant: Some(variant),
                    shelter: self.shelter,
                    source,
                    ..Default::default()
                },
            });
        }
        Ok(())
    }
}
