# Author a browser indicator

An indicator is a Rust crate compiled to a standalone WebAssembly module.
Users import the `.wasm` locally in the chart; the browser runs it in an
isolated Worker with **no imports** (no DOM, network, storage, clock or JS).
It computes outputs from bars or order-book snapshots supplied by the host. The normative contract
is cvd-sdk [`docs/plugin-wasm-v1.md`](https://github.com/k0Iry/cvd-sdk/blob/master/docs/plugin-wasm-v1.md).

## 1. Create a standalone crate

Requires Rust 1.96+ (a crate outside this checkout does not inherit its
`rust-toolchain.toml`).

Start from the public example [`examples/range`](../examples/range/src/lib.rs):

1. Create a directory outside this checkout, e.g. `$HOME/my-range-indicator`.
2. Copy `examples/range/src/lib.rs` to its `src/lib.rs`.
3. Add `Cargo.toml` (the `rev` is the SDK pin from this repository's `Cargo.toml`):

```toml
[package]
name = "my-range-indicator"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
cvd-indicator-sdk = { git = "https://github.com/k0Iry/cvd-sdk.git", rev = "22239e0d6db6b9dd6be141ee0405c55a733d9718" }
serde_json = "1.0"

[profile.wasm-release]
inherits = "release"
panic = "abort"
opt-level = 3
lto = true
codegen-units = 1
```

4. Add `.cargo/config.toml` (required: the host rejects modules without a
   memory maximum of at most 512 MiB):

```toml
[target.wasm32-unknown-unknown]
rustflags = ["-C", "link-arg=--max-memory=536870912"]
```

5. Change the descriptor id (`ID`, `"example.range"` in the copied file) to
   your own stable namespaced id, e.g. `"myname.range"`. Keep it unchanged
   across versions.

## 2. Build and import

Run from the new crate root, not from the examples checkout. Cargo searches for
`.cargo/config.toml` from the working directory upward. A dependency's settings do
not apply to your build; an explicit `RUSTFLAGS` can override the memory limit.

```sh
rustup target add wasm32-unknown-unknown
cargo build --profile wasm-release --target wasm32-unknown-unknown
# target/wasm32-unknown-unknown/wasm-release/my_range_indicator.wasm
```

Commit the generated `Cargo.lock` and add `--locked` on subsequent builds.
No wasm-bindgen, wasm-pack or JavaScript is required. In **Indicators → Import**,
choose the file, enable it and check both outputs. The file stays in the browser.

## 3. Implement the contract

Implement `Indicator` and export it:

```rust
impl Indicator for MyType {
    type Domain = Bars; // or Book for an order-book view
    fn descriptor() -> Descriptor { /* ... */ }
    fn new(params: &ParamValues) -> Result<Self, PluginError> { /* ... */ }
    fn compute(&mut self, i: BarsInput<'_>) -> Result<SeriesSet, PluginError> { /* ... */ }
}
export_indicator!(Bars: MyType);
```

A `Book` plugin's `compute` takes `&BookSnapshot` and returns `PriceLevels`
(see `indicators/orderbook`); export it with `export_indicator!(Book: MyType)`.
To adopt this SDK, migrate older source to the new trait and rebuild. The WASM
v1 ABI is unchanged; older binaries are not deliberately rejected, but are not
a supported compatibility target.

The descriptor declares parameters, outputs, pane placement, styling and
bounded historical context. Bar indicators compute from `i.ctx` (history/live phase and
source/aggregate mode) and return exactly one value per requested bar
`i.bars[i.output_from..]`, aligned to the input.
Use `None` (JSON `null`) for unavailable points — never a fake zero or a
shorter array.

- **History is stateless:** each history request runs on a fresh instance
  built from the load-time parameters and never touches live state.
- **Live** is one persistent instance: `live_init` with a bounded window, then
  `live_update` deltas (`append`/`replace`) with a fixed revision and strictly
  consecutive `seq`. Recompute touched bars; never accumulate across a replaced
  bar.
- Invalid parameters (checked by the SDK against your descriptor) fail the load
  with `invalid_params`.
- A panic traps: the host stops the Worker and the user must re-enable the
  indicator. Return `PluginError` for expected failures.
- Limits: module 16 MiB, input/output 32 MiB, memory 512 MiB, compute deadline
  (default 5 s). Exceeding them stops the indicator, not the chart.

### Chart parameters and drawings

Bar indicators can also declare these types:

| Parameter (`ParamKind`) | Value | `ParamValues` getter |
|---|---|---|
| `Time` | whole UTC epoch seconds | `time` |
| `Price` | finite number above 0 | `price` |
| `Color` | `#RRGGBB`, delivered in lowercase | `color` |
| `AnchorPoint` | one `{time, price}` chart point | `anchor_point` |

| Output (`OutputKind`) | Return | Drawn as |
|---|---|---|
| `StyledLine` | `SeriesValues::Line` | solid, dashed or dotted line |
| `Band` | `SeriesValues::DualRange` | filled band, `fill_opacity` 0–100 |
| `Marker` | `SeriesValues::Line` | one glyph per non-null bar, at most 8 marker outputs |
| `Readout` | `SeriesValues::Line` | text only, `precision` 0–8 decimals |

- `color_param` on a line, band or marker names a declared `Color` parameter. It
  changes the drawing only, never the values.
- The host owns the form, chart picking and drawing; the plugin only receives values.
- A picked time is the last second of its candle. For an exact anchor require
  `bar.time == anchor.time`; do not silently move it to another candle. Use `>=`
  only for an explicitly defined threshold. Return `None` if required history is absent.
- On current hosts, eligible price overlays with `AnchorPoint` parameters can be
  placed temporarily via **Indicators → Place** or saved per timeframe via **Draw**.
  For geometry without a calculation, see [Drawing Tools](../README.md#drawing-tools).
- **Host requirement:** the chart must support the declared chart vocabulary. SDK and host revisions are independent. Older hosts reject a module that declares any of these types. Modules
  using only the earlier types need no change.
- The host also limits layout: 3 separate panes per indicator, and 5 panes and
  64 series across all enabled indicators. Share a pane with `pane_group`.

Full rules: cvd-sdk [chart vocabulary](https://github.com/k0Iry/cvd-sdk/blob/master/docs/plugin-api-v1.md#chart-vocabulary).

## 4. Test

Follow [`conformance/`](../conformance) as the pattern: load the built `.wasm`
with an empty import object (`WasmPlugin::load`) and assert on its responses —
valid/invalid parameters, incomplete context, both modes, append/replace,
stateless history and gaps. Then import it in the chart to check rendering.
