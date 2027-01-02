//! High-precision drawing queue player with overrun auto-pause and guaranteed NO_INPUT release.

use crate::input;
use crate::planner::DrawPlan;
use parking_lot::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const OVERRUN_THRESHOLD_MS: u64 = 25;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerEvent {
    SendAction(u64),
    Progress {
        current_frame: usize,
        total_frames: usize,
        row: u16,
        column: u16,
        elapsed_ms: u64,
    },
    TimingOverrun {
        current_frame: usize,
        late_by_ms: u64,
    },
    Finished {
        elapsed_ms: u64,
    },
    Stopped,
}

enum Command {
    Start(DrawPlan),
    Pause,
    Resume,
    Stop,
    Shutdown,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct PlayerStatus {
    pub running: bool,
    pub paused: bool,
    pub current_index: usize,
}

pub struct ActionQueuePlayer {
    tx: Sender<Command>,
    status: Arc<Mutex<PlayerStatus>>,
    worker: Option<JoinHandle<()>>,
}

impl ActionQueuePlayer {
    pub fn new<F>(on_event: F) -> Self
    where
        F: FnMut(PlayerEvent) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let status = Arc::new(Mutex::new(PlayerStatus::default()));
        let status_bg = Arc::clone(&status);

        let worker = thread::Builder::new()
            .name("autosplatoon-player".into())
            .spawn(move || run_loop(rx, status_bg, on_event))
            .expect("failed to spawn action queue player thread");

        Self {
            tx,
            status,
            worker: Some(worker),
        }
    }

    pub fn status(&self) -> PlayerStatus {
        *self.status.lock()
    }

    pub fn is_running(&self) -> bool {
        self.status.lock().running
    }

    pub fn is_paused(&self) -> bool {
        self.status.lock().paused
    }

    pub fn start(&self, plan: DrawPlan) {
        let _ = self.tx.send(Command::Start(plan));
    }

    pub fn pause(&self) {
        let _ = self.tx.send(Command::Pause);
    }

    pub fn resume(&self) {
        let _ = self.tx.send(Command::Resume);
    }

    pub fn stop(&self) {
        let _ = self.tx.send(Command::Stop);
    }
}

impl Drop for ActionQueuePlayer {
    fn drop(&mut self) {
        let _ = self.tx.send(Command::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

struct PlayerWorker<F> {
    status: Arc<Mutex<PlayerStatus>>,
    emit: F,
    plan: Option<DrawPlan>,
    current_index: usize,
    running: bool,
    paused: bool,
    next_deadline: Option<Instant>,
    skip_next_overrun_check: bool,
    accumulated_active: Duration,
    segment_started: Instant,
}

impl<F: FnMut(PlayerEvent)> PlayerWorker<F> {
    fn sync_status(&self) {
        *self.status.lock() = PlayerStatus {
            running: self.running,
            paused: self.paused,
            current_index: self.current_index,
        };
    }

    fn elapsed_ms(&self) -> u64 {
        let total = if self.paused {
            self.accumulated_active
        } else {
            self.accumulated_active + self.segment_started.elapsed()
        };
        total.as_millis() as u64
    }

    fn handle_cmd(&mut self, cmd: Command) -> bool {
        match cmd {
            Command::Start(new_plan) => {
                self.plan = Some(new_plan);
                self.current_index = 0;
                self.running = true;
                self.paused = false;
                self.next_deadline = Some(Instant::now());
                self.skip_next_overrun_check = true;
                self.accumulated_active = Duration::ZERO;
                self.segment_started = Instant::now();
                self.sync_status();
            }
            Command::Pause if self.running && !self.paused => {
                self.paused = true;
                self.next_deadline = None;
                self.skip_next_overrun_check = true;
                self.accumulated_active += self.segment_started.elapsed();
                self.sync_status();
                (self.emit)(PlayerEvent::SendAction(input::NO_INPUT));
            }
            Command::Resume if self.running && self.paused => {
                self.paused = false;
                self.skip_next_overrun_check = true;
                self.segment_started = Instant::now();
                self.next_deadline = Some(Instant::now());
                self.sync_status();
            }
            Command::Stop => {
                let was_active = self.running || self.paused;
                self.plan = None;
                self.current_index = 0;
                self.running = false;
                self.paused = false;
                self.next_deadline = None;
                self.skip_next_overrun_check = false;
                self.sync_status();
                (self.emit)(PlayerEvent::SendAction(input::NO_INPUT));
                if was_active {
                    (self.emit)(PlayerEvent::Stopped);
                }
            }
            Command::Shutdown => {
                let was_active = self.running || self.paused;
                self.plan = None;
                self.running = false;
                self.paused = false;
                self.sync_status();
                if was_active {
                    (self.emit)(PlayerEvent::SendAction(input::NO_INPUT));
                }
                return true;
            }
            Command::Pause | Command::Resume => {}
        }
        false
    }

    fn drain_cmds(&mut self, rx: &mpsc::Receiver<Command>) -> bool {
        while let Ok(cmd) = rx.try_recv() {
            if self.handle_cmd(cmd) {
                return true;
            }
        }
        false
    }

    fn run_active_playback(&mut self, rx: &mpsc::Receiver<Command>, sleeper: &spin_sleep::SpinSleeper) -> bool {
        let Some(active_plan) = self.plan.take() else {
            self.running = false;
            self.sync_status();
            return false;
        };
        let total_frames = active_plan.frames.len();
        let mut next_deadline = self.next_deadline.unwrap_or_else(Instant::now);
        let mut restore_plan = true;
        let mut shutdown = false;

        loop {
            let now = Instant::now();
            if next_deadline > now {
                let remaining = next_deadline - now;
                if remaining > Duration::from_millis(3) {
                    match rx.recv_timeout(remaining - Duration::from_millis(2)) {
                        Ok(cmd) => {
                            let is_start = matches!(cmd, Command::Start(_));
                            if is_start {
                                restore_plan = false;
                            }
                            if self.handle_cmd(cmd) {
                                restore_plan = false;
                                shutdown = true;
                                break;
                            }
                            if !self.running || self.paused || is_start {
                                break;
                            }
                            continue;
                        }
                        Err(RecvTimeoutError::Disconnected) => {
                            restore_plan = false;
                            shutdown = true;
                            break;
                        }
                        Err(RecvTimeoutError::Timeout) => continue,
                    }
                }
                sleeper.sleep(remaining);
            }

            if let Ok(cmd) = rx.try_recv() {
                let mut exit = false;
                let mut first = Some(cmd);
                while let Some(c) = first.take().or_else(|| rx.try_recv().ok()) {
                    let is_start = matches!(c, Command::Start(_));
                    if is_start {
                        restore_plan = false;
                    }
                    if self.handle_cmd(c) {
                        restore_plan = false;
                        shutdown = true;
                        exit = true;
                        break;
                    }
                    if is_start {
                        exit = true;
                        break;
                    }
                }
                if exit || !self.running || self.paused {
                    break;
                }
            }

            if self.current_index >= total_frames {
                let total_elapsed = self.elapsed_ms();
                self.running = false;
                self.paused = false;
                self.next_deadline = None;
                restore_plan = false;
                self.sync_status();
                (self.emit)(PlayerEvent::SendAction(input::NO_INPUT));
                (self.emit)(PlayerEvent::Finished {
                    elapsed_ms: total_elapsed,
                });
                break;
            }

            let fire_time = Instant::now();
            if self.skip_next_overrun_check {
                self.skip_next_overrun_check = false;
            } else {
                let late_by_ms = fire_time.saturating_duration_since(next_deadline).as_millis() as u64;
                if late_by_ms > OVERRUN_THRESHOLD_MS {
                    self.paused = true;
                    self.skip_next_overrun_check = true;
                    self.next_deadline = None;
                    self.accumulated_active += self.segment_started.elapsed();
                    self.sync_status();
                    (self.emit)(PlayerEvent::SendAction(input::NO_INPUT));
                    (self.emit)(PlayerEvent::TimingOverrun {
                        current_frame: self.current_index,
                        late_by_ms,
                    });
                    break;
                }
            }

            let frame = active_plan.frames[self.current_index];
            self.current_index += 1;
            self.sync_status();

            let elapsed_ms = self.elapsed_ms();
            (self.emit)(PlayerEvent::SendAction(frame.action));
            (self.emit)(PlayerEvent::Progress {
                current_frame: self.current_index,
                total_frames,
                row: frame.row,
                column: frame.column,
                elapsed_ms,
            });
            next_deadline = fire_time + Duration::from_millis(u64::from(frame.duration_ms));
            self.next_deadline = Some(next_deadline);
        }

        if restore_plan && self.plan.is_none() && (self.running || self.paused) {
            self.plan = Some(active_plan);
        }
        shutdown
    }
}

fn run_loop<F: FnMut(PlayerEvent) + Send + 'static>(
    rx: mpsc::Receiver<Command>,
    status: Arc<Mutex<PlayerStatus>>,
    emit: F,
) {
    let sleeper = spin_sleep::SpinSleeper::default();
    let mut w = PlayerWorker {
        status,
        emit,
        plan: None,
        current_index: 0,
        running: false,
        paused: false,
        next_deadline: None,
        skip_next_overrun_check: false,
        accumulated_active: Duration::ZERO,
        segment_started: Instant::now(),
    };

    loop {
        if w.drain_cmds(&rx) {
            break;
        }
        if !w.running || w.paused {
            match rx.recv() {
                Ok(cmd) => {
                    if w.handle_cmd(cmd) {
                        break;
                    }
                    continue;
                }
                Err(_) => break,
            }
        }
        if w.run_active_playback(&rx, &sleeper) {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planner::ActionFrame;
    use std::time::Duration;

    fn make_plan(frames: Vec<ActionFrame>) -> DrawPlan {
        let duration_ms = frames.iter().map(|f| u64::from(f.duration_ms)).sum();
        DrawPlan {
            frames,
            duration_ms,
            black_pixels: 0,
            skipped_pixels: 0,
        }
    }

    fn wait_until(timeout: Duration, mut pred: impl FnMut() -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if pred() {
                return true;
            }
            thread::sleep(Duration::from_millis(5));
        }
        pred()
    }

    #[test]
    fn player_pause_resume_and_stop() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);
        let player = ActionQueuePlayer::new(move |ev| {
            events_cb.lock().push(ev);
        });

        let plan = make_plan(vec![
            ActionFrame { action: input::BTN_A, duration_ms: 60, row: 0, column: 0 },
            ActionFrame { action: input::NO_INPUT, duration_ms: 40, row: 0, column: 0 },
        ]);

        player.start(plan.clone());
        assert!(wait_until(Duration::from_secs(1), || {
            player.status().current_index >= 1
        }));
        player.pause();
        assert!(wait_until(Duration::from_secs(1), || player.is_paused()));
        assert_eq!(
            events.lock().iter().rev().find_map(|e| match e {
                PlayerEvent::SendAction(a) => Some(*a),
                _ => None,
            }),
            Some(input::NO_INPUT)
        );
        let idx = player.status().current_index;
        thread::sleep(Duration::from_millis(60));
        assert_eq!(player.status().current_index, idx);

        player.resume();
        assert!(wait_until(Duration::from_secs(2), || !player.is_running()));
        assert!(events.lock().iter().any(|e| matches!(e, PlayerEvent::Finished { .. })));

        player.start(plan);
        assert!(wait_until(Duration::from_secs(1), || player.is_running()));
        player.stop();
        assert!(wait_until(Duration::from_secs(1), || !player.is_running()));
        assert!(events.lock().iter().any(|e| matches!(e, PlayerEvent::Stopped)));
        assert_eq!(
            events.lock().iter().rev().find_map(|e| match e {
                PlayerEvent::SendAction(a) => Some(*a),
                _ => None,
            }),
            Some(input::NO_INPUT)
        );
    }

    #[test]
    fn player_stops_cleanly_on_drop() {
        let last_action = Arc::new(Mutex::new(None));
        let last_cb = Arc::clone(&last_action);
        {
            let player = ActionQueuePlayer::new(move |ev| {
                if let PlayerEvent::SendAction(a) = ev {
                    *last_cb.lock() = Some(a);
                }
            });
            player.start(make_plan(vec![
                ActionFrame { action: input::BTN_A, duration_ms: 100, row: 0, column: 0 },
                ActionFrame { action: input::BTN_B, duration_ms: 100, row: 0, column: 1 },
            ]));
            thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(*last_action.lock(), Some(input::NO_INPUT));
    }
}
