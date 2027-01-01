# ScrEditor Renaissance

Éditeur Rust des scripts et dialogues d’Arcanum pour Windows, Linux et macOS.
Ouvrez un fichier natif `.scr` ou `.dlg`, une source `.wscript` ou `.wdlg`,
ou un dossier de projet. Le dossier [examples/scripts](../../examples/scripts)
contient un exemple complet.

## Lancement

Depuis la racine du dépôt, compilez avec `cargo build --locked --release -p screditor-renaissance`.
Sous Linux ou macOS, lancez

```sh
./target/release/screditor-renaissance --game ./game --module Arcanum examples/scripts
```

Sous Windows, ajoutez `.exe` au nom du programme. Avec `--game`, la bibliothèque
affiche les ressources du module. Enregistrez une copie locale pour modifier
une ressource d’archive. La fenêtre peut aussi s’ouvrir depuis WorldEd.

## Édition

Utilisez **F7** pour valider le document et **Ctrl + Espace** pour insérer
une opération. Les propriétés donnent accès aux paramètres du script et le
mode aperçu permet de parcourir les répliques d’un dialogue. Enregistrez les
sources avant de compiler le projet avec **Ctrl + F7**. Sur macOS, utilisez
**Commande** à la place de **Ctrl**.

## Ligne de commande

```sh
./target/release/screditor-renaissance --compile-project examples/scripts --output build/scripts
./target/release/screditor-renaissance --validate build/scripts/scr/49000_reward_chest.scr
```

Pour un seul script, utilisez `--compile source.wscript --output destination.scr`.
Si la destination existe, le compilateur lit son en-tête avant de la remplacer.
Gardez les sources et les résultats de compilation dans des dossiers séparés.
