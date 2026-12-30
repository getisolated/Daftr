//! Liaison d'un appareil : demande de l'appareil, puis réponse du propriétaire.

use std::time::{Duration, Instant};

use cloud_protocol::messages::{
    MAX_PAIRING_BYTES, MAX_PAIRING_TTL, NewPairing, PairingAnswer, PairingState, PairingStatus,
};
use cloud_protocol::{AccessToken, ErrorCode, Opaque, PairingId, TokenHash};

use super::{Account, Caller, Outcome, State};

/// Temps laissé au propriétaire pour confirmer.
const CONFIRMATION: Duration = Duration::from_secs(300);

/// Temps laissé à l'appareil pour lire la réponse.
const COLLECTION: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub(super) struct Pairing {
    account: Account,
    token: TokenHash,
    state: PairingState,
    request: Option<Opaque>,
    answer: Option<Opaque>,
    deadline: Instant,
}

/// Côté qui appelle.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Owner,
    Device,
}

impl State {
    pub(crate) fn add_pairing(&mut self, caller: Caller, new: &NewPairing) -> Outcome<()> {
        let account = caller.account()?;
        if !(1..=MAX_PAIRING_TTL).contains(&new.ttl) {
            return Err(ErrorCode::Invalid);
        }
        self.forget_expired_pairings();
        if let Some(known) = self.pairings.get(&new.id) {
            let same = known.account == account && known.token == new.token_hash;
            return if same { Ok(()) } else { Err(ErrorCode::Exists) };
        }
        let pairing = Pairing {
            account,
            token: new.token_hash,
            state: PairingState::Waiting,
            request: None,
            answer: None,
            deadline: Instant::now() + Duration::from_secs(new.ttl),
        };
        self.pairings.insert(new.id, pairing);
        Ok(())
    }

    pub(crate) fn pairing(
        &mut self,
        token: Option<&AccessToken>,
        id: PairingId,
    ) -> Outcome<PairingStatus> {
        let (pairing, side) = self.find_pairing(token, id)?;
        Ok(PairingStatus {
            state: pairing.state,
            request: pairing.request.clone().filter(|_| side == Side::Owner),
            answer: pairing.answer.clone().filter(|_| side == Side::Device),
        })
    }

    pub(crate) fn request_pairing(
        &mut self,
        token: Option<&AccessToken>,
        id: PairingId,
        request: Opaque,
    ) -> Outcome<()> {
        let pairing = self.pairing_as(token, id, Side::Device)?;
        check_size(&request)?;
        match pairing.state {
            PairingState::Waiting => {
                pairing.state = PairingState::Requested;
                pairing.request = Some(request);
                pairing.deadline = Instant::now() + CONFIRMATION;
                Ok(())
            }
            // La même demande renvoyée après une réponse perdue
            _ if pairing.request.as_ref() == Some(&request) => Ok(()),
            PairingState::Requested => {
                pairing.state = PairingState::Contested;
                Err(ErrorCode::InvalidState)
            }
            PairingState::Accepted | PairingState::Refused | PairingState::Contested => {
                Err(ErrorCode::InvalidState)
            }
        }
    }

    pub(crate) fn answer_pairing(
        &mut self,
        token: Option<&AccessToken>,
        id: PairingId,
        answer: PairingAnswer,
    ) -> Outcome<()> {
        let pairing = self.pairing_as(token, id, Side::Owner)?;
        if answer.accept != answer.answer.is_some() {
            return Err(ErrorCode::Invalid);
        }
        answer.answer.as_ref().map_or(Ok(()), check_size)?;
        if pairing.state != PairingState::Requested {
            return Err(ErrorCode::InvalidState);
        }
        pairing.state = if answer.accept {
            PairingState::Accepted
        } else {
            PairingState::Refused
        };
        pairing.answer = answer.answer;
        pairing.deadline = Instant::now() + COLLECTION;
        Ok(())
    }

    pub(crate) fn finish_pairing(
        &mut self,
        token: Option<&AccessToken>,
        id: PairingId,
    ) -> Outcome<()> {
        self.pairing_as(token, id, Side::Device)?;
        self.pairings.remove(&id);
        Ok(())
    }

    fn pairing_as(
        &mut self,
        token: Option<&AccessToken>,
        id: PairingId,
        expected: Side,
    ) -> Outcome<&mut Pairing> {
        let (pairing, side) = self.find_pairing(token, id)?;
        if side == expected {
            Ok(pairing)
        } else {
            Err(ErrorCode::Forbidden)
        }
    }

    /// Une liaison inconnue ou expirée répond avant le contrôle du jeton : l'appareil doit
    /// lire « code expiré », pas « jeton refusé ».
    fn find_pairing(
        &mut self,
        token: Option<&AccessToken>,
        id: PairingId,
    ) -> Outcome<(&mut Pairing, Side)> {
        self.forget_expired_pairings();
        let known = self.pairings.get(&id).ok_or(ErrorCode::NotFound)?;
        let side = if token.is_some_and(|token| token.hash() == known.token) {
            Side::Device
        } else if self.caller(token)?.account()? == known.account {
            Side::Owner
        } else {
            return Err(ErrorCode::NotFound);
        };
        let pairing = self.pairings.get_mut(&id).ok_or(ErrorCode::NotFound)?;
        Ok((pairing, side))
    }

    fn forget_expired_pairings(&mut self) {
        let now = Instant::now();
        self.pairings.retain(|_, pairing| pairing.deadline > now);
    }
}

fn check_size(opaque: &Opaque) -> Outcome<()> {
    if opaque.as_bytes().len() <= MAX_PAIRING_BYTES {
        Ok(())
    } else {
        Err(ErrorCode::TooLarge)
    }
}
