//! One-shot deadlines while the Windows window is still hidden. Once it is
//! shown no script is evaluated, no document is reloaded and no timer remains.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

const DATA: &str = "data:text/html;charset=utf-8;base64,";
/// NavigateToString presents the host HTML as a data URL. Accept that exact
/// document once, with no broad permission to load other data URLs.
#[derive(Clone, Default)]
pub struct Navigation(Rc<RefCell<Option<String>>>);
impl Navigation {
    pub fn expect(&self, html: &str) {
        *self.0.borrow_mut() = Some(STANDARD.encode(html));
    }
    pub fn allows(&self, url: &str) -> bool {
        if url == "about:blank" {
            return true;
        }
        let Some(body) = url.strip_prefix(DATA) else {
            return false;
        };
        let mut expected = self.0.borrow_mut();
        if expected.as_deref() != Some(body) {
            return false;
        }
        expected.take();
        true
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Ping,
    Reload,
    Explain,
}
pub struct Deadlines {
    next: Option<Instant>,
    step: Step,
    retry: Duration,
    fail: Duration,
    pub attempt: u8,
}
impl Deadlines {
    pub fn new(now: Instant) -> Self {
        let delays = [5000, 7500, 15000];
        #[cfg(feature = "acceptance")]
        let delays = if std::env::var("UTM_STUDIO_TEST").is_ok_and(|m| m.starts_with("startup")) {
            [700, 1200, 5500]
        } else {
            delays
        };
        Self::with_delays(now, delays)
    }
    fn with_delays(now: Instant, delays: [u64; 3]) -> Self {
        let [ping, retry, fail] = delays.map(Duration::from_millis);
        Self {
            next: Some(now + ping),
            step: Step::Ping,
            retry,
            fail,
            attempt: 0,
        }
    }
    pub fn done(&mut self) {
        self.next = None;
    }
    pub fn wake(&self) -> Option<Instant> {
        self.next
    }
    pub fn poll(&mut self, now: Instant) -> Option<Step> {
        if now < self.next? {
            return None;
        }
        let step = self.step;
        match step {
            Step::Ping => {
                self.step = Step::Reload;
                self.next = Some(now + self.retry);
            }
            Step::Reload => {
                self.attempt = 1;
                self.step = Step::Explain;
                self.next = Some(now + self.fail);
            }
            Step::Explain => self.done(),
        }
        Some(step)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn embedded_bytes_only_once() {
        let n = Navigation::default();
        let url = |s: &str| format!("{DATA}{}", STANDARD.encode(s));
        assert!(!n.allows(&url("local")));
        n.expect("local");
        assert!(n.allows("about:blank"));
        for denied in [
            "file:///local",
            "https://example.invalid/",
            &url("other"),
            &format!("{}#jump", url("local")),
        ] {
            assert!(!n.allows(denied));
        }
        assert!(n.clone().allows(&url("local")));
        assert!(!n.allows(&url("local")));
        n.expect("retry");
        assert!(!n.allows(&url("local")));
        assert!(n.allows(&url("retry")));
    }
    #[test]
    fn one_reload_then_help_even_after_os_suspend() {
        let t = Instant::now();
        let at = |n| t + Duration::from_millis(n);
        let mut d = Deadlines::with_delays(t, [4, 5, 6]);
        assert!(d.poll(at(3)).is_none());
        assert_eq!(d.poll(at(900)), Some(Step::Ping));
        assert_eq!(d.wake(), Some(at(905)));
        assert!(d.poll(at(904)).is_none());
        assert_eq!(d.poll(at(905)), Some(Step::Reload));
        assert_eq!(d.attempt, 1);
        assert!(d.poll(at(910)).is_none());
        assert_eq!(d.poll(at(911)), Some(Step::Explain));
        assert!(d.wake().is_none() && d.poll(at(999)).is_none());
        for n in 0..3 {
            let mut d = Deadlines::with_delays(t, [4, 5, 6]);
            for i in 0..n {
                d.poll(at(8 + i * 8));
            }
            d.done();
            assert!(d.wake().is_none() && d.poll(at(999)).is_none());
        }
    }
}
