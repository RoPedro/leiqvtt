//! Compiles this crate to WASM and writes it with its JS and TypeScript bindings to
//! `web/packages/geometry-wasm/pkg` (not committed). Run it with `just wasm`.

#[cfg(not(target_arch = "wasm32"))]
fn main() -> anyhow::Result<()> {
    use anyhow::{Context, ensure};
    use std::path::Path;
    use std::process::Command;

    const TARGET: &str = "wasm32-unknown-unknown";
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Its own folder: a release WASM build must not wait for, or evict, the native ones.
    let target_dir = root.join("target/geometry-wasm");
    let status = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .args(["build", "--release", "--locked", "--lib"])
        .args(["-p", "leiqvtt-geometry-wasm", "--target", TARGET])
        .arg("--target-dir")
        .arg(&target_dir)
        .current_dir(&root)
        .status()
        .context("could not start cargo")?;
    ensure!(
        status.success(),
        "the WASM build failed (is the target installed? run `just setup`)"
    );
    let out = root.join("web/packages/geometry-wasm/pkg");
    wasm_bindgen_cli_support::Bindgen::new()
        .input_path(
            target_dir
                .join(TARGET)
                .join("release/leiqvtt_geometry_wasm.wasm"),
        )
        .web(true)?
        .typescript(true)
        .generate(&out)
        .context("could not write the bindings")?;
    println!("wrote {}", out.canonicalize()?.display());
    Ok(())
}

#[cfg(target_arch = "wasm32")]
fn main() {}
