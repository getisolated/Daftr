use super::*;

fn server() -> ServerAddress {
    ServerAddress::parse("https://notes.example.org/cloud").unwrap()
}

fn config() -> PairingConfig {
    PairingConfig {
        token: AccessToken::from_bytes(&[3; 32]),
        recovery: RecoveryKey::from_bytes([4; 32]),
        profile: Some("Perso".to_owned()),
    }
}

fn name() -> DeviceName {
    DeviceName::parse("Pixel 8").unwrap()
}

#[test]
fn the_scanned_device_receives_the_configuration() {
    let shown = PairingSecret::generate().unwrap();
    let (address, scanned) = PairingSecret::parse_uri(&shown.to_uri(&server())).unwrap();
    assert_eq!(address, server());
    assert_eq!(scanned.token().unwrap(), shown.token().unwrap());

    let phone = PairingRequester::new(scanned).unwrap();
    let candidate = shown
        .open_request(&phone.request(&name()).unwrap())
        .unwrap();
    assert_eq!(candidate.name(), &name());
    assert_eq!(candidate.code().unwrap(), phone.code().unwrap());

    let received = phone
        .open_answer(&candidate.seal_answer(&config()).unwrap())
        .unwrap();
    assert_eq!(received.token, config().token);
    assert_eq!(received.recovery.as_bytes(), config().recovery.as_bytes());
    assert_eq!(received.profile, config().profile);
}

#[test]
fn a_photo_of_the_qr_code_does_not_open_the_answer() {
    let shown = PairingSecret::generate().unwrap();
    let phone = PairingRequester::new(shown.clone()).unwrap();
    let thief = PairingRequester::new(shown.clone()).unwrap();
    let candidate = shown
        .open_request(&phone.request(&name()).unwrap())
        .unwrap();
    let answer = candidate.seal_answer(&config()).unwrap();
    assert!(thief.open_answer(&answer).is_err());
    assert_ne!(thief.code().unwrap(), phone.code().unwrap());
}

#[test]
fn the_server_cannot_make_or_move_a_request() {
    let (shown, other) = (
        PairingSecret::generate().unwrap(),
        PairingSecret::generate().unwrap(),
    );
    let request = PairingRequester::new(other).unwrap().request(&name());
    assert!(shown.open_request(&request.unwrap()).is_err());
    assert!(shown.open_request(&Opaque::new(vec![1; 90])).is_err());
}

#[test]
fn a_degenerate_public_key_is_refused() {
    let candidate = PairingCandidate {
        pairing: PairingSecret::generate().unwrap(),
        public: [0; 32],
        name: name(),
    };
    assert!(candidate.seal_answer(&config()).is_err());
}

#[test]
fn a_code_always_has_six_digits() {
    assert_eq!(PairingCode(7).to_string(), "000 007");
    assert_eq!(PairingCode(123_456).to_string(), "123 456");
}

#[test]
fn foreign_and_newer_links_are_told_apart() {
    let uri = PairingSecret::from_parts(PairingId::from_bytes([1; 16]), [2; 32]).to_uri(&server());
    let read = |text: &str| PairingSecret::parse_uri(text).map(|_| ());
    assert_eq!(read(&format!("  {}&x=1 ", uri.as_str())), Ok(()));
    assert_eq!(
        read(&uri.replace("v=1", "v=2")),
        Err(PairingUriError::Newer)
    );
    assert_eq!(
        read(&uri.replace("https", "http")),
        Err(PairingUriError::Address(AddressError::Insecure))
    );
    let cut = &uri[..uri.len() - 1];
    for bad in ["", "daftr-pair:x", cut, &uri.replace("/link", "/invite")] {
        assert_eq!(read(bad), Err(PairingUriError::Invalid), "{bad}");
    }
}

#[test]
fn the_secret_stays_out_of_debug_output() {
    let pairing = PairingSecret::from_parts(PairingId::from_bytes([1; 16]), [2; 32]);
    let secret = AccessToken::from_bytes(&[2; 32]);
    assert!(!format!("{pairing:?}").contains(secret.as_str()));
}
