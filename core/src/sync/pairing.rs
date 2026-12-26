//! Makes sure that two devices are the two in front of the user before they are paired.
//!
//! Each picks a nonce, and the code is made of both and of what each device is known by. Whoever is
//! between the two would have to show the same code on both sides. It can't try nonces until that is
//! so: the one who asks has to settle on its own, by its hash, before it sees the other one.

use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};
use uuid::Uuid;

use super::{Keeper, Said, Word};
use crate::nearby::Device;

/// How long the other app may take to answer
const ANSWER: Duration = Duration::from_secs(15);
/// How long the user may take to compare the codes
const COMPARED: Duration = Duration::from_secs(180);

/// How far a pairing is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// The other device is being asked.
    Asking,
    /// The user is to say whether both devices show this code.
    Compare(String),
    /// The user has done so here, but not yet there.
    Waiting,
    /// The other device doesn't answer, or the user has declined there.
    Failed,
    /// One of both has a version of Some that the other one doesn't understand: this one, if it is
    /// `here`.
    Old { here: bool },
}

/// A device that is being added, or wants to be.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub device: Device,
    /// Whether it has asked, rather than this one
    pub asked_there: bool,
    pub step: Step,
}

pub struct Handshake {
    pairing: Pairing,
    nonce: String,
    /// The hash of the other one's nonce, if that has asked
    sealed: Option<String>,
    agreed_there: bool,
    /// Whether the other device knows that the user has agreed here
    agreement_heard: bool,
    until: Instant,
}

impl Handshake {
    fn new(device: Device, sealed: Option<String>) -> Self {
        Self {
            pairing: Pairing {
                device,
                asked_there: sealed.is_some(),
                step: Step::Asking,
            },
            nonce: Uuid::new_v4().to_string(),
            sealed,
            agreed_there: false,
            agreement_heard: false,
            until: Instant::now() + ANSWER,
        }
    }

    /// What the user sees of it. There is nothing to say about another device's wish before there is
    /// a code.
    pub fn shown(&self) -> Option<Pairing> {
        let is_silent = self.pairing.asked_there && self.pairing.step == Step::Asking;
        (!is_silent).then(|| self.pairing.clone())
    }

    /// When it has taken too long, unless it is over.
    pub fn until(&self) -> Option<Instant> {
        let goes_on = !matches!(self.pairing.step, Step::Failed | Step::Old { .. });
        goes_on.then_some(self.until)
    }

    fn compare(&mut self, code: String) {
        self.pairing.step = Step::Compare(code);
        self.until = Instant::now() + COMPARED;
    }
}

fn hash(texts: &[&str]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for text in texts {
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(text);
    }
    hash.finalize().into()
}

/// What `nonce` is announced with.
fn seal(nonce: &str) -> String {
    let hash = hash(&["some sealed", nonce]);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Six digits for the device that has asked and the other one, each with its ID and its nonce.
fn code(asker: (&str, &str), other: (&str, &str)) -> String {
    let hash = hash(&["some code", asker.0, asker.1, other.0, other.1]);
    let (number, _) = hash.split_first_chunk().expect("a hash is longer");
    let number = u64::from_be_bytes(*number) % 1_000_000;
    format!("{:03} {:03}", number / 1000, number % 1000)
}

impl Keeper {
    /// Whether the device `id` is the one that is being added.
    pub(super) fn pairs_with(&self, id: &str) -> bool {
        self.goes_on(id).is_some()
    }

    /// The pairing with the device `id`, if that isn't over.
    fn goes_on(&self, id: &str) -> Option<&Handshake> {
        let handshake = self.handshake.as_ref();
        handshake.filter(|it| it.pairing.device.id == id && it.until().is_some())
    }

    fn goes_on_mut(&mut self, id: &str) -> Option<&mut Handshake> {
        let handshake = self.handshake.as_mut();
        handshake.filter(|it| it.pairing.device.id == id && it.until().is_some())
    }

    pub(super) fn begin_pairing(&mut self, id: &str) {
        let found = self.found.iter().find(|device| device.id == id);
        let device = found.cloned().or_else(|| {
            // It is tried again, but is gone by now.
            let before = self.handshake.take().map(|it| it.pairing.device);
            before.filter(|device| device.id == id)
        });
        if let Some(device) = device {
            let handshake = Handshake::new(device, None);
            let sealed = seal(&handshake.nonce);
            self.handshake = Some(handshake);
            self.say(id, &Word::Pair { sealed }, Said::Pairing);
        }
    }

    pub(super) fn asked_to_pair(&mut self, from: Device, sealed: String) {
        let own = self.nearby.id().unwrap_or_default();
        let id = from.id.clone();
        let current = self.handshake.as_ref().filter(|it| it.until().is_some());
        if let Some(current) = current {
            let is_same = current.pairing.device.id == id;
            let is_asking = current.pairing.step == Step::Asking && current.sealed.is_none();
            if is_same && is_asking && own < id {
                // Both have asked at once, and the other one gives way.
                return;
            }
            if !is_same {
                return self.say(&id, &Word::Leave, Said::Other);
            }
        }
        let handshake = Handshake::new(from, Some(sealed));
        let nonce = handshake.nonce.clone();
        self.handshake = Some(handshake);
        self.say(&id, &Word::Nonce { nonce }, Said::Pairing);
    }

    /// The device that was asked has picked its nonce.
    pub(super) fn nonce_came(&mut self, id: &str, theirs: &str) {
        let own = self.nearby.id().unwrap_or_default();
        let Some(handshake) = self.goes_on_mut(id) else {
            return;
        };
        if handshake.sealed.is_some() || handshake.pairing.step != Step::Asking {
            return;
        }
        let nonce = handshake.nonce.clone();
        handshake.compare(code((&own, &nonce), (id, theirs)));
        self.say(id, &Word::Open { nonce }, Said::Pairing);
    }

    /// The device that has asked shows its nonce.
    pub(super) fn opened(&mut self, id: &str, theirs: &str) {
        let own = self.nearby.id().unwrap_or_default();
        let Some(handshake) = self.goes_on_mut(id) else {
            return;
        };
        if handshake.pairing.step != Step::Asking {
            return;
        }
        if handshake.sealed.as_ref() == Some(&seal(theirs)) {
            let code = code((id, theirs), (&own, &handshake.nonce));
            handshake.compare(code);
        } else {
            log::warn!("a device has changed its mind about its nonce");
            self.pairing_failed(true);
        }
    }

    pub(super) fn agree(&mut self) {
        let Some(handshake) = &mut self.handshake else {
            return;
        };
        if matches!(handshake.pairing.step, Step::Compare(_)) {
            handshake.pairing.step = Step::Waiting;
            let id = handshake.pairing.device.id.clone();
            self.say(&id, &Word::Agree, Said::Agreed);
        }
    }

    pub(super) fn agreed_there(&mut self, id: &str) {
        if let Some(handshake) = self.goes_on_mut(id)
            // Before the codes are there, nobody can have compared them.
            && handshake.pairing.step != Step::Asking
        {
            handshake.agreed_there = true;
            self.join(id);
        }
    }

    pub(super) fn agreement_heard(&mut self, id: &str) {
        if let Some(handshake) = self.goes_on_mut(id)
            && handshake.pairing.step == Step::Waiting
        {
            handshake.agreement_heard = true;
            self.join(id);
        }
    }

    /// Pairs the device `id` once the user has agreed on both.
    fn join(&mut self, id: &str) {
        let is_agreed = |it: &&Handshake| it.agreed_there && it.agreement_heard;
        let Some(handshake) = self.goes_on(id).filter(is_agreed) else {
            return;
        };
        let device = handshake.pairing.device.clone();
        self.handshake = None;
        self.adding = false;
        self.library.belong_to(self.nearby.id().as_deref());
        self.library.pair(id, &device.name, device.kind);
        self.peers.remove(id);
        self.learn();
        self.turn(true);
    }

    /// The user doesn't want to go on.
    pub(super) fn leave(&mut self) {
        let Some(handshake) = self.handshake.take() else {
            return;
        };
        if handshake.until().is_some() {
            self.say(&handshake.pairing.device.id, &Word::Leave, Said::Other);
        }
    }

    pub(super) fn left_there(&mut self, id: &str) {
        let Some(handshake) = self.goes_on(id) else {
            return;
        };
        let has_agreed = handshake.pairing.step == Step::Waiting;
        if handshake.pairing.asked_there && !has_agreed {
            // It was their idea, so there is nothing to say about it here.
            self.handshake = None;
        } else {
            self.pairing_failed(false);
        }
    }

    /// Ends the pairing, which the other device has to be told of if it is there to `tell`.
    pub(super) fn pairing_failed(&mut self, tell: bool) {
        let Some(handshake) = &mut self.handshake else {
            return;
        };
        let id = handshake.pairing.device.id.clone();
        if handshake.shown().is_some() {
            handshake.pairing.step = Step::Failed;
        } else {
            self.handshake = None;
        }
        if tell {
            self.say(&id, &Word::Leave, Said::Other);
        }
    }

    pub(super) fn pairing_is_old(&mut self, here: bool) {
        if let Some(handshake) = &mut self.handshake {
            handshake.pairing.step = Step::Old { here };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_the_same_on_both_sides_only() {
        let (one, other) = (("one", "1"), ("other", "2"));
        let shown = code(one, other);
        assert_eq!(shown.len(), 7);
        assert_eq!(shown, code(one, other));
        for changed in [
            code(other, one),
            code(("on", "e1"), other),
            code(("one", "3"), other),
            code(one, ("between", "2")),
        ] {
            assert_ne!(shown, changed);
        }
        assert_ne!(seal("1"), seal("2"));
    }
}
