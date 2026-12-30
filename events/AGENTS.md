# Working on Events

This is a planned provider for occurrences and consequences over time.
Read [the current scope](README.md). There is no runnable module here yet.

- Establish graph time requirements before adding event rules. Declare
  the relationships and properties each rule needs from other modules.
- Keep simulation time distinct from camera flight duration, command
  waits and playback time. Pausing a recording or skipping a rendered
  frame must leave the simulated event sequence reproducible.
- When implementation begins, document the clock, ordering and replay
  contract. Verify equivalent results from the same initial state and
  simulation times. Use the shared [programming guide](https://github.com/splativerse/splativerse/blob/main/programs/README.md)
  to collect visual evidence alongside the graph trace.
