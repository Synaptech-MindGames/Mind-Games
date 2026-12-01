use mindgames_pico_park::protocol::FrameDecoder;
use serde_json::Value;
use std::io::Read;
use std::net::TcpListener;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

#[test]
fn launched_game_runs_headless_and_authenticates_the_interface_protocol() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind local test interface");
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || -> Result<(), String> {
        listener
            .set_nonblocking(true)
            .map_err(|error| error.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(8);
        let (mut stream, _) = loop {
            match listener.accept() {
                Ok(connection) => break connection,
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    if Instant::now() >= deadline {
                        return Err("game did not connect to the test interface".into());
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(error) => return Err(error.to_string()),
            }
        };
        stream
            .set_nonblocking(false)
            .map_err(|error| error.to_string())?;
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .map_err(|error| error.to_string())?;
        let mut decoder = FrameDecoder::default();
        let mut buffer = [0_u8; 256];
        let mut authenticated = false;
        let mut notified = false;
        while !notified {
            let count = stream
                .read(&mut buffer)
                .map_err(|error| error.to_string())?;
            if count == 0 {
                return Err("game closed before completing protocol handshake".into());
            }
            for message in decoder
                .feed(&buffer[..count])
                .map_err(|error| error.to_string())?
            {
                match message.get("type").and_then(Value::as_str) {
                    Some("hello") => {
                        authenticated = message.get("token").and_then(Value::as_str)
                            == Some("smoke-test-token");
                    }
                    Some("connected") if authenticated => notified = true,
                    _ => return Err("unexpected or unauthenticated game message".into()),
                }
            }
        }
        Ok(())
    });

    let output = Command::new(env!("CARGO_BIN_EXE_mindgames-pico-park"))
        .args(["--smoke-test"])
        .env("MINDGAMES_HOST", "127.0.0.1")
        .env("MINDGAMES_PORT", port.to_string())
        .env("MINDGAMES_TOKEN", "smoke-test-token")
        .output()
        .expect("launch Pico Park smoke test");

    let server_result = server.join().expect("test interface thread did not panic");
    assert!(
        server_result.is_ok(),
        "interface handshake failed: {server_result:?}"
    );
    assert!(
        output.status.success(),
        "smoke launch failed: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("interface-protocol smoke checks passed")
    );
}
