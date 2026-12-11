use reexaudio::config::{Config, State};
use serde::{Serialize, Serializer, ser::Error};

struct Failing;

impl Serialize for Failing {
    fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
        Err(S::Error::custom("serialización fallida"))
    }
}

#[test]
fn saves_new_and_existing_config() {
    let dir = tempfile::tempdir().unwrap();
    let state = State::at(dir.path().join("state")).unwrap();
    let mut config = Config {
        volume: 80,
        ..Config::default()
    };
    state.save(&config).unwrap();
    assert_eq!(state.config().unwrap().volume, 80);

    config.volume = 120;
    config.microphone = "USB microphone".into();
    config.theme = Some(2);
    state.save(&config).unwrap();
    let saved = state.config().unwrap();
    assert_eq!(saved.volume, 120);
    assert_eq!(saved.microphone, "USB microphone");
    assert_eq!(saved.theme, Some(2));
}

#[test]
fn older_config_keeps_existing_theme_preference_and_default_microphone() {
    let cfg: Config = serde_json::from_str(r#"{"volume":80,"dark":false}"#).unwrap();
    assert!(cfg.microphone.is_empty());
    assert_eq!(cfg.theme, None);
    assert!(!cfg.dark);
}

#[test]
fn serialization_failure_does_not_destroy_existing_config() {
    let dir = tempfile::tempdir().unwrap();
    let state = State::at(dir.path().join("state")).unwrap();
    let config = Config {
        volume: 90,
        ..Config::default()
    };
    state.save(&config).unwrap();

    let result = reexaudio::config::atomic_json(&state.dir.join("config.json"), &Failing);
    assert!(result.is_err());
    assert_eq!(state.config().unwrap().volume, 90);
}

#[test]
fn concurrent_saves_do_not_share_a_temporary_file() {
    let dir = tempfile::tempdir().unwrap();
    let state = State::at(dir.path().join("state")).unwrap();
    let handles: Vec<_> = (0..16)
        .map(|index| {
            let state = state.clone();
            std::thread::spawn(move || {
                let config = Config {
                    volume: 50 + index,
                    ..Config::default()
                };
                state.save(&config).unwrap();
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    assert!((50..66).contains(&state.config().unwrap().volume));
}
