//! Cadrage de la réception : longueur du manifeste, manifeste JSON, octets des objets.

use crate::messages::Changes;

const LENGTH_BYTES: usize = 4;

/// Page de `changes` illisible.
#[derive(Debug, thiserror::Error)]
pub enum FrameError {
    /// Réponse coupée, ou qui n'est pas une page de `changes`.
    #[error("truncated changes page")]
    Truncated,
    /// Manifeste illisible.
    #[error("malformed changes manifest: {0}")]
    Manifest(#[from] serde_json::Error),
    /// Un objet dépasse les octets reçus.
    #[error("object range out of bounds")]
    OutOfBounds,
}

/// Une page de `changes`, dont l'étendue de chaque objet est vérifiée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Le manifeste.
    pub changes: Changes,
    data: Vec<u8>,
}

impl Frame {
    /// Assemble une page ; refuse une étendue hors de `data`.
    pub fn new(changes: Changes, data: Vec<u8>) -> Result<Self, FrameError> {
        let fits = |offset, length| slice(&data, offset, length).is_some();
        if !changes.items.iter().all(|i| fits(i.offset, i.length)) {
            return Err(FrameError::OutOfBounds);
        }
        Ok(Self { changes, data })
    }

    /// Les octets à envoyer.
    pub fn encode(&self) -> Result<Vec<u8>, FrameError> {
        let manifest = serde_json::to_vec(&self.changes)?;
        let length = u32::try_from(manifest.len()).map_err(|_| FrameError::OutOfBounds)?;
        let mut bytes = Vec::with_capacity(LENGTH_BYTES + manifest.len() + self.data.len());
        bytes.extend_from_slice(&length.to_be_bytes());
        bytes.extend_from_slice(&manifest);
        bytes.extend_from_slice(&self.data);
        Ok(bytes)
    }

    /// Lit une page reçue.
    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        let (length, rest) = bytes
            .split_first_chunk::<LENGTH_BYTES>()
            .ok_or(FrameError::Truncated)?;
        let length =
            usize::try_from(u32::from_be_bytes(*length)).map_err(|_| FrameError::Truncated)?;
        let (manifest, data) = rest.split_at_checked(length).ok_or(FrameError::Truncated)?;
        Self::new(serde_json::from_slice(manifest)?, data.to_vec())
    }

    /// Les objets de la page : leur ligne du manifeste et leurs octets.
    pub fn objects(&self) -> impl Iterator<Item = (&crate::messages::ChangedObject, &[u8])> {
        self.changes.items.iter().filter_map(|item| {
            slice(&self.data, item.offset, item.length).map(|bytes| (item, bytes))
        })
    }
}

/// L'étendue `offset`, `length` de `data`, `None` si elle en sort.
pub fn slice(data: &[u8], offset: u64, length: u64) -> Option<&[u8]> {
    let start = usize::try_from(offset).ok()?;
    let end = start.checked_add(usize::try_from(length).ok()?)?;
    data.get(start..end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ObjectId;
    use crate::messages::ChangedObject;

    fn page(offset: u64, length: u64) -> Changes {
        Changes {
            epoch: "e".to_owned(),
            next: 3,
            more: false,
            items: vec![ChangedObject {
                id: ObjectId::from_bytes([1; 32]),
                rev: 3,
                offset,
                length,
            }],
        }
    }

    #[test]
    fn a_page_round_trips() {
        let frame = Frame::new(page(1, 2), vec![9, 8, 7]).unwrap();
        let read = Frame::decode(&frame.encode().unwrap()).unwrap();
        assert_eq!(read, frame);
        let objects: Vec<_> = read.objects().map(|(_, bytes)| bytes).collect();
        assert_eq!(objects, [[8, 7]]);
    }

    #[test]
    fn ranges_out_of_the_data_are_refused() {
        for (offset, length) in [(0, 4), (4, 0), (u64::MAX, 1), (1, u64::MAX)] {
            let frame = Frame::new(page(offset, length), vec![0; 3]);
            assert!(matches!(frame, Err(FrameError::OutOfBounds)));
        }
    }

    #[test]
    fn anything_else_than_a_page_is_refused() {
        let whole = Frame::new(page(0, 3), vec![0; 3])
            .unwrap()
            .encode()
            .unwrap();
        for bad in [
            &b""[..],
            b"\0\0",
            b"<!DOCTYPE html><html></html>",
            &whole[..whole.len() - 1],
        ] {
            assert!(Frame::decode(bad).is_err());
        }
    }
}
