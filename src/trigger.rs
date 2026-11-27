//! Pure hold state machine. Platform adapters supply monotonic timestamps.
#![allow(dead_code)]
use std::time::Duration;
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    None,
    Show,
    Hide,
    Refresh,
}
#[derive(Debug, PartialEq, Eq)]
enum State {
    Idle,
    Pending(Duration),
    Visible,
}
pub struct Hold {
    state: State,
    threshold: Duration,
}
impl Hold {
    pub fn new(threshold: Duration) -> Self {
        Self {
            state: State::Idle,
            threshold,
        }
    }
    pub fn is_visible(&self) -> bool {
        self.state == State::Visible
    }
    pub fn is_active(&self) -> bool {
        self.state != State::Idle
    }
    pub fn should_prepare(&self, now: Duration, lead: Duration) -> bool {
        matches!(self.state, State::Pending(start) if now.saturating_sub(start) >= self.threshold.saturating_sub(lead))
    }
    pub fn press(&mut self, now: Duration) {
        if self.state == State::Idle {
            self.state = State::Pending(now);
        }
    }
    pub fn tick(&mut self, now: Duration) -> Effect {
        if let State::Pending(start) = self.state
            && now.saturating_sub(start) >= self.threshold
        {
            self.state = State::Visible;
            return Effect::Show;
        }
        Effect::None
    }
    pub fn cancel(&mut self) -> Effect {
        let effect = if self.state == State::Visible {
            Effect::Hide
        } else {
            Effect::None
        };
        self.state = State::Idle;
        effect
    }
    pub fn release(&mut self) -> Effect {
        self.cancel()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn release_repeat_and_disconnect() {
        let mut h = Hold::new(Duration::from_secs(3));
        h.press(Duration::ZERO);
        assert_eq!(h.tick(Duration::from_secs(2)), Effect::None);
        assert_eq!(h.release(), Effect::None);
        assert_eq!(h.tick(Duration::from_secs(5)), Effect::None);
        h.press(Duration::from_secs(6));
        h.press(Duration::from_secs(8));
        assert_eq!(h.tick(Duration::from_secs(9)), Effect::Show);
        assert_eq!(h.tick(Duration::from_secs(10)), Effect::None);
        assert_eq!(h.cancel(), Effect::Hide);
        assert_eq!(h.release(), Effect::None);
        h.press(Duration::from_secs(11));
        assert_eq!(h.tick(Duration::from_secs(14)), Effect::Show);
        assert_eq!(h.release(), Effect::Hide);
    }
}
