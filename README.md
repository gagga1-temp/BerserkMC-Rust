# BerserkMC Rust

Lanceur Minecraft en français pour Windows, Linux et macOS. Gère tes instances, tes mods, tes mondes et tes skins. Le lanceur choisit Java selon la version du jeu, sauf si tu as indiqué un exécutable dans les réglages.

**[Télécharger la dernière version](https://github.com/gagga1-temp/BerserkMC-Rust/releases/latest)** · [Historique des versions](https://github.com/gagga1-temp/BerserkMC-Rust/releases) · [Signaler un problème](https://github.com/gagga1-temp/BerserkMC-Rust/issues)

## Installation

| Plateforme | Fichier | Procédure |
| --- | --- | --- |
| [Windows x64](https://github.com/gagga1-temp/BerserkMC-Rust/releases/latest/download/BerserkMC-Windows-x64.zip) | ZIP | Extrais toute l’archive et lance `BerserkMC.exe`. Garde les DLL, les plugins et les modules QML à côté du lanceur. |
| [Debian 12+ amd64](https://github.com/gagga1-temp/BerserkMC-Rust/releases/latest/download/BerserkMC-Linux-amd64.deb) | DEB | Lance `sudo apt install ./BerserkMC-Linux-amd64.deb` dans le dossier du téléchargement. |
| [Arch Linux x86_64](https://github.com/gagga1-temp/BerserkMC-Rust/releases/latest) | PKG.TAR.ZST | Lance `sudo pacman -U ./berserkmc-0.1.4-1-x86_64.pkg.tar.zst` en adaptant la version au fichier téléchargé. |
| [macOS Intel et Apple Silicon](https://github.com/gagga1-temp/BerserkMC-Rust/releases/latest/download/BerserkMC-macOS-Universal.tar.gz) | TAR.GZ | Installe Qt 5 avec `brew install qt@5`, extrais l’archive et ouvre `BerserkMC.app`. L’application n’est pas notariée. |

## Mises à jour automatiques

Depuis la 0.1.2, BerserkMC vérifie les versions publiques sur GitHub en arrière-plan à chaque ouverture. Si une version plus récente existe, il la télécharge et affiche une notification. Ferme puis rouvre le lanceur pour l’installer. Le bouton des réglages permet de relancer la vérification.

Le lanceur vérifie la taille et l’empreinte SHA-256 du paquet avant l’installation. Sous Windows, la 0.1.4 reconnaît et retire la sauvegarde officielle `BerserkMC.backup-0.1.3` créée pendant la transition. Les sauvegardes des mondes et des instances restent intactes.

Sous Windows et macOS, le dossier d’installation doit être accessible en écriture. Si les bibliothèques Windows changent, extrais le nouveau ZIP complet. Sous Linux, l’installation demande une autorisation via `pkexec`.

## Dossiers

| Système | Profils, réglages et instances | Java géré |
| --- | --- | --- |
| Windows | Dossier Documents de Windows, sous-dossier `BerserkMC` (y compris si Documents est redirigé) | `java` à côté de l’exécutable |
| Linux | `$XDG_DATA_HOME/BerserkMC` ou `~/.local/share/BerserkMC` | `java` dans le dossier des données |
| macOS | `~/Library/Application Support/BerserkMC` | `java` dans le dossier des données |

Ferme les jeux et les autres versions du lanceur avant le premier démarrage. Le port Rust partage les instances avec le lanceur C++ et garde ses réglages dans `berserk-rust.json`. Sous Linux et macOS, les anciennes installations C++ restent prioritaires si leur fichier `berserkmc.cfg` est présent dans le dossier historique ou celui du binaire.

Au premier démarrage sans configuration Rust, le lanceur copie les données de l’ancien dossier `data` ou de `BerserkMC-Rust` dans le nouvel emplacement. Les originaux restent en place comme sauvegarde. Prévois l’espace pour la copie. Les éléments existants sont conservés. Une instance homonyme est copiée avec le suffixe `-rust` si ce nom est libre. Les liens symboliques et jonctions ne sont pas copiés.

Le marqueur `portable` est ignoré. Pour choisir un autre dossier sans migration, lance `BerserkMC --dir DOSSIER` ou `BerserkMC -d DOSSIER`. Les anciens raccourcis avec `--dir` continuent à viser leur dossier explicite.

## Java

Pour Minecraft 26.x, le mode automatique cherche et installe Java 25 si nécessaire. Un exécutable Java renseigné dans les réglages prend la priorité, sans recherche ni installation de secours.

## Éditeur d’instance et Forge

Le bouton Éditer ouvre la fenêtre QML, avec le même thème que la bibliothèque. Dans Version, le bouton Forge affiche les versions compatibles. Le téléchargement s’effectue avec Tout télécharger ou au prochain lancement. Serveurs affiche en lecture seule la liste locale non compressée. Les réglages de l’instance permettent de changer le nom, le chemin Java et la mémoire maximale. Les fonctions avancées du C++ comme les composants personnalisés et le remplacement manuel du JAR ne sont pas incluses.

Pour les profils Forge anciens portant le marqueur legacyFML, le moteur crée un JAR temporaire sans modifier le client d’origine. Il utilise le composant Java historique du projet, incorporé dans l’exécutable. Pour régénérer ce composant après modification des sources Java avec un JDK 17, depuis le projet sous PowerShell avec javac et jar dans le PATH, exécute

~~~powershell
$classes = New-Item -ItemType Directory -Force target/legacy-classes
javac --release 8 -encoding UTF-8 -d $classes.FullName (Get-ChildItem legacy -Recurse -Filter *.java).FullName
jar cf assets/NewLaunch.jar -C $classes.FullName .
~~~

## Compilation

Les vues QML communiquent avec le moteur Rust via une passerelle C++ Qt 5.15. Utilise Rust stable, un compilateur C++17 et Qt 5.15 avec Qt Quick, Controls 2, Layouts, SVG, Widgets et Graphical Effects. Ajoute les outils Qt au PATH ou définis QMAKE. Lance `cargo build --release --locked` puis `cargo test --locked`. Pour le moteur seul, ajoute `--no-default-features`.

Pour recréer le dossier Windows avec MSVC, définis QT_HOME et ajoute son dossier bin au PATH. Depuis le répertoire du projet dans PowerShell développeur, exécute

```powershell
$env:BERSERK_RES="$PWD\..\BerserkMC.res"
rc.exe /nologo /fo $env:BERSERK_RES qt\icon.rc
cargo build --release --locked --target-dir ..\release-build
.\package-windows.ps1
```

## Préparer une publication

La version est définie dans `Cargo.toml`. Mets aussi à jour `Cargo.lock` avant de lancer les tests. Le workflow [Distributions](https://github.com/gagga1-temp/BerserkMC-Rust/actions/workflows/build.yml) produit le ZIP Windows et les exécutables Linux, Mac Intel et Mac Apple Silicon. Il permet de relancer une seule plateforme.

Pour créer les paquets Unix avec Node.js 24, place les exécutables décompressés dans les chemins suivants, à côté du dépôt nommé `BerserkMC-Rust`.

| Cible | Chemin depuis le dossier parent |
| --- | --- |
| Linux | `release-build/x86_64-unknown-linux-gnu/release/berserkmc` |
| Mac Apple Silicon | `release-build/aarch64-apple-darwin/release/berserkmc` |
| Mac Intel | `intel-build/x86_64-apple-darwin/release/berserkmc` |

Lance `node tools/pack-unix.cjs` depuis la racine du dépôt. Les dossiers voisins `BerserkMC-Linux` et `BerserkMC-macOS` reçoivent les paquets. Ajoute les quatre fichiers à une publication GitHub stable avec le tag correspondant, par exemple `v0.1.4`.

Consulte [les vérifications restantes](TODO.md) et [la licence](COPYING.md).
