use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(reason) => {
            eprintln!("linguine build.rs failed: {reason}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let target_os = std::env::var("CARGO_CFG_TARGET_OS")
        .map_err(|err| format!("CARGO_CFG_TARGET_OS is not set: {err}"))?;

    match target_os.as_str() {
        "macos" => build_syphon(),
        "windows" => build_spout(),
        _ => Ok(()),
    }
}

/// Locates (or builds) `Syphon.framework`, compiles and links the Syphon
/// bridge against it, and publishes rpath/framework-dir metadata for
/// downstream consumers.
///
/// Three-tier resolution, checked in order:
/// 1. `LINGUINE_SYPHON_FRAMEWORK_DIR` env var, if set.
/// 2. `$CARGO_MANIFEST_DIR/vendor/Syphon.framework`, if present.
/// 3. Build it from the `vendor/syphon-src` submodule via xcodebuild, into
///    `$OUT_DIR`.
fn build_syphon() -> Result<(), String> {
    println!("cargo:rerun-if-env-changed=LINGUINE_SYPHON_FRAMEWORK_DIR");
    println!("cargo:rerun-if-changed=cpp/syphon_bridge.mm");
    println!("cargo:rerun-if-changed=cpp/syphon_bridge.h");

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|err| format!("CARGO_MANIFEST_DIR is not set: {err}"))?;

    let framework_dir = match std::env::var("LINGUINE_SYPHON_FRAMEWORK_DIR") {
        Ok(raw) => resolve_env_framework_dir(&raw)?,
        Err(_) => {
            let vendored = Path::new(&manifest_dir).join("vendor");
            if vendored.join("Syphon.framework").is_dir() {
                println!("cargo:rerun-if-changed={}", vendored.join("Syphon.framework").display());
                vendored
            } else {
                build_syphon_from_source(&manifest_dir)?
            }
        }
    };

    link_syphon_bridge(&framework_dir)
}

/// Tier 1: validates an operator-supplied `LINGUINE_SYPHON_FRAMEWORK_DIR`.
///
/// Cargo resolves `.cargo/config.toml` env entries declared with
/// `relative = true` to an absolute path (relative to the parent of the
/// `.cargo/` directory, i.e. the consumer's project root) before this build
/// script ever runs — so in the common case `raw` is already absolute. Handle a
/// relative value anyway (e.g. hand-set in the shell outside that
/// mechanism) by resolving it against the build script's working directory.
fn resolve_env_framework_dir(raw: &str) -> Result<PathBuf, String> {
    let path = Path::new(raw);
    let dir = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir()
            .map_err(|err| format!("failed to read the working directory: {err}"))?
            .join(path)
    };

    if !dir.join("Syphon.framework").is_dir() {
        return Err(format!(
            "LINGUINE_SYPHON_FRAMEWORK_DIR={raw} does not contain Syphon.framework (looked in \
             {}). Build it with ./scripts/build-syphon.sh and point this variable at the \
             directory it writes vendor/Syphon.framework into, or unset it to fall back to the \
             vendored/from-source resolution.",
            dir.display()
        ));
    }

    Ok(dir)
}

/// Tier 3: builds `Syphon.framework` from the `vendor/syphon-src` submodule
/// via xcodebuild, deriving into `$OUT_DIR/syphon-derived` and copying the
/// product into `$OUT_DIR` (a location this build script is always allowed
/// to write to, unlike the source tree).
fn build_syphon_from_source(manifest_dir: &str) -> Result<PathBuf, String> {
    let out_dir = std::env::var("OUT_DIR").map_err(|err| format!("OUT_DIR is not set: {err}"))?;
    let syphon_src = Path::new(manifest_dir).join("vendor/syphon-src");
    let derived_data = Path::new(&out_dir).join("syphon-derived");

    println!("cargo:rerun-if-changed={}", syphon_src.display());

    let status = std::process::Command::new("xcodebuild")
        .current_dir(&syphon_src)
        .arg("-project")
        .arg("Syphon.xcodeproj")
        .arg("-scheme")
        .arg("Syphon")
        .arg("-configuration")
        .arg("Release")
        .arg("-derivedDataPath")
        .arg(&derived_data)
        .arg("ONLY_ACTIVE_ARCH=NO")
        .arg("BUILD_LIBRARY_FOR_DISTRIBUTION=YES")
        .status()
        .map_err(|err| format!("failed to run xcodebuild (is Xcode installed?): {err}"))?;

    if !status.success() {
        return Err(format!("xcodebuild exited with {status} while building vendor/syphon-src"));
    }

    let built = derived_data.join("Build/Products/Release/Syphon.framework");
    let dest = Path::new(&out_dir).join("Syphon.framework");
    if dest.exists() {
        std::fs::remove_dir_all(&dest)
            .map_err(|err| format!("failed to clear stale {}: {err}", dest.display()))?;
    }
    copy_dir_recursive(&built, &dest).map_err(|err| {
        format!("failed to copy {} to {}: {err}", built.display(), dest.display())
    })?;

    Ok(PathBuf::from(out_dir))
}

/// Recursive directory copy (`cp -R` equivalent) — `Syphon.framework` is a
/// directory bundle, and `std::fs` has no built-in recursive copy.
fn copy_dir_recursive(src: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dest)?;
    for entry in std::fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let dest_path = dest.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else if file_type.is_symlink() {
            // `read_link` is only needed on the `unix` branch below — on
            // other platforms (e.g. this build script cross-compiled for
            // Windows) computing it would be dead code and trip clippy's
            // unused-variable lint under `-D warnings`.
            #[cfg(unix)]
            {
                let target = std::fs::read_link(entry.path())?;
                std::os::unix::fs::symlink(target, &dest_path)?;
            }
            #[cfg(not(unix))]
            std::fs::copy(entry.path(), &dest_path)?;
        } else {
            std::fs::copy(entry.path(), &dest_path)?;
        }
    }
    Ok(())
}

/// Compiles `cpp/syphon_bridge.mm` against the framework at `framework_dir`
/// and emits the link directives (this crate's own binaries) plus the
/// `links = "linguine"` metadata channel downstream crates read back as
/// `DEP_LINGUINE_RPATH` / `DEP_LINGUINE_FRAMEWORK_DIR`.
fn link_syphon_bridge(framework_dir: &Path) -> Result<(), String> {
    let framework_str = framework_dir
        .to_str()
        .ok_or_else(|| format!("framework path {} is not valid UTF-8", framework_dir.display()))?;

    cc::Build::new()
        .file("cpp/syphon_bridge.mm")
        .include("cpp")
        .flag("-ObjC++")
        .flag("-std=c++17")
        .flag("-fobjc-arc")
        .flag("-F")
        .flag(framework_str)
        .try_compile("syphon_bridge")
        .map_err(|err| format!("failed to compile cpp/syphon_bridge.mm: {err}"))?;

    // C++ runtime, required because syphon_bridge.mm is compiled as C++17.
    println!("cargo:rustc-link-lib=c++");

    println!("cargo:rustc-link-lib=framework=Syphon");
    println!("cargo:rustc-link-lib=framework=Metal");
    println!("cargo:rustc-link-lib=framework=IOSurface");
    println!("cargo:rustc-link-lib=framework=Cocoa");
    println!("cargo:rustc-link-lib=framework=QuartzCore");
    println!("cargo:rustc-link-search=framework={framework_str}");
    println!("cargo:rustc-link-arg=-Wl,-rpath,{framework_str}");

    // `cargo:rustc-link-arg` only applies to this crate's own binaries, not
    // downstream ones, so also publish the resolved directory via the
    // `links = "linguine"` metadata channel: downstream build scripts read
    // it back as `DEP_LINGUINE_RPATH` / `DEP_LINGUINE_FRAMEWORK_DIR`.
    println!("cargo::metadata=rpath={framework_str}");
    println!("cargo::metadata=framework_dir={framework_str}");

    Ok(())
}

/// Compiles and links the Spout bridge against the Spout2 SDK subset
/// committed at `vendor/Spout2` (see `scripts/fetch-spout.sh` for how that
/// subset is refreshed when the pinned tag bumps). Unlike Syphon (a dylib
/// framework needing rpath), Spout2 links statically, so — unlike
/// `build_syphon`'s `cargo::metadata=rpath=`/`framework_dir=` pair on the
/// `links = "linguine"` channel — no metadata is published here; there is
/// nothing downstream needs to locate at runtime.
fn build_spout() -> Result<(), String> {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR")
        .map_err(|err| format!("CARGO_MANIFEST_DIR is not set: {err}"))?;
    let crate_dir = Path::new(&manifest_dir);
    let spout2 = crate_dir.join("vendor").join("Spout2");
    let spout_dx = spout2.join("SpoutDirectX").join("SpoutDX");
    let spout_gl = spout2.join("SpoutGL");

    if !spout_dx.join("SpoutDX.cpp").exists() {
        return Err(format!(
            "Spout2 SDK not found at {} — checkout incomplete; the SDK subset is committed, so \
             re-clone the repository, or run scripts/fetch-spout.sh to re-fetch it.",
            spout2.display()
        ));
    }

    println!("cargo:rerun-if-changed=cpp/spout_bridge.cpp");
    println!("cargo:rerun-if-changed=cpp/spout_bridge.h");
    println!("cargo:rerun-if-changed={}", spout2.display());

    cc::Build::new()
        .cpp(true)
        .file("cpp/spout_bridge.cpp")
        .file(spout_dx.join("SpoutDX.cpp"))
        .file(spout_gl.join("SpoutDirectX.cpp"))
        .file(spout_gl.join("SpoutSenderNames.cpp"))
        .file(spout_gl.join("SpoutFrameCount.cpp"))
        .file(spout_gl.join("SpoutUtils.cpp"))
        .file(spout_gl.join("SpoutCopy.cpp"))
        .file(spout_gl.join("SpoutSharedMemory.cpp"))
        .include(&spout_dx)
        .include(&spout_gl)
        .include("cpp")
        .flag("/EHsc")
        .flag("/std:c++17")
        .try_compile("spout_bridge")
        .map_err(|err| format!("failed to compile cpp/spout_bridge.cpp: {err}"))?;

    for lib in
        ["d3d11", "dxgi", "user32", "gdi32", "shell32", "ole32", "comdlg32", "comctl32", "shlwapi"]
    {
        println!("cargo:rustc-link-lib={lib}");
    }

    Ok(())
}
