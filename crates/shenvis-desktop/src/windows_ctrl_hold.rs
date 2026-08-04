//! Windows-only modifier hold activation for system-wide dictation.
//!
//! The Tauri global-shortcut plugin requires one non-modifier key in every
//! shortcut, so it cannot represent Ctrl by itself. This module observes the
//! Windows low-level keyboard stream without suppressing events: Ctrl must stay
//! down for five seconds before Hold dictation starts, and releasing Ctrl stops
//! only a session started by this module.

use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};
use windows_sys::Win32::Foundation::{GetLastError, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, PeekMessageW, SetWindowsHookExW, TranslateMessage,
    UnhookWindowsHookEx, KBDLLHOOKSTRUCT, MSG, PM_REMOVE, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use crate::{start_dictation, stop_dictation};
use shenvis_core::events::DictationMode;

const CTRL_HOLD_THRESHOLD: Duration = Duration::from_secs(5);
const VK_LCONTROL: u32 = 0xA2;
const VK_RCONTROL: u32 = 0xA3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ControlEvent {
    Down,
    Up,
}

#[derive(Debug, Default)]
struct HoldState {
    ctrl_down: bool,
    armed: bool,
    started_at: Option<Instant>,
}

impl HoldState {
    fn on_down(&mut self, now: Instant) {
        if !self.ctrl_down {
            self.ctrl_down = true;
            self.started_at = Some(now);
        }
    }

    fn on_up(&mut self) -> bool {
        let was_armed = self.armed;
        self.ctrl_down = false;
        self.armed = false;
        self.started_at = None;
        was_armed
    }

    fn ready_to_arm(&self, now: Instant) -> bool {
        self.ctrl_down
            && !self.armed
            && self.started_at.is_some_and(|started| {
                now.saturating_duration_since(started) >= CTRL_HOLD_THRESHOLD
            })
    }
}

static CONTROL_EVENTS: OnceLock<Mutex<Option<Sender<ControlEvent>>>> = OnceLock::new();

/// Install the modifier-only Ctrl observer once for the lifetime of the app.
pub fn install(app: AppHandle) -> Result<(), String> {
    let (tx, rx) = mpsc::channel::<ControlEvent>();
    let sender_slot = CONTROL_EVENTS.get_or_init(|| Mutex::new(None));
    {
        let mut sender = sender_slot.lock().unwrap_or_else(|e| e.into_inner());
        if sender.is_some() {
            return Err("Ctrl hold observer is already installed".into());
        }
        *sender = Some(tx);
    }

    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    if let Err(error) = thread::Builder::new()
        .name("shenvis-ctrl-hold".into())
        .spawn(move || run(app, rx, ready_tx))
    {
        let mut sender = sender_slot.lock().unwrap_or_else(|e| e.into_inner());
        *sender = None;
        return Err(format!("could not start Ctrl hold observer: {error}"));
    }

    ready_rx
        .recv_timeout(Duration::from_secs(2))
        .map_err(|_| "Ctrl hold observer did not start in time".to_string())?
}

fn run(app: AppHandle, rx: Receiver<ControlEvent>, ready: Sender<Result<(), String>>) {
    let hook =
        unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), std::ptr::null_mut(), 0) };
    if hook.is_null() {
        let _ = ready.send(Err(format!(
            "SetWindowsHookExW failed with Win32 error {}",
            unsafe { GetLastError() }
        )));
        clear_sender();
        return;
    }

    let _ = ready.send(Ok(()));
    let mut state = HoldState::default();
    let mut message = MSG::default();
    let mut running = true;

    while running {
        // WH_KEYBOARD_LL callbacks are delivered to the installing thread,
        // which must keep pumping its message queue.
        unsafe {
            while PeekMessageW(&mut message, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }

        loop {
            match rx.try_recv() {
                Ok(ControlEvent::Down) => state.on_down(Instant::now()),
                Ok(ControlEvent::Up) => {
                    if state.on_up() {
                        let _ = stop_dictation(app.state());
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    running = false;
                    break;
                }
            }
        }

        if state.ready_to_arm(Instant::now()) {
            if !app
                .state::<std::sync::Arc<crate::AppState>>()
                .running
                .load(std::sync::atomic::Ordering::SeqCst)
                && start_dictation(app.clone(), app.state(), DictationMode::Hold).is_ok()
            {
                state.armed = true;
            }
        }

        thread::sleep(Duration::from_millis(5));
    }

    unsafe {
        UnhookWindowsHookEx(hook);
    }
    clear_sender();
}

fn clear_sender() {
    if let Some(slot) = CONTROL_EVENTS.get() {
        let mut sender = slot.lock().unwrap_or_else(|e| e.into_inner());
        *sender = None;
    }
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && lparam != 0 {
        let message = wparam as u32;
        let is_down = matches!(message, WM_KEYDOWN | WM_SYSKEYDOWN);
        let is_up = matches!(message, WM_KEYUP | WM_SYSKEYUP);
        if is_down || is_up {
            let key = *(lparam as *const KBDLLHOOKSTRUCT);
            if matches!(key.vkCode, VK_LCONTROL | VK_RCONTROL) {
                if let Some(slot) = CONTROL_EVENTS.get() {
                    if let Ok(sender) = slot.lock() {
                        if let Some(sender) = sender.as_ref() {
                            let _ = sender.send(if is_down {
                                ControlEvent::Down
                            } else {
                                ControlEvent::Up
                            });
                        }
                    }
                }
            }
        }
    }

    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctrl_hold_does_not_arm_before_five_seconds() {
        let started = Instant::now();
        let mut state = HoldState::default();
        state.on_down(started);
        assert!(!state.ready_to_arm(started + Duration::from_secs(4)));
        assert!(state.ready_to_arm(started + CTRL_HOLD_THRESHOLD));
    }

    #[test]
    fn releasing_ctrl_reports_only_an_armed_session() {
        let mut state = HoldState::default();
        assert!(!state.on_up());
        state.armed = true;
        assert!(state.on_up());
        assert!(!state.ctrl_down);
        assert!(!state.armed);
    }
}
