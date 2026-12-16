use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Input snapshot shared by the OpenGL (LWJGL injection) and Vulkan (Win32
/// polling) paths. Bits: W, A, S, D, Space, Shift, LMB, RMB.
#[derive(Default)]
pub struct InputState {
    pub(crate) mask: u8,
    pub(crate) clicks: VecDeque<Instant>,
}

impl InputState {
    pub fn mask(&self) -> u8 {
        self.mask
    }

    pub fn set_key(&mut self, key: i32, pressed: bool, now: Instant) {
        let Ok(bit_index) = usize::try_from(key) else {
            return;
        };
        if bit_index >= 8 {
            return;
        }
        let bit = 1_u8 << bit_index;
        let was_pressed = self.mask & bit != 0;
        if pressed {
            self.mask |= bit;
            if !was_pressed && bit_index >= 6 {
                self.clicks.push_back(now);
            }
        } else {
            self.mask &= !bit;
        }
        self.prune(now);
    }

    pub fn apply_mask(&mut self, next: u8, now: Instant) {
        let rising = next & !self.mask;
        let clicks = rising & 0b1100_0000;
        for _ in 0..clicks.count_ones() {
            self.clicks.push_back(now);
        }
        self.mask = next;
        self.prune(now);
    }

    pub fn cps(&mut self, now: Instant) -> u32 {
        self.prune(now);
        u32::try_from(self.clicks.len()).unwrap_or(u32::MAX)
    }

    fn prune(&mut self, now: Instant) {
        while let Some(front) = self.clicks.front() {
            if now.saturating_duration_since(*front) >= Duration::from_secs(1) {
                self.clicks.pop_front();
            } else {
                break;
            }
        }
    }
}
