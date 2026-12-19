//! XInput 1.4 snapshots for the existing launcher navigation worker.
use crate::input::*;
use std::time::{Duration, Instant};
use windows_sys::Win32::UI::Input::XboxController::*;

fn axis(value: i16) -> f32 {
    f32::from(value) / if value < 0 { 32768.0 } else { 32767.0 }
}

fn normalize(raw: XINPUT_GAMEPAD) -> ControllerState {
    let mut buttons = 0;
    for (bit, code) in [
        (XINPUT_GAMEPAD_START, MENU),
        (XINPUT_GAMEPAD_BACK, VIEW),
        (XINPUT_GAMEPAD_A, A),
        (XINPUT_GAMEPAD_B, B),
        (XINPUT_GAMEPAD_X, X),
        (XINPUT_GAMEPAD_Y, Y),
        (XINPUT_GAMEPAD_DPAD_UP, UP),
        (XINPUT_GAMEPAD_DPAD_DOWN, DOWN),
        (XINPUT_GAMEPAD_DPAD_LEFT, LEFT),
        (XINPUT_GAMEPAD_DPAD_RIGHT, RIGHT),
        (XINPUT_GAMEPAD_LEFT_SHOULDER, LEFT_SHOULDER),
        (XINPUT_GAMEPAD_RIGHT_SHOULDER, RIGHT_SHOULDER),
        (XINPUT_GAMEPAD_LEFT_THUMB, LEFT_STICK),
        (XINPUT_GAMEPAD_RIGHT_THUMB, RIGHT_STICK),
    ] {
        if raw.wButtons & bit != 0 {
            buttons |= code;
        }
    }
    ControllerState {
        buttons,
        left_trigger: f32::from(raw.bLeftTrigger) / 255.0,
        right_trigger: f32::from(raw.bRightTrigger) / 255.0,
        left_x: axis(raw.sThumbLX),
        left_y: axis(raw.sThumbLY),
        right_x: axis(raw.sThumbRX),
        right_y: axis(raw.sThumbRY),
    }
}

#[derive(Default)]
pub struct Controllers {
    retry: [Option<Instant>; XUSER_MAX_COUNT as usize],
}

impl Controllers {
    #[cfg(windows)]
    pub fn connected(&mut self) -> Vec<(u64, ControllerState)> {
        self.scan(Instant::now(), |slot| {
            let mut state = XINPUT_STATE::default();
            // SAFETY: slot is below XUSER_MAX_COUNT and state is valid writable storage.
            let result = unsafe { XInputGetState(slot, &mut state) };
            (result == 0).then_some(state.Gamepad)
        })
    }

    fn scan(
        &mut self,
        now: Instant,
        mut read: impl FnMut(u32) -> Option<XINPUT_GAMEPAD>,
    ) -> Vec<(u64, ControllerState)> {
        let mut devices = Vec::new();
        for (index, retry) in self.retry.iter_mut().enumerate() {
            if retry.is_some_and(|at| at > now) {
                continue;
            }
            if let Some(raw) = read(index as u32) {
                *retry = None;
                devices.push((index as u64, normalize(raw)));
            } else {
                // Avoid querying disconnected devices at the worker's 8 ms rate.
                *retry = Some(now + Duration::from_secs(1));
            }
        }
        devices
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_simultaneous_buttons_and_full_axis_ranges() {
        let pad = normalize(XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_DPAD_UP | XINPUT_GAMEPAD_RIGHT_SHOULDER,
            sThumbLX: i16::MIN,
            sThumbLY: i16::MAX,
            sThumbRY: -16384,
            bLeftTrigger: 255,
            ..Default::default()
        });
        assert_eq!(pad.buttons, A | UP | RIGHT_SHOULDER);
        assert_eq!(
            (pad.left_x, pad.left_y, pad.right_x, pad.right_y),
            (-1.0, 1.0, 0.0, -0.5)
        );
        assert_eq!((pad.left_trigger, pad.right_trigger), (1.0, 0.0));
    }

    #[test]
    fn tracks_slots_across_failures_and_reconnection() {
        let mut pads = Controllers::default();
        let t = Instant::now();
        let ids = |samples: Vec<(u64, ControllerState)>| {
            samples.into_iter().map(|p| p.0).collect::<Vec<_>>()
        };
        assert_eq!(
            ids(pads.scan(t, |i| (i % 2 == 1).then(XINPUT_GAMEPAD::default))),
            [1, 3]
        );
        let mut called = Vec::new();
        assert!(
            pads.scan(t, |i| {
                called.push(i);
                None
            })
            .is_empty()
        );
        assert_eq!(called, [1, 3]);
        assert_eq!(
            ids(pads.scan(t + Duration::from_secs(1), |_| Some(
                XINPUT_GAMEPAD::default()
            ))),
            [0, 1, 2, 3]
        );
    }
}
