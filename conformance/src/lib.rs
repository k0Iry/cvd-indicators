//! cvd-wasm v1 conformance for the public browser indicator modules.
//!
//! [`WasmPlugin`] loads a REAL `wasm32-unknown-unknown` artifact (built with
//! `--profile wasm-release`) with an empty import object and drives exactly
//! the exports a browser host uses: `cvd_alloc` -> copy -> call -> copy the
//! result slot -> `cvd_dealloc`. No server runner and no native library is
//! needed. [`corpus`] is the shared deterministic request script also replayed
//! by the direct-Node and real-Chromium (actual cvd-core host) harnesses and by
//! the temporary `#[ignore]`d native-oracle parity test.

pub mod dist;

use cvd_indicator_sdk::{
    bar_period_start, tf_seconds, HistoryRequest, InputBar, LiveInit, LiveOp, LiveUpdate, Mode,
    PeriodBaseline, PeriodKind, Scope,
};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use wasmi::{Engine, Instance, Linker, Memory, Module, Store, TypedFunc};

pub const OP_HISTORY: u32 = 1;
pub const OP_LIVE_INIT: u32 = 2;
pub const OP_LIVE_UPDATE: u32 = 3;
pub const STATUS_OK: i32 = 0;
pub const STATUS_ERROR: i32 = 1;
pub const STATUS_INVALID_ARGUMENT: i32 = 3;

/// The public allowlist: (cargo package, wasm file, descriptor id).
pub const PUBLIC: [(&str, &str, &str); 5] = [
    ("cvd-indicator-cvd", "cvd_indicator_cvd.wasm", "cvd"),
    (
        "cvd-indicator-cvd-anchored",
        "cvd_indicator_cvd_anchored.wasm",
        "cvd_anchored",
    ),
    ("cvd-indicator-flow", "cvd_indicator_flow.wasm", "flow"),
    (
        "cvd-indicator-example-range",
        "cvd_indicator_example_range.wasm",
        "example.range",
    ),
    (
        "cvd-indicator-orderbook",
        "cvd_indicator_orderbook.wasm",
        "orderbook",
    ),
];
/// Drawing packages published beside the indicators: (cargo package, crate
/// directory, wasm file, package id). Each is a standalone crate with its own
/// lock file and `release` profile. It declares tools and computes nothing, so
/// the indicator corpus does not apply to it.
pub const DRAWINGS: [(&str, &str, &str, &str); 1] = [(
    "drawing-tools",
    "examples/drawing-tools",
    "drawing_tools.wasm",
    "drawing_tools",
)];

/// Every published `.wasm` file: the indicators, then the drawing packages.
pub fn release_wasm() -> Vec<&'static str> {
    let indicators = PUBLIC.iter().map(|p| p.1);
    indicators.chain(DRAWINGS.iter().map(|d| d.2)).collect()
}
/// Order-book operation (`BookSnapshot` body, `PriceLevels` result).
pub const OP_BOOK: u32 = 4;
/// Incremental order-book operation (`BookDelta` body, `PriceLevels` result);
/// only for a plugin whose descriptor declares `context.book_delta`.
pub const OP_BOOK_UPDATE: u32 = 5;

/// Directory of the wasm-release artifacts: `CVD_WASM_DIR`, else
/// `$CARGO_TARGET_DIR|<workspace>/target` + `wasm32-unknown-unknown/wasm-release`.
/// Build first: `scripts/public-gate.sh <OUT>` (packages into `<OUT>/dist`) or the
/// `package` binary; see README "Testing".
pub fn wasm_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("CVD_WASM_DIR") {
        return PathBuf::from(d);
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("target"))
        .join("wasm32-unknown-unknown/wasm-release")
}

pub fn wasm_bytes(file: &str) -> Vec<u8> {
    let p = wasm_dir().join(file);
    std::fs::read(&p).unwrap_or_else(|e| {
        panic!("{}: {e}; build with `cargo build --locked --profile wasm-release --target wasm32-unknown-unknown --workspace --exclude cvd-indicators-conformance`", p.display())
    })
}

/// One instantiation of a real plugin module (one browser Worker equivalent).
pub struct WasmPlugin {
    store: Store<()>,
    memory: Memory,
    alloc: TypedFunc<i32, i32>,
    dealloc: TypedFunc<(i32, i32), ()>,
    describe: TypedFunc<(), i32>,
    create: TypedFunc<(i32, i32), i32>,
    invoke: TypedFunc<(i32, i32, i32), i32>,
    destroy: TypedFunc<(), ()>,
    rptr: TypedFunc<(), i32>,
    rlen: TypedFunc<(), i32>,
    pub abi: i32,
    pub exports: Vec<String>,
}

impl WasmPlugin {
    pub fn load(bytes: &[u8]) -> Self {
        let engine = Engine::default();
        let module = Module::new(&engine, bytes).expect("valid wasm module");
        assert_eq!(module.imports().count(), 0, "plugin must have no imports");
        let exports = module.exports().map(|e| e.name().to_string()).collect();
        let mut store = Store::new(&engine, ());
        // Empty import object, exactly like the browser Worker.
        let linker = Linker::<()>::new(&engine);
        let inst: Instance = linker
            .instantiate_and_start(&mut store, &module)
            .expect("instantiate");
        let f = |s: &Store<()>, n: &str| {
            inst.get_func(s, n)
                .unwrap_or_else(|| panic!("missing export {n}"))
        };
        macro_rules! t {
            ($n:literal) => {
                f(&store, $n)
                    .typed(&store)
                    .unwrap_or_else(|e| panic!("{}: {e}", $n))
            };
        }
        let abi_f: TypedFunc<(), i32> = t!("cvd_wasm_abi_version");
        let mut me = Self {
            memory: inst.get_memory(&store, "memory").expect("exported memory"),
            alloc: t!("cvd_alloc"),
            dealloc: t!("cvd_dealloc"),
            describe: t!("cvd_describe"),
            create: t!("cvd_create"),
            invoke: t!("cvd_invoke"),
            destroy: t!("cvd_destroy"),
            rptr: t!("cvd_result_ptr"),
            rlen: t!("cvd_result_len"),
            store,
            abi: 0,
            exports,
        };
        me.abi = abi_f.call(&mut me.store, ()).unwrap();
        me
    }

    pub fn file(file: &str) -> Self {
        Self::load(&wasm_bytes(file))
    }

    fn result(&mut self) -> Vec<u8> {
        let p = self.rptr.call(&mut self.store, ()).unwrap() as u32 as usize;
        let n = self.rlen.call(&mut self.store, ()).unwrap() as u32 as usize;
        let mem = self.memory.data(&self.store);
        assert!(
            p.checked_add(n).is_some_and(|e| e <= mem.len()),
            "result region out of bounds"
        );
        mem[p..p + n].to_vec()
    }

    fn with_input(
        &mut self,
        input: &[u8],
        call: impl FnOnce(&mut Self, i32, i32) -> i32,
    ) -> (i32, Vec<u8>) {
        let (ptr, len) = if input.is_empty() {
            (0, 0)
        } else {
            let ptr = self
                .alloc
                .call(&mut self.store, input.len() as i32)
                .unwrap();
            assert_ne!(ptr, 0, "cvd_alloc failed");
            self.memory
                .write(&mut self.store, ptr as u32 as usize, input)
                .expect("input in bounds");
            (ptr, input.len() as i32)
        };
        let status = call(self, ptr, len);
        let out = self.result(); // copy BEFORE dealloc (result slot lifetime)
        if len > 0 {
            self.dealloc.call(&mut self.store, (ptr, len)).unwrap();
        }
        (status, out)
    }

    pub fn describe(&mut self) -> (i32, Vec<u8>) {
        let s = self.describe.call(&mut self.store, ()).unwrap();
        (s, self.result())
    }
    pub fn create(&mut self, params: &[u8]) -> (i32, Vec<u8>) {
        self.with_input(params, |m, p, l| {
            m.create.call(&mut m.store, (p, l)).unwrap()
        })
    }
    pub fn invoke(&mut self, op: u32, body: &[u8]) -> (i32, Vec<u8>) {
        self.with_input(body, |m, p, l| {
            m.invoke.call(&mut m.store, (op as i32, p, l)).unwrap()
        })
    }
    pub fn destroy(&mut self) {
        self.destroy.call(&mut self.store, ()).unwrap()
    }
    pub fn memory_bytes(&self) -> usize {
        self.memory.data(&self.store).len()
    }
    pub fn memory_max_pages(&self) -> Option<u64> {
        self.memory.ty(&self.store).maximum()
    }
}

pub fn scope(mode: Mode) -> Scope {
    Scope {
        exchange: "binance".into(),
        market: "spot".into(),
        symbol: "BTC".into(),
        tf: "1m".into(),
        mode,
    }
}

/// Synthetic loopback bar. `cvd`/`ac` are deliberately NOT the running sum of
/// the deltas, so a projection can be told apart from a recomputation.
pub fn bar(i: i64) -> InputBar {
    let f = i as f64;
    let price = 30_000.0 + 50.0 * (f / 7.0).sin();
    let (buy, sell) = (5_000.0 + 1_000.0 * (f / 3.0).sin(), 5_000.0);
    InputBar {
        time: 1_700_000_040 + 60 * i,
        po: price - 1.0,
        ph: price + 5.0,
        pl: price - 5.0,
        price_close: price,
        apo: price + 9.0,
        aph: price + 15.0,
        apl: price + 5.0,
        apc: price + 10.0,
        cvd_usdt: 1_000_000.0 + 37.0 * f,
        ac: -2_000_000.0 - 11.0 * f,
        delta_usdt: buy - sell,
        ad: 2.0 * (buy - sell),
        bvb: buy / price,
        abvb: 2.0 * buy / price,
        svb: sell / price,
        asvb: 2.0 * sell / price,
        buy_volume_usdt: buy,
        agb: 2.0 * buy,
        sell_volume_usdt: sell,
        ags: 2.0 * sell,
        trades: 10 + i as u64,
    }
}

/// Bars that exercise binary64 transport (non-representable decimals, huge,
/// tiny/subnormal magnitudes, true zeros) and the Flow nullable contract
/// (true zero, unreconciled source, aggregate-only mismatch, fp noise).
pub fn edge_bars(n: i64) -> Vec<InputBar> {
    let mut v: Vec<InputBar> = (0..n).map(bar).collect();
    for (i, b) in v.iter_mut().enumerate() {
        match i % 9 {
            1 => {
                b.buy_volume_usdt = 0.0;
                b.sell_volume_usdt = 0.0;
                b.delta_usdt = 0.0;
            }
            2 => b.delta_usdt += 5.0,
            3 => b.ad += 1000.0,
            4 => {
                b.buy_volume_usdt = 1_000_000.0;
                b.sell_volume_usdt = 400_000.0;
                b.delta_usdt = 600_000.000_5;
            }
            5 => {
                b.cvd_usdt = 0.1 + 0.2;
                b.ac = -1.0e15 - 0.3;
                b.ph += 1.0e-9;
            }
            6 => {
                b.cvd_usdt = 4.9e-324;
                b.ac = -0.0 + 2.2250738585072014e-308;
                b.apc = 123_456_789.123_456_78;
            }
            7 => {
                b.cvd_usdt = 9.007_199_254_740_993e15;
                b.ac = 1.0 / 3.0;
            }
            _ => {}
        }
    }
    v
}

#[derive(Clone, Debug)]
pub struct Step {
    pub label: String,
    pub op: u32,
    pub body: String,
}

#[derive(Clone, Debug)]
pub struct Case {
    pub name: String,
    pub package: &'static str,
    pub wasm: &'static str,
    pub params: String,
    pub steps: Vec<Step>,
}

fn hist(label: &str, mode: Mode, from: usize, bars: &[InputBar], rev: u64) -> Step {
    let body = serde_json::to_string(&HistoryRequest {
        scope: scope(mode),
        revision: rev,
        output_from: from,
        bars: bars.to_vec(),
        periods: None,
    })
    .unwrap();
    Step {
        label: label.into(),
        op: OP_HISTORY,
        body,
    }
}
fn init(label: &str, mode: Mode, bars: &[InputBar], rev: u64) -> Step {
    let body = serde_json::to_string(&LiveInit {
        scope: scope(mode),
        revision: rev,
        bars: bars.to_vec(),
        periods: None,
    })
    .unwrap();
    Step {
        label: label.into(),
        op: OP_LIVE_INIT,
        body,
    }
}
fn upd(label: &str, rev: u64, seq: u64, ops: Vec<LiveOp>) -> Step {
    let body = serde_json::to_string(&LiveUpdate {
        revision: rev,
        seq,
        ops,
        periods: None,
    })
    .unwrap();
    Step {
        label: label.into(),
        op: OP_LIVE_UPDATE,
        body,
    }
}

/// Deterministic shared script per public plugin and parameter set: history
/// (source/aggregate, warm-up/output_from, edge values, invalid input), live
/// init + append/replace/multi-op deltas, stale revision and sequence gap,
/// and stateless history interleaved with the live session.
pub fn corpus() -> Vec<Case> {
    let mut out = Vec::new();
    let sets: [(usize, &[&str]); 4] = [
        (0, &["{}"]),
        (
            1,
            &[
                // The generic script carries no `periods`, which a
                // periods-declaring plugin rejects (host capability). Real
                // values + that rejection: see anchored_cases().
                r#"{"anchor":"none"}"#,
            ],
        ),
        (2, &["", "{}"]),
        (
            3,
            &[
                r#"{"length":5}"#,
                r#"{"length":5,"source":"close"}"#,
                "{}",
                r#"{"length":2}"#,
                r#"{"length":1}"#,
                r#"{"source":"open"}"#,
                r#"{"unknown":1}"#,
            ],
        ),
    ];
    for (idx, params_list) in sets {
        let (package, wasm, id) = PUBLIC[idx];
        for params in params_list {
            let a = edge_bars(620);
            let mut bad = a[..30].to_vec();
            bad.swap(1, 2);
            let mut nonmono = a[..30].to_vec();
            nonmono[10].time = nonmono[9].time;
            let mut steps = vec![
                hist("history.source.full", Mode::Source, 0, &a, 1),
                hist("history.aggregate.full", Mode::Aggregate, 0, &a, 1),
                hist("history.source.warmup500", Mode::Source, 500, &a, 2),
                hist("history.aggregate.warmup7", Mode::Aggregate, 7, &a[..40], 2),
                hist("history.source.short12", Mode::Source, 0, &a[..12], 3),
                hist("history.empty_output", Mode::Source, 12, &a[..12], 3),
                hist("history.bad_order", Mode::Source, 0, &bad, 4),
                hist("history.non_monotonic", Mode::Source, 0, &nonmono, 4),
            ];
            let base: Vec<InputBar> = a[..560].to_vec();
            let mut next = a[560].clone();
            let mut after = a[561].clone();
            steps.push(init("live.init.source", Mode::Source, &base, 7));
            steps.push(upd(
                "live.append",
                7,
                1,
                vec![LiveOp::Append { bar: next.clone() }],
            ));
            // Stateless history interleaved with the persistent live session.
            steps.push(hist("history.interleaved", Mode::Aggregate, 3, &a[..50], 8));
            next.cvd_usdt = 123.0;
            next.ph += 7.0;
            next.delta_usdt = 0.0;
            next.buy_volume_usdt = 0.0;
            next.sell_volume_usdt = 0.0;
            steps.push(upd(
                "live.replace1",
                7,
                2,
                vec![LiveOp::Replace { bar: next.clone() }],
            ));
            next.cvd_usdt = 456.0;
            steps.push(upd(
                "live.replace2",
                7,
                3,
                vec![LiveOp::Replace { bar: next.clone() }],
            ));
            steps.push(upd(
                "live.replace_same",
                7,
                4,
                vec![LiveOp::Replace { bar: next.clone() }],
            ));
            after.delta_usdt += 3.0; // unreconciled -> Flow gap
            steps.push(upd(
                "live.multi_replace_append",
                7,
                5,
                vec![
                    LiveOp::Replace { bar: next.clone() },
                    LiveOp::Append { bar: after.clone() },
                ],
            ));
            steps.push(upd(
                "live.stale_revision",
                6,
                6,
                vec![LiveOp::Append {
                    bar: a[562].clone(),
                }],
            ));
            steps.push(upd(
                "live.sequence_gap",
                7,
                9,
                vec![LiveOp::Append {
                    bar: a[562].clone(),
                }],
            ));
            steps.push(upd(
                "live.append_after_rejections",
                7,
                6,
                vec![LiveOp::Append {
                    bar: a[562].clone(),
                }],
            ));
            steps.push(hist("history.after_live_repeat", Mode::Source, 0, &a, 1));
            steps.push(init("live.reinit.aggregate", Mode::Aggregate, &a[..100], 9));
            steps.push(upd(
                "live.aggregate.append",
                9,
                1,
                vec![LiveOp::Append {
                    bar: a[100].clone(),
                }],
            ));
            out.push(Case {
                name: format!(
                    "{id}:{}",
                    if params.is_empty() { "<empty>" } else { params }
                ),
                package,
                wasm,
                params: params.to_string(),
                steps,
            });
        }
    }
    out.extend(anchored_cases());
    out.extend(orderbook_cases());
    out.extend(orderbook_delta_cases());
    out
}

/// Bars with canonical-bucket times (last second of each `secs` bucket from
/// `t0`) whose cumulatives are continuous with their deltas (host rule
/// `cum += delta`), so the UTC-anchored plugin produces real values.
pub fn continuous_bars(t0: i64, secs: i64, n: i64) -> Vec<InputBar> {
    let (mut c, mut a) = (1_000_000.0, -2_000_000.0);
    (0..n)
        .map(|i| {
            let mut b = bar(i);
            b.time = t0 + secs * i + secs - 1;
            c += b.delta_usdt;
            a += b.ad;
            b.cvd_usdt = c;
            b.ac = a;
            b
        })
        .collect()
}

pub fn scope_tf(mode: Mode, tf: &str) -> Scope {
    Scope { tf: tf.into(), ..scope(mode) }
}

/// Host-equivalent boundary references (both declared kinds) covering
/// `out`: `value` = the scope's cumulative (`cvd_usdt` / aggregate `ac`) of the
/// EXACT canonical bar at `start - 1` as returned by `lookup`, else `null`.
/// Mirrors the coordinator: one reference per touched period, never an
/// earlier bar.
pub fn period_refs(
    tf: &str,
    mode: Mode,
    out: &[InputBar],
    lookup: impl Fn(i64) -> Option<InputBar>,
) -> Vec<PeriodBaseline> {
    let tfs = tf_seconds(tf).expect("canonical tf");
    let mut keys: Vec<(PeriodKind, i64)> = [PeriodKind::UtcDay, PeriodKind::UtcWeek]
        .iter()
        .flat_map(|&k| out.iter().map(move |b| (k, bar_period_start(k, tfs, b.time))))
        .collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .map(|(kind, start)| PeriodBaseline {
            kind,
            start,
            value: lookup(start - 1).map(|b| if mode == Mode::Aggregate { b.ac } else { b.cvd_usdt }),
        })
        .collect()
}

/// Exact-time lookup in a canonical bar set.
pub fn canon(bars: &[InputBar]) -> impl Fn(i64) -> Option<InputBar> + '_ {
    move |t| bars.iter().find(|b| b.time == t).cloned()
}

/// Order-book plugin through `OP_BOOK`: exact, manual group and the optional
/// official-tick modes, each over the same books with and without a
/// host-supplied exact-decimal `tick_size` and across a BTC -> ETH source
/// switch. Expectations are whatever the real .wasm returns under the Rust
/// harness; the browser smoke must reproduce them bit-for-bit. Without a
/// `tick_size` tick modes are a recoverable `invalid_input`; with one they
/// yield distinct 1/5/10 widths.
fn orderbook_cases() -> Vec<Case> {
    let (package, wasm, _) = PUBLIC[4];
    // Mirror the host's projection rule: `tick_size` reaches only a module
    // whose descriptor declares `context.book: ["tick_size"]`. A pre-tick
    // module (old plugin on a new host) gets the exact old bodies.
    let declared = {
        let mut m = WasmPlugin::load(&wasm_bytes(wasm));
        let d: serde_json::Value = serde_json::from_slice(&m.describe().1).unwrap();
        d["context"]["book"]
            .as_array()
            .is_some_and(|b| b.iter().any(|f| f == "tick_size"))
    };
    let body = |sym: &str, tick: Option<&str>, bids: &[[f64; 2]], asks: &[[f64; 2]]| {
        let tick = tick.filter(|_| declared);
        let mut v = serde_json::json!({
            "source": {"exchange": "binance", "market": "usdm", "symbol": sym},
            "base": sym, "quote": "USDT", "generation": 1, "seq": 1, "exchange_time_ms": 1_700_000_000_000i64,
            "bids": bids, "asks": asks,
            "coverage": {"bid_floor": bids[bids.len() - 1][0], "ask_ceiling": asks[asks.len() - 1][0]}
        });
        if let Some(t) = tick {
            v["tick_size"] = t.into();
        }
        Step {
            label: format!("book.{sym}.{}", tick.unwrap_or("none")),
            op: OP_BOOK,
            body: v.to_string(),
        }
    };
    let btc = |t| {
        body(
            "BTC",
            t,
            &[[95_000.4, 1.0], [94_999.7, 2.0], [94_998.1, 3.0]],
            &[[95_000.5, 0.5], [95_001.3, 4.0]],
        )
    };
    let eth = |t| {
        body(
            "ETH",
            t,
            &[[3_000.37, 1.0], [3_000.21, 2.0], [2_999.95, 3.0]],
            &[[3_000.38, 0.5], [3_000.61, 4.0]],
        )
    };
    let params = [
        r#"{"rows":5}"#,
        r#"{"rows":5,"group":1.0,"unit":"quote"}"#,
        r#"{"rows":5,"ticks":"1"}"#,
        r#"{"rows":5,"ticks":"5"}"#,
        r#"{"rows":5,"ticks":"10","unit":"quote"}"#,
        r#"{"rows":5,"ticks":"5","group":1.0}"#,
        r#"{"rows":5,"ticks":"off","group":1.0}"#,
    ];
    params
        .iter()
        .map(|p| Case {
            name: format!("orderbook {p}"),
            package,
            wasm,
            params: (*p).into(),
            steps: vec![
                btc(Some("0.1")),
                btc(None),
                eth(Some("0.01")),
                eth(None),
                btc(Some("0.1")),
            ],
        })
        .collect()
}

/// One absolute patch: `[price, base qty]`, best-first per side, qty 0 deletes.
#[derive(Clone, Copy, Debug)]
pub struct BookPatch {
    pub label: &'static str,
    pub seq: u64,
    pub bids: &'static [[f64; 2]],
    pub asks: &'static [[f64; 2]],
}

/// Eight levels per side, so `rows: 5` hides levels that deletions reveal.
pub const BOOK_BIDS: [[f64; 2]; 8] = [
    [100.4, 1.1],
    [100.1, 0.2],
    [99.9, 0.3],
    [99.8, 0.1],
    [99.3, 4.0],
    [98.7, 5.5],
    [98.2, 6.0],
    [97.9, 7.0],
];
pub const BOOK_ASKS: [[f64; 2]; 8] = [
    [100.6, 0.5],
    [100.9, 0.1],
    [101.2, 0.2],
    [101.3, 0.3],
    [101.8, 4.0],
    [102.4, 5.0],
    [102.9, 6.7],
    [103.3, 7.0],
];
/// Consecutive patches over `BOOK_BIDS`/`BOOK_ASKS` starting at seq 100.
/// Sequence numbers are opaque: they grow but are not contiguous.
pub const BOOK_PATCHES: [BookPatch; 8] = [
    BookPatch {
        label: "metadata_only",
        seq: 101,
        bids: &[],
        asks: &[],
    },
    BookPatch {
        label: "opaque_skip_insert_replace",
        seq: 1_000_000,
        bids: &[[100.3, 0.7], [99.9, 0.9]],
        asks: &[[100.7, 0.4]],
    },
    BookPatch {
        label: "one_side_only",
        seq: 1_000_007,
        bids: &[],
        asks: &[[101.2, 0.25]],
    },
    BookPatch {
        label: "delete_best_and_interior",
        seq: 1_000_008,
        bids: &[[100.4, 0.0], [99.3, 0.0]],
        asks: &[[100.6, 0.0], [101.3, 0.0]],
    },
    BookPatch {
        label: "new_best_both",
        seq: 1_000_020,
        bids: &[[100.5, 2.5]],
        asks: &[[100.6, 0.3]],
    },
    BookPatch {
        label: "coverage_bid_in_ask_out",
        seq: 1_000_021,
        bids: &[[97.9, 0.0]],
        asks: &[[104.1, 9.0]],
    },
    BookPatch {
        label: "coverage_bid_out_ask_in",
        seq: 1_000_022,
        bids: &[[97.5, 8.0]],
        asks: &[[103.3, 0.0], [104.1, 0.0]],
    },
    BookPatch {
        label: "market_moves_through_old_bids",
        seq: 1_000_500,
        bids: &[[100.5, 0.0], [100.3, 0.0], [100.1, 0.0]],
        asks: &[[100.4, 1.2]],
    },
];

/// Host-side reference book: builds `OP_BOOK_UPDATE` bodies and, by a plain
/// find/remove/sort merge independent of the SDK, the equivalent full
/// `OP_BOOK` body after each patch. Coverage follows the outermost levels.
#[derive(Clone, Debug)]
pub struct BookScript {
    symbol: String,
    tick: Option<String>,
    generation: u64,
    seq: u64,
    time: i64,
    bids: Vec<[f64; 2]>,
    asks: Vec<[f64; 2]>,
}

impl BookScript {
    pub fn new(
        symbol: &str,
        generation: u64,
        seq: u64,
        tick: Option<&str>,
        bids: &[[f64; 2]],
        asks: &[[f64; 2]],
    ) -> Self {
        Self {
            symbol: symbol.into(),
            tick: tick.map(Into::into),
            generation,
            seq,
            time: 1_700_000_000_000,
            bids: bids.to_vec(),
            asks: asks.to_vec(),
        }
    }

    fn body(&self, bids: &[[f64; 2]], asks: &[[f64; 2]]) -> Value {
        let mut v = json!({
            "source": {"exchange": "binance", "market": "usdm", "symbol": self.symbol},
            "base": self.symbol, "quote": "USDT", "generation": self.generation,
            "seq": self.seq, "exchange_time_ms": self.time,
            "bids": bids, "asks": asks,
            "coverage": {
                "bid_floor": self.bids[self.bids.len() - 1][0],
                "ask_ceiling": self.asks[self.asks.len() - 1][0],
            },
        });
        if let Some(t) = &self.tick {
            v["tick_size"] = json!(t);
        }
        v
    }

    /// Full `BookSnapshot` of the current state.
    pub fn snapshot(&self) -> Value {
        self.body(&self.bids, &self.asks)
    }

    /// Advances the reference book and returns the matching `BookDelta`.
    pub fn patch(&mut self, p: &BookPatch) -> Value {
        fn merge(side: &mut Vec<[f64; 2]>, patch: &[[f64; 2]]) {
            for l in patch {
                let known = side.iter().any(|x| x[0] == l[0]);
                assert!(known || l[1] != 0.0, "scripted delete of a missing level");
                side.retain(|x| x[0] != l[0]);
                if l[1] != 0.0 {
                    side.push(*l);
                }
            }
        }
        let base_seq = self.seq;
        merge(&mut self.bids, p.bids);
        merge(&mut self.asks, p.asks);
        self.bids.sort_by(|a, b| b[0].total_cmp(&a[0]));
        self.asks.sort_by(|a, b| a[0].total_cmp(&b[0]));
        self.seq = p.seq;
        self.time += 250;
        let mut v = self.body(p.bids, p.asks);
        v["base_seq"] = json!(base_seq);
        v
    }
}

/// `context.book_delta` as emitted by the real module; omitted means false.
pub fn declares_book_delta(wasm: &str) -> bool {
    let d: Value = serde_json::from_slice(&WasmPlugin::file(wasm).describe().1).unwrap();
    d["context"]["book_delta"] == json!(true)
}

/// Real `OP_BOOK_UPDATE` chains, plus a source/generation reset through
/// `OP_BOOK`. Emitted only when the module opts in: a module without
/// `book_delta` (built against an older SDK, whose host has no such operation)
/// keeps exactly the earlier corpus. Every step here must succeed; rejections
/// are covered by the Rust tests.
fn orderbook_delta_cases() -> Vec<Case> {
    let (package, wasm, _) = PUBLIC[4];
    if !declares_book_delta(wasm) {
        return Vec::new();
    }
    let step = |label: String, op: u32, body: Value| Step {
        label,
        op,
        body: body.to_string(),
    };
    let mut btc = BookScript::new("BTC", 1, 100, Some("0.1"), &BOOK_BIDS, &BOOK_ASKS);
    let mut steps = vec![step("delta.init".into(), OP_BOOK, btc.snapshot())];
    for p in &BOOK_PATCHES {
        steps.push(step(
            format!("delta.{}", p.label),
            OP_BOOK_UPDATE,
            btc.patch(p),
        ));
    }
    let mut eth = BookScript::new("ETH", 2, 7, Some("0.1"), &BOOK_BIDS, &BOOK_ASKS);
    steps.push(step("delta.reset.eth".into(), OP_BOOK, eth.snapshot()));
    steps.push(step(
        "delta.after_reset".into(),
        OP_BOOK_UPDATE,
        eth.patch(&BOOK_PATCHES[1]),
    ));
    [
        r#"{"rows":5}"#,
        r#"{"rows":5,"group":1.0,"unit":"quote"}"#,
        r#"{"rows":5,"ticks":"5"}"#,
    ]
    .iter()
    .map(|p| Case {
        name: format!("orderbook delta {p}"),
        package,
        wasm,
        params: (*p).into(),
        steps: steps.clone(),
    })
    .collect()
}

/// UTC-anchored CVD with host period references: 1m day (history + live
/// append/replace across midnight; known nonzero, exact zero, missing
/// boundary -> null), late-Sunday 1m week + next Monday reset (no week of
/// bars), aggregate scope, and requests lacking references (rejected).
fn anchored_cases() -> Vec<Case> {
    const MON: i64 = 1_794_787_200; // 2026-11-16 00:00 UTC
    const WEEK: i64 = 7 * 86_400;
    let (package, wasm, _) = PUBLIC[1];
    let h = |label: &str, tf: &str, mode: Mode, from: usize, bars: &[InputBar], lk: &dyn Fn(i64) -> Option<InputBar>| {
        let mut s = hist(label, mode, from, bars, 1);
        let periods = Some(period_refs(tf, mode, &bars[from.min(bars.len())..], lk));
        s.body = serde_json::to_string(&HistoryRequest { scope: scope_tf(mode, tf), revision: 1, output_from: from, bars: bars.to_vec(), periods }).unwrap();
        s
    };
    let day = continuous_bars(MON - 30 * 60, 60, 60); // 23:30 Sun .. 00:29 Mon
    let mut gap = day.clone();
    gap.remove(29); // boundary bar 23:59 absent/unknown -> Monday null
    let mut zero = day.clone();
    zero[40].cvd_usdt = day[29].cvd_usdt; // exactly back at the boundary cumulative
    zero[41].ac = day[29].ac;
    let mut steps = vec![
        h("anchored.day.source", "1m", Mode::Source, 0, &day, &canon(&day)),
        h("anchored.day.aggregate.from20", "1m", Mode::Aggregate, 20, &day, &canon(&day)),
        h("anchored.day.missing_boundary", "1m", Mode::Source, 0, &gap, &canon(&gap)),
        h("anchored.day.exact_zero.source", "1m", Mode::Source, 30, &zero, &canon(&zero)),
        h("anchored.day.exact_zero.aggregate", "1m", Mode::Aggregate, 30, &zero, &canon(&zero)),
        hist("anchored.day.no_periods_rejected", Mode::Source, 0, &day, 1),
    ];
    let mut li = init("anchored.live.init", Mode::Source, &day[..50], 5);
    li.body = serde_json::to_string(&LiveInit {
        scope: scope_tf(Mode::Source, "1m"),
        revision: 5,
        bars: day[..50].to_vec(),
        periods: Some(period_refs("1m", Mode::Source, &day[49..50], canon(&day))),
    })
    .unwrap();
    steps.push(li);
    let mut next = day[50].clone();
    let lu = |label: &str, seq: u64, op: LiveOp, b: &InputBar| {
        let mut s = upd(label, 5, seq, vec![op]);
        s.body = serde_json::to_string(&LiveUpdate {
            revision: 5,
            seq,
            ops: s_ops(&s.body),
            periods: Some(period_refs("1m", Mode::Source, std::slice::from_ref(b), canon(&day))),
        })
        .unwrap();
        s
    };
    steps.push(lu("anchored.live.append", 1, LiveOp::Append { bar: next.clone() }, &next));
    next.cvd_usdt += 7.0;
    next.delta_usdt += 7.0;
    steps.push(lu("anchored.live.replace", 2, LiveOp::Replace { bar: next.clone() }, &next));
    // Late Sunday 1m: only the last 30 minutes of the week are supplied; the
    // week reference (Monday 00:00 boundary, a week earlier) comes from the
    // host, not from 10080 bars of warm-up.
    let late = continuous_bars(MON + WEEK - 30 * 60, 60, 40); // Sun 23:30 .. next Mon 00:09
    let week_base = InputBar { time: MON - 1, cvd_usdt: 777_000.5, ac: -1_234_567.25, ..Default::default() };
    let lk_week = |t: i64| if t == MON - 1 { Some(week_base.clone()) } else { canon(&late)(t) };
    let week_cases = vec![
        h("anchored.week1m.late_sunday.source", "1m", Mode::Source, 0, &late, &lk_week),
        h("anchored.week1m.late_sunday.aggregate", "1m", Mode::Aggregate, 0, &late, &lk_week),
        h("anchored.week1m.missing_week_ref", "1m", Mode::Source, 0, &late, &canon(&late)),
    ];
    vec![
        Case { name: "cvd_anchored:day-periods".into(), package, wasm, params: r#"{"anchor":"utc_day"}"#.into(), steps },
        Case { name: "cvd_anchored:week-periods".into(), package, wasm, params: r#"{"anchor":"utc_week"}"#.into(), steps: week_cases },
    ]
}

fn s_ops(body: &str) -> Vec<LiveOp> {
    serde_json::from_str::<LiveUpdate>(body).expect("upd body").ops
}

/// Outcome of one call: status + raw result-slot bytes (UTF-8 JSON).
#[derive(Clone, Debug, PartialEq)]
pub struct Outcome {
    pub status: i32,
    pub body: String,
}

/// Replays a case on a fresh real-wasm instantiation: `create` outcome,
/// then one outcome per step (skipped when create failed).
pub fn replay(case: &Case) -> (Outcome, Vec<Outcome>) {
    let mut p = WasmPlugin::file(case.wasm);
    let (s, b) = p.create(case.params.as_bytes());
    let created = Outcome {
        status: s,
        body: String::from_utf8(b).unwrap(),
    };
    let mut outs = Vec::new();
    if s == STATUS_OK {
        for st in &case.steps {
            let (s, b) = p.invoke(st.op, st.body.as_bytes());
            outs.push(Outcome {
                status: s,
                body: String::from_utf8(b).unwrap(),
            });
        }
    }
    p.destroy();
    (created, outs)
}

pub fn sha256_hex(b: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(b)
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// Corpus + expected outcomes as JSON (for the Node/Chromium harnesses).
pub fn corpus_json() -> Value {
    let mut cases = Vec::new();
    for c in corpus() {
        let wasm = wasm_bytes(c.wasm);
        let mut d = WasmPlugin::load(&wasm);
        let (ds, desc) = d.describe();
        assert_eq!(ds, STATUS_OK);
        let (created, outs) = replay(&c);
        cases.push(json!({
            "name": c.name, "package": c.package, "wasm": c.wasm, "wasm_sha256": sha256_hex(&wasm),
            "params": c.params, "descriptor": String::from_utf8(desc).unwrap(),
            "create": {"status": created.status, "body": created.body},
            "steps": c.steps.iter().zip(outs.iter().map(Some).chain(std::iter::repeat(None))).map(|(s, o)| json!({
                "label": s.label, "op": s.op, "body": s.body,
                "expect": o.map(|o| json!({"status": o.status, "body": o.body})),
            })).collect::<Vec<_>>(),
        }));
    }
    // Drawing packages have no steps: the host must admit each one and return
    // the package it describes.
    let mut packages = Vec::new();
    for (package, _, file, _) in DRAWINGS {
        let wasm = wasm_bytes(file);
        let (status, described) = WasmPlugin::load(&wasm).describe();
        assert_eq!(status, STATUS_OK);
        packages.push(json!({
            "package": package, "wasm": file, "wasm_sha256": sha256_hex(&wasm),
            "descriptor": String::from_utf8(described).unwrap(),
        }));
    }
    json!({"format": "cvd-wasm-public-corpus/1", "cases": cases, "packages": packages})
}
