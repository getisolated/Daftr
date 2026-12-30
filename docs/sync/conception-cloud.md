# Synchronisation cloud

- **Statut** : En revue (rien n'est implémenté)
- **Date** : 2026-12-30
- **Auteur** : Dorian Thivolle

Prolonge la synchronisation LAN des [notes](plan.md) et des [collections](collections.md), qui reste inchangée et cohabite avec le cloud.

Les décisions du §13 ont été prises avec l'auteur. Les détails techniques des §4 à §9 (formats, dérivations, codes d'erreur) sont une proposition à relire avant le lot 1.

## 1. Contexte et objectif

La synchronisation LAN exige que les appareils soient allumés en même temps sur le même réseau. Le cloud doit permettre :

- de retrouver ses notes et collections n'importe où, y compris sur téléphone ;
- de synchroniser un appareil absent au moment de la modification ;
- de partager une note ou une collection avec une personne éloignée ;
- de voir qui consulte une note, et de l'écrire à plusieurs.

**Daftr ne fournit aucun serveur.** Il définit un contrat HTTP. Chacun configure l'adresse d'un serveur qui le respecte.

## 2. Périmètre

**Inclus** : dossier Cloud, collections cloud, partage par lien, présence, coédition des notes, liaison d'un appareil par QR code, client mobile.

**Exclu de la v1** : images et fichiers autres que `.md`, historique des versions, lecture des notes sur un site web, partage d'un sous-dossier Cloud ou d'un profil entier, curseurs et coédition dans les fichiers de collection, changement de la clé de récupération.

## 3. Vocabulaire et règles métier

| Terme | Sens |
|---|---|
| **Coffre** | Ensemble d'objets chiffrés sur le serveur, avec sa clé et son compteur de versions |
| **Coffre du profil** | Contient le dossier Cloud (notes non partagées, arborescence) et l'index |
| **Index** | Liste chiffrée des collections cloud, des notes partagées, de leurs clés et de leurs liens |
| **Lien** | Invitation : un token et un droit (lecture ou modification) |
| **Hôte / invité** | Celui qui partage / celui qui a ouvert un lien |

Il y a un coffre par profil, un par collection cloud et un par note partagée. Partager une note ne donne donc jamais la clé du reste.

### 3.1 Notes

- Chaque profil configure son propre serveur, ou aucun.
- Un profil avec cloud possède un dossier spécial **Cloud**. Tout ce qu'il contient, sous-dossiers compris, est cloud. Le reste est local.
- Une note cloud reste **enregistrée en local** : la recherche, le graphe, les backlinks, le MCP et le hors-ligne fonctionnent comme pour une note locale.
- Menu contextuel d'une note locale : « Déplacer vers le cloud ». D'une note cloud : « Sortir du cloud ».
- « Partager » sur une note locale la déplace d'abord dans le dossier Cloud.
- **Sortir du cloud** : réservé au propriétaire, avec confirmation.
  - La note devient locale sur l'appareil qui l'a sortie, et sur ceux qui partagent le profil en LAN.
  - Elle disparaît des autres. Un appareil qui a des modifications non envoyées en garde une copie locale.
  - Tous ses liens sont révoqués.
- Supprimer une note partagée révoque tous ses liens, avec confirmation.
- Un lien `note://` vers une note que le lecteur n'a pas s'affiche « note non disponible ».

### 3.2 Collections

- Une collection est cloud **en entier** ou pas du tout. Ni sous-dossier ni fichier seul.
- Les fichiers restent de vrais fichiers sur le disque de chaque PC.
- États affichés : à jour, envoi, réception, en attente, conflit, erreur, stockage indisponible.
- Règles de fichiers, d'exclusion, de taille et de conflit : celles du [LAN](collections.md).
- Retour en local : chaque PC garde ses fichiers, et le LAN continue s'il était actif. Le téléphone retire la collection, après un avertissement si des modifications n'ont pas été envoyées.

### 3.3 Partage

- **Le lien donne accès directement**, sans confirmation de l'hôte. Il est réutilisable et valable jusqu'à sa révocation. Toute personne qui l'obtient a l'accès.
- Le lien copié est **toujours un lien `https://`** vers une page du serveur de l'hôte (§5.6), qui ouvre ensuite Daftr.
- Un élément peut avoir plusieurs liens, chacun avec un nom facultatif et un droit. Pour pouvoir retirer une seule personne, il faut lui créer son propre lien.
- **Révoquer** : le lien ne marche plus et toutes les personnes entrées par lui perdent l'accès.
- **Régénérer** : révocation, puis création d'un nouveau lien de même nom et de même droit.
- Ces deux actions exigent d'être en ligne. Elles ne sont jamais mises en attente.
- L'hôte est averti quand quelqu'un rejoint. Le nom affiché est déclaré par l'invité.
- L'invité peut « Quitter le partage ». Il ne peut ni supprimer la note, ni la déplacer, ni créer de lien.

| | Note reçue | Collection reçue |
|---|---|---|
| Sur le disque de l'invité | Cache chiffré seulement | Fichiers en clair |
| Hors ligne | Inaccessible | Accessible |
| Recherche globale, graphe, MCP | Exclue | Comme une autre collection |
| Après révocation | Fermée, cache effacé | Fichiers conservés, synchronisation arrêtée |

La révocation d'une note n'est pas absolue : l'invité a pu copier le texte ou modifier son application. L'interface ne doit pas promettre le contraire.

#### Ce que voit un invité

L'invité n'a pas besoin de serveur. S'il en a un, sa configuration ne change pas : Daftr contacte celui de l'hôte pour cet élément seulement.

| | Appareils de l'hôte | Invité |
|---|---|---|
| Entrée | liaison confirmée (§7) | lien de partage |
| Accès | tout le cloud du profil | une seule note ou collection |
| Jeton du serveur, clé de récupération | oui | jamais |
| Autres notes, liens et appareils | visibles | invisibles |
| Stocker ses propres notes sur ce serveur | oui | non |

L'invité peut connaître **l'adresse du serveur**, présente dans le lien. Sans jeton, elle ne donne accès à rien.

Un partage reçu est enregistré dans l'index du profil s'il a un cloud, donc retrouvé sur ses autres appareils. Sinon, il reste sur l'appareil qui a ouvert le lien.

### 3.4 Vue « Partages »

Entrée de la barre latérale, visible dès que le cloud est configuré ou qu'un partage est reçu. Elle porte sur le profil actif.

- **« Par moi »** : notes et collections partagées, avec le nombre de liens, les personnes, la présence et la dernière activité.
  - Un élément se déplie sur ses liens : nom, droit, date de création, personnes entrées par lui.
  - Actions : copier, régénérer ou révoquer un lien ; « Arrêter le partage », avec sélection multiple.
  - Tri par dernière activité, filtres par type et par droit.
- **« Avec moi »** : nom de l'hôte, droit, présence, « Quitter le partage ». Un accès révoqué disparaît, avec une notification.
- Une icône de partage figure aussi sur l'élément dans l'arborescence.
- Hors ligne, la liste reste lisible avec la date de sa dernière mise à jour.

## 4. Architecture

```
app::cloud     : décisions pures (lots, conflits, états) + ports CloudStore, SecretStore, CloudTransport
adapter-cloud  : NOUVELLE crate — client HTTP, chiffrement, moteur. Aucune dépendance à Tauri
adapter-sqlite : impl CloudStore
desktop/mobile : cycle de vie, commandes, événements, impl SecretStore
frontend       : réglages, dossier Cloud, Partages, présence, coédition
```

- **`adapter-sync` garde son interdiction de sortir du LAN.** Tout le trafic Internet passe par `adapter-cloud`.
- TLS par `rustls`, sans OpenSSL. `reqwest` et `rustls` sont déjà dans `Cargo.lock`.
- `SecretStore` garde les jetons, la clé de récupération et les secrets des liens : coffre du système sur PC, avec repli sur un fichier à accès restreint ; Keystore sur Android.
- La fréquence est pilotée par l'application hôte (§8.3), pas par la crate.

### 4.1 Données locales ajoutées (base du profil)

- `cloud_vaults` : identifiant, type, `epoch`, curseur de réception, dernier `seq` local envoyé, état.
- `cloud_objects` : coffre, objet, dernier `rev` connu, empreinte de la version échangée.
- Nouveau document CRDT `cloud` : arborescence du dossier Cloud. Il est distinct de `space`, pour ne pas envoyer les noms des dossiers locaux au serveur.

Une note a **un seul document CRDT**, transporté par le LAN et par le cloud. La recevoir deux fois ne change rien.

Pour une note partagée, le dossier, l'ordre, la couleur et les tags sont dans l'index de l'hôte et non dans la note : l'invité ne les voit pas.

## 5. Contrat du serveur

Préfixe : l'adresse configurée, suivie de `/v1`. **Seulement `GET` et `POST`**, car certains hébergements filtrent les autres verbes. HTTPS obligatoire, sauf pour `localhost` et les adresses de bouclage.

### 5.1 Routes

| Route | Accès | Rôle |
|---|---|---|
| `GET /info` | public | version du protocole, tailles maximales, options (`websocket`) |
| `GET /devices`, `POST /devices`, `POST /devices/{id}/revoke` | propriétaire | appareils cloud, un jeton chacun |
| `POST /pairings` et `/pairings/{i}/…` | §7 | liaison d'un appareil |
| `POST /vaults` | propriétaire | créer un coffre |
| `POST /vaults/{v}/delete` | propriétaire | supprimer un coffre |
| `GET /vaults/{v}/changes?since=<rev>` | lecture | objets modifiés depuis le curseur, paginés |
| `POST /vaults/{v}/objects` | modification | envoyer un lot d'objets |
| `GET /vaults/{v}/keyring` | lecture | trousseau chiffré pour l'accès utilisé |
| `POST /vaults/{v}/links`, `POST /vaults/{v}/links/{i}/revoke` | propriétaire | créer, révoquer un lien |
| `GET /share/{i}` | public | **obligatoire** : page web d'un lien de partage (§5.6) |
| `GET /vaults/{v}/members`, `POST /vaults/{v}/join`, `POST /vaults/{v}/leave` | selon l'accès | personnes entrées par un lien |
| `POST /vaults/{v}/live` | lecture | présence et coédition (§9) |

Authentification : `Authorization: Bearer <jeton>`. Le serveur ne garde que l'empreinte des jetons.

### 5.2 Envoi d'objets

`multipart/form-data`, un champ JSON `manifest` et un fichier `data` qui contient les octets des objets bout à bout. Un seul fichier par requête évite les limites de certains hébergements sur le nombre de fichiers.

```json
{
  "generation": 3,
  "items": [
    { "id": "9f2c…", "base": 41, "offset": 0, "length": 812 },
    { "id": "b07e…", "base": 17, "deleted": true }
  ]
}
```

Réponse, un résultat par objet :

```json
{ "results": [ { "id": "9f2c…", "status": "ok", "rev": 58 },
               { "id": "b07e…", "status": "conflict", "rev": 52 } ] }
```

- `base` est le dernier `rev` connu, `0` pour un nouvel objet. L'écriture a lieu seulement si `base` est le `rev` actuel.
- Sur `conflict`, le client reçoit la version actuelle, fusionne et renvoie.
- Une `generation` inférieure à celle du coffre est refusée (`stale_key`) : le client relit le trousseau.

### 5.3 Réception

`changes` répond en `application/octet-stream` : longueur du manifeste (4 octets, gros-boutiste), manifeste JSON, puis octets des objets.

```json
{ "epoch": "c1…", "next": 58, "more": false,
  "items": [ { "id": "9f2c…", "rev": 58, "offset": 0, "length": 812 } ] }
```

### 5.4 Obligations du serveur

1. `rev` est un compteur **par coffre**, strictement croissant, attribué dans l'ordre de validation des transactions. Un lecteur ne doit jamais voir 58 avant que 57 soit lisible.
2. Il garde la dernière version de chaque objet et les marqueurs de suppression, sans limite de durée.
3. `epoch` est une valeur aléatoire créée avec le coffre. Elle doit changer après une restauration de sauvegarde. Le client refait alors une synchronisation complète, **sans déduire aucune suppression**.
4. Il contrôle les droits : un lien en lecture ne peut pas écrire.
5. Il limite les essais sur les liens et les liaisons.

### 5.5 Erreurs

Format : `{ "error": { "code", "message" } }`.

| Statut | Code | Réaction de Daftr |
|---|---|---|
| 401 | `unauthorized` | « Jeton refusé », synchronisation en pause |
| 403 | `forbidden` | droit insuffisant, passage en lecture seule |
| 404 | `not_found` | « Introuvable sur le serveur », **rien n'est effacé** |
| 410 | `revoked` | seul cas qui efface le cache d'une note reçue |
| 413 | `too_large` | objet ignoré et signalé |
| 429 | `rate_limited` | attente de `Retry-After` |
| 507 | `quota_exceeded` | « Espace du serveur plein », envoi en pause |

Une panne réseau ou une erreur 5xx entraîne une nouvelle tentative espacée, de 30 s à 10 min.

### 5.6 Page de partage

Le serveur **doit** fournir cette page : c'est elle que l'invité ouvre, comme pour un partage Google Drive. Elle ne montre jamais le contenu, car seul Daftr peut le déchiffrer.

```
https://notes.example.org/v1/share/Zk3vQ8sT1mXc7RbNpLw2Yg#v=1&t=note&k=h7Jd2KxVn5QeTf9WaRz3LuBy6MpCs8GiNo4XvDk1Pt0
```

| Réponse | Contenu |
|---|---|
| `200` | « On vous partage une note (ou une collection) Daftr », boutons « Ouvrir dans Daftr », « Copier le lien » et « Installer Daftr » |
| `410` | « Ce lien n'est plus valable » (révoqué ou régénéré) |
| `404` | « Lien inconnu » |

- La partie après `#` n'est pas envoyée au serveur par le navigateur : le secret `k` n'apparaît pas dans ses journaux.
- « Ouvrir dans Daftr » construit dans le navigateur le lien `daftr://cloud/invite` (§7).
- La page ne transmet jamais la partie après `#`, ne charge aucun script tiers, et envoie `Referrer-Policy: no-referrer`, `Cache-Control: no-store` et `X-Robots-Tag: noindex`.
- Ouvrir la page ne donne ni ne consomme aucun accès : l'aperçu automatique d'une messagerie est sans effet.
- L'adresse est fixe : `<adresse configurée>/v1/share/<i>`. Daftr en déduit l'adresse du serveur quand le lien est collé dans l'application.
- **Limite** : le code de la page peut lire `k` dans le navigateur. L'invité et l'hôte font donc confiance au serveur de l'hôte sur ce point.

Un serveur `localhost` donne un lien `http://`, réservé aux tests sur la même machine.

## 6. Chiffrement

Tout est chiffré de bout en bout. Le serveur ne voit ni contenu, ni titre, ni chemin, ni nom de personne. Il voit les tailles, les dates, le nombre d'objets et quel accès utilise quel coffre.

- **Clé de récupération** : 32 octets aléatoires, créée à l'activation. La clé et l'identifiant du coffre du profil en sont dérivés (HKDF-SHA-256).
  - Elle est affichée à l'activation, avec confirmation de sauvegarde, puis à la demande.
  - Si le profil a un mot de passe maître, il est exigé avant l'affichage. Il verrouille l'interface, il ne chiffre pas la base.
  - Tous les appareils et cette clé perdus : les données sont irrécupérables.
- **Clé de coffre** : aléatoire pour chaque collection et chaque note partagée, gardée dans l'index.
- **Objet** : version (1 octet), génération (4 octets), nonce (24 octets), puis XChaCha20-Poly1305. Données associées : coffre, identifiant de l'objet, génération.
- **Identifiant d'objet** : HMAC-SHA-256 de `note:<uuid>`, `file:<chemin>`, `cloud` ou `index`, avec une clé propre au coffre et fixe.
- **Lien** : il contient un secret `k`, que ni Daftr ni la page de partage n'envoient au serveur. On en dérive un jeton d'accès, et une clé qui déchiffre le trousseau déposé pour ce lien.

**Révocation d'un lien** :
1. le serveur refuse aussitôt le lien ;
2. l'hôte crée une nouvelle clé de coffre (génération suivante) ;
3. il redépose le trousseau pour chaque lien restant, dont il garde le secret dans l'index.

Les anciens objets ne sont pas rechiffrés d'un coup : la personne révoquée y avait déjà eu accès. Ils le sont à leur prochaine modification.

**Note reçue** : le trousseau n'est jamais écrit sur le disque. Il est redemandé à chaque session et gardé en mémoire. Sans réponse du serveur, le cache reste donc illisible. Les modifications non envoyées sont gardées chiffrées, et partent à la réouverture.

**Limites acceptées** : un serveur malveillant peut servir une ancienne version (Daftr refuse un `rev` inférieur au dernier connu) ou retenir des données. Révoquer un appareil lui retire son jeton, mais ne change pas la clé de récupération.

## 7. Liaison d'un appareil

```mermaid
sequenceDiagram
    participant T as Téléphone
    participant S as Serveur
    participant P as PC
    P->>S: crée une liaison (i), renouvelée toutes les 30 s
    P-->>T: QR code (adresse, i, k)
    T->>S: clé publique et nom, authentifiés par k
    S->>P: demande reçue
    P->>P: « Pixel 8 veut accéder au cloud du profil Perso »
    P->>S: configuration chiffrée pour ce téléphone
    S->>T: configuration, puis effacement
```

- « Lier un téléphone » demande le mot de passe maître si le profil en a un.
- Le QR change toutes les 30 s, et reste accepté 30 s de plus. Il ne contient **ni jeton ni clé de récupération**.
- L'utilisateur autorise ou refuse sur le PC. Le téléphone affiche « Confirmez sur votre PC », puis gère les cas refusé, expiré et hors ligne.
- La configuration est chiffrée avec une clé issue d'un échange X25519 et de `k`. Le serveur ne peut donc ni la lire ni se substituer au téléphone.
- Chaque appareil a son jeton, révocable dans « Appareils cloud ».
- **PC distant** : même mécanisme avec un lien à coller, valable 10 min et à usage unique.
- **Aucun appareil lié disponible** : saisie de l'adresse, du jeton et de la clé de récupération.

### Format des liens

```
daftr://cloud/link?v=1&s=<adresse>&i=<identifiant>&k=<secret>
daftr://cloud/invite?v=1&t=<note|collection>&s=<adresse>&i=<identifiant>&k=<secret>
```

- `daftr://cloud/invite` n'est jamais le lien copié : la page de partage le construit (§5.6). Daftr accepte aussi le lien `https://` collé.
- `s` est encodé URL. `i` (16 octets) et `k` (32 octets) sont en base64url sans remplissage.
- `v` inconnu : « Mettez Daftr à jour ». Paramètre inconnu : ignoré.
- `k` n'est jamais écrit dans un journal.
- Si le système n'ouvre pas Daftr, le lien se colle à la main.
- Sur Android, une autre application peut déclarer `daftr://` et capter une invitation. Risque accepté : le recours est de révoquer ou de régénérer le lien.

## 8. Synchronisation

### 8.1 Notes

1. Recevoir `changes` depuis le curseur, déchiffrer, appliquer par lots avec le `apply_remote` existant.
2. Envoyer les documents dont le `seq` local dépasse le dernier envoyé.
3. En cas de conflit : recevoir, fusionner (CRDT), renvoyer.

Une suppression de note est une information du CRDT. Un objet effacé du serveur signifie « sortie du cloud », ce qui est différent.

### 8.2 Collections

- Le cloud est traité comme un appareil : la dernière version échangée sert de base à la fusion à trois voies.
- Un fichier supprimé devient un marqueur sur le serveur. Une modification gagne toujours sur une suppression.
- **Dossier absent ou illisible : aucune suppression n'est jamais déduite.** La collection passe en « stockage indisponible ».

### 8.3 Fréquence

| Situation | Envoi | Réception |
|---|---|---|
| PC, fenêtre active | quelques secondes après une modification | au focus, puis toutes les 30 s |
| PC, arrière-plan | idem | toutes les 5 min |
| Téléphone, premier plan | idem | au retour, puis toutes les 30 s |
| Téléphone, arrière-plan | immédiat au passage en arrière-plan | aucune |

Android peut couper l'envoi au passage en arrière-plan : il reprend à la réouverture.

### 8.4 Passage du LAN au cloud

L'appareil qui passe un élément en cloud prévient les autres par la session LAN chiffrée. Ils s'adaptent seuls, avec une notification, une fois l'accès accordé.

| | Collection | Note |
|---|---|---|
| Accès transmis | cette collection seulement | configuration cloud du profil |
| Sur les autres PC | même dossier, même `sync_id`, fichiers identiques non retéléchargés | même note, déplacée dans le dossier Cloud |
| Modifiée des deux côtés | fusion, ou copie en conflit | fusion CRDT |

- **Avant de transmettre la configuration cloud du profil**, l'hôte confirme, une fois par appareil : « PC-Portable partage ce profil en LAN. Lui donner accès à tout ton cloud ? ». En cas de refus, l'appareil garde les notes par le LAN, sans accès au serveur.
- La base connue en LAN avec l'appareil d'origine sert de première base cloud, pour éviter de faux conflits.
- Appareil éteint : il bascule à sa prochaine connexion LAN, ou par le cloud s'il y est déjà lié.
- Appareil sans accès au serveur, ou version trop ancienne : il continue en LAN.
- Le LAN reste actif en parallèle.
- Les nouveaux messages LAN sont ajoutés en fin d'énumération et annoncés par un bit de `features`.

### 8.5 Téléphone

- Collections **cloud uniquement**, en lecture et en écriture. Les collections locales et LAN restent réservées au PC.
- Aucun emplacement ni confirmation demandés. Les collections du profil arrivent dès la liaison, celles d'un lien dès son ouverture.
- « Retirer de ce téléphone » libère la place sans toucher au cloud ni aux autres appareils. Les modifications pas encore envoyées partent d'abord. Hors ligne, Daftr avertit avec le nombre de fichiers concernés avant de continuer.
- Une suppression reçue est définitive, faute de corbeille.
- **Réglage « Stockage des collections »** : stockage interne par défaut, ou carte SD si elle est détectée, dans le dossier privé de Daftr.
  - Carte retirée : « Stockage indisponible », synchronisation en pause, pas de bascule automatique vers le stockage interne.
  - Un fichier témoin identifie chaque collection sur la carte. S'il manque (carte vide ou différente), Daftr retélécharge tout.
  - Les modifications pas encore envoyées sont gardées dans le stockage interne jusqu'à leur envoi : une carte perdue ou remplacée ne les fait pas perdre.
  - Changement de réglage : copie, vérification, puis effacement de l'ancienne copie. Interrompu, l'ancien emplacement reste utilisé.
  - Le réglage indique que les fichiers y sont en clair.
- Les notes et les clés restent sur le stockage interne.

### 8.6 Désactivation

Désactiver le cloud d'un profil rend tout local sur l'appareil. Effacer les données du serveur est une option séparée, avec confirmation.

## 9. Présence et coédition

- **Transport** : WebSocket si le serveur l'annonce. Sinon `POST live`, qui envoie et reçoit en une requête : toutes les 1 à 2 s quand plusieurs personnes sont sur la note, toutes les 20 s sinon.
- **États** : actif ; inactif quand l'élément est ouvert dans un onglet mais n'est plus au premier plan depuis 2 min ; absent au signal de départ, ou après 45 s sans signal.
- Un téléphone en arrière-plan est absent tout de suite.
- **Affichage** : un cercle par personne, avec l'icône de son profil ou son acronyme, et une couleur stable. Hors ligne, la présence est masquée.
- Nom, icône, fichier consulté et position du curseur sont chiffrés avec la clé du coffre.
- **Collections** : présence par fichier, sans curseurs.
- **Notes** : `y-codemirror.next` dans l'éditeur, avec les curseurs et sélections colorés. Le document `yrs` du backend reste la référence enregistrée.
- Les messages temps réel sont éphémères. Après une coupure, la reprise repart du curseur de `changes`.
- L'annulation (Ctrl+Z) ne défait que ses propres modifications.
- Une modification distante ne casse pas un mot en cours de composition et ne déplace pas le curseur.

## 10. Contraintes d'hébergement

Le contrat doit pouvoir être respecté sur un hébergement mutualisé courant, sans processus permanent. Ce qu'un hébergeur accepte varie. Par exemple, OVH mutualisé refuse les `POST` au corps binaire brut, mais accepte `multipart/form-data`.

- Verbes : `GET` et `POST` seulement.
- Envois : `multipart/form-data`, avec les tailles maximales annoncées par `GET /info`.
- WebSocket : facultatif. Sans lui, les curseurs ont 1 à 2 s de retard.
- `Authorization` : certains serveurs web retirent cet en-tête, il faut alors le laisser passer dans leur configuration.
- Ordre des `rev` : l'attribution et l'écriture se font dans une même transaction, sans écriture concurrente sur le coffre.

## 11. Critères d'acceptation

1. Une note déplacée dans Cloud sur un PC apparaît sur un autre réseau, sans que les deux soient allumés ensemble.
2. Deux appareils modifient la même note hors ligne : à la reconnexion, les deux modifications sont présentes.
3. Un appareil absent 6 mois se remet à jour, suppressions comprises.
4. Le serveur de test ne contient aucun titre, chemin, nom ni contenu en clair.
5. Un lien ouvre la note directement. Révoqué, il la ferme chez l'invité connecté et rend son cache illisible.
6. Une panne, une erreur 404 ou 5xx, un `epoch` changé ou une carte SD retirée n'effacent aucun fichier ni aucune note.
7. Une collection LAN passée en cloud ne crée ni doublon ni faux conflit sur les autres PC.
8. Une collection se lit et se modifie hors ligne sur téléphone.
9. Un QR code photographié ne sert plus après 60 s, et jamais sans confirmation sur le PC.
10. Sans cloud configuré, Daftr n'ouvre aucune connexion de synchronisation vers Internet.
11. « Copier le lien » donne un lien `https://` cliquable dans une messagerie. L'invité sans serveur configuré accède à l'élément, et à rien d'autre.
12. Le secret d'un lien n'apparaît dans aucune requête reçue par le serveur.

Tests à écrire : suite de conformité du contrat, lancée sur le serveur de test et utilisable sur n'importe quel serveur ; `proptest` de convergence avec LAN et cloud mélangés ; droits, révocation et changement de génération.

## 12. Lots

| Lot | Contenu | Dépend de |
|---|---|---|
| 1 | Contrat, serveur de test local, tests de conformité | — |
| 2 | Chiffrement, client HTTP, `SecretStore`, compilation Android | 1 |
| 3 | Dossier Cloud, réglages, liaison d'un appareil, passage du LAN au cloud (notes) | 2 |
| 4 | Essai en conditions réelles, sur un serveur hébergé qui respecte le contrat | 1, 3 |
| 5 | Collections cloud, passage du LAN au cloud (collections) | 3 |
| 6 | Liens, page de partage du serveur de test, droits, révocation, vue « Partages » | 3, 5 |
| 7 | Présence | 6 |
| 8 | Coédition et curseurs | 7 |

Une seule branche et une seule PR pour la fonctionnalité, avec des commits par lot. Le client mobile suit son propre plan et réutilise `adapter-cloud` dès le lot 3.

## 13. Décisions

| # | Décision | Raison | Écarté | Statut |
|---|---|---|---|---|
| 1 | Daftr définit un contrat, sans fournir de serveur | chacun utilise le sien | serveur Daftr | Retenue |
| 2 | Données locales, sauvegardées dans le cloud | recherche, graphe et hors-ligne | notes seulement distantes | Retenue |
| 3 | Coffre d'objets versionnés, sans file par appareil | un seul mécanisme, serveur simple | file d'attente par appareil | Retenue |
| 4 | Chiffrement de bout en bout | seul Daftr doit lire les notes | lecture par le serveur | Retenue |
| 5 | Dossier Cloud par profil | choix visible, note par note | profil entier cloud | Retenue |
| 6 | Collection cloud en entier | demande de l'auteur | sous-dossier ou fichier seul | Retenue |
| 7 | Un serveur par profil | demande de l'auteur | serveur commun à l'installation | Retenue |
| 8 | Note reçue inaccessible hors ligne | la révocation doit couper l'accès local | accès hors ligne de quelques jours | Retenue |
| 9 | Seul le propriétaire sort une note du cloud | demande de l'auteur | tout participant | Retenue |
| 10 | Droits lecture et modification dès la v1 | raison non documentée | modification seule | Retenue |
| 11 | `multipart/form-data` partout | un seul format, accepté même par des hébergeurs qui refusent le binaire brut (OVH, par exemple) | test du binaire avec repli en base64 | Retenue |
| 12 | 1 à 2 s de retard sans WebSocket | hébergement mutualisé sans processus permanent | WebSocket obligatoire | Retenue |
| 13 | Lien à usage unique, valable 7 jours | limiter la diffusion | — | Remplacée par #14 |
| 14 | Lien direct, réutilisable, révocable et régénérable | accès immédiat | confirmation par l'hôte, `https` vérifié | Retenue |
| 15 | QR contenant jeton et clé de récupération | simplicité | — | Remplacée par #16 |
| 16 | QR renouvelé toutes les 30 s, confirmation sur le PC | une photo du QR ne donne rien | QR fixe | Retenue |
| 17 | Clé de récupération réaffichable | la sauvegarder plus tard | affichage unique | Retenue |
| 18 | Vue « Partages » dans la barre latérale | ne pas oublier ses partages, modérer | section « Partagées avec moi » seule | Retenue |
| 19 | Collections désactivées sur mobile | dossiers Android sans chemin | — | Remplacée par #20 |
| 20 | Collections cloud sur mobile, en lecture et écriture | lire ses fichiers `.md` partout | lecture seule | Retenue |
| 21 | Sur mobile, stockage par réglage, sans demande | simplicité | choix du dossier à chaque réception | Retenue |
| 22 | Les autres appareils suivent seuls le passage du LAN au cloud | éviter doublons et manipulations | migration manuelle | Retenue |
| 23 | Lien copié toujours en `https://`, page de partage obligatoire dans le contrat ; `daftr://` conservé | cliquable partout, utilisable sans Daftr installé | copier un lien `daftr://`, page facultative | Retenue |
| 24 | Confirmer avant de donner la configuration cloud à un appareil LAN | il peut appartenir à quelqu'un d'autre | transmission automatique | Retenue |
| 25 | Sur mobile, modifications de collections non envoyées : envoyées avant un retrait, gardées en stockage interne avec la carte SD | ne perdre aucune modification | — | Retenue |

Toutes datent du 2026-12-30.

## 14. À vérifier

Sur au moins un hébergement mutualisé (OVH, par exemple) :

- [ ] L'en-tête `Authorization` arrive jusqu'au code du serveur.
- [ ] Une requête `live` toutes les 1 à 2 s par personne est supportée.
- [ ] Tailles maximales réelles des envois `multipart`, à annoncer dans `GET /info`.

Côté Daftr :

- [ ] Vérification des certificats par `reqwest` et `rustls-platform-verifier` sur Android.
- [ ] `y-codemirror.next` avec un clavier virtuel et la composition de mots.
- [ ] Coffres système : crate à choisir et surcoût du binaire.
