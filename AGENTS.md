# Working on Structures

The [README](README.md) describes the intended module boundaries. Run
`cargo test --locked` and the marker check there for scene attachment changes.

- Give authored assets local dimensions, frames and places. Keep placement
  separable from the rules that could generate a settlement or habitat.
  A missing builder population must leave an authored asset inspectable.
- Declare requirements for each generator. Preserve the distinction
  between absent data and an evaluated site with no suitable builders.
- Verify placement and representation independently. A useful first
  comparison is one asset in a local gallery and attached to a moving frame.
  Use the shared [programming guide](https://github.com/splativerse/splativerse/blob/main/programs/README.md)
  for recording evidence. Document runnable checks when a provider lands.
