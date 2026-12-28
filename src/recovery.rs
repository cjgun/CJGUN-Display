use std::time::{Duration, Instant};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Idle,
    Once,
    Live,
    Waiting,
    Releasing,
    Stopping,
}
#[derive(Default)]
pub struct Recovery {
    pub deadline: Option<Instant>,
    confirmed: bool,
    attempt: u32,
}
impl Recovery {
    pub fn wake(&mut self, mode: Mode, now: Instant) -> bool {
        if !self.confirmed || !matches!(mode, Mode::Live | Mode::Waiting) {
            return false;
        }
        self.deadline = Some(now);
        self.attempt = 0;
        true
    }
    pub fn can_release(&self, mode: Mode) -> bool {
        self.confirmed && mode == Mode::Live && self.deadline.is_none()
    }
    pub fn released(&mut self, now: Instant) -> Mode {
        if !self.confirmed {
            return Mode::Idle;
        }
        self.deadline = Some(now + Duration::from_secs(10));
        self.attempt = 0;
        Mode::Waiting
    }
    pub fn confirmed(&mut self) {
        self.confirmed = true;
        self.attempt = 0;
        self.deadline = None;
    }
    pub fn failure(&mut self, mode: Mode, now: Instant) -> Mode {
        if mode == Mode::Releasing {
            return self.released(now);
        }
        if self.confirmed && matches!(mode, Mode::Live | Mode::Waiting) {
            let seconds = (1u64 << self.attempt).min(15);
            self.deadline = Some(now + Duration::from_secs(seconds));
            self.attempt = (self.attempt + 1).min(4);
            Mode::Waiting
        } else {
            *self = Self::default();
            Mode::Idle
        }
    }
}
#[test]
fn only_resume_confirmed_stream() {
    let now = Instant::now();
    let mut r = Recovery::default();
    for m in [Mode::Once, Mode::Live, Mode::Idle] {
        assert_eq!(r.failure(m, now), Mode::Idle)
    }
    r.confirmed();
    for secs in [1, 2, 4, 8, 15, 15] {
        assert_eq!(r.failure(Mode::Live, now), Mode::Waiting);
        assert_eq!(r.deadline, Some(now + Duration::from_secs(secs)));
    }
    r.confirmed();
    assert_eq!(r.failure(Mode::Live, now), Mode::Waiting);
    assert_eq!(r.deadline, Some(now + Duration::from_secs(1)));
    assert_eq!(r.failure(Mode::Stopping, now), Mode::Idle);
    assert_eq!(r.deadline, None);
    assert_eq!(r.failure(Mode::Live, now), Mode::Idle);
}

#[test]
fn wake_does_not_authorize_an_idle_or_unconfirmed_display() {
    let mut r = Recovery::default();
    let now = Instant::now();
    assert!(!r.wake(Mode::Live, now));
    r.confirmed();
    for mode in [Mode::Once, Mode::Stopping, Mode::Idle] {
        assert!(!r.wake(mode, now))
    }
    assert!(r.wake(Mode::Live, now));
    assert_eq!(r.deadline, Some(now));
    assert_eq!(r.failure(Mode::Live, now), Mode::Waiting);
    assert_eq!(r.deadline, Some(now + Duration::from_secs(1)));
    assert!(r.wake(Mode::Waiting, now));
    assert_eq!(r.deadline, Some(now));
    r.confirmed();
    assert!(r.deadline.is_none());
}

#[test]
fn release_needs_confirmation_and_can_be_cancelled() {
    let now = Instant::now();
    let mut r = Recovery::default();
    assert!(!r.can_release(Mode::Live));
    assert_eq!(r.released(now), Mode::Idle);
    r.confirmed();
    assert!(r.can_release(Mode::Live));
    assert_eq!(r.released(now), Mode::Waiting);
    assert!(!r.can_release(Mode::Waiting));
    assert_eq!(r.deadline, Some(now + Duration::from_secs(10)));
    assert_eq!(r.failure(Mode::Stopping, now), Mode::Idle);
    assert_eq!(r.deadline, None);
}
