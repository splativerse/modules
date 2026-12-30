# What survives when a blade becomes an ellipse?

The reference uses the same flowering lineage as the [5158/p3 walk](https://github.com/splativerse/splativerse/blob/main/docs/reference/milestone-6.md#one-root-through-orbit-and-restart).
Each ribbon is one blade or petal. The stem, flower disc and stamens keep all
675 triangles. Only the other 456 triangles change. These are orthographic
CPU projections of the 0.8 m prototype. The captured plant was 0.721 m tall.

## Where the pieces meet

![Two views of the source and one, two and three pieces per ribbon. The joins have narrow waists.](exact.png)

Each ellipse ends in a point. In the lower right leaf viewed from above,
three such ellipses make a chain with pinched joints. Summing their areas
would miss that error.

![The same projections with extra overlap at internal joins.](overlap.png)

In the second trial each **internal** end extends an extra quarter of
the interval length. The outer ends stay put. The blade reads more
continuously from above. From the side, sharp turns can still leave
a spur. The trial changes drawn support in the comparison only. Use
the source area once when accumulating optical depth. An opaque depth
buffer hides overlap, while adding independent translucent splats
there can overstate density.

## Results

Eight lineages each had four views. These are medians over the 32
projections. The size is the scale of an upright 0.8 m stem on the
image plane. A tilted plant can project to a shorter height.

| Pixels | One ellipse | Two separate | Two overlapping | Three separate | Three overlapping |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 384 | 83.66% | 84.89% | 87.79% | 86.92% | 90.39% |
| 96 | 85.23% | 85.52% | 88.50% | 87.37% | 90.91% |
| 48 | 86.78% | 86.65% | 89.61% | 88.57% | 91.70% |
| 24 | 89.16% | 88.83% | 91.57% | 90.48% | 93.69% |
| 12 | 91.72% | 91.74% | 93.78% | 92.70% | 95.41% |

For the three-piece fit at 24 pixels, median missed coverage dropped
from 5.96% to 2.33% of source area. Extra coverage stayed near 4%.
The lowest overlap score after the change was 89.86%. The two-piece
version lost a little overlap in two of the 32 views at 12 pixels.

Lighting uses a two-sided diffuse response to one fixed direction
plus ambient light. The flat control uses the normalized sum of
the two end normals. The gradient interpolates those normals over
the drawn length and normalizes before shading. At 24 pixels and
one ellipse, the mean absolute linear RGB error on shared coverage
fell from 0.01664 to 0.01325. With three overlapping pieces it
changed from 0.01160 to 0.01140. The lighting comparison excludes
coverage errors.

Keep the original mesh up close. Three overlapping ellipses are worth
testing for curved ribbons in the middle distance. At small sizes a
single ellipse with a shading gradient is a candidate. Projected
thresholds need motion, shadow, GPU and memory comparisons in Ray.
The exercise leaves the live mesh and its current distance path intact.

## Reproduce

From the Life checkout, choose a new output folder. The script uses
Bash, a C++20 compiler, Python 3, NumPy and Pillow. IBM Plex Sans or
DejaVu Sans is needed for captions.

```sh
bash plantae/review/run.sh /tmp/plantae-review
```

The script compiles [the projector](project.cpp) and writes two PNGs,
tables and CSV files. [The comparison](compare.py) averages premultiplied
RGB and opaque coverage over fixed pixel blocks before measuring.
Silhouette overlap is summed minimum coverage divided by summed maximum
coverage. Missed and extra area use the reference's total coverage as
denominator. The full-image colour error uses a black backing and the
same denominator. Each CSV row preserves the camera angles, lineage,
piece budget, shading mode, counts and errors. The PNGs use the endpoint
lighting and a dark backing. They show two crops of one lineage.
