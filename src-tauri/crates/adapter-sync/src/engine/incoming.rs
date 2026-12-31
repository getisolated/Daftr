//! Profils reçus en attente du choix de l'utilisateur : un nouveau profil, ou le profil
//! courant. Rien n'est écrit, ni même demandé à l'autre appareil, avant sa réponse.
//!
//! Une proposition ne vit que le temps de la connexion : l'appareil qui partage la renvoie à la
//! suivante. La réponse, elle, est retenue jusqu'à la fin de la réception, pour qu'une coupure
//! ne repose pas la question.

use std::sync::Arc;

use app::ports::sync::{ProfileOffer, SyncEvent};
use domain::sync::{DeviceKey, DeviceName, SpaceId};

use super::shared::State;
use super::{Command, Shared};
use crate::error::{Error, Result};
use crate::stores::ProfileKey;

/// Où va le contenu d'un profil reçu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OfferTarget<P> {
    /// Un nouveau profil, du même nom que l'original.
    NewProfile,
    /// Un profil d'ici, pas encore synchronisé : les notes des deux sont réunies.
    Existing(P),
}

/// Un profil proposé par un appareil connecté, en attente de réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingProfile {
    /// Le profil proposé.
    pub offer: ProfileOffer,
    /// L'appareil qui le partage.
    pub device: DeviceKey,
    /// Son nom.
    pub device_name: DeviceName,
}

impl PendingProfile {
    fn is(&self, device: &DeviceKey, space: &SpaceId) -> bool {
        self.device == *device && self.offer.space_id == *space
    }
}

impl<P: ProfileKey> Shared<P> {
    /// Met la proposition en attente (sans doublon) et prévient l'interface.
    pub(crate) fn hold_offer(&self, pending: PendingProfile) {
        {
            let mut state = self.state();
            state
                .incoming_offers
                .retain(|held| !held.is(&pending.device, &pending.offer.space_id));
            state.incoming_offers.push(pending);
        }
        self.publish(SyncEvent::ProfileOffersChanged);
    }

    /// La réponse déjà donnée pour ce profil, si sa réception n'est pas finie.
    pub(crate) fn offer_target(&self, device: DeviceKey, space: SpaceId) -> Option<OfferTarget<P>> {
        self.state().offer_targets.get(&(device, space)).cloned()
    }

    /// L'espace est arrivé ici : plus rien à demander à son sujet, quel que soit l'appareil.
    pub(crate) fn offer_settled(&self, space: &SpaceId) {
        self.state()
            .offer_targets
            .retain(|(_, settled), _| settled != space);
        self.drop_offers(|_, held| held.offer.space_id == *space);
    }

    /// L'appareil n'est plus connecté (sauf si une autre session l'a remplacé) : ses
    /// propositions reviendront avec lui.
    pub(crate) fn offers_disconnected(&self, device: &DeviceKey) {
        self.drop_offers(|state, held| {
            held.device == *device && !state.sessions.contains_key(device)
        });
    }

    fn drop_offers(&self, dropped: impl Fn(&State<P>, &PendingProfile) -> bool) {
        let changed = {
            let mut state = self.state();
            let held = std::mem::take(&mut state.incoming_offers);
            let before = held.len();
            let kept: Vec<_> = held
                .into_iter()
                .filter(|held| !dropped(&state, held))
                .collect();
            let changed = kept.len() != before;
            state.incoming_offers = kept;
            changed
        };
        if changed {
            self.publish(SyncEvent::ProfileOffersChanged);
        }
    }
}

/// Réponse de l'utilisateur : la réception démarre vers `target`. Refusée si la proposition n'est
/// plus en attente, ou si le profil choisi est déjà synchronisé (un seul espace par profil).
pub(super) async fn answer<P: ProfileKey>(
    shared: &Arc<Shared<P>>,
    device: DeviceKey,
    space: SpaceId,
    target: OfferTarget<P>,
) -> Result<()> {
    if let OfferTarget::Existing(profile) = &target {
        let synced = shared
            .stores
            .with(profile, |store| Ok(store.space_id()?.is_some()))
            .await?;
        if synced {
            return Err(Error::UnknownOffer);
        }
    }
    {
        let mut state = shared.state();
        let index = state
            .incoming_offers
            .iter()
            .position(|held| held.is(&device, &space))
            .ok_or(Error::UnknownOffer)?;
        state.incoming_offers.remove(index);
        state.offer_targets.insert((device, space), target);
    }
    shared.publish(SyncEvent::ProfileOffersChanged);
    // Sans session, la réponse sert à la prochaine proposition de cet appareil
    shared.command(&device, Command::AcceptOffer(space));
    Ok(())
}
