//! Reproducible public release packaging (Rust-first, no shell pipeline).
//!
//!   cargo run --locked --release -p cvd-indicators-conformance --bin package -- <OUT_DIR> [--version vX.Y.Z]
//!
//! 1. Builds ONLY the public allowlist (`PUBLIC`) for wasm32-unknown-unknown
//!    with `--profile wasm-release`, `--locked`, the 512 MiB memory maximum and
//!    path remapping (no local/CI absolute paths inside the artifacts). Each
//!    drawing package (`DRAWINGS`) is a standalone crate: it is built from its
//!    own directory and lock file with its own `release` profile and the same
//!    flags, and its lock must pin the same SDK source as the workspace.
//! 2. Loads every artifact through the cvd-wasm v1 harness (ABI 1, exports,
//!    declared memory max, descriptor or drawing package id/version).
//! 3. Writes `<OUT_DIR>/{<file>.wasm, manifest.json, SHA256SUMS}` (+ the
//!    `.cvd-public-dist` ownership marker): exactly the files that may be
//!    published. Nothing else from target/ is ever copied.
//!
//! `<OUT_DIR>` must be new, empty, or a dist previously written by this tool;
//! anything else is refused untouched BEFORE building. Outputs are built and
//! validated first, staged beside `<OUT_DIR>`, then swapped in; a failure
//! preserves the previous dist (see `cvd_indicators_conformance::dist`).
//!
//! The SDK source is read from Cargo.lock. A local development override
//! (`CVD_SDK_PATH`, which adds a Cargo `[patch]` via `--config`) is recorded as
//! `local-override` and refused unless `--allow-local-sdk` is given; a release
//! must use the immutable public cvd-sdk git pin. `source.commit` is read from
//! the checkout itself; `--version` refuses a checkout with modified tracked files.
use cvd_indicators_conformance::{
    dist, release_wasm, sha256_hex, WasmPlugin, DRAWINGS, PUBLIC, STATUS_OK,
};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;

const SDK_GIT: &str = "https://github.com/k0Iry/cvd-sdk.git";
const MAX_MEMORY_FLAG: &str = "link-arg=--max-memory=536870912";

/// SDK source line of the `Cargo.lock` in `dir`.
fn sdk_source(dir: &Path) -> Option<String> {
    let lock = std::fs::read_to_string(dir.join("Cargo.lock")).expect("Cargo.lock");
    let mut in_sdk = false;
    for l in lock.lines() {
        if l == "[[package]]" {
            in_sdk = false;
        } else if l == "name = \"cvd-indicator-sdk\"" {
            in_sdk = true;
        } else if in_sdk {
            if let Some(s) = l.strip_prefix("source = \"") {
                return Some(s.trim_end_matches('"').to_string());
            }
        }
    }
    None
}

/// Source provenance from the actual checkout (never an injected string):
/// `{"commit": <HEAD>}` when tracked files are unmodified, else `dirty: true`.
/// Untracked paths (e.g. CI's nested `.core` host checkout) are ignored.
fn source_commit(root: &Path) -> serde_json::Value {
    let git = |a: &[&str]| {
        Command::new("git")
            .current_dir(root)
            .args(a)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let commit = git(&["rev-parse", "--verify", "HEAD^{commit}"])
        .filter(|c| c.len() == 40 && c.bytes().all(|b| b.is_ascii_hexdigit()));
    match (
        commit,
        git(&["status", "--porcelain", "--untracked-files=no"]),
    ) {
        (Some(c), Some(s)) if s.is_empty() => json!({ "commit": c }),
        (c, _) => json!({ "commit": c, "dirty": true }),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let out = PathBuf::from(
        args.first()
            .filter(|a| !a.starts_with("--"))
            .expect("usage: package <OUT_DIR> [--version V] [--allow-local-sdk]"),
    );
    let flag = |n: &str| args.iter().position(|a| a == n);
    let allow_local = flag("--allow-local-sdk").is_some();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let pkg_version = env!("CARGO_PKG_VERSION");
    let version = flag("--version")
        .map(|i| args[i + 1].clone())
        .unwrap_or_else(|| format!("v{pkg_version}-dev"));
    let semver = |v: &str| {
        let p: Vec<&str> = v.strip_prefix('v').unwrap_or("").split('.').collect();
        p.len() == 3
            && p.iter()
                .all(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    if flag("--version").is_some() && version != "dev" && !semver(&version) {
        eprintln!("package: --version must be `dev` or vMAJOR.MINOR.PATCH, got {version}");
        std::process::exit(2);
    }

    let allowed: Vec<&str> = release_wasm()
        .into_iter()
        .chain(["manifest.json", "SHA256SUMS"])
        .collect();
    let result = dist::install(&out, &allowed, || {
        let sdk_override = std::env::var("CVD_SDK_PATH").ok().filter(|s| !s.is_empty());
        let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
        cargo.current_dir(&root);
        if let Some(p) = &sdk_override {
            cargo.arg(format!(
                "--config=patch.\"{SDK_GIT}\".cvd-indicator-sdk.path=\"{p}\""
            ));
        }
        cargo.args([
            "build",
            "--locked",
            "--profile",
            "wasm-release",
            "--target",
            "wasm32-unknown-unknown",
        ]);
        for (p, _, _) in PUBLIC {
            cargo.args(["-p", p]);
        }
        // RUSTFLAGS replaces .cargo/config.toml rustflags, so repeat the memory cap.
        let home = std::env::var("CARGO_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cargo")
            });
        let mut flags = vec!["-C".to_string(), MAX_MEMORY_FLAG.to_string()];
        flags.push(format!("--remap-path-prefix={}=/cargo", home.display()));
        flags.push(format!("--remap-path-prefix={}=/src", root.display()));
        if let Some(p) = &sdk_override {
            flags.push(format!("--remap-path-prefix={p}=/cvd-indicator-sdk"));
        }
        cargo
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
            .env_remove("RUSTFLAGS");
        let st = cargo.status().expect("spawn cargo");
        assert!(st.success(), "wasm build failed");

        let target = std::env::var_os("CARGO_TARGET_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| root.join("target"));
        // Standalone drawing packages: own manifest, lock and `release` profile,
        // same flags, and a target directory of their own below the shared one.
        for (package, dir, _, _) in DRAWINGS {
            let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
            cargo.current_dir(&root);
            if let Some(p) = &sdk_override {
                cargo.arg(format!(
                    "--config=patch.\"{SDK_GIT}\".cvd-indicator-sdk.path=\"{p}\""
                ));
            }
            cargo.args([
                "build",
                "--locked",
                "--release",
                "--target",
                "wasm32-unknown-unknown",
            ]);
            cargo
                .arg("--manifest-path")
                .arg(root.join(dir).join("Cargo.toml"));
            cargo.arg("--target-dir").arg(target.join(package));
            cargo
                .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"))
                .env_remove("RUSTFLAGS");
            let st = cargo.status().expect("spawn cargo");
            assert!(st.success(), "{package}: wasm build failed");
            assert!(
                sdk_override.is_some() || sdk_source(&root.join(dir)) == sdk_source(&root),
                "{dir}/Cargo.lock must pin the same SDK source as the workspace"
            );
        }

        let source = match (&sdk_override, sdk_source(&root)) {
            (Some(_), _) | (None, None) => {
                assert!(allow_local, "SDK is a local override; release packaging requires the public git pin (or pass --allow-local-sdk for development)");
                "local-override (development only, not publishable)".to_string()
            }
            (None, Some(s)) => {
                assert!(
                    s.starts_with(&format!("git+{SDK_GIT}?rev=")),
                    "SDK must come from the immutable public cvd-sdk git pin, got {s}"
                );
                s
            }
        };

        let provenance = source_commit(&root);
        assert!(
            flag("--version").is_none() || provenance.get("dirty").is_none(),
            "a release (--version) must be packaged from a clean git checkout: {provenance}"
        );

        let wasm_dir = target.join("wasm32-unknown-unknown/wasm-release");
        let mut files: dist::Files = Vec::new();
        let mut artifacts = Vec::new();
        let mut sums = String::new();
        let indicators = PUBLIC
            .iter()
            .map(|&(package, file, id)| (package, file, id, wasm_dir.join(file), false));
        let drawings = DRAWINGS.iter().map(|&(package, _, file, id)| {
            let built = target.join(package).join("wasm32-unknown-unknown/release");
            (package, file, id, built.join(file), true)
        });
        for (package, file, id, path, drawing) in indicators.chain(drawings) {
            let bytes = std::fs::read(&path).expect("artifact");
            let mut m = WasmPlugin::load(&bytes);
            assert_eq!(m.abi, 1, "{file}: wasm abi");
            let max = m.memory_max_pages().expect("declared memory max");
            assert!(max <= 8192);
            let (s, d) = m.describe();
            assert_eq!(s, STATUS_OK);
            // What the module describes: an indicator, or a package of drawing tools.
            let (kind, described_id, name, version, descriptor_abi) = if drawing {
                let p: cvd_indicator_sdk::DrawingPackage = serde_json::from_slice(&d).unwrap();
                p.validate()
                    .unwrap_or_else(|e| panic!("{file}: {}", e.message));
                ("drawing_package", p.id, p.name, p.version, p.abi)
            } else {
                let d: cvd_indicator_sdk::Descriptor = serde_json::from_slice(&d).unwrap();
                ("indicator", d.id, d.name, d.version, d.abi)
            };
            assert_eq!(described_id, id);
            let text = String::from_utf8_lossy(&bytes);
            for leak in [
                root.to_string_lossy().as_ref(),
                home.to_string_lossy().as_ref(),
            ] {
                assert!(
                    leak.len() < 2 || !text.contains(leak),
                    "{file} embeds local path {leak}"
                );
            }
            let sha = sha256_hex(&bytes);
            files.push((file.to_string(), bytes.clone()));
            sums.push_str(&format!("{sha}  {file}\n"));
            artifacts.push(json!({
                "file": file, "package": package, "kind": kind, "id": described_id, "name": name, "version": version,
                "descriptor_abi": descriptor_abi, "wasm_abi": m.abi, "max_memory_pages": max, "bytes": bytes.len(), "sha256": sha,
            }));
        }
        let manifest = json!({
            "format": "cvd-public-indicators-manifest/1",
            "repository": "https://github.com/k0Iry/cvd-indicators",
            "release": version,
            "source": provenance,
            "abi": {"wasm": 1, "descriptor": 1, "target": "wasm32-unknown-unknown", "profile": "wasm-release"},
            "sdk": {"crate": "cvd-indicator-sdk", "source": source},
            "toolchain": String::from_utf8_lossy(&Command::new("rustc").arg("-V").output().map(|o| o.stdout).unwrap_or_default()).trim(),
            "artifacts": artifacts,
        });
        let mj = serde_json::to_vec_pretty(&manifest).unwrap();
        sums.push_str(&format!("{}  manifest.json\n", sha256_hex(&mj)));
        println!("{}", String::from_utf8_lossy(&mj));
        files.push(("manifest.json".into(), mj));
        files.push(("SHA256SUMS".into(), sums.into_bytes()));
        Ok(files)
    });
    if let Err(e) = result {
        eprintln!("package: {e}");
        std::process::exit(2);
    }
}
