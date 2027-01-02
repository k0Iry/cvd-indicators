# cvd-indicators

Download individual `.wasm` files for a CVD chart. They run in your browser.
No Rust installation or server access is needed to **use** a plugin.

## Use

1. Pick the files you need from the rolling [dev pre-release](https://github.com/k0Iry/cvd-indicators/releases/tag/dev):

   | File | What it adds |
   | --- | --- |
   | [CVD](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_cvd.wasm) | Cumulative volume delta in its own pane |
   | [Flow](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_flow.wasm) | Delta bars, buy/sell range and total volume |
   | [Anchored CVD](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_cvd_anchored.wasm) | CVD since the start of the UTC day or week |
   | [Order Book](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_orderbook.wasm) | Live bid and ask ladder for the selected source |
   | [Drawing Tools](https://github.com/k0Iry/cvd-indicators/releases/download/dev/drawing_tools.wasm) | Nine tools including trend lines, channels and risk/reward zones |

2. Check your files against the matching [SHA256SUMS](https://github.com/k0Iry/cvd-indicators/releases/download/dev/SHA256SUMS).
   [manifest.json](https://github.com/k0Iry/cvd-indicators/releases/download/dev/manifest.json) identifies the source commit.
3. Choose **Indicators → Import**, select the file and enable the indicator.
   For Drawing Tools, open **Draw** instead (**More → Draw** on small screens).

The site remembers imports and settings in this browser profile. To update a plugin,
import the newer file. Updating the server alone does not replace installed files.
Clearing site data removes imports and drawings. CVD and Flow need no parameters.

### Reading the data

- **Anchored CVD** subtracts the cumulative value on the exact bar ending one second
  before midnight UTC (Monday for weeks). The host supplies that reference for the
  same scope (`cvd_usdt` for Source, `ac` for Agg), so even 1m charts need no week-long
  warm-up. This requires `context.periods`. A missing or invalid boundary leaves the
  period empty; a pending lookup waits. Neither is zero. Plain CVD is unaffected.
- **Order Book** shows displayed liquidity for one source, even with Agg on. The ladder
  clears while syncing or stale. Depth beyond what the exchange supplied is unknown.
  Select base or quote units. Price groups round bids down and asks up. A tick group
  (1, 5 or 10 ticks) overrides the manual group; **off** restores it (0 = exact prices).
  A missing tick size is an error, not a fallback. For up to 5,000 levels per side,
  reimport an Order Book built with deeper-book support.

## Drawing Tools

On hosts with a local drawing workspace, drawings survive a reload and follow the
same instrument and Source/Agg mode across timeframes. Compatible style updates keep
saved drawings. An incompatible replacement is rejected if it would change them.
Confirming removal deletes the package's saved drawings across markets.

Older hosts may only keep drawings until reload. Export a screenshot before upgrading
from a session-only host. A host without geometry support rejects the file.

To change a tool, edit [its declaration](examples/drawing-tools/src/lib.rs) and build the package from this repository root:

```sh
cargo test --locked --manifest-path examples/drawing-tools/Cargo.toml
cargo build --locked --manifest-path examples/drawing-tools/Cargo.toml --release --target wasm32-unknown-unknown
```

Your build is `examples/drawing-tools/target/wasm32-unknown-unknown/release/drawing_tools.wasm`.
It is a standalone crate with its own lock file; the release builds the same source with the same
locked dependencies. See the [geometry guide](https://github.com/k0Iry/cvd-sdk/blob/master/docs/drawing-geometry.md).

## Build or write your own

For a new plugin, follow the [authoring guide](docs/authoring.md). The optional
[range example](https://github.com/k0Iry/cvd-indicators/releases/download/dev/cvd_indicator_example_range.wasm)
plots a rolling midline and range width.

To build this workspace, use the pinned Rust toolchain and [SDK](https://github.com/k0Iry/cvd-sdk).
Run from the repository root so Cargo reads `.cargo/config.toml`:

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --profile wasm-release --target wasm32-unknown-unknown \
  -p cvd-indicator-cvd -p cvd-indicator-cvd-anchored -p cvd-indicator-flow -p cvd-indicator-orderbook -p cvd-indicator-example-range
# target/wasm32-unknown-unknown/wasm-release/cvd_indicator_{cvd,cvd_anchored,flow,orderbook,example_range}.wasm
```

Check with `bash scripts/public-gate.sh ../cvd-public-gate` (Rust, Clippy, Bash and
`jq`). For the Chromium smoke test, also use Node 22, Chromium and set
`CVD_WASM_HOST_DIR` to the host bundle. Set `CVD_REQUIRE_BROWSER=1` to require it.
CI uses a [frozen ABI v1 host](https://github.com/k0Iry/cvd-sdk/releases/tag/abi-v1-host-944c09a),
not the live app or the SDK dependency. No host checkout or image is required.

## Releases

`dev` tracks the last published build, not necessarily the tip of `master`. Publication
requires successful CI and a current tip. Retry a temporary 404 during replacement.
For a fixed version use a [release tag](https://github.com/k0Iry/cvd-indicators/releases)
(`vX.Y.Z` on `master`); v0.1.0 predates Order Book.

## License

Apache-2.0 (see `LICENSE`).
