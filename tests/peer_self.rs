use reexaudio::config::State;
use std::time::Duration;
use tokio::{process::Command, time::timeout};

#[tokio::test]
async fn refuses_its_own_pairing_link_before_opening_audio() {
    let dir = tempfile::tempdir().unwrap();
    let state = State::at(dir.path().into()).unwrap();
    let pairing = format!("http://127.0.0.1:53317/{}?profile=balanced", state.token);
    let mut peer = Command::new(env!("CARGO_BIN_EXE_reexaudio-peer"));
    peer.args([pairing.as_str(), "duplex"])
        .env("REEXAUDIO_STATE_DIR", dir.path())
        .kill_on_drop(true);
    let output = timeout(Duration::from_secs(5), peer.output())
        .await
        .unwrap()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("El enlace pertenece a este PC"),
        "{:?}",
        output
    );
}
