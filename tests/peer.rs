#![cfg(target_os = "linux")]

//! Exercise the real peer executable against the server with controlled PCM processes.
use reexaudio::{config::State, server::Server};
use std::{os::unix::fs::PermissionsExt, path::Path, process::Stdio, time::Duration};
use tempfile::TempDir;
use tokio::{
    process::{Child, Command},
    time::timeout,
};

fn script(dir: &Path, name: &str, body: &str) -> std::path::PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/usr/bin/python3\n{body}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path
}

async fn fixture() -> (TempDir, Server, String, tokio::task::JoinHandle<()>) {
    let dir = tempfile::tempdir().unwrap();
    let server_state = State::at(dir.path().join("server-state")).unwrap();
    let mut server_cfg = server_state.config().unwrap();
    server_cfg.reverse_sink = "physical-server".into();
    server_cfg.microphone = "server-mic".into();
    server_state.save(&server_cfg).unwrap();
    let client_state = State::at(dir.path().join("client-state")).unwrap();
    let mut client_cfg = client_state.config().unwrap();
    client_cfg.reverse_sink = "physical-client".into();
    client_cfg.microphone = "client-mic".into();
    client_state.save(&client_cfg).unwrap();
    let capture = script(
        dir.path(),
        "parec",
        r#"import os, sys, time
if '--channels=1' in sys.argv:
    mic = 'client-mic' if os.environ.get('REEXAUDIO_STATE_DIR', '').endswith('/client-state') else 'server-mic'
    assert '--device=' + mic in sys.argv, sys.argv
while True:
    os.write(1, b'\x01\x02\x03\x04' * 1920)
    time.sleep(0.01)"#,
    );
    let playback = script(
        dir.path(),
        "pacat",
        &format!(
            "import os, sys\nfrom pathlib import Path\nname = next(a.split('=', 1)[1] for a in sys.argv if a.startswith('--device='))\nwith (Path({:?}) / (name + '.pcm')).open('ab', buffering=0) as target:\n    while True:\n        data = os.read(0, 4096)\n        if not data: break\n        target.write(data)",
            dir.path()
        ),
    );
    let mut server = Server::new(server_state);
    server.capture_program = capture;
    server.playback_program = playback;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap().to_string();
    let app = server.router();
    let cancelled = server.cancel.clone();
    let task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(cancelled.cancelled_owned())
            .await
            .unwrap();
    });
    (dir, server, address, task)
}

fn peer(dir: &TempDir, url: &str, mode: &str) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_reexaudio-peer"));
    command
        .arg(url)
        .arg(mode)
        .env("REEXAUDIO_STATE_DIR", dir.path().join("client-state"))
        .env("PATH", format!("{}:/usr/bin:/bin", dir.path().display()))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    command
}

async fn wait_pcm(path: &Path) {
    timeout(Duration::from_secs(5), async {
        loop {
            if std::fs::metadata(path).is_ok_and(|meta| meta.len() >= 3840) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(&std::fs::read(path).unwrap()[..4], &[1, 2, 3, 4]);
}

async fn stop(mut child: Child) {
    let status = Command::new("kill")
        .args(["-INT", &child.id().unwrap().to_string()])
        .status()
        .await
        .unwrap();
    assert!(status.success());
    assert!(
        timeout(Duration::from_secs(5), child.wait())
            .await
            .unwrap()
            .unwrap()
            .success()
    );
}

#[tokio::test]
async fn peer_cli_uses_qr_link_for_send_receive_and_duplex() {
    let (dir, server, address, task) = fixture().await;
    let url = format!(
        "http://{address}/{}?profile=performance",
        server.state.token
    );
    let server_pcm = dir.path().join("physical-server.pcm");
    let client_pcm = dir.path().join("physical-client.pcm");

    let child = peer(&dir, &url, "send-desktop").spawn().unwrap();
    wait_pcm(&server_pcm).await;
    stop(child).await;
    std::fs::remove_file(&server_pcm).unwrap();

    let child = peer(&dir, &url, "receive-microphone").spawn().unwrap();
    wait_pcm(&client_pcm).await;
    stop(child).await;
    std::fs::remove_file(&client_pcm).unwrap();

    let child = peer(&dir, &url, "duplex").spawn().unwrap();
    tokio::join!(wait_pcm(&server_pcm), wait_pcm(&client_pcm));
    stop(child).await;

    let bad_url = format!("http://{address}/wrong-token");
    let result = timeout(
        Duration::from_secs(5),
        peer(&dir, &bad_url, "send-microphone").output(),
    )
    .await
    .unwrap()
    .unwrap();
    assert!(!result.status.success());

    server.cancel.cancel();
    server.tasks.close();
    timeout(Duration::from_secs(5), server.tasks.wait())
        .await
        .unwrap();
    timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn peer_reconnects_after_server_restart() {
    let (dir, server, address, task) = fixture().await;
    let url = format!("http://{address}/{}", server.state.token);
    let server_pcm = dir.path().join("physical-server.pcm");
    let child = peer(&dir, &url, "send-microphone").spawn().unwrap();
    wait_pcm(&server_pcm).await;

    server.cancel.cancel();
    server.tasks.close();
    timeout(Duration::from_secs(5), server.tasks.wait())
        .await
        .unwrap();
    timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
    std::fs::remove_file(&server_pcm).unwrap();

    let mut restarted = Server::new(State::at(dir.path().join("server-state")).unwrap());
    restarted.capture_program = dir.path().join("parec");
    restarted.playback_program = dir.path().join("pacat");
    let listener = tokio::net::TcpListener::bind(&address).await.unwrap();
    let cancelled = restarted.cancel.clone();
    let app = restarted.router();
    let task = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(cancelled.cancelled_owned())
            .await
            .unwrap();
    });
    wait_pcm(&server_pcm).await;
    stop(child).await;
    restarted.cancel.cancel();
    restarted.tasks.close();
    timeout(Duration::from_secs(5), restarted.tasks.wait())
        .await
        .unwrap();
    timeout(Duration::from_secs(5), task)
        .await
        .unwrap()
        .unwrap();
}
