# cvd-indicators

Public CVD, Flow and Order Book indicators and the Drawing Tools package for the CVD browser chart, built with the [public SDK](https://github.com/k0Iry/cvd-sdk). Each one is a single `.wasm` file that you import in your
browser — no plugin is installed or run on the server.

## Use

1. Download the latest published `master` build (the rolling [`dev` pre-release](https://github.com/k0Iry/cvd-indicators/releases/tag/dev)):
   - [`cvd_indicator_cvd.wasm`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_cvd.wasm) — cumulative volume delta line in its own pane.
   - [`cvd_indicator_cvd_anchored.wasm`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_cvd_anchored.wasm) — optional companion: CVD since the UTC day or week start (Monday 00:00 UTC), `cum(bar) − cum(boundary)`, where the boundary value is the host-supplied period reference (`context.periods`): the same scope's established cumulative (source `cvd_usdt` / aggregate `ac`) of the exact canonical bar ending at `start − 1`. No warm-up, so `utc_week` works on every timeframe including 1m (one boundary lookup per period, never a week of bars). If the boundary bar is absent, invalid or unknown, the period stays empty (never 0, never inferred from an earlier bar); an unavailable lookup leaves the indicator waiting rather than showing a guess. Requires a cvd-core host with period references. The plain CVD line is unchanged.
   - [`cvd_indicator_flow.wasm`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_flow.wasm) — per-bar delta histogram, buy/sell range and total volume.
   - [`cvd_indicator_orderbook.wasm`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_orderbook.wasm) — live price ladder for the BTC/ETH spot and perpetual sources the server offers (Binance, Coinbase): rows per side, optional price grouping (exact decimal buckets: bids round down, asks up) and base or quote (notional) units. An optional tick group (`off`/1/5/10 × the exchange tick size of the current market) takes precedence over the manual price group while selected, without changing it: `off` resumes the stored manual group (or exact levels at 0). If the market's tick size is unavailable, tick grouping reports an error rather than falling back to the manual group. It shows resting displayed liquidity of the selected source only, within the supplied depth (upstream limits apply; unknown beyond it), and hides all levels while the book is syncing or stale.
   - [`drawing_tools.wasm`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/drawing_tools.wasm) — nine drawing tools, from trend lines to risk and reward zones. See [Drawing Tools](#drawing-tools).
2. Optional: compare the downloaded files with [`SHA256SUMS`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/SHA256SUMS); [`manifest.json`](https://github.com/k0Iry/cvd-indicators/releases/download/dev/manifest.json) names the source commit.
3. In the chart click **Indicators → Import**, choose the file, then enable it. Drawing Tools has nothing to enable: its tools appear in **Draw**.

Imported indicators and their settings are stored in your browser for that
site. If you clear site data or switch browser, import them again. CVD and Flow
have no parameters.

Upgrading: deeper book input (up to 5000 levels per side) needs an Order Book
built against the updated SDK — download/rebuild it and import it again.
Updating the server alone does not replace the plugin stored in your browser.

`dev` updates after successful CI if that commit is still the latest on `master`.
Download links may briefly return 404 during replacement; retry. For a fixed
version, choose a `vX.Y.Z` tag on the [releases page](https://github.com/k0Iry/cvd-indicators/releases).
Version v0.1.0 predates Order Book.

`cvd_indicator_example_range.wasm` in the same release is an **author example**
(rolling high/low midline and range width). Regular users don't need it.

## Drawing Tools

`drawing_tools.wasm` is published with the indicators. Import it once and choose a tool in **Draw**.
It needs a chart that supports drawing geometry; an older one refuses the file and changes nothing.

Importing it again replaces the package and removes the drawings of this session, so save a
screenshot first. Drawings are not kept across a reload either; the package is.

To change a tool, edit [its declaration](examples/drawing-tools/src/lib.rs) and build the package from this repository root:

```sh
cargo test --locked --manifest-path examples/drawing-tools/Cargo.toml
cargo build --locked --manifest-path examples/drawing-tools/Cargo.toml --release --target wasm32-unknown-unknown
```

Your build is `examples/drawing-tools/target/wasm32-unknown-unknown/release/drawing_tools.wasm`.
It is a standalone crate with its own lock file; the release builds the same source with the same
locked dependencies. See the [geometry guide](https://github.com/k0Iry/cvd-sdk/blob/master/docs/drawing-geometry.md).

## Build or write your own

Indicators are Rust crates compiled to `wasm32-unknown-unknown` against the
public SDK pinned in `Cargo.toml`. To build this repository's modules:

```sh
cargo build --locked --profile wasm-release --target wasm32-unknown-unknown \
  -p cvd-indicator-cvd -p cvd-indicator-cvd-anchored -p cvd-indicator-flow -p cvd-indicator-orderbook -p cvd-indicator-example-range
# target/wasm32-unknown-unknown/wasm-release/cvd_indicator_{cvd,cvd_anchored,flow,orderbook,example_range}.wasm
```

Local checks: `scripts/public-gate.sh /tmp/cvd-public-gate` (needs Rust, Node 22
and `jq`). The real-Chromium smoke runs only when `CVD_WASM_HOST_DIR` points to a
cvd-core host bundle; set `CVD_REQUIRE_BROWSER=1` to fail instead of skip.
CI uses a [frozen ABI v1 reference host](https://github.com/k0Iry/cvd-sdk/releases/tag/abi-v1-host-944c09a): three checksum-verified files from revision `944c09a63d13dc8bca5c0cac724ae9992e78ba7d`, published as a cvd-sdk pre-release. It is a fixed reference, not the current host, and is independent of the SDK crate pin. No host checkout or container image is required.
Formal releases come from `vX.Y.Z` tags on `master`.

To write your own indicator, follow the [authoring guide](docs/authoring.md).

## License

Apache-2.0 (see `LICENSE`).
