//! Deux connexions sur la même base, comme pour un profil synchronisé qui n'est pas actif.

use std::time::Duration;

use super::{SqliteStore, add_note, new_note, notes};
use crate::storage;

#[test]
fn a_write_that_reads_first_survives_another_connection() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("daftr.db");
    let (one, other) = (
        SqliteStore::open(&path).unwrap(),
        SqliteStore::open(&path).unwrap(),
    );

    std::thread::scope(|scope| {
        let written = one.write(|transaction, _| {
            let count = "SELECT COUNT(*) FROM notes";
            let before: i64 = transaction
                .query_row(count, [], |row| row.get(0))
                .map_err(storage)?;
            // L'autre connexion écrit entre la lecture et l'écriture, ou attend son tour
            scope.spawn(|| notes(&other).insert(&new_note("autre", "", None)).unwrap());
            std::thread::sleep(Duration::from_millis(100));
            let insert = "INSERT INTO folders (name) VALUES (?)";
            transaction.execute(insert, [before]).map_err(storage)
        });
        assert_eq!(written.unwrap(), 1);
    });
    add_note(&one, "encore", None);
    assert_eq!(notes(&one).all().unwrap().len(), 2);
}
