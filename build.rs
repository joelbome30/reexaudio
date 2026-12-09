fn main() {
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
