# Security Policy

## Supported versions

Only the latest released version of Daftr receives security fixes. Please make
sure you are on the most recent [release](https://github.com/getisolated/Daftr/releases/latest)
before reporting an issue.

## Reporting a vulnerability

Please **do not** open a public issue for a security vulnerability.

Report it privately through GitHub's
[private vulnerability reporting](https://github.com/getisolated/Daftr/security/advisories/new)
("Report a vulnerability" on the *Security* tab). Include:

- the affected version and platform (Windows, macOS, Linux);
- a description of the issue and its impact;
- the steps to reproduce it, and a proof of concept if you have one.

We aim to acknowledge a report within a few days and to agree on a disclosure
timeline with you. Please give us a reasonable time to ship a fix before any
public disclosure.

## Threat model and accepted risks

Daftr is a **local-first** desktop application. A few design choices are
intentional and are *not* considered vulnerabilities:

- **Notes are not encrypted at rest.** The master password locks a profile
  *inside Daftr*; it does not encrypt the SQLite database or the collection
  files on disk. Anyone with read access to the data directory can read the
  notes. (End-to-end encrypted cloud notes are a separate, upcoming feature.)
- **Markdown notes may load images from any URL.** This is a deliberate feature
  (an image in a note can point to any website). As a consequence, opening a
  note crafted by someone else can trigger a request to a third-party server
  (for example a tracking pixel). The rest of the rendered HTML is sanitized
  with DOMPurify and further constrained by a Content-Security-Policy that
  forbids scripts, objects, frames, form submissions and non-image network
  requests from note content.
- **The desktop builds are signed with a non-identity certificate.** The
  Windows installer uses an ephemeral self-signed certificate and the macOS app
  is ad-hoc signed and not notarized, so the operating systems show a warning on
  first launch (see the README). Update integrity is instead guaranteed by the
  **minisign** signature that the auto-updater verifies against a public key
  embedded in the application. A future option for real Windows signing is
  [SignPath Foundation](https://signpath.org/) (free for open-source projects);
  macOS notarization requires a paid Apple Developer account.

## Hardening already in place

- Renderer/back-end boundary enforced by explicit, typed `#[tauri::command]`
  handlers and a minimal capabilities allow-list; `withGlobalTauri` is off.
- A strict Content-Security-Policy on the application window.
- The local MCP server binds to `127.0.0.1` only, requires a random bearer
  token compared in constant time, and checks the `Origin` header
  (anti DNS-rebinding).
- LAN sync uses the Noise XX handshake (`Noise_XX_25519_ChaChaPoly_BLAKE2s`)
  and SPAKE2 pairing bound to the handshake transcript; only private/link-local
  addresses are ever dialed or accepted. Received file paths are validated and
  symbolic links are never followed.
- Master passwords are hashed with salted Argon2id (OWASP parameters).
- `unsafe` code is forbidden across the workspace except in the PDF-export
  adapter, where each block carries a `// SAFETY` justification.
