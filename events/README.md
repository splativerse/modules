# Events

Events is a planned [Splativerse](https://github.com/splativerse/splativerse) module for tracking what happens in a world and when. This repository contains design notes only.

Consider two recordings of the same world. One skips frames and the other pauses halfway through. At the same simulation time, both should show the same sequence of events up to that point.

The first design task is to define how the graph represents time, orders simultaneous events, and replays them from a known starting state.
