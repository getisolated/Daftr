//! Les règles vérifiées, par thème.

mod access;
mod concurrency;
mod links;
mod members;
mod objects;
mod pairings;
mod vaults;

use std::future::Future;
use std::pin::Pin;

use crate::suite::Suite;

type Run = for<'a> fn(&'a Suite) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send + 'a>>;

/// Une règle du contrat.
pub(crate) struct Check {
    pub(crate) name: &'static str,
    pub(crate) needs_other: bool,
    pub(crate) run: Run,
}

macro_rules! checks {
    ($($name:literal => $function:path),+ $(,)?) => {
        [$(Check { name: $name, needs_other: false, run: |suite| Box::pin($function(suite)) }),+]
    };
}

pub(crate) fn all() -> Vec<Check> {
    let mut all = Vec::new();
    all.extend(account_checks());
    all.extend(object_checks());
    all.extend(sharing_checks());
    all.push(Check {
        name: "un compte ne voit ni ne prend les coffres d'un autre",
        needs_other: true,
        run: |suite| Box::pin(access::accounts_are_isolated(suite)),
    });
    all
}

fn account_checks() -> impl IntoIterator<Item = Check> {
    checks![
        "un jeton absent ou inconnu est refusé" => access::bad_tokens_are_refused,
        "un jeton d'installation est propriétaire" => access::the_setup_token_owns_the_account,
        "un appareil ajouté a son propre jeton" => access::a_device_gets_its_token,
        "un appareil révoqué est refusé sans « revoked »" => access::a_revoked_device_is_unauthorized,
        "un coffre se crée une seule fois" => vaults::creation_is_idempotent,
        "un coffre supprimé disparaît et se recrée" => vaults::a_deleted_vault_can_be_recreated,
        "un identifiant mal formé est refusé" => vaults::malformed_identifiers_are_refused,
    ]
}

fn object_checks() -> impl IntoIterator<Item = Check> {
    checks![
        "les octets d'un objet sont rendus intacts" => objects::bytes_are_kept,
        "une mauvaise base est un conflit" => objects::a_wrong_base_conflicts,
        "un objet refusé n'empêche pas les autres" => objects::items_are_independent,
        "seule la dernière version est rendue" => objects::only_the_last_version_is_listed,
        "un objet vide est accepté" => objects::an_empty_object_is_accepted,
        "un curseur trop avancé rend le dernier rev" => objects::a_cursor_ahead_reveals_a_rollback,
        "epoch et generation sont contrôlés" => objects::epoch_and_generation_are_checked,
        "un envoi incohérent est refusé en entier" => objects::incoherent_batches_are_refused,
        "un objet trop gros est signalé seul" => objects::oversized_objects_are_reported,
        "la pagination ne perd rien" => objects::pages_cover_everything,
        "un seul de plusieurs envois simultanés gagne" => concurrency::one_writer_wins,
        "un lecteur ne saute aucun rev" => concurrency::a_reader_misses_nothing,
    ]
}

fn sharing_checks() -> impl IntoIterator<Item = Check> {
    checks![
        "un lien n'ouvre que son coffre" => links::a_link_opens_one_vault,
        "un lien en lecture n'écrit pas" => links::a_read_link_cannot_write,
        "un lien n'a pas les droits du propriétaire" => links::a_link_is_not_an_owner,
        "la création d'un lien est rejouable" => links::creation_can_be_replayed,
        "révoquer change la clé pour les autres liens" => links::revocation_rotates_the_key,
        "une révocation incomplète ne change rien" => links::a_partial_revocation_is_refused,
        "supprimer un coffre révoque ses liens" => links::deleting_a_vault_revokes_its_links,
        "les personnes entrées sont listées" => members::members_are_listed,
        "un lien ne retire que ses propres entrées" => members::a_link_only_removes_its_members,
        "une liaison acceptée transmet la réponse" => pairings::an_accepted_pairing_delivers,
        "une liaison refusée ne transmet rien" => pairings::a_refused_pairing_delivers_nothing,
        "deux demandes bloquent la liaison" => pairings::a_second_request_blocks_the_pairing,
        "une liaison expire" => pairings::pairings_expire,
        "une liaison ne donne aucun autre accès" => pairings::a_pairing_token_opens_nothing_else,
    ]
}
