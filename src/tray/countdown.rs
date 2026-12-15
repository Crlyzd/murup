/// Tracks the tray auto-exit countdown in seconds, pausing while the flyout is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountdownTimer {
    pub remaining_secs: u64,
    pub initial_secs: u64,
    pub paused: bool,
}

impl CountdownTimer {
    /// Creates a new running countdown with the given initial duration in seconds.
    pub fn new(initial_secs: u64) -> Self {
        Self {
            remaining_secs: initial_secs,
            initial_secs,
            paused: false,
        }
    }

    /// Advances the timer by one second when active. Returns `true` once expired.
    pub fn tick(&mut self) -> bool {
        if self.paused {
            return false;
        }
        if self.remaining_secs > 0 {
            self.remaining_secs -= 1;
        }
        self.remaining_secs == 0
    }

    /// Pauses the countdown (e.g., while the interactive flyout window is visible).
    pub fn pause(&mut self) {
        self.paused = true;
    }

    /// Resumes the countdown (e.g., when the flyout window is hidden back to tray).
    pub fn resume(&mut self) {
        self.paused = false;
    }

    /// Updates the configured duration and resets the remaining countdown to `secs`.
    pub fn set_duration(&mut self, secs: u64) {
        self.initial_secs = secs;
        self.remaining_secs = secs;
    }

    /// Formats the remaining countdown as `MM:SS`.
    pub fn format_mm_ss(&self) -> String {
        let mins = self.remaining_secs / 60;
        let secs = self.remaining_secs % 60;
        format!("{mins:02}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_decrements_and_expires() {
        let mut timer = CountdownTimer::new(3);
        assert_eq!(timer.format_mm_ss(), "00:03");
        assert!(!timer.tick());
        assert_eq!(timer.remaining_secs, 2);
        assert!(!timer.tick());
        assert_eq!(timer.remaining_secs, 1);
        assert!(timer.tick());
        assert_eq!(timer.remaining_secs, 0);
        assert_eq!(timer.format_mm_ss(), "00:00");
        assert!(timer.tick());
    }

    #[test]
    fn pause_and_resume_on_hide() {
        let mut timer = CountdownTimer::new(180);
        assert!(!timer.tick());
        assert_eq!(timer.remaining_secs, 179);

        timer.pause();
        assert!(timer.paused);
        assert!(!timer.tick());
        assert!(!timer.tick());
        assert_eq!(timer.remaining_secs, 179);

        timer.resume();
        assert!(!timer.paused);
        assert!(!timer.tick());
        assert_eq!(timer.remaining_secs, 178);
        assert_eq!(timer.format_mm_ss(), "02:58");
    }

    #[test]
    fn set_duration_updates_timer_and_formats() {
        let mut timer = CountdownTimer::new(180);
        assert!(!timer.tick());
        timer.set_duration(300);
        assert_eq!(timer.initial_secs, 300);
        assert_eq!(timer.remaining_secs, 300);
        assert_eq!(timer.format_mm_ss(), "05:00");
    }
}
