use mindgames_pico_park::bridge::{InterfaceBridge, send_smoke_handshake_from_environment};
use mindgames_pico_park::runtime::{InputMode, run_game, run_headless_smoke_test};
use std::error::Error;

#[derive(Debug)]
struct Options {
    mode: InputMode,
    players: u8,
    smoke_test: bool,
}

fn main() -> Result<(), Box<dyn Error>> {
    let options = parse_args(std::env::args().skip(1))?;
    if options.smoke_test {
        run_headless_smoke_test().map_err(std::io::Error::other)?;
        let connected = send_smoke_handshake_from_environment()?;
        if connected {
            println!("Pico Park headless and interface-protocol smoke checks passed.");
        } else {
            println!("Pico Park headless smoke check passed.");
        }
        return Ok(());
    }

    if options.mode == InputMode::HandTracking {
        eprintln!("Hand tracking is not connected; player 1 will remain neutral.");
    }
    let bridge = InterfaceBridge::start(options.mode == InputMode::Bci);
    run_game(options.mode, options.players, bridge);
    Ok(())
}

fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Options, Box<dyn Error>> {
    let mut options = Options {
        mode: InputMode::Keyboard,
        players: 2,
        smoke_test: false,
    };
    let mut args = args.into_iter();
    while let Some(argument) = args.next() {
        match argument.as_str() {
            "--help" | "-h" => {
                println!(
                    "mindgames-pico-park [--mode keyboard|bci|hand-tracking] [--players 1..4]\n\
                     mindgames-pico-park --smoke-test\n\
                     Keyboard mode is the standalone default. BCI mode reads only emitted\n\
                     task_action messages from the authenticated Mind-Games interface."
                );
                std::process::exit(0);
            }
            "--mode" => {
                let value = args.next().ok_or("--mode requires a value")?;
                options.mode = match value.as_str() {
                    "keyboard" => InputMode::Keyboard,
                    "bci" => InputMode::Bci,
                    "hand-tracking" => InputMode::HandTracking,
                    _ => return Err(format!("unsupported input mode: {value}").into()),
                };
            }
            "--players" => {
                let value = args.next().ok_or("--players requires a value")?;
                let players = value.parse::<u8>()?;
                if !(1..=4).contains(&players) {
                    return Err("--players must be between 1 and 4".into());
                }
                options.players = players;
            }
            "--smoke-test" => options.smoke_test = true,
            _ => return Err(format!("unknown argument: {argument}; use --help").into()),
        }
    }
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_controls_are_keyboard_and_two_players() {
        let options = parse_args(Vec::<String>::new()).unwrap();
        assert_eq!(options.mode, InputMode::Keyboard);
        assert_eq!(options.players, 2);
        assert!(!options.smoke_test);
    }

    #[test]
    fn bci_mode_and_player_count_are_configurable() {
        let options = parse_args([
            "--mode".to_owned(),
            "bci".to_owned(),
            "--players".to_owned(),
            "4".to_owned(),
        ])
        .unwrap();
        assert_eq!(options.mode, InputMode::Bci);
        assert_eq!(options.players, 4);
    }

    #[test]
    fn invalid_player_count_is_rejected() {
        let error = parse_args(["--players".to_owned(), "5".to_owned()]).unwrap_err();
        assert!(error.to_string().contains("between 1 and 4"));
    }
}
