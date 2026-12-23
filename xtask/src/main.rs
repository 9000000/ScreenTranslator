use anyhow::{Context, Result, bail};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("dist-win") => dist_windows(),
        Some("test") => run_tests(),
        _ => {
            println!("Usage: cargo xtask <command>");
            println!("  test      Run cargo test --workspace");
            println!("  dist-win  Build release binary and bundle Tesseract/Leptonica DLLs into dist/win64");
            Ok(())
        }
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask parent")
        .to_path_buf()
}

fn run_tests() -> Result<()> {
    let status = Command::new("cargo")
        .current_dir(workspace_root())
        .args(["test", "--workspace"])
        .status()
        .context("running cargo test")?;
    if !status.success() {
        bail!("cargo test failed");
    }
    Ok(())
}

fn dist_windows() -> Result<()> {
    let root = workspace_root();
    let status = Command::new("cargo")
        .current_dir(&root)
        .args(["build", "--release", "-p", "st-app"])
        .status()
        .context("building release binary")?;
    if !status.success() {
        bail!("cargo build --release failed");
    }

    let exe_src = root.join("target/release/screen-translator.exe");
    let dist_dir = root.join("dist/win64");
    fs::create_dir_all(&dist_dir)?;
    fs::copy(&exe_src, dist_dir.join("screen-translator.exe"))?;

    // Locate MSYS2 UCRT64 prefix (works both locally at C:\msys64\ucrt64 and in GitHub Actions)
    let ucrt_prefix = env::var("MSYSTEM_PREFIX")
        .ok()
        .map(PathBuf::from)
        .filter(|p| p.join("bin").is_dir())
        .or_else(|| {
            env::var("MSYS2_ROOT")
                .ok()
                .map(|r| PathBuf::from(r).join("ucrt64"))
                .filter(|p| p.join("bin").is_dir())
        })
        .unwrap_or_else(|| PathBuf::from(r"C:\msys64\ucrt64"));

    // Copy MSYS2 UCRT64 runtime DLLs needed by libtesseract-5.5.dll & libleptonica-6.dll
    let msys_bin = ucrt_prefix.join("bin");
    if msys_bin.is_dir() {
        let mut copied = 0usize;
        for entry in fs::read_dir(&msys_bin)?.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("dll") {
                if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                    fs::copy(&path, dist_dir.join(name))?;
                    copied += 1;
                }
            }
        }
        println!("Bundled {copied} Tesseract/Leptonica runtime DLLs from {} into {}", msys_bin.display(), dist_dir.display());
        if copied == 0 {
            bail!("No DLLs found in {}", msys_bin.display());
        }
    } else {
        bail!("MSYS2 UCRT64 bin directory not found at {}", msys_bin.display());
    }

    // Copy pre-installed tessdata (eng, vie) for out-of-the-box portable testing
    let msys_tessdata = ucrt_prefix.join("share/tessdata");
    if msys_tessdata.is_dir() {
        let tess_dst = dist_dir.join("assets/tessdata");
        fs::create_dir_all(&tess_dst)?;
        for entry in fs::read_dir(&msys_tessdata)?.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("traineddata") {
                if let Some(name) = path.file_name() {
                    fs::copy(&path, tess_dst.join(name))?;
                }
            }
        }
    }

    // Write default portable settings.toml if not present so dist/win64 works out of the box
    let portable_cfg = dist_dir.join("settings.toml");
    if !portable_cfg.exists() {
        fs::write(&portable_cfg, "portable = true\n")?;
    }

    println!("Windows distribution ready at {}", dist_dir.display());
    Ok(())
}
