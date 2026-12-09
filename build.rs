fn main() {
    #[cfg(all(target_os = "windows", feature = "desktop"))]
    embed_windows_icon();
    println!("cargo:rerun-if-changed=android/app/build.gradle");
    println!("cargo:rerun-if-env-changed=REEXAUDIO_VERSION");
    let gradle = std::fs::read_to_string("android/app/build.gradle").unwrap();
    let version = gradle
        .lines()
        .find_map(|line| {
            let line = line.trim();
            line.strip_prefix(
                "versionName providers.gradleProperty('releaseVersionName').getOrElse('",
            )
            .and_then(|s| s.strip_suffix("')"))
            .or_else(|| {
                line.strip_prefix("versionName '")
                    .and_then(|s| s.strip_suffix('\''))
            })
        })
        .expect("Android versionName");
    let version = std::env::var("REEXAUDIO_VERSION")
        .ok()
        .filter(|value| !value.is_empty())
        .map(|value| value.trim_start_matches('v').to_owned())
        .unwrap_or_else(|| version.to_owned());
    println!("cargo:rustc-env=REEXAUDIO_VERSION={version}");
    #[cfg(feature = "desktop")]
    {
        let config = slint_build::CompilerConfiguration::new().with_library_paths(
            std::collections::HashMap::from([(
                "material".into(),
                std::path::PathBuf::from("vendor/material-1.1.0/material.slint"),
            )]),
        );
        slint_build::compile_with_config("ui/main.slint", config).unwrap();
    }
}

#[cfg(all(target_os = "windows", feature = "desktop"))]
fn embed_windows_icon() {
    use std::{env, path::PathBuf, process::Command};

    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    println!("cargo:rerun-if-changed=packaging/windows-icon.rc");
    println!("cargo:rerun-if-changed=packaging/reexaudio.ico");

    let rc = env::var_os("PATH")
        .and_then(|path| {
            env::split_paths(&path)
                .map(|dir| dir.join("rc.exe"))
                .find(|p| p.is_file())
        })
        .or_else(|| {
            let kits = PathBuf::from(env::var_os("ProgramFiles(x86)")?).join("Windows Kits/10/bin");
            let mut versions = std::fs::read_dir(kits)
                .ok()?
                .flatten()
                .map(|entry| entry.path().join("x64/rc.exe"))
                .filter(|path| path.is_file())
                .collect::<Vec<_>>();
            versions.sort();
            versions.pop()
        })
        .expect("Falta rc.exe del Windows SDK; instala Visual Studio Build Tools con Windows SDK");
    let output = PathBuf::from(env::var("OUT_DIR").unwrap()).join("reexaudio.res");
    let status = Command::new(rc)
        .current_dir("packaging")
        .arg("/nologo")
        .arg(format!("/fo{}", output.display()))
        .arg("windows-icon.rc")
        .status()
        .expect("No se pudo ejecutar rc.exe");
    assert!(status.success(), "No se pudo crear el icono de Windows");
    println!("cargo:rustc-link-arg-bin=reexaudio={}", output.display());
}
