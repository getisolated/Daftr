# Daftr mobile : conception et plan

- **Statut** : Validé le 2026-12-30
- **Date** : 2026-12-30
- **Branche** : `NF/feat/mobile-261230`, depuis `main` (v1.7.1)
- **Existant repris** : aucune conception mobile n'existait. Le client mobile était prévu par la synchronisation LAN ([conception-lan.md](../sync/conception-lan.md), [plan.md](../sync/plan.md)) : QR code d'appairage au format figé, SPAKE2 documenté dans [pake.rs](../../src-tauri/crates/adapter-sync/src/pake.rs).

## 1. Objectif et périmètre

Consulter, écrire et synchroniser ses notes depuis un téléphone Android, avec le même code que l'application de bureau. Le principal intérêt du mobile est d'avoir ses notes partout : il s'appuie donc sur la synchronisation cloud, en cours de conception à part (§5).

**V1** : notes, dossiers, tags, recherche, éditeur et aperçu, graphe, profils et mot de passe maître, thèmes, synchronisation LAN des profils, appairage par scan du QR code, dossier Cloud, export Markdown et HTML.

**Absent du mobile** : collections locales et LAN (les collections cloud arrivent aux lots 8 et 9, §4), tray, overlay de note rapide, raccourci global, lancement au démarrage, serveur MCP, mode zen, mise à jour intégrée, association des fichiers `.md`.

**Reporté, sans date** : iOS, Google Play, export PDF, partage depuis une autre application vers Daftr, synchronisation en arrière-plan.

## 2. Décisions

| # | Décision | Raison | Alternative écartée | Statut |
|---|---|---|---|---|
| 1 | Tauri 2 mobile, dans le même dépôt | `domain`, `app`, `adapter-sqlite`, `adapter-sync` et le front Angular sont repris ; SPAKE2 et CRDT restent identiques des deux côtés | Client natif, Capacitor : réécriture du moteur de synchronisation | Retenue |
| 2 | Android d'abord, iOS ensuite | Développement possible sous Windows ; iOS exige un Mac, un compte Apple et une découverte réseau différente | Les deux ensemble | Retenue |
| 3 | Le crate `desktop` devient lib + bin, modules de bureau sous `#[cfg(desktop)]` | Une seule configuration Tauri, un seul routeur de commandes | Deux crates d'application : configuration et commandes en double | Retenue |
| 4 | Trois axes séparés dans le front : fonctions disponibles (backend), largeur d'écran, pointeur tactile | Une tablette est large et tactile, une petite fenêtre de PC est étroite avec une souris | Un seul booléen `isMobile` | Retenue |
| 5 | Synchronisation au premier plan seulement | Le système suspend l'application ; un service permanent coûte batterie et notification | Service Android de premier plan | Retenue |
| 6 | Collections hors V1 | Pas de sélecteur de dossier sur mobile dans `tauri-plugin-dialog` ; le crate `trash` n'a pas d'implémentation Android ni iOS | Accès par SAF : un second adaptateur de fichiers complet | Remplacée par #8 |
| 7 | Sauvegarde Android désactivée pour les données de l'app | Une restauration dupliquerait `sync/device.key`, donc l'identité de l'appareil, et enverrait les notes chez Google | Exclure seulement `sync/` | Retenue |
| 8 | Collections désactivées entièrement sur mobile, interface et backend | Voir §4 | Dossiers du téléphone, ou copies dans le dossier privé de l'app | Remplacée par #17 |
| 9 | Diffusion par GitHub Releases, Android seulement | Choix du 2026-12-30 | Google Play, iOS | Retenue |
| 10 | Bêta avec la synchronisation LAN, version stable avec le cloud | La bêta valide l'interface et l'éditeur sans attendre le cloud | Attendre le cloud pour toute diffusion | Retenue |
| 11 | Le PC affiche, sur demande, un QR code de liaison au cloud, renouvelé toutes les 30 s, puis confirme la liaison | Rien à taper sur le téléphone, et aucun secret durable dans le QR code | Saisie manuelle seule ; QR code contenant jeton et clé de récupération | Retenue (révisée le 2026-12-30) |
| 12 | Synchronisation cloud en données mobiles activée par défaut, désactivable | Hors du Wi-Fi, le téléphone ne recevrait rien | Désactivée par défaut | Retenue |
| 13 | L'appui long ouvre le menu, avec « Sélectionner » en premier | Toutes les actions restent accessibles en un geste | Passer directement en sélection multiple | Retenue |
| 14 | Les maquettes fixent l'apparence, jamais les données ni la logique | Ce sont de simples maquettes ; ce plan et la conception cloud décident du comportement | Maquettes comme spécification | Retenue |
| 15 | Invitation par lien à accès direct, que l'hôte peut révoquer ou régénérer ; sans boîte « Invitations » | Pas de comptes ni d'annuaire à gérer ; fonctionne avec quelqu'un d'un autre serveur | Nom d'utilisateur ; usage unique ; confirmation par l'hôte | Retenue (révisée le 2026-12-30). Lien réutilisable jusqu'à sa révocation : interprétation à confirmer |
| 16 | Clé de récupération réaffichable à la demande, après le mot de passe maître si le profil en a un | Indispensable à la saisie manuelle : le QR code ne la contient pas (#11) | Affichée une seule fois | Retenue |
| 17 | Collections **cloud uniquement** sur mobile, en lecture et en écriture, hors ligne compris | Lire et modifier ses fichiers `.md` partout ; le dossier privé de l'app n'a pas le blocage des URI (§4) | Désactivation complète (#8) ; lecture seule | Retenue (2026-12-30) |

## 3. Écarts à combler

### Backend

| Sujet | Constat | Action |
|---|---|---|
| Point d'entrée | [main.rs](../../src-tauri/crates/desktop/src/main.rs) est un binaire seul | `lib.rs` avec `run()` et `mobile_entry_point`, `crate-type = ["staticlib", "cdylib", "rlib"]` |
| Lint `unsafe_code = "forbid"` | La macro d'entrée mobile génère un `#[unsafe(no_mangle)]` | Passer ce crate en `deny` avec exception locale, comme `adapter-print` |
| Plugins | `updater`, `single-instance`, `global-shortcut`, `autostart` : aucun support mobile | Dépendances et code sous `cfg(desktop)` |
| Fenêtres | `tray`, `menu`, `overlay`, `acrylic`, `shortcut`, `startup`, `updater`, `open_args` | `cfg(desktop)` ; `DesktopState` et `settings_effects` suivent ; fenêtre principale mobile sans décorations ni géométrie |
| Cycle de vie | [lifecycle.rs](../../src-tauri/crates/desktop/src/lifecycle.rs) empêche la sortie sans tray | Sortie normale sur mobile ; au retour au premier plan : `network_changed` puis `sync_now` |
| Corbeille | [disk.rs](../../src-tauri/crates/adapter-fs/src/disk.rs) appelle `trash::delete` : ne compile pas sur Android | Dépendance par cible ; suppression définitive sur mobile (sert aussi à supprimer un profil et les fichiers des collections cloud) |
| Export | `into_path()` échoue sur une URI `content://` | **Fait.** Export écrit dans le cache, recopié par `tauri-plugin-fs` vers l'URI choisie, puis effacé du cache ; Markdown, HTML et ZIP ; PDF masqué |
| Nom et type de l'appareil | `/etc/hostname` et batterie : inadaptés | Nom du modèle, `DeviceKind::Phone`. Une version antérieure lit un type inconnu comme `Unknown` : protocole inchangé |
| Collections | Un PC pourrait proposer une collection au téléphone | Ne pas annoncer `FEATURE_COLLECTIONS` sur mobile ; vérifier que le PC désactive alors l'interrupteur |
| Fonctions disponibles | Le front ne sait pas ce que la plateforme permet | Commande `app_capabilities` (DTO `ts-rs`) |

### Réseau

- La découverte est déjà un port ([discovery.rs](../../src-tauri/crates/adapter-sync/src/discovery.rs)) : son implémentation change sans toucher au moteur.
- **Android** : essai de `mdns-sd` avec un `MulticastLock` pris par un petit plugin Kotlin, actif seulement pendant la synchronisation. Repli : `NsdManager` derrière le même port.
- **Android 17** : une app qui cible l'API 37 doit demander `ACCESS_LOCAL_NETWORK`. La V1 cible l'API 36, minimum exigé par Google Play depuis le 31 août 2026.
- **Sans découverte** (mDNS filtré, permission refusée) : le QR code contient déjà les adresses du PC ; il doit suffire à lier l'appareil.
- **Wi-Fi qui isole ses appareils** (« isolation AP », réseau invité) : aucune connexion directe possible, même par adresse IP. **Limite acceptée** le 2026-12-30 : c'est un réglage de sécurité, on ne demande pas de le désactiver. La synchronisation LAN n'y fonctionne pas ; le cloud, si.

### Front

| Sujet | Constat | Action |
|---|---|---|
| Coquille | Barre d'onglets, barre latérale et page côte à côte | Sous 720 px : une page à la fois, barre latérale en tiroir, barre du haut (menu, titre, aperçu, actions), onglets dans une liste |
| Hauteur | `100vh` dans 8 fichiers | `100dvh`, `env(safe-area-inset-*)`, `viewport-fit=cover` |
| Clavier virtuel | Le clavier peut réduire seulement la zone visible | Barre de mise en forme ancrée au-dessus du clavier par `visualViewport` |
| Actions au survol | `:hover` dans 43 fichiers, bouton « + » des dossiers, menu des profils | Toujours visibles ou au toucher sous `(pointer: coarse)` ; cibles de 44 px au moins |
| Clic droit | Notes, dossiers, onglets, accueil | Appui long commun, menu affiché en feuille basse |
| Glisser-déposer | HTML5 `draggable` dans l'arbre et les onglets, en conflit avec l'appui long | Désactivé au toucher ; « Déplacer vers… » existe déjà |
| Sélection multiple | `Ctrl` / `Maj` + clic | Mode sélection depuis le menu d'appui long |
| Ouverture d'une note | Barre latérale et fenêtres restent ouvertes par-dessus | Sur mobile, ouvrir une note ferme la barre latérale, les menus et les fenêtres, sauf si elle est ouverte exprès depuis l'une d'elles |
| Dialogues | Réglages, synchronisation et palette conçus pour une grande fenêtre | Plein écran sous 720 px, une colonne |
| Liens dans l'éditeur | `Ctrl` + clic | Toucher en aperçu ; action « Ouvrir le lien » en édition |
| Graphe | Molette et souris | Pincement et déplacement à un doigt |
| Bouton retour Android | Non géré | `onBackButtonPress` : ferme menu, dialogue, tiroir, note, puis quitte |
| Perte de saisie | Enregistrement différé, l'app peut être tuée en arrière-plan | Vider `PendingSavesService` sur `visibilitychange` |
| Raccourcis | Affichés dans les infobulles et les réglages | Masqués sans clavier |

## 4. Collections : ce qui bloque

Le nombre de fichiers n'est pas le blocage : le parcours est déjà borné à 20 000 fichiers et 32 niveaux.

| Cas | Blocage |
|---|---|
| **Ouvrir un dossier du téléphone** | Android ne donne pas de chemin vers un dossier choisi, mais des URI (SAF). Tout [adapter-fs](../../src-tauri/crates/adapter-fs/src/) travaille sur des chemins : lecture, parcours, renommage et surveillance seraient à réécrire. L'autorisation « accès à tous les fichiers » l'éviterait, mais elle est disproportionnée pour des notes |
| **Recevoir une collection** d'un PC ou du cloud, dans le dossier privé de l'app | Pas de blocage de fond : les chemins y fonctionnent. Il reste la suppression sans corbeille, l'interface et la place occupée |

**Décision (#17)** : collections cloud uniquement, dans le dossier privé de Daftr. Les collections locales et LAN restent absentes, et `FEATURE_COLLECTIONS` n'est toujours pas annoncé. La conception fait foi : `docs/sync/conception-cloud.md`, §8.5 (pas encore commitée, en revue).

| Sujet | Comportement sur mobile |
|---|---|
| Arrivée | Sans demander d'emplacement ni de confirmation : à la liaison pour celles du profil, à l'ouverture du lien pour une invitation |
| « Retirer de ce téléphone » | Libère la place, sans effet sur le cloud ni sur les autres appareils |
| Réglage « Stockage des collections » | Interne par défaut, ou carte SD si elle est détectée (dossier privé de l'app sur la carte) |
| Changement de stockage | Copie, vérification, puis effacement de l'ancienne copie |
| Carte retirée | « Stockage indisponible », synchronisation en pause. Jamais lu comme une suppression, pas de bascule automatique |
| Carte vide ou différente | Détectée par un fichier témoin : tout est retéléchargé |
| Suppression reçue | Définitive, faute de corbeille |
| Fichiers | `.md` seulement : les images locales ne s'affichent pas |

À prévoir dans le code :

- `app_capabilities` : séparer les collections locales des collections cloud, aujourd'hui réunies dans `collections` ;
- emplacement de la carte SD : fourni par Android (`getExternalFilesDirs`), donc un petit pont Kotlin.

Modifications **pas encore envoyées** (décidé le 2026-12-30) :

- **« Retirer de ce téléphone »** : Daftr les envoie d'abord. Hors ligne, il avertit avec le nombre de fichiers concernés avant de continuer.
- **Carte SD** : elles sont gardées dans le stockage interne jusqu'à leur envoi. Une carte perdue ou remplacée ne les fait pas perdre.

## 5. Synchronisation cloud

Conçue dans une autre discussion (`docs/sync/conception-cloud.md`, en revue, pas encore commitée) : serveur personnel configurable par profil, chiffrement de bout en bout, dossier Cloud, partage de notes, présence et coédition. Le mobile est un client comme un autre. Cette section ne liste que ce qui lui est propre.

### Contraintes à reporter dans la conception cloud

| Sujet | Contrainte |
|---|---|
| Client HTTP | TLS en Rust pur (`rustls`), sans OpenSSL ; à compiler pour Android dès le premier lot du client, et à y valider l'initialisation de la vérification des certificats (`reqwest` / `rustls-platform-verifier`) |
| Crate `adapter-cloud` | Aucune dépendance au bureau (Tauri, fenêtres) : le même crate sert au mobile |
| Jeton et clés | Protégés par le Keystore d'Android, donc stockage derrière un port |
| Fréquence | Interrogation au premier plan seulement ; envoi immédiat au passage en arrière-plan, réception au retour |
| Présence | App en arrière-plan : absent, sans attendre l'expiration des signaux |
| WebSocket | Coupé à chaque mise en veille : la reprise doit repartir du curseur |
| Coédition | `y-codemirror.next` à tester avec un clavier virtuel : une modification distante pendant la composition d'un mot ne doit ni la casser ni déplacer le curseur |
| Partager | « Partager » copie ou envoie, par la feuille de partage d'Android, un lien `https://` vers la page de partage du serveur : `<adresse du serveur>/v1/share/<i>#v=1&t=<note\|collection>&k=<secret>` |
| Ouvrir une invitation | Le bouton « Ouvrir dans Daftr » de cette page ouvre `daftr://cloud/invite?v=1&t=<note\|collection>&s=…&i=…&k=…` : lien profond à déclarer dans le manifeste (`BROWSABLE`), app fermée comme déjà ouverte. À défaut, l'app accepte les deux liens collés à la main et déduit l'adresse du serveur du lien `https://`. Prévoir l'état « Ce lien n'est plus valable » |
| Sécurité des liens | Pas d'App Links : le domaine est celui du serveur de chacun. Une autre app Android peut déclarer `daftr://` et capter le secret : risque accepté, le recours est de révoquer ou de régénérer le lien. `k` n'est jamais écrit dans un journal |

### Première connexion du téléphone

1. **À la maison** : scan du QR code du PC. Le lien LAN transmet la configuration cloud et la clé, rien à saisir.
2. **Ailleurs, avec le PC en ligne** : QR code de liaison, sans jeton ni clé de récupération.
   - Sur le PC, « Lier un téléphone », après le mot de passe maître si le profil en a un. Le QR code change toutes les 30 s ; un code reste accepté 30 s de plus.
   - Il contient l'adresse du serveur, un identifiant et un secret temporaires. Son préfixe diffère de `daftr-pair:`, pour que le même écran de scan reconnaisse les deux. Format proposé par la conception cloud, **à confirmer** : `daftr://cloud/link?v=1&s=<serveur>&i=<identifiant>&k=<secret>`. L'analyser dans une seule fonction ; `v` inconnu : « Mettez Daftr à jour » ; paramètre inconnu : ignoré ; `k` jamais journalisé.
   - Le téléphone scanne et envoie sa clé publique, authentifiée par ce secret, que le serveur ne voit jamais. Il affiche « Confirmez sur votre PC ».
   - Le PC demande d'autoriser ou de refuser, puis dépose sur le serveur la configuration chiffrée pour ce téléphone ; elle est effacée une fois lue.
   - Le téléphone a son propre jeton, révocable seul depuis le PC.
   - Cas à prévoir côté mobile : refusé, code expiré, hors ligne. Les deux appareils doivent être en ligne, pas forcément sur le même réseau.
3. **Ailleurs, sans le PC** : saisie manuelle de l'adresse, du jeton et de la clé de récupération.

**Test local** : sur le téléphone, `localhost` désigne le téléphone. `adb reverse` redirige le port vers le serveur du PC.

## 6. Lots

Une seule branche (`NF/feat/mobile-261230`) et une seule PR pour tout le mode mobile, avec au moins un commit par lot. Les lots 1 et 3 ne changent rien de visible sur PC.

| Lot | Contenu | Dépend de | Taille |
|---|---|---|---|
| **0. Essai** (non fusionné) | App lancée sur le téléphone, SQLite ouvert, appairage et synchronisation avec un PC, clavier dans CodeMirror | outillage | M |
| **1. Socle Rust** | lib + bin, `cfg(desktop)`, plugins par cible, corbeille, cycle de vie, `app_capabilities` | 0 | L |
| **2. Projet Android** | `gen/android` versionné, manifeste, icônes, sauvegarde désactivée, job CI de compilation, version propre au mobile | 1 | M |
| **3. Socle front** | Service de plateforme, `dvh` et zones sûres, appui long, feuille basse, fonctions absentes masquées | 1 | M |
| **4. Navigation mobile** | Coquille étroite, tiroir refermé à l'ouverture d'une note, liste des onglets, bouton retour, dialogues plein écran, sélection multiple | 3 | L |
| **5. Éditeur mobile** | Barre au-dessus du clavier, liens, tableaux, aperçu, vidage des sauvegardes, graphe tactile | 4 | L |
| **6. Synchronisation LAN** | Découverte, permissions, reprise au premier plan, scan du QR code, `DeviceKind::Phone` | 2, 4 | L |
| **7. Bêta Android** | Export (fait), clé de signature, `release-android.yml`, avis de nouvelle version avec lien vers la page, README | 5, 6 | M |
| **8. Cloud sur mobile** | Configuration, Keystore, dossier Cloud, collections cloud du profil et leur stockage (§4), cycle de vie, première connexion | 7, dossier et collections Cloud livrés sur PC | L |
| **9. Partage sur mobile** | Invitations par lien (notes et collections), entrée « Partages » de la barre latérale (« Par moi », « Avec moi »), présence, coédition | 8, partage livré sur PC | L |

La version stable sort après le lot 8. Le mobile (lots 0 à 7) et le cloud sur PC avancent en parallèle.

### Le lot 0 décide de la suite

| Question | Si la réponse est non |
|---|---|
| `mdns-sd` avec `MulticastLock` trouve-t-il le PC, et l'inverse ? | `NsdManager` |
| CodeMirror est-il utilisable avec Gboard (composition, correction, sélection) ? | Revoir l'éditeur mobile avant le lot 3 |
| Démarrage à froid sous 2 s sur un téléphone de milieu de gamme ? | Chargement différé de Mermaid et du graphe |
| Le socket TCP se rétablit-il après une mise en veille ? | Reconnexion forcée au retour |

### Résultats du lot 0 (2026-12-30)

Xiaomi M2101K9G, Android 12, WebView 159, version de débogage.

| Question | Résultat |
|---|---|
| Compilation Android, version PC intacte | ✅ |
| SQLite ouvert et migré | ✅ |
| Démarrage à froid < 2 s | ✅ environ 1,5 s (3 essais) |
| Zones système | ✅ Marges posées par l'activité Android (barres, encoche, clavier) : sans elles, la barre du haut est inatteignable |
| Saisie dans CodeMirror | ✅ Utilisable. Correction coupée par défaut par CodeMirror : réactivée sur écran tactile, vérifiée avec Gboard |
| Découverte mDNS, appairage, reprise après veille | ⚠️ **Non testés**, par choix : le Wi-Fi utilisé isole les appareils. Tout a été vérifié depuis au lot 6, sur le téléphone |

### Synchronisation LAN (lot 6)

- **Liaison** : « Scanner le QR code » (`tauri-plugin-barcode-scanner`, caméra derrière la page), « Saisir un code », ou code du téléphone montré à l'autre appareil.
- **Collections** : le téléphone ne les annonce pas dans `Hello` ; les autres appareils ne lui en proposent aucune, et n'affichent pas d'interrupteur de collection pour lui.
- **Type** : `DeviceKind::Phone`. Une version plus ancienne de Daftr l'affiche comme « appareil inconnu ».

| Point | Résultat (2026-12-30) |
|---|---|
| Liaison par le contenu d'un QR code, réception d'un profil, notes dans les deux sens | ✅ Émulateur Android et moteur de synchronisation réel sur PC |
| Affichage de la caméra, autorisation accordée, retour | ✅ Émulateur |
| Autorisation refusée, QR code étranger, appareil injoignable | ✅ Interface seulement, dans un navigateur avec une caméra simulée |
| Lecture du QR code par la caméra, liaison, réception d'un profil, synchronisation des notes | ✅ Xiaomi M2101K9G et PC Windows, par le point d'accès du PC (2026-12-31) |
| Découverte mDNS (reconnexion sans nouveau scan), reprise après veille | ✅ Même téléphone, même réseau (2026-12-31) |

### Publication : deux pipelines, deux versions

**En attente** (2026-12-30) : aucune publication mobile, bêta comprise, avant l'accord du propriétaire du dépôt sur l'app mobile. Le lot 6 passe avant le lot 7.

- `release.yml` publie le PC (tags `vX.Y.Z`), `release-android.yml` publie le mobile (tags `android-vX.Y.Z`, `versionCode` toujours croissant). Un échec Android ne bloque jamais une version PC.
- La CI des pull requests reste commune, avec un job de compilation Android.
- Une release Android est toujours publiée avec `--latest=false` : l'updater PC lit `releases/latest/download/latest.json`.
- Une modification qui ne touche qu'Android ne publie pas de version PC. La release Android est lancée à la main au début.
- La compatibilité de la synchronisation dépend de la version du protocole, jamais de celle des applications.

La version mobile est dans `src-tauri/crates/desktop/tauri.android.conf.json`, à partir de `0.1.0` ; Tauri en déduit le `versionCode`. Le projet Android (`gen/android`) est versionné et cible l'API 36.

### Taille du texte

Réglage propre au téléphone, décidé le 2026-12-31 : « Taille du texte » (`textSizePercent`, 80 à 150 %), dans Apparence. Le zoom du PC (`zoomPercent`, [PR #105](https://github.com/getisolated/Daftr/pull/105)) n'y est ni appliqué ni proposé.

- Appliqué par `WebSettings.textZoom` (`MainActivity.setTextSize`, appelé depuis `main_window.rs`), multiplié par la taille de police choisie dans Android. Les textes grossissent, l'interface garde ses dimensions.
- Les noms du graphe, dessinés sur un canevas, suivent le réglage à part.
- Écarté : `text-size-adjust` en CSS, sans effet dans la WebView 124.

### Tableaux

Sur mobile, l'appui long sur une cellule d'un tableau affiché ouvre le menu du clic droit sur PC. La [PR #106](https://github.com/getisolated/Daftr/pull/106) complète ce menu (déplacer une ligne ou une colonne) et ajoute des boutons « + » au survol de la souris. Fusionnée le 2026-12-31, avec `tableMenu()` dans le menu d'appui long et l'appui long natif gardé dans le texte :

- sous-menus de `tableMenu()` (Insérer, Supprimer, Déplacer, Aligner) : sous 720 px, la feuille basse les affiche déjà à plat, chaque groupe sous son titre. À essayer au doigt, y compris en paysage, où le menu du PC s'ouvre au survol ;
- tableau en Markdown (curseur dedans) : l'appui long y garde la sélection et le copier-coller d'Android, validé le 2026-12-30 ;
- **décidé le 2026-12-30** : les actions de tableau de la barre de mise en forme restent, le menu d'appui long vient en plus ;
- boutons « + » de la PR : rien à faire, ils n'apparaissent qu'au survol de la souris. Au doigt, les actions de la barre de mise en forme les remplacent.

## 7. Critères d'acceptation de la V1

- [ ] Une note modifiée sur le PC apparaît sur le téléphone ouvert, sur le même Wi-Fi, en moins de 5 s, et inversement.
- [ ] L'appairage par scan aboutit sans rien saisir, même sans découverte mDNS.
- [ ] En 4G, une note du dossier Cloud modifiée sur le PC apparaît au retour dans l'app.
- [ ] Deux modifications hors ligne de la même note fusionnent au retour.
- [ ] Passer en arrière-plan juste après une frappe ne perd aucun caractère.
- [ ] Toutes les actions de l'arbre sont accessibles sans souris ni clavier physique.
- [ ] Aucun contenu sous l'encoche, la barre système ou le clavier, de 360 px de large à un écran pliable ouvert.
- [ ] Le bouton retour ne quitte jamais l'app tant qu'un élément est ouvert.
- [ ] Aucune fonction absente du mobile n'est visible.
- [ ] Windows, macOS et Linux : tests verts, comportement inchangé.

**Tests** : unitaires pour les fonctions disponibles, la pile du bouton retour, l'appui long et le type `Phone` (aller-retour et lecture par une ancienne version) ; compilation `aarch64-linux-android` en CI ; recette sur un téléphone réel et le Pixel Fold émulé.

## 8. Risques et outillage

- 🔴 **Découverte réseau** sur Android : selon le constructeur et le point d'accès. Le QR code avec adresses est le filet de sécurité, sauf sur un Wi-Fi qui isole ses appareils (limite acceptée, §3).
- 🔴 **CodeMirror et claviers virtuels** : l'éditeur a beaucoup d'extensions maison (`/`, tableaux, listes, brouillons).
- 🟠 **Clé de signature Android** : perdue, plus aucune mise à jour ne s'installe par-dessus l'app existante. À sauvegarder hors du dépôt.
- 🟠 **Données en clair** : la base n'est pas chiffrée. Sur un téléphone, seule la protection du système s'applique ; le mot de passe maître ne verrouille que l'interface.
- 🟠 **Régression sur PC** pendant le lot 1 : déplacement seul, sans changement de comportement.
- 🟠 **`rust-version`** : le plugin de scan demande Rust 1.94, le workspace déclare 1.90.

### Outillage du poste (Windows)

| Élément | État |
|---|---|
| Android Studio et son JDK (`jbr`), SDK 34 à 36, émulateurs Pixel 7 et Pixel Fold | ✅ |
| Téléphone Android réel | ✅ |
| NDK et Command-line Tools | ❌ à installer par le SDK Manager |
| `NDK_HOME` ; `JAVA_HOME` vers le `jbr` d'Android Studio (JDK 25 actuellement) | ❌ |
| Cibles Rust Android (`rustup target add aarch64-linux-android x86_64-linux-android`) | ❌ |
| Dépendances npm du worktree et du plugin de scan | ❌ à installer par le développeur (`npm install` interdit à Claude) |

## 9. Maquettes

Fichier « Daftr mobile - maquette.html » (37 écrans, clair et sombre), hors du dépôt, version du 2026-12-30 à 18 h 50. Il guide la mise en page seulement (#14) : en cas d'écart sur les données ou la logique, les décisions de ce plan et de la conception cloud priment.

| Écrans | Lot |
|---|---|
| 1 Déverrouillage, 2 et 3 Accueil, 4 Tiroir, 10 Palette, 11 Actions, 12 Déplacer, 13 Confirmation, 14 et 15 Profils, 16 et 17 Paramètres, 20 Onglets, 21 Recherche, 24 Sélection, 30 Tablette, 32 Menu d'un dossier | 4 |
| 5 Source, 6 Aperçu, 7 Table des matières, 8 Rechercher, 9 Menu slash, 22 Clavier ouvert | 5 |
| 18 et 19 Synchronisation, 26 Erreur, 28 Scan, 31 Appareil photo refusé | 6 |
| 36 Nouvelle version | 7 |
| 25 Hors ligne, 29 Réglages cloud, 33 Première configuration | 8 |
| 23 Présence, 27 Note partagée hors ligne, 34 Partage, 35 et 37 Invitations | 9 |

### Écarts : ce que le code doit faire

| Écran | Maquette | Comportement retenu |
|---|---|---|
| 34 | Invitation par nom d'utilisateur | Lien d'invitation révocable et régénérable, avec le droit choisi : il n'y a ni compte ni annuaire (#15) |
| 4, 30, 37 | Boîte « Invitations » avec un compteur | Sans objet avec des liens : l'invitation s'ouvre par son lien (35) (#15) |
| 35 | Invitation à une note seulement | Vaut aussi pour une collection, qui arrive dès l'ouverture du lien (#17) |
| 29 | Données mobiles désactivées | Activées par défaut (#12) |
| 29 | Ni clé de récupération, ni désactivation | Champ « Clé de récupération » pour un appareil supplémentaire ; « Désactiver le cloud » |
| 33 | Clé « plus jamais affichée » | Réaffichable depuis les réglages cloud (#16) : texte à adapter |
| 11 | Pas de « Sélectionner » ni de « Transférer vers un profil » | « Sélectionner » en premier (#13), « Transférer vers un profil » sous « Déplacer vers… » |
| 32 | Mêmes manques pour un dossier | Mêmes ajouts |
| 26 | Message de pare-feu, propre à Windows | « Connectez-vous au Wi-Fi » ou « Autorisez l'accès au réseau local » |
| 36 | « Télécharger et installer », redémarrage | Ouvre la page de la version dans le navigateur : pas de mise à jour intégrée sur Android |
| 9 | Menu plus haut que la place restante avec le clavier | Hauteur limitée à la zone visible, liste défilante |
| 20 | L'accueil est un onglet qui se ferme et se compte | L'accueil n'est ni compté ni fermable, comme sur PC |
| 23, 25 | Bouton des onglets absent | Présent sur tous les écrans d'accueil et de note |
| 6, 7 | Titre réduit à « Bases du … » | Table des matières dans le menu « ⋮ » sous 400 px |
| 16, 17 | Position de la barre ; « votre ordinateur » | Réglage masqué, texte adapté |
| 30 | Dessiné à 1 100 px ; un pliable ouvert fait environ 840 px | Table des matières en feuille basse sous 1 000 px ; barre de mise en forme en bas, comme sur téléphone |

Les paramètres (16, 17) sont en cours de refonte sur `NF/feat/settings-panel-261230` : le lot 4 part de cette version une fois fusionnée.

## 10. Points restants

Aucune décision en attente. Le lot 0 attend l'outillage du poste (§8).

## 11. Sources

- [Prérequis Tauri](https://v2.tauri.app/start/prerequisites/), [dialogues](https://v2.tauri.app/plugin/dialog/), [scan](https://v2.tauri.app/plugin/barcode-scanner/), [Google Play](https://v2.tauri.app/distribute/google-play/)
- [Permission réseau local d'Android](https://developer.android.com/privacy-and-security/local-network-permission), [API cible exigée](https://developer.android.com/google/play/requirements/target-sdk), [zones sûres dans la WebView](https://developer.android.com/develop/ui/views/layout/webapps/understand-window-insets)
- Support mobile des plugins : métadonnées des crates en cache (`tauri-plugin-*`, `trash` 5.2.9)
