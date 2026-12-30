# Rebuilding the reference growth model

Use the [input catalog and acceptance cases](README.md) with this implementation guide. All lengths are metres in a right-handed, Y-up local frame. Rotations are radians except for host and seasonal inputs. Treat the coefficients as the conventions of this generator revision. They are illustrative response curves.

## Expression before growth

In the equations below, sat clamps to [0,1] and mix(a,b,t) = a + t(b−a). Normalize habit, support, blade, spread, forks and storage from percent-like controls to fractions. Keep wetness on its original 0–100 scale. Evaluate historical resources first if present. Use doubles for growth.

```text
submerged = sat((wetness − 75)/25)
supply    = sat(wetness/55 × soilFactor)
water     = mix(sat(supply + waterDelta), 1, submerged)
warmth    = exp(−((temp − mix(23,15,submerged))/20)²)
pCO2_Pa   = pressure × co2 / 1000
pO2_kPa   = pressure × oxygen / 100
carbon    = max(0, pCO2_Pa − 0.21 pO2_kPa exp(0.04(temp − 25)))
air       = carbon/(carbon + 17 + 0.65 pO2_kPa) × pO2_kPa/(pO2_kPa + 1.5)
gas       = mix(air, 0.54, submerged)
usable    = dot(spectrum, pigmentResponse) × light × transmission
I         = usable/(usable + 310)
E         = sat(1.57 sqrt(gas × I × warmth) × (0.17 + 0.83 water))
reach     = stature × (0.12 + 0.88 E) × (1 − 0.18 submerged)
wood      = support × (1 − submerged)
S         = storage × (1 − submerged)
succulent = S × sat(2(0.8 − support))
bottle    = S × sat(2.5(support − 0.52))
lift      = mix(0.05 + 0.95 habit, 0.9, submerged)
branch    = forks × (0.38 + 0.62 E) × (1 − 0.45 submerged)
width     = blade × (0.47 + 0.53 water) × (1.17 − 0.29 I)
```

Soil factors are Rock 0.41, Sand 0.57, Loam 1 and Clay 0.79. The [catalog](catalog.json) gives response and photon arrays in order of 400–500, 500–600, 600–700 and 700–750 nm. Each pigment also has a packed sRGB color. For a specimen with a history, use historical E for structure. Update water, usable light and active energy from current resources before applying seasonal state. The atlas can draw an organism even with poor growing conditions. Its minimum vigor of 0.12 must never seed a sterile host.

## Reproducible attachment order

The reference uses Mulberry32. Advance the unsigned state by 0x6d2b79f5 modulo 2³² per draw. For state x, let t = (x XOR (x >>> 15)) × (x OR 1). Replace t by t XOR (t + (t XOR (t >>> 7)) × (t OR 61)). Return unsigned(t XOR (t >>> 14))/2³². Use 32-bit wraparound and logical shifts. Use floor(u × 2³²) for a child seed. Numerical rounding of positive counts follows JavaScript Math.round.

| Stream | First state | Draw order |
|---|---|---|
| Individual | seed | Phase, then per primary tilt, nonfirst length and shoot seed |
| Shoot | Child seed | Wave, two turns per segment, optional branch count draw, then child position, angle, azimuth, length and child seed per lateral. Create blades after recursion. |
| Buds | seed XOR 0x8174 | Terminal selection, size, then rotation for ordinary buds |
| Condition | seed XOR 0x92353 | Two draws per axis and one per blade, including detached descendants |
| Debris | seed XOR 0xa0be | Source item, bearing, distance, orientation and tint |
| Neighborhood | Fresh stream from seed | Variation on mixed neighbors, then distance and individual seed |

Allocate a durable birth key from the root identity and pre-pruning parent path with an ordinal for each organ. The original post-pruning array indices serve only as references inside one snapshot. Preserve the original parent and node on detached material before compacting arrays. A new attachment scheme must survive leaf fall, an empty view and a later replay.

## Shoots and connectors

1. Choose phase 2πu and use 2.39996323 radians between successive primary directions. The primary count is 1 + round(12(1−habit)²). A runner or rhizome first gets one connector at Y = 0.012 or −0.075 times reach. Connector X values are spaced by 0.37 reach about the center. Z is 0.14 reach × sin(phase + 1.4i). Its radius is 0.018 reach. Prepend an extra point at X = −0.27 reach, Z = 0 for one primary. Attach each shoot at its exact connector point. Other primaries start at the origin.
2. The direction has polar tilt (1−lift) × (0.4 for clones, 1.56 otherwise) × (0.56 + 0.58u). First length equals reach. Later lengths multiply it by 0.53 + 0.49u. Let B = succulent¹⁰ × (1−0.84 sat((log10(stature)+1.6)/3.6)). Base radius divided by length is 0.006 for vines, otherwise 0.006 + 0.019 wood + 0.018(1−blade)(1−wood) + 0.085 S² + 0.21 B.
3. Append each axis before its children. An axis carries parent index, node, order, points, radii, color, optional connector kind, ribs and dead flag. Segment counts for orders 0, 1, 2 and 3 are 18, 10, 5 and 5. A primary climber uses 56. Keep the segment draws on climbers even though their positions are overridden. Use the basis perpendicular to the heading by crossing it with Y, or X when |heading.y| ≥ 0.95. Rotate this side about the heading by the azimuth, then combine heading × cosine and side × sine of the deflection.
4. Wave = 6.28u. At normalized distance t, bend by u × (0.055 + 0.21(1−wood)) × (1−0.92 S), multiplying by 1−0.73 habit on primaries. Azimuth is 6.28 times the next draw. Add to Y either 0.045 lift − 0.02 for laterals or 0.055(lift−0.43) − 0.064t(1−wood) for primaries. First-order arms add succulent times 0.025 for the first two steps and 0.54 thereafter. Add submerged × (0.16 cos(7t+wave), 0, 0.07 sin(9t+wave)). Normalize and advance by one step. Floor Y at the lesser of half a step and base radius × (1−0.9t). Climbers override with origin + length × (0.044(cos(6πt)−1), 0.67t, 0.044 sin(6πt)).
5. Radius is base times 0.07 + 0.93(1−t)^0.79, with a 1.09 multiplier on the first primary step. For orders 0 and 1, blend toward 1−0.08t−0.88t¹⁴+0.8 B sin(πt) by sat(1.6 succulent). On primaries blend again toward 1−0.21t−0.75t¹⁰ by bottle. Lower orders carry succulent as rib amplitude.

### Branches

Stop at orders 0, 1, 2 or 3 as branch crosses 0.09, 0.32 and 0.59. Capacities before that cutoff are (7 + 24 habit²)/√primaries, 6 and 3.2. Count = floor(capacity × branch × (1−0.64 bottle) × (1−0.5 succulent) + u + 0.72). Use no count draw at the cutoff.

For child i of n let f = (i + 0.3 + 0.38u)/n. Interpolate from mix(0.06 + 0.32 wood × habit, 0.84, bottle) to 0.96−0.37 succulent along primary axes, or from 0.13 to 0.96 on laterals. Round to a node excluding both ends. Use the incoming tangent. Deflect by (0.23 + 1.34 spread)(0.85 + 0.32u)(1−0.29f), with azimuth wave + phase + golden angle × i + 0.39u from the next draw. Floor Y at −0.22 and blend it toward 0.12 + 0.2f by bottle for a primary parent. Normalize.

The envelope blends a round crown 0.5 + 0.53 sin(2.7f + 0.24) toward a cone 1.01−0.86f by sat(3.58(habit−0.72)). Multiply by 0.32 + 0.23u on laterals or (0.77−0.54 habit³)(0.77 + 0.46u) on primaries. On primaries blend the result first toward 0.44 by bottle and then toward 0.9−0.47f by succulent. Multiply by parent length. The child radius is min(0.59 parent node radius, child length × (0.019 + 0.008 wood)). On primaries blend this toward node radius × (0.66−0.45 bottle) by S.

### Blades and reproductive sites

Skip blades at blade = 0 and when a shoot has more than two children and order below maximum−1. Climbers on primary axes and shoots with succulent > 0.32 use twice the segment count. Otherwise terminal shoots use round((5+8E)(1.37−0.52 blade)) and nonterminals use four. Space them from 0.13 for terminal or succulent shoots, 0.69 otherwise, to 1. For blade k interpolate at (k+1)/count and call that fraction f. Attach at ceil(f × segment count).

Deflect the tangent by (1.46−0.94f)(0.78+0.4u) at wave + phase + golden angle × k. Blend Y floored at −0.38 toward 0.75 by 0.64 submerged. Normalize. Use the perpendicular as before with X fallback above 0.98 and rotate by 1.48(u−0.5). Scale = (0.65+0.58u)(1.24−0.5f). The next draw varies brightness by 0.28 + 0.73u + 0.24f. Chlorophyll consumes one additional tip tint draw. The last two draws control bend and twist.

```text
spray   = reach × (0.049 + 0.042 E) × (0.7 + 0.3 wood)
normal  = max(spray, shootLength × (0.32 + 0.36 blade + 0.36 submerged))
          × scale × (1 if terminal else 0.49)
length  = mix(normal, reach × 0.067 × scale, sat(2.1 succulent))
          or shootLength × 0.097 × scale for a climbing primary
half    = length × (0.035 + 0.32 width^1.54 + 0.085 wood × habit) × (1−0.69 submerged)
bend    = (0.18 + 0.39u)(1−0.7 wood)(1−1.55 submerged)
twist   = 2u−1
```

For reproduction other than None, take up to 56 stratified samples of terminal axes in insertion order. Index floor((i+u) × available/count). Blend each end tangent 52% toward up, normalize and take size = reach × (0.044 + 0.11/√count)(0.8 + 0.4u). Turn by 6.28u. Selected climbing primaries instead use every sixth node from 6 onward, size 0.044 reach and radial orientation along the helix with Y = 0.12 before normalization. They still consume the size draw. Bud position is independent of the display choice.

## Seasonal state and damage

Convert latitude and phase to radians. With declination D = asin(sin(tilt)sin(phase)), set a = sin(latitude)sin(D), b = cos(latitude)cos(D). Day length is 24/π × acos(clamp(−a/b,−1,1)). When b < 1e−12, return 12 hours if |a| < 1e−12, otherwise 24 for positive a and 0 for negative a. Amplitude A = |sin(latitude)|sin(tilt). Seasonal temperature is temp − 32(A−a).

Rest is the greater of sat((11.75−daylight)/3) and sat((9−seasonal temperature)/8). Autumn means cos(phase)sin(latitude) < 0. Transition = sat(4A) × sat(1−|daylight−12|/3.5). Leaf loss fraction = deciduous/100 × max(rest, transition × (0.29 in autumn or 0.52 otherwise)). Active energy = E × (1−rest)(1−damage), with damage = dieback/100.

Apply damage to the completed structure. First-order threshold = 0.68 × attachment fraction + 0.32u. Other orders consume a draw for 0.55 + 0.45u. Death propagates from the parent, from total damage, or from exceeding the threshold on a lateral. Detach dead laterals when u^(1/max(1,order)) ≥ retention/100. Detach all descendants of detached parents. Retain primary stems. Keep one draw per blade and shed it if its parent died, its rank falls below loss or it sits on a primary and rank is below damage. Hide buds on dead parents or at rest ≥ 0.85. Remap surviving parent indices once.

Report state in precedence order. Total damage gives Standing dead, complete rest gives Dormant, positive damage gives Partial dieback. For transition > 0.4 with positive deciduousness use Senescing or Leafing out. Lesser rest gives Slowing or Waking. Otherwise use Active.

See [geometry, stands and debris](outputs.md) for the material and neighborhood stages.
