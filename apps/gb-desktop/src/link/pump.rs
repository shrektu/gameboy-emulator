use std::collections::VecDeque;
use std::time::{Duration, Instant};

use super::{NetEvent, Polled, SessionLink};
use crate::session::{Machine, T_CYCLES_PER_FRAME};

const ANSWER_WAIT: Duration = Duration::from_millis(4);
const MAX_CATCH_UP_CYCLES: u64 = 2 * T_CYCLES_PER_FRAME;
const HELD_EVENT_LIMIT: usize = 32;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum PumpState {
    Active,
    Ended,
}

pub(crate) trait Host {
    fn machine(&mut self) -> &mut Machine;
    fn catch_up(&mut self, cycles: u64) -> u64;
    fn holding(&self) -> bool;
}

impl Host for Machine {
    fn machine(&mut self) -> &mut Machine {
        self
    }

    fn catch_up(&mut self, cycles: u64) -> u64 {
        let mut ran = 0;
        while ran < cycles {
            ran += u64::from(self.step());
        }
        ran
    }

    fn holding(&self) -> bool {
        false
    }
}

pub(crate) struct Pump {
    link: SessionLink,
    clock: u64,
    offset: i128,
    held: VecDeque<NetEvent>,
    late_transfers: u64,
    awaiting_answer: bool,
    answer_wait_spent: bool,
}

impl Pump {
    pub(crate) fn new(link: SessionLink) -> Self {
        Self {
            link,
            clock: 0,
            offset: 0,
            held: VecDeque::new(),
            late_transfers: 0,
            awaiting_answer: false,
            answer_wait_spent: false,
        }
    }

    pub(crate) fn advance(&mut self, cycles: u32) {
        self.clock += u64::from(cycles);
    }

    pub(crate) fn late_transfers(&self) -> u64 {
        self.late_transfers
    }

    fn apply(&mut self, event: NetEvent, host: &mut impl Host) -> PumpState {
        match event {
            NetEvent::Linked => {
                self.clock = 0;
                self.offset = 0;
                host.machine().set_link_attached(true);
            }
            NetEvent::Transfer { byte, time } => {
                self.catch_up_to(time, host);
                self.offset = i128::from(self.clock) - i128::from(time);
                let reply = host.machine().receive_link_transfer(byte);
                self.link.send_reply(reply);
            }
            NetEvent::Answer(byte) => {
                self.awaiting_answer = false;
                host.machine().receive_link_answer(byte);
            }
            NetEvent::Lost => return self.end(host),
        }
        self.forward(host);
        PumpState::Active
    }

    fn catch_up_to(&mut self, time: u64, host: &mut impl Host) {
        let behind = i128::from(time) + self.offset - i128::from(self.clock);
        if behind <= 0 {
            return;
        }
        match u64::try_from(behind) {
            Ok(cycles) if cycles <= MAX_CATCH_UP_CYCLES => {
                self.clock += host.catch_up(cycles);
            }
            _ => self.late_transfers += 1,
        }
    }

    fn end(&mut self, host: &mut impl Host) -> PumpState {
        self.awaiting_answer = false;
        host.machine().set_link_attached(false);
        PumpState::Ended
    }

    fn forward(&mut self, host: &mut impl Host) {
        if let Some(byte) = host.machine().take_link_transfer() {
            self.link.send_transfer(byte, self.clock);
            self.awaiting_answer = true;
            self.answer_wait_spent = false;
        }
    }

    fn hold(&mut self, host: &mut impl Host) -> PumpState {
        loop {
            match self.link.poll() {
                Polled::Event(NetEvent::Lost) | Polled::Gone => return self.end(host),
                Polled::Event(event) => self.held.push_back(event),
                Polled::Empty => break,
            }
            if self.held.len() > HELD_EVENT_LIMIT {
                return self.end(host);
            }
        }
        PumpState::Active
    }

    fn next(&mut self) -> Polled {
        match self.held.pop_front() {
            Some(event) => Polled::Event(event),
            None => self.link.poll(),
        }
    }

    pub(crate) fn pump(&mut self, host: &mut impl Host) -> PumpState {
        loop {
            if host.holding() {
                return self.hold(host);
            }
            match self.next() {
                Polled::Event(event) => {
                    if self.apply(event, host) == PumpState::Ended {
                        return PumpState::Ended;
                    }
                }
                Polled::Empty => break,
                Polled::Gone => return self.end(host),
            }
        }
        self.forward(host);
        PumpState::Active
    }

    pub(crate) fn wait(&mut self, host: &mut impl Host, timeout: Duration) -> Option<PumpState> {
        if host.holding() {
            return None;
        }
        self.forward(host);
        let polled = match self.held.pop_front() {
            Some(event) => Polled::Event(event),
            None => self.link.wait(timeout),
        };
        match polled {
            Polled::Event(event) => Some(self.apply(event, host)),
            Polled::Empty => None,
            Polled::Gone => Some(self.end(host)),
        }
    }

    pub(crate) fn await_answer(&mut self, host: &mut impl Host) -> PumpState {
        if !self.awaiting_answer || self.answer_wait_spent {
            return PumpState::Active;
        }
        self.answer_wait_spent = true;
        let deadline = Instant::now() + ANSWER_WAIT;
        while self.awaiting_answer {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            match self.wait(host, left) {
                Some(PumpState::Ended) => return PumpState::Ended,
                Some(PumpState::Active) => {}
                None => break,
            }
        }
        PumpState::Active
    }
}
