# BerserkMC en Rust

Sous Windows x64, ouvre `BerserkMC-Windows\BerserkMC.exe`. Garde les DLL, les plugins et les modules QML à côté du lanceur.

## Dossiers

| Système | Profils, réglages et instances | Java géré |
| --- | --- | --- |
| Windows | Dossier Documents de Windows, sous-dossier `BerserkMC` (y compris si Documents est redirigé) | `java` à côté de l’exécutable |
| Linux | `$XDG_DATA_HOME/BerserkMC` ou `~/.local/share/BerserkMC` | `java` dans le dossier des données |
| macOS | `~/Library/Application Support/BerserkMC` | `java` dans le dossier des données |

Ferme les jeux et les autres versions du lanceur avant le premier démarrage. Le port Rust partage les instances avec le lanceur C++ et garde ses réglages dans `berserk-rust.json`. Sous Linux et macOS, les anciennes installations C++ restent prioritaires si leur fichier `berserkmc.cfg` est présent dans le dossier historique ou celui du binaire.

Au premier démarrage sans configuration Rust, le lanceur copie les données de l’ancien dossier `data` ou de `BerserkMC-Rust` dans le nouvel emplacement. Les originaux restent en place comme sauvegarde. Prévois l’espace pour la copie. Les éléments existants sont conservés. Une instance homonyme est copiée avec le suffixe `-rust` si ce nom est libre. Les liens symboliques et jonctions ne sont pas copiés.

Le marqueur `portable` est ignoré. Pour choisir un autre dossier sans migration, lance `BerserkMC --dir DOSSIER` ou `BerserkMC -d DOSSIER`. Les anciens raccourcis avec `--dir` continuent à viser leur dossier explicite.

Le moteur Rust réutilise les vues QML françaises du lanceur via une passerelle C++ Qt 5.15. Les halos ont été supprimés. Pour Minecraft 26.x, le mode automatique cherche et installe Java 25 si nécessaire. Un exécutable Java renseigné dans les réglages prend la priorité, sans recherche ni installation de secours.

## Compilation

Utilise Rust stable, un compilateur C++17 et Qt 5.15 avec Qt Quick, Controls 2, Layouts, SVG, Widgets et Graphical Effects. Ajoute les outils Qt au PATH ou définis QMAKE. Lance `cargo build --release --locked` puis `cargo test --locked`. Pour le moteur seul, ajoute `--no-default-features`.

Pour recréer le dossier Windows avec MSVC, définis QT_HOME et ajoute son dossier bin au PATH. Depuis le répertoire du projet dans PowerShell développeur, exécute

```powershell
$env:BERSERK_RES="$PWD\..\BerserkMC.res"
rc.exe /nologo /fo $env:BERSERK_RES qt\icon.rc
cargo build --release --locked --target-dir ..\release-build
.\package-windows.ps1
```

La version Windows a été testée localement. Le paquet Linux x64 et l’application macOS universelle incluent les vues QML. Leur démarrage reste à vérifier sur ces systèmes.

Sous Debian 12 ou Ubuntu 24.04 x64, lance `sudo apt install ./BerserkMC-Linux-amd64.deb` dans le dossier du paquet.

Sur Mac Intel ou Apple Silicon, installe Qt 5 avec `brew install qt@5` dans le préfixe Homebrew standard, puis décompresse BerserkMC-macOS-Universal.tar.gz et ouvre BerserkMC.app. L’application n’est pas notariée. Les dialogues natifs, la connexion Microsoft et les mises à jour restent à valider.

## Éditeur d’instance et Forge

Le bouton Éditer ouvre la fenêtre QML, avec le même thème que la bibliothèque. Dans Version, le bouton Forge affiche les versions compatibles. Le téléchargement s’effectue avec Tout télécharger ou au prochain lancement. Serveurs affiche en lecture seule la liste locale non compressée. Les réglages de l’instance permettent de changer le nom, le chemin Java et la mémoire maximale. Les fonctions avancées du C++ comme les composants personnalisés et le remplacement manuel du JAR ne sont pas incluses.

Pour les profils Forge anciens portant le marqueur legacyFML, le moteur crée un JAR temporaire sans modifier le client d’origine. Il utilise le composant Java historique du projet, incorporé dans l’exécutable. Pour régénérer ce composant après modification des sources Java avec un JDK 17, depuis le projet sous PowerShell avec javac et jar dans le PATH, exécute

~~~powershell
$classes = New-Item -ItemType Directory -Force target/legacy-classes
javac --release 8 -encoding UTF-8 -d $classes.FullName (Get-ChildItem legacy -Recurse -Filter *.java).FullName
jar cf assets/NewLaunch.jar -C $classes.FullName .
~~~

## Mises à jour privées

À chaque ouverture, le lanceur vérifie la dernière publication stable de gagga1-temp/BerserkMC-Rust en arrière-plan. Connectez GitHub CLI avec `gh auth login` ou utilisez Git avec un gestionnaire d’identifiants connecté au compte autorisé. Une machine sans accès peut toujours jouer. Le bouton des réglages permet de relancer la vérification.

Après confirmation, le lanceur télécharge le paquet, contrôle sa taille et son SHA-256, puis lance l’installation. Relancez ensuite BerserkMC. Linux demande une autorisation via pkexec. Sous Windows et macOS, le dossier doit être accessible en écriture. Si les bibliothèques Windows changent, réinstallez le ZIP complet. Les versions antérieures à 0.1.1 nécessitent une première installation manuelle.
