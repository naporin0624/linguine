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

/// Compiles and links the Syphon bridge. Filled in during Stage L3.
fn build_syphon() -> Result<(), String> {
    Ok(())
}

/// Compiles and links the Spout bridge. Filled in during Stage L4.
fn build_spout() -> Result<(), String> {
    Ok(())
}
