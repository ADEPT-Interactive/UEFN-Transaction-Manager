//! Session decisions only. The host must authenticate the connector before
//! passing a heartbeat. A discovery result or successful attach is never proof.
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Project {
    pub content: PathBuf, // canonical host path after prefix mapping
    pub mount: String,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Editor {
    pub project: Project,
    pub pid: u32,
    pub started: u64, // process creation identity, not a wall clock comparison
}
pub enum Probe {
    Closed,
    Unknown,
    Ambiguous,
    Opening,
    Open { editor: Editor, python: bool },
}
pub struct Heartbeat {
    pub editor: Editor,
    pub generation: u64,
    pub received: Instant,
    pub ready: bool,
}
pub trait Transport {
    fn probe(&mut self) -> Probe;
    fn authenticated_heartbeat(&mut self) -> Option<Heartbeat>;
    // Implementations enqueue a focus-free attach, never synthesize keyboard input.
    fn request_attach(&mut self, editor: &Editor, generation: u64);
}
#[derive(Debug, PartialEq, Eq)]
pub enum State {
    Closed,
    Unknown,
    Ambiguous,
    Opening,
    DifferentProject,
    PythonRequired,
    Waiting,
    AwaitingReadiness,
    Connected,
}
pub struct Session {
    project: Project,
    editor: Option<Editor>,
    generation: u64,
    last: Option<Heartbeat>,
    next: Instant,
    attempts: u32,
}
impl Session {
    pub(crate) fn current(&self) -> Option<&Editor> {
        self.editor.as_ref()
    }
    pub fn new(project: Project, now: Instant) -> Self {
        Self {
            project,
            editor: None,
            generation: 0,
            last: None,
            next: now,
            attempts: 0,
        }
    }
    pub fn attempts(&self) -> u32 {
        self.attempts
    }
    fn clear(&mut self, state: State) -> State {
        self.editor = None;
        self.last = None;
        self.attempts = 0;
        state
    }
    pub fn poll(&mut self, transport: &mut impl Transport, now: Instant) -> State {
        let editor = match transport.probe() {
            Probe::Closed => return self.clear(State::Closed),
            Probe::Unknown => return self.clear(State::Unknown),
            Probe::Ambiguous => return self.clear(State::Ambiguous),
            Probe::Opening => return self.clear(State::Opening),
            Probe::Open { editor, python } => {
                if editor.project != self.project {
                    return self.clear(State::DifferentProject);
                }
                if editor.pid == 0 || editor.started == 0 {
                    return self.clear(State::Unknown);
                }
                if !python {
                    return self.clear(State::PythonRequired);
                }
                editor
            }
        };
        if self.editor.as_ref() != Some(&editor) {
            self.generation += 1;
            self.editor = Some(editor.clone());
            self.attempts = 0;
            self.last = None;
            self.next = now + Duration::from_secs(4);
        }
        if self
            .last
            .as_ref()
            .is_some_and(|b| now.duration_since(b.received) > Duration::from_secs(8))
        {
            self.generation += 1;
            self.last = None;
            self.next = now;
        }
        if let Some(beat) = transport.authenticated_heartbeat() {
            if beat.editor == editor
                && beat.generation == self.generation
                && beat.received <= now
                && now.duration_since(beat.received) <= Duration::from_secs(8)
                && self
                    .last
                    .as_ref()
                    .is_none_or(|last| beat.received > last.received)
            {
                self.last = Some(beat);
            }
        }
        if let Some(beat) = &self.last {
            self.attempts = 0;
            return if beat.ready {
                State::Connected
            } else {
                State::AwaitingReadiness
            };
        }
        if now >= self.next {
            self.attempts = self.attempts.saturating_add(1);
            self.next = now
                + Duration::from_secs(match self.attempts {
                    1 => 2,
                    2 => 5,
                    _ => 30,
                });
            transport.request_attach(&editor, self.generation);
        }
        State::Waiting
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Fake {
        editor: Editor,
        beat: Option<Heartbeat>,
        sent: Vec<u64>,
        ambiguous: bool,
    }
    impl Transport for Fake {
        fn probe(&mut self) -> Probe {
            if self.ambiguous {
                Probe::Ambiguous
            } else {
                Probe::Open {
                    editor: self.editor.clone(),
                    python: true,
                }
            }
        }
        fn authenticated_heartbeat(&mut self) -> Option<Heartbeat> {
            self.beat.take()
        }
        fn request_attach(&mut self, _: &Editor, g: u64) {
            self.sent.push(g)
        }
    }
    fn setup() -> (Session, Fake, Instant) {
        let now = Instant::now();
        let project = Project {
            content: "/island/Content".into(),
            mount: "Island".into(),
        };
        (
            Session::new(project.clone(), now),
            Fake {
                editor: Editor {
                    project,
                    pid: 123,
                    started: 1,
                },
                beat: None,
                sent: vec![],
                ambiguous: false,
            },
            now,
        )
    }
    #[test]
    fn delayed_attach_readiness_and_expiry() {
        let (mut s, mut t, start) = setup();
        let at = |sec| start + Duration::from_secs(sec);
        for sec in [0, 3, 4, 5, 6, 10, 11, 40, 41] {
            assert_eq!(s.poll(&mut t, at(sec)), State::Waiting)
        }
        assert_eq!(t.sent, vec![1, 1, 1, 1]);
        for (sec, g, ready, state) in [
            (42, 1, false, State::AwaitingReadiness),
            (43, 1, true, State::Connected),
            (52, 1, true, State::Waiting),
            (53, 2, true, State::Connected),
        ] {
            if sec == 52 {
                assert_eq!(s.poll(&mut t, at(sec)), State::Waiting)
            }
            t.beat = Some(Heartbeat {
                editor: t.editor.clone(),
                generation: g,
                received: at(sec),
                ready,
            });
            assert_eq!(s.poll(&mut t, at(sec)), state);
        }
    }
    #[test]
    fn identity_and_ambiguity_revoke_proof() {
        let (mut s, mut t, now) = setup();
        s.poll(&mut t, now);
        t.beat = Some(Heartbeat {
            editor: t.editor.clone(),
            generation: 1,
            received: now,
            ready: true,
        });
        assert_eq!(s.poll(&mut t, now), State::Connected);
        t.editor.started += 1;
        assert_eq!(s.poll(&mut t, now), State::Waiting);
        t.ambiguous = true;
        assert_eq!(s.poll(&mut t, now), State::Ambiguous);
        t.ambiguous = false;
        t.editor.project.mount = "Other".into();
        assert_eq!(s.poll(&mut t, now), State::DifferentProject);
    }
}
