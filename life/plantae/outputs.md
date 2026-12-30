# Geometry, stands and debris

Continue from [growth](growth.md). All three stages consume the same plant snapshot. The numerical details below describe the reference at the revisions in the [catalog](catalog.json).

## Geometry and color

Use indexed triangles in metres, double-sided blade sheets and vertex colors. Convert sRGB swatches to linear components before mixing. Reference color factors include stylistic shading. Preserve them for comparison and distinguish them from illumination when preparing Ray materials. The reference allows intersecting stems. Geometry does not establish physical volume.

For chlorophyll, start with the pigment swatch. Blend toward #185744 by sat(2(0.48−blade)+0.8 submerged) then #879c76 by sat(0.65(1−warmth)+0.35(1−heightFactor)), with heightFactor = sat((log10(stature)+1.6)/3.6). For every pigment blend toward #bd8435 by 0.68(1−water)(1−submerged). Bark blends this green toward #713f27 by sat(1.6 wood−0.44), then #35764b by sat(1.45 succulent) and #b78a6b by bottle. Blend bark toward green by sat(0.24 order + 0.44(1−wood)). Dead laterals use #88745e, dead primaries #776859. After blade brightness, chlorophyll tips blend toward #b7d934 by 0.09 f³u. Deciduous blades blend toward #d55d13 in autumn or #9fbb3f in spring by transition × deciduous/100 × (0.47 + 0.5 rank). Multiply by 1−0.32 rest.

| Group | Construction | Preview |
|---|---|---|
| Shoots, Standing dead wood, Clonal stems | Sweep rings along the centered tangent. Start the side vector at X and project the previous side onto each normal plane. Use 12 sides for primaries, six for laterals. Cap both ends. | Four sides, open ends |
| Ribbed axes and Spines | Above rib amplitude 0.28 use 24 sides. Alternate radius by ±12% times amplitude. At every fourth vertex of an interior ring add a four-sided spine of length min(0.036 reach, 0.9 radius) and base radius 0.12 length. | Retain rib rings and omit spines |
| Blades | Single base and tip, three vertices per interior row. Six longitudinal steps, ten when submerged. | Three steps, two vertices per interior row |
| Reproductive organs | Petals, stamens, disc, hanging fruit and caps as appropriate. Revolve regular profiles with 12 sides. | Six sides on regular profiles, reduced petals, no stamens |

For each blade, use t along the blade and u across it from −1 to 1. Width w = half × sin(πt)^0.72 × (1−0.33t). At origin + direction × t × length, subtract bend × t² × length from Y and add submerged × length × 0.09 sin(5t)t to X. Rotate the side vector about the direction by twist × t × (0.49 + 2 submerged). Add side × uw and cross(side,direction) × w|u|(0.24 + 0.12 sin(8t)). Floor Y at zero. The reference emits the base directly at the origin. Brightness factors are 0.53 at the base, 0.67 + 0.53t plus 0.22 at the midrib, and 1.34 at the tip. Stem rings use 0.55 + 0.53 × point index / point count + 0.08 on odd vertices.

### Flowers, berries and nuts

Use a perpendicular based on the organ axis crossed with Y, substituting X if its absolute Y exceeds 0.91. Profile pairs below are axial height and radius in units of organ size. A zero radius makes a single pole.

- The seed modulo five selects both the petal count (five through nine) and the color (#e34749, #ffb51b, #fff1c8, #a352bf, #f45b90). Radiate petals evenly from the organ turn. Use six steps or three in preview. The petal center moves t outward and 0.19t + 0.3t² axially. Half width w = 0.04 + 0.44 sin(πt^1.5)^0.55. Give each row a center and two edges lifted by 0.29w. Multiply color by 0.39 + 0.96t.
- The gold disc follows (0,0), (0.15,0.29), (0.3,0.21), (0.36,0). Seven five-sided stamens lean radially by adding 0.27 of the radial vector to the axis before normalization. Profiles follow (0.2,0.024), (0.5,0.02), (0.51,0.046), (0.59,0). Gold is #f09a0c.
- Fruit hangs from a five-sided stem aimed along the organ direction with Y replaced by −0.48 and normalized. The stem tapers from 0.039 to 0.03 over length 1.13. Start the downward fruit 1.12 along the stem.
- Berry (#d32424) follows (0,0), (0.1,0.37), (0.39,0.51), (0.68,0.44), (0.87,0.28), (0.96,0). Nut (#a4501b) follows (0,0), (0.28,0.39), (0.74,0.33), (1.01,0). Its cap (#65411f) follows (−0.04,0), (0.12,0.38), (0.32,0.43), (0.35,0.31).

## Neighborhood

Specimen settings default to Solo, shelter on, zero years, decay on and woodDecay 1. Stand adds eight neighbors of the same lineage. Mixed varies only neighbors 1, 3, 5 and 7. Draw habit, forks and blade by rounding 100u, 100u and 10+90u. Scale stature by 0.35+1.15u, clamped to 0.025–100 m. These are per-neighbor overrides, independent of the focal plant.

Compute spacing from the focal solo expression as reach × (0.35 + 1.24(1−habit) + 0.21 spread). At angle (i−1)π/4 use radius spacing × (0.89 + 0.32u). Draw a seed after each distance. The center keeps its original seed. Grow all nine independently before resolving a single synchronous competition step.

1. Find maximum axis height and horizontal radius including shed axes. Include foliage tips estimated at origin + direction × length, subtracting bend × length from Y. Crown radius is max(0.05 reach, 0.76 maximum radius). Potential opacity = 0.16 + 0.6 sat(log10(total blades + 1)/3)(0.5+0.5 blade). For current opacity, scale 0.16 by the surviving fraction of axes and the remainder by the surviving fraction of blades. Use denominator at least one.
2. Rasterize disks at the 48 × 48 cell centers of a square three spacings wide. Sort each stack by descending height with stable ties. Multiply transmission by one minus each opacity. An individual receives transmission before its turn. Its shelter cover is one minus the product over all other plants. Average over the individual's disk hits. Use both potential and current opacity. Whole-patch cover averages one minus current transmission over the square.
3. Each other neighbor contributes max(0,1−distance/(1.65 spacing)) times activity to water demand. Use activity one for the historical pass. Water adjustment = 0.51 × shelter cover × (1−solo water) × sat(wetness/10) minus 0.086 × demand × solo water. Disabling shelter removes only the positive term.
4. Regrow each individual with its two observations. The reference inspector shows full detail for the center and reduced geometry for neighbors. Its reported change is the focal active energy minus its solo value. A production sampler must keep the same result under neighboring requests or page eviction.

## Detritus

The reference accounts in cubic metres of estimated dry volume for a continually replaced patch. Years range from 0 to 100. The input and initial stock of each pool are separate. The ledger tracks volume independently of displayed pieces.

| Pool | Volume proxy | Annual fraction for living parts | Base decay | Sample cap |
|---|---|---|---|---|
| Blades | length × half × 1.35 × min(0.001, 0.009 length) | 0.9 − 0.62 wood | 0.76 | 100 |
| Sticks | Frusta of lateral axes | 0.14(1.15 − 0.55 wood) | 0.27 × woodDecay | 24 |
| Logs | Frusta of primary axes | 0.028(1.15 − 0.55 wood) | 0.065 × woodDecay | 3 |

A segment of length L with radii a and b contributes πL(a²+ab+b²)/3. Shed parts enter initial surface stock once. Exclude retained dead wood from annual turnover. Flood fraction F = sat((wetness−60)/23). Decay activity is warmth × (0.08 + 0.92 water) × (1−0.96F) × (submerged + (1−submerged) sat(oxygen/21)), or zero with decomposition disabled.

Each year first add input, then transfer activity × base decay of the surface stock to decayed, then bury 0.003 + 0.11F of what remains. For every pool check **initial + years × input = surface + buried + decayed**. Recompute from age on a backward clock jump. This avoids accumulating debris twice.

For a bounded visual sample, divide surface stock by annual input + 0.12 initial stock, using one for a zero denominator. Multiply by 9, 2 or 0.045 for blades, sticks or logs, cap and round. Draw a source part and a random bearing. Place at distance √u × reach × (0.93−0.46 habit). Orient blades flat with zero twist and bend. Rotate branches horizontally and support each point at its radius. The inspector displays debris only for positive years. A production bare site with no biological input must never acquire litter from a shader default.
