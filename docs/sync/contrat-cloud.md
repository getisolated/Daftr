# Contrat du serveur cloud (version 1)

- **Statut** : Proposition, implémentée par le serveur de test
- **Date** : 2026-12-30

Référence pour écrire un serveur compatible. Le pourquoi est dans la [conception](conception-cloud.md). Un serveur est conforme quand la suite [`cloud-conformance`](../../src-tauri/crates/cloud-conformance/) passe (§8).

## 1. Règles générales

- Préfixe : `<adresse configurée>/v1`. HTTPS obligatoire, sauf pour `localhost`, les noms en `.localhost` et les adresses de bouclage. Aucune redirection n'est suivie.
- Seulement `GET` et `POST`.
- Tout `POST` est en `multipart/form-data` : un champ `manifest` (JSON, sans nom de fichier) et, pour l'envoi d'objets, un fichier `data`.
- Réponse en JSON, sauf `changes` (§5.2) et la page de partage (§7). Une action sans résultat répond `{}`.
- Toute réponse porte `Cache-Control: no-store`.
- Un champ JSON inconnu est ignoré, des deux côtés.

| Valeur | Format |
|---|---|
| Coffre, appareil, personne | 16 octets, 32 chiffres hexadécimaux minuscules |
| Objet | 32 octets, 64 chiffres hexadécimaux minuscules |
| Lien, liaison | 16 octets, base64url sans remplissage (22 caractères, **casse significative**) |
| Données chiffrées dans le JSON | base64url sans remplissage, opaques pour le serveur |
| `token_hash` | SHA-256 du jeton **tel qu'écrit dans l'en-tête**, 64 chiffres hexadécimaux |
| Date | secondes Unix, entier |

Les identifiants sont choisis par le client. Un identifiant mal formé donne `400 invalid`.

## 2. Accès

`Authorization: Bearer <jeton>`. Le serveur ne garde que l'empreinte des jetons.

| Jeton | Donné par | Droits |
|---|---|---|
| **Installation** | l'administrateur du serveur, hors contrat (128 bits d'aléa au moins) | propriétaire |
| **Appareil** | `POST /devices` | propriétaire |
| **Lien** | `POST /vaults/{v}/links` | un seul coffre, en lecture (`read`) ou en modification (`write`) |
| **Liaison** | `POST /pairings` | une seule liaison |

- Un jeton propriétaire appartient à un **compte**. Un serveur peut en héberger plusieurs : l'un ne voit jamais les coffres de l'autre.
- Le jeton d'installation ne se révoque pas par le contrat. Daftr l'échange contre un jeton d'appareil, puis l'oublie.

Contrôles, dans cet ordre :

1. jeton absent ou inconnu, appareil révoqué : `401 unauthorized` ;
2. lien révoqué, ou coffre du lien supprimé : `410 revoked` ;
3. coffre inconnu, d'un autre compte ou d'un autre lien : `404 not_found` ;
4. droit insuffisant : `403 forbidden`.

## 3. Erreurs

`{ "error": { "code": "stale_key", "message": "texte libre" } }`

| Statut | Code | Sens |
|---|---|---|
| 400 | `invalid` | requête mal formée |
| 401 | `unauthorized` | jeton refusé |
| 403 | `forbidden` | droit insuffisant |
| 404 | `not_found` | inconnu |
| 409 | `exists` | identifiant déjà pris avec d'autres données |
| 409 | `epoch_changed` | l'`epoch` envoyé n'est pas celui du coffre |
| 409 | `stale_key` | la `generation` envoyée n'est pas celle attendue |
| 409 | `links_changed` | les trousseaux ne couvrent pas exactement les liens restants |
| 409 | `invalid_state` | étape de liaison impossible dans cet état |
| 410 | `revoked` | accès révoqué |
| 413 | `too_large` | requête trop grosse |
| 429 | `rate_limited` | trop de requêtes, avec `Retry-After` en secondes |
| 507 | `quota_exceeded` | espace plein |

Une requête refusée ne modifie rien. **Daftr n'interprète `revoked` que s'il lit ce code dans ce format** : un `410` d'un autre logiciel est une panne.

## 4. Serveur et compte

| Route | Accès | Corps | Réponse |
|---|---|---|---|
| `GET /info` | public | | voir ci-dessous |
| `GET /access` | propriétaire, lien | | `{ "kind": "owner", "device": "<id>" ou null }` ou `{ "kind": "link", "vault", "right" }` |
| `GET /devices` | propriétaire | | `{ "devices": [{ "id", "label", "created_at" }] }`, sans les révoqués |
| `POST /devices` | propriétaire | `{ "id", "token_hash", "label" }` | `{}` |
| `POST /devices/{id}/revoke` | propriétaire | `{}` | `{}` |

```json
{ "service": "daftr-cloud", "protocol": 1, "websocket": false,
  "limits": { "object": 11534336, "request": 16777216, "items": 500 } }
```

- `object` : octets d'un objet chiffré ; `request` : octets de `data` par envoi, au moins `object` ; `items` : objets par envoi.
- Minimum : `object` de 1 Mio. Recommandé : 11 Mio, car Daftr accepte des fichiers de 10 Mio.
- `label` : nom chiffré de l'appareil.

**Créations rejouables** (`devices`, `links`, `pairings`) : la même demande envoyée deux fois réussit deux fois. Le même identifiant avec un autre `token_hash` donne `409 exists`.

## 5. Coffres

| Route | Accès | Corps | Réponse |
|---|---|---|---|
| `GET /vaults` | propriétaire | | `{ "vaults": [{ "id", "epoch", "generation" }] }` |
| `POST /vaults` | propriétaire | `{ "id", "keyring" }` | `{ "epoch", "generation", "created" }` |
| `POST /vaults/{v}/delete` | propriétaire | `{}` | `{}` |
| `GET /vaults/{v}/keyring` | propriétaire, lien | | `{ "generation", "keyring" }`, trousseau de **cet** accès |
| `GET /vaults/{v}/changes?since=<rev>` | propriétaire, lien | | §5.2 |
| `POST /vaults/{v}/objects` | propriétaire, lien `write` | §5.1 | §5.1 |

- Un nouveau coffre a `generation` 1 et un `epoch` aléatoire (texte de 64 caractères au plus).
- Coffre déjà présent dans le compte : `created` vaut `false`, rien ne change, et le client relit le trousseau. Coffre d'un autre compte : `409 exists`.
- Supprimer un coffre efface ses objets et révoque ses liens. Le même identifiant peut être recréé, avec un nouvel `epoch`.

### 5.1 Envoi d'objets

`data` contient les octets des objets bout à bout.

```json
{ "epoch": "c1…", "generation": 3,
  "items": [ { "id": "9f2c…", "base": 41, "offset": 0, "length": 812 } ] }
```

```json
{ "results": [ { "id": "9f2c…", "status": "ok", "rev": 58 } ] }
```

| `status` | Sens | `rev` |
|---|---|---|
| `ok` | écrit | nouveau `rev` |
| `conflict` | `base` n'est pas le `rev` actuel | `rev` actuel, `0` si l'objet n'existe pas |
| `too_large` | objet au-delà de la limite | `rev` actuel |
| `quota_exceeded` | plus de place pour cet objet | `rev` actuel |

- Un résultat par objet, dans l'ordre reçu. Un objet refusé n'empêche pas les autres.
- `base` vaut `0` pour un nouvel objet.
- `epoch` ou `generation` différents de ceux du coffre : toute la requête est refusée.
- Liste vide, objet cité deux fois, trop d'objets ou étendue hors de `data` : `400 invalid`.
- **Espace plein** : une version qui ne grossit pas l'objet est toujours acceptée, sinon on ne pourrait plus rien supprimer.
- Le serveur ne connaît pas les suppressions : pour lui, c'est une nouvelle version, très courte.

### 5.2 Réception

`application/octet-stream` : longueur du manifeste (4 octets, gros-boutiste), manifeste JSON, puis octets des objets.

```json
{ "epoch": "c1…", "next": 58, "more": false,
  "items": [ { "id": "9f2c…", "rev": 58, "offset": 0, "length": 812 } ] }
```

- Objets dont le `rev` dépasse `since`, par `rev` croissant, une seule fois chacun, dans leur dernière version.
- Le serveur choisit la taille des pages, 64 Mio au plus. Si `more` est vrai, la page contient au moins un objet.
- `next` est le curseur suivant : le dernier `rev` de la page si `more` est vrai, sinon le dernier `rev` du coffre. Il est donc **inférieur à `since`** quand le coffre est revenu en arrière.

### 5.3 Obligations

1. `rev` est un compteur par coffre, strictement croissant, inférieur à 2⁵³, attribué dans l'ordre de validation des transactions. Un lecteur ne voit jamais 58 avant que 57 soit lisible.
2. Comparer `base`, attribuer `rev` et écrire se font dans la même transaction.
3. La dernière version de chaque objet est gardée sans limite de durée.
4. **`epoch` change après toute restauration de sauvegarde.** Sans cela, une écriture peut remplacer une version que son auteur n'a jamais lue.

## 6. Partage et liaison

### 6.1 Liens

| Route | Accès | Corps | Réponse |
|---|---|---|---|
| `GET /vaults/{v}/links` | propriétaire | | `{ "links": [{ "id", "right", "created_at" }] }`, sans les révoqués |
| `POST /vaults/{v}/links` | propriétaire | `{ "id", "token_hash", "right", "generation", "keyring" }` | `{}` |
| `POST /vaults/{v}/links/revoke` | propriétaire | voir ci-dessous | `{}` |
| `GET /vaults/{v}/members` | propriétaire | | `{ "members": [{ "id", "link", "name", "joined_at" }] }` |
| `POST /vaults/{v}/join` | lien | `{ "member", "name" }` | `{}` |
| `POST /vaults/{v}/leave` | lien | `{ "member" }` | `{}` |

La révocation change la clé du coffre **dans la même transaction** :

```json
{ "links": ["<révoqué>"], "generation": 4, "keyring": "<propriétaire>",
  "keyrings": [ { "link": "<restant>", "keyring": "…" } ] }
```

- `generation` doit valoir la génération actuelle plus un, sinon `stale_key`.
- Chaque lien de `links` doit être actif et `keyrings` doit citer exactement tous les liens actifs restants, sinon `links_changed`.
- Le serveur garde l'empreinte des jetons révoqués, pour répondre `410` et non `401`. Un identifiant de lien révoqué n'est jamais réutilisable (`exists`).
- `member` est tiré au hasard par l'invité, et connu de lui et du propriétaire seulement. `join` répété met le nom à jour.
- `leave` ne retire que quelqu'un entré par **ce** lien. Sinon, il répond `{}` sans rien faire.
- Les personnes entrées par un lien révoqué ne sont plus listées.

### 6.2 Liaison d'un appareil

| Route | Accès | Corps | Réponse |
|---|---|---|---|
| `POST /pairings` | propriétaire | `{ "id", "token_hash", "ttl" }` | `{}` |
| `POST /pairings/{i}/request` | liaison | `{ "request" }` | `{}` |
| `GET /pairings/{i}` | propriétaire, liaison | | `{ "state", "request" }` au propriétaire, `{ "state", "answer" }` à la liaison |
| `POST /pairings/{i}/answer` | propriétaire | `{ "accept", "answer" }` | `{}` |
| `POST /pairings/{i}/finish` | liaison | `{}` | `{}`, la liaison est effacée |

- États : `waiting`, `requested`, `accepted`, `refused`, `contested`.
- `ttl` : 1 à 600 s. Une demande reçue prolonge la liaison à 300 s, une réponse à 120 s.
- Liaison inconnue, effacée ou expirée : `404 not_found`, avant le contrôle du jeton.
- **Deuxième demande, différente, avant la réponse** : elle reçoit `409 invalid_state` et la liaison passe à `contested`, définitivement. Quelqu'un d'autre a vu le QR code.
- `answer` n'est possible qu'à l'état `requested`. Il est présent si `accept` est vrai.
- `request` et `answer` : 16 Kio au plus.

## 7. Prévu, pas encore spécifié en détail

- `GET /share/{i}` (public, obligatoire) : page de partage, voir la [conception](conception-cloud.md), §5.4. Lot 6.
- `POST /vaults/{v}/live` : présence et coédition. Lot 7.

## 8. Vérifier un serveur

Depuis `src-tauri` :

```bash
# Le serveur de test, en mémoire : il affiche deux jetons d'installation
cargo run -p cloud-test-server -- --port 8787

# La suite, sur n'importe quel serveur
CLOUD_TOKEN=… CLOUD_OTHER_TOKEN=… cargo run -p cloud-conformance -- https://notes.example.org

# Deux installations de Daftr qui passent par ce serveur, avec un compte d'essai
CLOUD_SERVER=https://notes.example.org CLOUD_TOKEN=… cargo test -p adapter-cloud --test engine -- --ignored
```

- `CLOUD_OTHER_TOKEN` : jeton d'un second compte, facultatif. Sans lui, l'isolation des comptes n'est pas vérifiée et le rapport le signale.
- La suite ne touche qu'aux coffres et appareils qu'elle crée, et les supprime.
- **Non vérifiable de l'extérieur** : le changement d'`epoch` après une restauration, le stockage des seules empreintes de jetons, le comportement avec un espace plein.
