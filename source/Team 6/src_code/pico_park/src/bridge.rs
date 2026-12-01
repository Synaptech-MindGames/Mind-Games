use crate::protocol::{FrameDecoder, PROTOCOL_VERSION, write_frame};
use bevy::prelude::Resource;
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::io::{self, Read};
use std::net::{SocketAddr, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const ACTION_TIMEOUT: Duration = Duration::from_millis(500);
const JUMP_BUFFER: Duration = Duration::from_millis(180);
pub const PICO_PARK_TASK_ID: &str = "pico-park";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BridgeAction {
    MoveLeft,
    MoveRight,
    Jump,
}

pub fn task_action_from_message(message: &Value) -> Option<Option<BridgeAction>> {
    if message.get("type").and_then(Value::as_str) != Some("task_action") {
        return None;
    }
    let valid_envelope = message.get("version").and_then(Value::as_u64) == Some(PROTOCOL_VERSION)
        && message.get("task").and_then(Value::as_str) == Some(PICO_PARK_TASK_ID)
        && message
            .get("source")
            .and_then(Value::as_str)
            .is_some_and(|value| !value.is_empty())
        && message
            .get("timestamp")
            .and_then(Value::as_f64)
            .is_some_and(f64::is_finite);
    if !valid_envelope || message.get("status").and_then(Value::as_str) != Some("emitted") {
        return Some(None);
    }
    let confidence = message.get("confidence").and_then(Value::as_f64);
    if !confidence.is_some_and(|value| value.is_finite() && (0.0..=1.0).contains(&value)) {
        return Some(None);
    }
    let action = match message.get("action").and_then(Value::as_str) {
        Some("move_left") => BridgeAction::MoveLeft,
        Some("move_right") => BridgeAction::MoveRight,
        Some("jump") => BridgeAction::Jump,
        _ => return Some(None),
    };
    Some(Some(action))
}

#[derive(Debug, Clone, Copy)]
enum BridgeEvent {
    Connected,
    Disconnected,
}

#[derive(Default)]
struct BridgeQueue {
    events: VecDeque<BridgeEvent>,
    latest_action: Option<(Option<BridgeAction>, Instant)>,
    blink_pulses: VecDeque<(Instant, u64)>,
    connected: bool,
}

#[derive(Default)]
struct BridgeBatch {
    events: Vec<BridgeEvent>,
    latest_action: Option<(Option<BridgeAction>, Instant)>,
    blink_pulses: u64,
}

#[derive(Resource, Default)]
pub struct BciControlState {
    direction: i8,
    action_deadline: Option<Instant>,
    jump_deadline: Option<Instant>,
    previous_action: Option<BridgeAction>,
    blink_pulse_count: u64,
}

impl BciControlState {
    fn apply_action(&mut self, action: Option<BridgeAction>, now: Instant) {
        let Some(action) = action else {
            self.neutral();
            return;
        };

        self.action_deadline = Some(now + ACTION_TIMEOUT);
        match action {
            BridgeAction::MoveLeft => {
                self.direction = -1;
                self.jump_deadline = None;
            }
            BridgeAction::MoveRight => {
                self.direction = 1;
                self.jump_deadline = None;
            }
            BridgeAction::Jump => {
                self.direction = 0;
                if self.previous_action != Some(BridgeAction::Jump) {
                    self.jump_deadline = Some(now + JUMP_BUFFER);
                }
            }
        }
        self.previous_action = Some(action);
    }

    pub(crate) fn record_blink_pulses(&mut self, pulses: u64) {
        self.blink_pulse_count = self.blink_pulse_count.saturating_add(pulses);
    }

    pub(crate) fn blink_pulse_count(&self) -> u64 {
        self.blink_pulse_count
    }

    pub(crate) fn neutral(&mut self) {
        self.direction = 0;
        self.action_deadline = None;
        self.jump_deadline = None;
        self.previous_action = None;
    }

    pub fn controls(&mut self, now: Instant) -> (i8, bool) {
        if self.action_deadline.is_some_and(|deadline| now >= deadline) {
            self.neutral();
        }
        let jump = self.jump_deadline.is_some_and(|deadline| now <= deadline);
        if !jump {
            self.jump_deadline = None;
        }
        (self.direction, jump)
    }
}

#[derive(Resource, Clone)]
pub struct InterfaceBridge {
    queue: Arc<Mutex<BridgeQueue>>,
    status: String,
    connected: bool,
}

impl InterfaceBridge {
    pub fn start(enabled: bool) -> Self {
        let queue = Arc::new(Mutex::new(BridgeQueue::default()));
        let mut bridge = Self {
            queue: Arc::clone(&queue),
            connected: false,
            status: if enabled {
                "Waiting for the authenticated EEG interface; BCI controls are neutral.".into()
            } else {
                "Keyboard mode".into()
            },
        };
        if !enabled {
            return bridge;
        }

        let host = std::env::var("MINDGAMES_HOST").ok();
        let port = std::env::var("MINDGAMES_PORT")
            .ok()
            .and_then(|value| value.parse::<u16>().ok());
        let token = std::env::var("MINDGAMES_TOKEN").ok();
        let (Some(host), Some(port), Some(token)) = (host, port, token) else {
            bridge.status =
                "No interface connection is configured; BCI controls remain neutral.".into();
            return bridge;
        };
        if token.is_empty() {
            bridge.status = "The interface token is empty; BCI controls remain neutral.".into();
            return bridge;
        }

        if thread::Builder::new()
            .name("pico-park-interface".into())
            .spawn(move || interface_reader(host, port, token, queue))
            .is_err()
        {
            bridge.status =
                "Could not start the interface reader; BCI controls remain neutral.".into();
        }
        bridge
    }

    pub fn status(&self) -> &str {
        &self.status
    }

    pub(crate) fn is_connected(&self) -> bool {
        self.connected
    }

    pub(crate) fn set_connected(&mut self, connected: bool) {
        self.connected = connected;
    }

    pub(crate) fn game_paused(&mut self) {
        self.status = "Game paused; BCI controls are neutral.".into();
    }

    pub(crate) fn game_resumed(&mut self) {
        self.status = "Game resumed; waiting for a fresh task action (neutral).".into();
    }

    pub(crate) fn game_restarted(&mut self) {
        self.status = "Game restarted; waiting for a fresh task action (neutral).".into();
    }

    fn drain_events(&mut self) -> BridgeBatch {
        let Ok(mut queue) = self.queue.lock() else {
            return BridgeBatch::default();
        };
        let now = Instant::now();
        while queue.blink_pulses.front().is_some_and(|(received_at, _)| {
            now.saturating_duration_since(*received_at) >= ACTION_TIMEOUT
        }) {
            queue.blink_pulses.pop_front();
        }
        let blink_pulses = queue
            .blink_pulses
            .drain(..)
            .fold(0_u64, |count, (_, pulses)| count.saturating_add(pulses));
        BridgeBatch {
            events: queue.events.drain(..).collect(),
            latest_action: queue.latest_action.take(),
            blink_pulses,
        }
    }
}

fn push_event(queue: &Arc<Mutex<BridgeQueue>>, event: BridgeEvent) {
    if let Ok(mut queue) = queue.lock() {
        match event {
            BridgeEvent::Connected => {
                queue.connected = true;
                queue.latest_action = None;
                queue.blink_pulses.clear();
                queue.events.push_back(BridgeEvent::Connected);
            }
            BridgeEvent::Disconnected => {
                queue.connected = false;
                queue.latest_action = None;
                queue.blink_pulses.clear();
                queue.events.push_back(BridgeEvent::Disconnected);
            }
        }
        while queue.events.len() > 64 {
            queue.events.pop_front();
        }
    }
}

fn push_task_action(
    queue: &Arc<Mutex<BridgeQueue>>,
    action: Option<BridgeAction>,
    received_at: Instant,
) {
    if let Ok(mut queue) = queue.lock() {
        if !queue.connected {
            return;
        }
        if action == Some(BridgeAction::Jump) {
            // The interface maps blink-to-jump into this action. Keep each fresh pulse.
            while queue
                .blink_pulses
                .front()
                .is_some_and(|(at, _)| received_at.saturating_duration_since(*at) >= ACTION_TIMEOUT)
            {
                queue.blink_pulses.pop_front();
            }
            if let Some((bucket_start, pulses)) = queue.blink_pulses.back_mut()
                && received_at.saturating_duration_since(*bucket_start) < Duration::from_millis(1)
            {
                *pulses = pulses.saturating_add(1);
            } else {
                queue.blink_pulses.push_back((received_at, 1));
            }
        }
        queue.latest_action = Some((action, received_at));
    }
}

fn interface_reader(host: String, port: u16, token: String, queue: Arc<Mutex<BridgeQueue>>) {
    let address = match format!("{host}:{port}").parse::<SocketAddr>() {
        Ok(address) => address,
        Err(_) => {
            push_event(&queue, BridgeEvent::Disconnected);
            return;
        }
    };
    let mut stream = match connect_with_retry(address) {
        Ok(stream) => stream,
        Err(_) => {
            push_event(&queue, BridgeEvent::Disconnected);
            return;
        }
    };
    let hello = json!({"version": PROTOCOL_VERSION, "type": "hello", "token": token});
    let connected = json!({"version": PROTOCOL_VERSION, "type": "connected"});
    if write_frame(&mut stream, &hello).is_err() || write_frame(&mut stream, &connected).is_err() {
        push_event(&queue, BridgeEvent::Disconnected);
        return;
    }
    let _ = stream.set_read_timeout(Some(Duration::from_millis(150)));
    push_event(&queue, BridgeEvent::Connected);

    let mut decoder = FrameDecoder::default();
    let mut buffer = [0_u8; 8192];
    loop {
        match stream.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => match decoder.feed(&buffer[..count]) {
                Ok(messages) => {
                    for message in messages {
                        if let Some(action) = task_action_from_message(&message) {
                            push_task_action(&queue, action, Instant::now());
                        }
                    }
                }
                Err(_) => break,
            },
            Err(error) if is_timeout(&error) => continue,
            Err(_) => break,
        }
    }
    push_event(&queue, BridgeEvent::Disconnected);
}

pub fn send_smoke_handshake_from_environment() -> io::Result<bool> {
    let host = std::env::var("MINDGAMES_HOST").ok();
    let port = std::env::var("MINDGAMES_PORT")
        .ok()
        .and_then(|value| value.parse::<u16>().ok());
    let token = std::env::var("MINDGAMES_TOKEN").ok();
    let (Some(host), Some(port), Some(token)) = (host, port, token) else {
        return Ok(false);
    };
    let address = format!("{host}:{port}")
        .parse::<SocketAddr>()
        .map_err(io::Error::other)?;
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
    stream.set_nodelay(true)?;
    write_frame(
        &mut stream,
        &json!({"version": PROTOCOL_VERSION, "type": "hello", "token": token}),
    )?;
    write_frame(
        &mut stream,
        &json!({"version": PROTOCOL_VERSION, "type": "connected"}),
    )?;
    Ok(true)
}

fn connect_with_retry(address: SocketAddr) -> io::Result<TcpStream> {
    let mut last_error = None;
    for attempt in 0..10 {
        match TcpStream::connect_timeout(&address, Duration::from_millis(500)) {
            Ok(stream) => {
                stream.set_nodelay(true)?;
                return Ok(stream);
            }
            Err(error) => last_error = Some(error),
        }
        if attempt < 9 {
            thread::sleep(Duration::from_millis(200));
        }
    }
    Err(last_error.unwrap_or_else(|| io::Error::other("interface connection failed")))
}

fn is_timeout(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
    )
}

pub fn update_interface(
    mut bridge: bevy::prelude::ResMut<InterfaceBridge>,
    mut controls: bevy::prelude::ResMut<BciControlState>,
) {
    let batch = bridge.drain_events();
    for event in batch.events {
        match event {
            BridgeEvent::Connected => {
                bridge.set_connected(true);
                bridge.status =
                    "Interface connected; no validated task action yet, so BCI controls are neutral."
                        .into();
            }
            BridgeEvent::Disconnected => {
                bridge.set_connected(false);
                controls.neutral();
                bridge.status = "Interface disconnected; BCI controls are neutral.".into();
            }
        }
    }
    if let Some((action, received_at)) = batch.latest_action
        && bridge.is_connected()
    {
        controls.apply_action(action, received_at);
        bridge.status = match action {
            Some(BridgeAction::MoveLeft) => "Interface action: move_left".into(),
            Some(BridgeAction::MoveRight) => "Interface action: move_right".into(),
            Some(BridgeAction::Jump) => "Interface action: jump".into(),
            None => {
                "Interface abstained or sent an unsupported action; controls are neutral.".into()
            }
        };
    }
    controls.record_blink_pulses(batch.blink_pulses);
    let action_was_active = controls.action_deadline.is_some();
    let _ = controls.controls(Instant::now());
    if action_was_active && controls.action_deadline.is_none() {
        bridge.status = "No fresh task action; BCI controls are neutral.".into();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn emitted(action: &str) -> Value {
        json!({
            "version": 1,
            "type": "task_action",
            "task": PICO_PARK_TASK_ID,
            "source": "test",
            "timestamp": 12.5,
            "action": action,
            "confidence": 0.9,
            "status": "emitted"
        })
    }

    #[test]
    fn only_emitted_allowlisted_actions_are_controls() {
        assert_eq!(
            task_action_from_message(&emitted("move_left")),
            Some(Some(BridgeAction::MoveLeft))
        );
        assert_eq!(
            task_action_from_message(&emitted("move_right")),
            Some(Some(BridgeAction::MoveRight))
        );
        assert_eq!(
            task_action_from_message(&emitted("jump")),
            Some(Some(BridgeAction::Jump))
        );
        assert_eq!(task_action_from_message(&emitted("focus")), Some(None));

        let mut unrelated_task = emitted("move_left");
        unrelated_task["task"] = json!("mindball");
        assert_eq!(task_action_from_message(&unrelated_task), Some(None));

        let mut abstained = emitted("jump");
        abstained["status"] = json!("abstained");
        assert_eq!(task_action_from_message(&abstained), Some(None));
        assert_eq!(
            task_action_from_message(&json!({"type": "eeg_snapshot"})),
            None
        );
    }

    #[test]
    fn malformed_confidence_or_timestamp_is_neutral() {
        let mut invalid_confidence = emitted("move_left");
        invalid_confidence["confidence"] = json!(1.1);
        assert_eq!(task_action_from_message(&invalid_confidence), Some(None));

        let mut invalid_timestamp = emitted("move_left");
        invalid_timestamp["timestamp"] = json!("old");
        assert_eq!(task_action_from_message(&invalid_timestamp), Some(None));
    }

    #[test]
    fn actions_expire_and_jump_is_edge_triggered() {
        let now = Instant::now();
        let mut state = BciControlState::default();
        state.apply_action(Some(BridgeAction::MoveLeft), now);
        assert_eq!(state.controls(now), (-1, false));
        assert_eq!(state.controls(now + ACTION_TIMEOUT), (0, false));

        state.apply_action(Some(BridgeAction::Jump), now);
        assert_eq!(state.controls(now), (0, true));
        state.apply_action(Some(BridgeAction::Jump), now + Duration::from_millis(30));
        assert_eq!(state.controls(now + Duration::from_millis(31)), (0, true));
        state.apply_action(None, now + Duration::from_millis(40));
        state.apply_action(Some(BridgeAction::Jump), now + Duration::from_millis(50));
        assert_eq!(state.controls(now + Duration::from_millis(51)), (0, true));
    }

    #[test]
    fn every_blink_pulse_survives_action_coalescing_and_disconnect_clears_pending_pulses() {
        use bevy::prelude::*;

        let queue = Arc::new(Mutex::new(BridgeQueue::default()));
        let bridge = InterfaceBridge {
            queue: Arc::clone(&queue),
            status: "starting".into(),
            connected: false,
        };
        let mut app = App::new();
        app.insert_resource(bridge)
            .init_resource::<BciControlState>()
            .add_systems(Update, update_interface);

        push_event(&queue, BridgeEvent::Connected);
        let now = Instant::now();
        push_task_action(&queue, Some(BridgeAction::Jump), now);
        push_task_action(&queue, Some(BridgeAction::Jump), now);
        push_task_action(&queue, None, now);
        app.update();

        assert!(app.world().resource::<InterfaceBridge>().is_connected());
        assert_eq!(
            app.world()
                .resource::<BciControlState>()
                .blink_pulse_count(),
            2
        );
        assert_eq!(
            app.world_mut()
                .resource_mut::<BciControlState>()
                .controls(Instant::now()),
            (0, false)
        );

        push_task_action(&queue, Some(BridgeAction::Jump), now);
        push_event(&queue, BridgeEvent::Disconnected);
        app.update();
        assert!(!app.world().resource::<InterfaceBridge>().is_connected());
        assert_eq!(
            app.world()
                .resource::<BciControlState>()
                .blink_pulse_count(),
            2,
            "a queued pre-disconnect pulse must be discarded"
        );
        assert_eq!(
            app.world_mut()
                .resource_mut::<BciControlState>()
                .controls(Instant::now()),
            (0, false)
        );

        push_event(&queue, BridgeEvent::Connected);
        push_task_action(
            &queue,
            Some(BridgeAction::Jump),
            Instant::now() - ACTION_TIMEOUT - Duration::from_millis(1),
        );
        app.update();
        assert_eq!(
            app.world()
                .resource::<BciControlState>()
                .blink_pulse_count(),
            2,
            "stale blink pulses must remain neutral"
        );
    }

    #[test]
    fn interface_status_returns_to_neutral_after_action_timeout() {
        use bevy::prelude::*;

        let queue = Arc::new(Mutex::new(BridgeQueue::default()));
        let bridge = InterfaceBridge {
            queue: Arc::clone(&queue),
            status: "starting".into(),
            connected: false,
        };
        let mut app = App::new();
        app.insert_resource(bridge)
            .init_resource::<BciControlState>()
            .add_systems(Update, update_interface);

        push_event(&queue, BridgeEvent::Connected);
        app.update();
        assert!(
            app.world()
                .resource::<InterfaceBridge>()
                .status()
                .contains("neutral")
        );

        push_task_action(
            &queue,
            Some(BridgeAction::MoveLeft),
            Instant::now() - ACTION_TIMEOUT - Duration::from_millis(1),
        );
        app.update();
        assert_eq!(
            app.world().resource::<InterfaceBridge>().status(),
            "No fresh task action; BCI controls are neutral."
        );
        assert_eq!(
            app.world_mut()
                .resource_mut::<BciControlState>()
                .controls(Instant::now()),
            (0, false)
        );
    }
}
