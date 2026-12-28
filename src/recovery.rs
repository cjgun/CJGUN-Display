use std::time::{Duration, Instant};
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Idle,
    Once,
    Live,
    Waiting,
    Stopping,
}
#[derive(Default)]
pub struct Recovery {
    pub deadline: Option<Instant>,
    confirmed: bool,
    attempt: u32,
}
impl Recovery {
    pub fn confirmed(&mut self) {
        self.confirmed = true;
        self.attempt = 0;
        self.deadline = None;
    }
    pub fn failure(&mut self, mode: Mode, now: Instant) -> Mode {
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
