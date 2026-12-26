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

fn run_loop<F>(
    rx: mpsc::Receiver<Command>,
    status: Arc<Mutex<PlayerStatus>>,
    mut emit: F,
) where
    F: FnMut(PlayerEvent) + Send + 'static,
{
    let sleeper = spin_sleep::SpinSleeper::default();
    let mut plan: Option<DrawPlan> = None;
    let mut current_index = 0usize;
    let mut running = false;
    let mut paused = false;
    let mut next_deadline: Option<Instant> = None;
    let mut skip_next_overrun_check = false;
    let mut task_started = Instant::now();
    let mut accumulated_active = Duration::ZERO;
    let mut segment_started = Instant::now();

    let sync_status = |running: bool, paused: bool, current_index: usize| {
        let mut guard = status.lock();
        guard.running = running;
        guard.paused = paused;
        guard.current_index = current_index;
    };

    let elapsed_ms = |accumulated: Duration, seg_start: Instant, is_paused: bool| -> u64 {
        let total = if is_paused {
            accumulated
        } else {
            accumulated + seg_start.elapsed()
        };
        total.as_millis() as u64
    };

    let handle_cmd = |cmd: Command,
                      plan: &mut Option<DrawPlan>,
                      current_index: &mut usize,
                      running: &mut bool,
                      paused: &mut bool,
                      next_deadline: &mut Option<Instant>,
                      skip_next_overrun_check: &mut bool,
                      task_started: &mut Instant,
                      accumulated_active: &mut Duration,
                      segment_started: &mut Instant,
                      emit: &mut F|
     -> bool {
        match cmd {
            Command::Start(new_plan) => {
                *plan = Some(new_plan);
                *current_index = 0;
                *running = true;
                *paused = false;
                *next_deadline = Some(Instant::now());
                *skip_next_overrun_check = true;
                *task_started = Instant::now();
                *accumulated_active = Duration::ZERO;
                *segment_started = Instant::now();
                sync_status(true, false, 0);
            }
            Command::Pause => {
                if *running && !*paused {
                    *paused = true;
                    *next_deadline = None;
                    *skip_next_overrun_check = true;
                    *accumulated_active += segment_started.elapsed();
                    sync_status(true, true, *current_index);
                    emit(PlayerEvent::SendAction(input::NO_INPUT));
                }
            }
            Command::Resume => {
                if *running && *paused {
                    *paused = false;
                    *skip_next_overrun_check = true;
                    *segment_started = Instant::now();
                    *next_deadline = Some(Instant::now());
                    sync_status(true, false, *current_index);
                }
            }
            Command::Stop => {
                let was_active = *running || *paused;
                *plan = None;
                *current_index = 0;
                *running = false;
                *paused = false;
                *next_deadline = None;
                *skip_next_overrun_check = false;
                sync_status(false, false, 0);
                emit(PlayerEvent::SendAction(input::NO_INPUT));
                if was_active {
                    emit(PlayerEvent::Stopped);
                }
            }
            Command::Shutdown => {
                let was_active = *running || *paused;
                *plan = None;
                *running = false;
                *paused = false;
                sync_status(false, false, 0);
                if was_active {
                    emit(PlayerEvent::SendAction(input::NO_INPUT));
                }
                return true;
            }
        }
        false
    };

    loop {
        // Drain any immediately queued commands first so Stop/Pause always take priority.
        let mut shutdown = false;
        while let Ok(cmd) = rx.try_recv() {
            if handle_cmd(
                cmd,
                &mut plan,
                &mut current_index,
                &mut running,
                &mut paused,
                &mut next_deadline,
                &mut skip_next_overrun_check,
                &mut task_started,
                &mut accumulated_active,
                &mut segment_started,
                &mut emit,
            ) {
                shutdown = true;
                break;
            }
        }
        if shutdown {
            break;
        }

        if !running || paused {
            match rx.recv() {
                Ok(cmd) => {
                    if handle_cmd(
                        cmd,
                        &mut plan,
                        &mut current_index,
                        &mut running,
                        &mut paused,
                        &mut next_deadline,
                        &mut skip_next_overrun_check,
                        &mut task_started,
                        &mut accumulated_active,
                        &mut segment_started,
                        &mut emit,
                    ) {
                        break;
                    }
                }
                Err(_) => break,
            }
            continue;
        }

        let Some(deadline) = next_deadline else {
            continue;
        };

        let now = Instant::now();
        if deadline > now {
            let remaining = deadline - now;
            // Wake slightly early when remaining > 3ms to check for commands while avoiding busy-spin.
            if remaining > Duration::from_millis(3) {
                let wait = remaining - Duration::from_millis(2);
                match rx.recv_timeout(wait) {
                    Ok(cmd) => {
                        if handle_cmd(
                            cmd,
                            &mut plan,
                            &mut current_index,
                            &mut running,
                            &mut paused,
                            &mut next_deadline,
                            &mut skip_next_overrun_check,
                            &mut task_started,
                            &mut accumulated_active,
                            &mut segment_started,
                            &mut emit,
                        ) {
                            break;
                        }
                        continue;
                    }
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => break,
                }
            } else {
                sleeper.sleep(remaining);
            }
        }

        // Re-check commands right after waking.
        while let Ok(cmd) = rx.try_recv() {
            if handle_cmd(
                cmd,
                &mut plan,
                &mut current_index,
                &mut running,
                &mut paused,
                &mut next_deadline,
                &mut skip_next_overrun_check,
                &mut task_started,
                &mut accumulated_active,
                &mut segment_started,
                &mut emit,
            ) {
                shutdown = true;
                break;
            }
        }
        if shutdown {
            break;
        }
        if !running || paused {
            continue;
        }

        let fire_time = Instant::now();
        if current_index > 0 {
            if skip_next_overrun_check {
                skip_next_overrun_check = false;
            } else if let Some(expected) = next_deadline {
                let late_by = fire_time.saturating_duration_since(expected);
                if late_by.as_millis() as u64 > OVERRUN_THRESHOLD_MS {
                    paused = true;
                    skip_next_overrun_check = true;
                    next_deadline = None;
                    accumulated_active += segment_started.elapsed();
                    sync_status(true, true, current_index);
                    emit(PlayerEvent::SendAction(input::NO_INPUT));
                    emit(PlayerEvent::TimingOverrun {
                        current_frame: current_index,
                        late_by_ms: late_by.as_millis() as u64,
                    });
                    continue;
                }
            }
        } else {
            skip_next_overrun_check = false;
        }

        let Some(active_plan) = plan.as_ref() else {
            running = false;
            sync_status(false, false, 0);
            continue;
        };

        if current_index >= active_plan.frames.len() {
            let total_elapsed = elapsed_ms(accumulated_active, segment_started, false);
            running = false;
            paused = false;
            plan = None;
            next_deadline = None;
            sync_status(false, false, current_index);
            emit(PlayerEvent::SendAction(input::NO_INPUT));
            emit(PlayerEvent::Finished {
                elapsed_ms: total_elapsed,
            });
            continue;
        }

        let frame = active_plan.frames[current_index];
        let total_frames = active_plan.frames.len();
        current_index += 1;
        sync_status(true, false, current_index);

        emit(PlayerEvent::SendAction(frame.action));
        emit(PlayerEvent::Progress {
            current_frame: current_index,
            total_frames,
            row: frame.row,
            column: frame.column,
            elapsed_ms: elapsed_ms(accumulated_active, segment_started, false),
        });

        let duration = Duration::from_millis(u64::from(frame.duration_ms));
        next_deadline = Some(fire_time + duration);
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

    #[test]
    fn player_pause_resume_and_stop() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let events_cb = Arc::clone(&events);
        let player = ActionQueuePlayer::new(move |ev| {
            events_cb.lock().push(ev);
        });

        let plan = make_plan(vec![
            ActionFrame { action: input::BTN_A, duration_ms: 40, row: 0, column: 0 },
            ActionFrame { action: input::NO_INPUT, duration_ms: 40, row: 0, column: 0 },
        ]);

        player.start(plan.clone());
        thread::sleep(Duration::from_millis(10));
        player.pause();
        thread::sleep(Duration::from_millis(20));

        assert!(player.is_paused());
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
        thread::sleep(Duration::from_millis(150));
        assert!(!player.is_running());
        assert!(events.lock().iter().any(|e| matches!(e, PlayerEvent::Finished { .. })));

        player.start(plan);
        thread::sleep(Duration::from_millis(5));
        player.stop();
        thread::sleep(Duration::from_millis(20));
        assert!(!player.is_running());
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
