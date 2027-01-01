# Arcanum Renaissance World Editor

Ce port expérimental utilise les données d’Arcanum et les ressources Windows de
`WorldEd.exe` 1.0.7.4. Il vérifie l’empreinte de l’exécutable avant de lire les
menus, dialogues, icônes et tables de commandes. Le code de l’éditeur s’exécute
en Rust sur Windows, Linux et macOS. Le fichier de référence sert uniquement
à lire des ressources. Wine est inutile. Sans le fichier reconnu, l’interface
de secours offre un choix réduit de menus et de fiches.

## Lancement

Depuis la racine du dépôt, dans PowerShell avec Rust installé, exécutez

```powershell
cargo build --locked --release -p worlded-renaissance-v2 -p screditor-renaissance
./target/release/worlded-renaissance-v2.exe
```

Au lancement, **Open Module** propose trois choix dans la même fenêtre.
Sélectionnez un module et validez avec **OK**, ou cliquez sur **Arcanum campaign**
ou **Edwin Harrow**. Pour changer de mode, revenez à **File → Open Module**.
Les modifications en cours demandent confirmation avant de quitter la carte.

Le programme recherche le jeu et le fichier de référence dans les dossiers
parents. Si la référence manque, **File → Load original interface** permet de
sélectionner le fichier dans l’interface de secours. Pour ouvrir directement
une installation et une carte, utilisez

```powershell
./target/release/worlded-renaissance-v2.exe --game ./game-en --reference ../WorldEd.exe --module Vormantown --map Multiplayer-Map
```

Sous Linux et macOS, compilez avec la même commande Cargo et lancez

```sh
./target/release/worlded-renaissance-v2 --game ./game --reference ../WorldEd.exe
```

Sous Windows, `--portable` permet d’utiliser la même interface que sur Linux
et macOS. Par défaut, la version Windows utilise les contrôles Win32 avec le
fichier de référence reconnu. Laissez [ScrEditor](../screditor-renaissance/README.md)
à côté de WorldEd pour qu’il puisse ouvrir les scripts du module.

Un double-clic sur `worlded-renaissance-v2.exe` donne accès à toutes les catégories,
y compris les groupes de prototypes sans catégorie. Ce réglage reste actif
quand vous changez de module.

## Cartes et modules

Travaillez sur une copie de votre module. Une modification de carte peut rendre
les sauvegardes de jeu existantes incompatibles.

1. Saisissez un nouveau nom dans **Open Module** pour créer un module avec le
   modèle fourni par le jeu. **Allow Multiplayer** ajoute le fichier `mp.txt`.
2. À l’ouverture d’un module, WorldEd affiche une carte vierge. Utilisez
   **File → Open Map** pour charger une carte existante ou **File → New Map**
   pour définir la taille et le terrain. Chaque secteur mesure 64 × 64 cases.
3. Utilisez les onglets de gauche pour choisir une catégorie et **Select** pour
   choisir un prototype. Le bouton central déplace la vue. Un clic droit sur une
   case libre donne accès aux propriétés du secteur et à **Set as start location**.
4. **Save Map** écrit les fichiers de travail dans `modules/<module>/maps` et
   actualise `rules/maplist.mes` si nécessaire. **Save Map As** accepte un nom
   libre. **Revert** recharge la carte enregistrée et abandonne les changements
   en mémoire.
5. Après enregistrement, la fermeture ou le changement de module déclenche
   la création du `.dat` si un point de départ est défini. L’éditeur relit et
   compare chaque entrée avant de publier le fichier. Il demande confirmation
   pour remplacer une archive existante. Les fichiers de travail restent sur le
   disque et priment sur l’archive. Vormantown et les modules avec
   correctifs `.patch0` à `.patch9` conservent leurs changements en fichiers
   séparés. Les dossiers Save, Players et TIGCache sont exclus.

Pour supprimer une carte, ouvrez d’abord une autre carte enregistrée du module.
Dans **File → Open Map**, sélectionnez la carte à retirer et cliquez sur
**Delete Map**. La suppression est immédiate. Les autres cartes gardent leur
numéro. Vérifiez les destinations des passages qui menaient à la carte retirée.
Si vous supprimez la carte de départ, désignez-en une autre avant de créer
l’archive.

Dans **Tools → Generate town maps**, la première confirmation lance la commande.
À la question sur le remplacement, choisissez **No** pour générer uniquement
les plans manquants ou **Yes** pour reconstruire tous les plans après une
dernière confirmation. Le compteur inclut les cases vides du plan, même
lorsqu’elles ne produisent aucun fichier BMP.

Pour copier l’identifiant d’un objet, faites un clic droit sur l’objet et
cliquez sur l’identifiant au bas du menu. Dans un module, le premier clic
droit sur un objet statique sans identifiant lui en attribue un. Enregistrez
la carte pour le conserver, même si le titre ne porte pas d’astérisque.
En mode campagne ou Edwin Harrow, ouvrir ce menu conserve les identifiants
d’origine et laisse les objets sans identifiant tels quels.

## Campagne et contributions

Ouvrez **File → Open Arcanum campaign** ou utilisez `--campaign`. Modifiez
la carte, puis choisissez **File → Export Renaissance update**. Donnez au
nouveau dossier un identifiant unique en minuscules, par exemple
`tarant.quais`. Vérifiez le résumé avant de confirmer. L’éditeur produit
`manifest.json`, `runtime.rwp` et les éventuels objets ajoutés sous `objects/`.
Il laisse les modifications ouvertes en mémoire. Conservez le dossier exporté
avant d’abandonner la carte.

Cette commande crée la première révision d’un paquet. Les changements de sol,
toit et blocage sont conditionnels. On peut ajouter des objets, masquer un décor,
déplacer un coffre ou un décor mobile dans son secteur et modifier certains
champs. Les changements incompatibles bloquent l’export. Ne réutilisez pas
l’identifiant d’un paquet publié. Consultez le [format de mise à jour](../../docs/world-updates.md)
pour les règles de compatibilité et le contrôle du paquet.

### Maisons d’Edwin Harrow

1. Choisissez **File → Edwin Harrow properties** ou lancez `--house`.
   Repérez la parcelle dans la vue de dessus. Gardez le bâtiment et tous les
   raccords de sol dans un même secteur de 64 × 64 cases.
2. Placez les murs, les portes et les objets de la maison. Les portes et les
   coffres utiliseront la clé de la propriété. Conservez les objets d’origine.
3. Cliquez sur **Save**. Si nécessaire, sélectionnez le fichier
   `resources/house/catalog.json` de Renaissance. Saisissez les textes anglais
   et français, le prix et le nom du dossier. Choisissez les gardes parmi
   les PNJ ajoutés. Vérifiez les identifiants proposés dans les scripts et
   les autres contributions. L’éditeur contrôle les collisions du catalogue.
4. Cliquez sur **Export for review** et choisissez un dossier neuf. Intégrez
   le catalogue et le nouveau dossier de scène à `resources/house/` dans une
   copie de travail. Vérifiez le résultat avec le [guide des propriétés](../../docs/housing.md)
   avant de proposer les fichiers en PR. Aucun envoi ni installation automatique.

## Navigation et édition

Avec **Verr Num activé**, utilisez les touches 8, 6, 2 et 4 pour déplacer la
vue vers le haut, la droite, le bas et la gauche. Les touches 7, 9, 3 et 1
permettent les diagonales. Maintenez une touche pour répéter le déplacement.
La touche 5 laisse la vue en place. **View → Scrolling** règle la vitesse.
**Début** recentre la carte sur (64, 64), dans la limite de ses dimensions.
À l’ouverture d’une carte de module, la vue se place au centre. Les champs
**Location** indiquent la case sous le pointeur. Pour rejoindre une autre
case, saisissez ses coordonnées puis appuyez sur **Entrée** ou cliquez sur
**Set**. Dans ces champs, le pavé numérique saisit des chiffres. Dans
**Vormantown**, ouvrez **Multiplayer-Map** et saisissez **1916** et **134**
pour rejoindre le quartier de départ depuis le centre de la carte.

Un clic sur la minicarte centre la vue sur un secteur. Les deux lignes
sous la minicarte indiquent les coordonnées du secteur sélectionné et,
en dessous, celles du secteur survolé.

- Dans **Environment**, choisissez le losange vert puis **Select**. Dans
  **Select-O-Art**, utilisez les flèches en bas à droite pour changer de page.
  Cliquez sur une vignette pour choisir un sol. La première page contient
  notamment l’herbe (`grs`), la terre (`drt`) et l’eau profonde (`dwr`).
- Cliquez sur la carte ou faites glisser le pinceau. Les variantes et les
  raccords se placent automatiquement. L’eau profonde sur l’herbe forme
  une rive sur plusieurs cases. Maintenez **Ctrl** pour peindre uniquement
  les cases visées et conserver leurs voisines.
- Avec la flèche de sélection, faites glisser un objet, une lumière, un point
  de passage entre cartes ou un script de case. Pour copier un objet,
  maintenez **Ctrl** au début du geste. Le bouton central déplace la vue.
- Déposez un objet sur un coffre ou un PNJ pour le ranger dans son inventaire.
  Maintenez **Maj** au moment de le lâcher sur un PNJ pour tenter de l’équiper.
  Si l’emplacement choisi est occupé, le PNJ range l’ancien équipement dans
  son sac. Si l’échange est impossible, il conserve son équipement.
- Pour remplacer le trajet d’un PNJ, faites un clic droit sur lui et choisissez
  **Waypoints**. Sa position devient le point de départ. Cliquez sur les cases
  suivantes puis terminez par un clic droit. Un clic droit immédiat efface le
  trajet. Chaque étape, retour au départ compris, doit tenir dans 31 cases
  sur chaque axe. Au-delà, **Waypoints Invalid** signale que le trajet a été
  effacé. **Show Waypoints** affiche ou masque les repères numérotés de ce
  PNJ en vue isométrique. L’astérisque indique qu’un trajet est défini.
- Dans **Edit**, posez un point de passage puis sélectionnez la carte et les
  coordonnées d’arrivée dans **Edit Jump Point**. Le premier point propose
  la case (0, 0) de la carte courante. Les suivants reprennent la dernière
  destination choisie. Pour mémoriser une destination avant de changer de
  carte, faites un clic droit sur la case puis **Remember for jump point**.
  Pour modifier un point existant, utilisez le clic droit puis **Edit**.
  Si vous utilisez l’outil de pose sur un point existant, **Cancel** retire
  ce point.
- La flèche de sélection mémorise le script de la case cliquée avec ses
  indicateurs et ses compteurs. L’outil de pose applique ce script dès
  que vous relâchez la souris, même sur une case déjà occupée. **Cancel**
  annule la saisie et laisse le script posé. Pour modifier un script en
  conservant ses valeurs de départ, ouvrez son menu par clic droit.
- Pour une case ou un secteur, saisissez le numéro dans **Script ID**.
  **Remove** inscrit 0. Validez pour retirer le script. Pour un numéro
  différent de zéro, **Script Data** permet de modifier les indicateurs
  et les quatre compteurs. Cliquez sur le numéro pour le changer ou
  recharger les valeurs initiales du fichier `.scr`.
  Comme dans WorldEd 1.0.7.4, la validation de cette fiche conserve
  les bits 1 à 31 et remet le bit 0 à zéro.
- Un clic droit sur une case libre permet de régler l’éclairage, la musique,
  l’ambiance et l’aptitude magique ou technologique du secteur. Dans **Town Map**,
  sélectionnez un plan en vue isométrique pour activer **Generate data**.
- Dans un module, **Sector → Delete** retire les objets du secteur et le rattache
  au terrain de base. Le blocage sur la carte du monde reste inchangé.
  Enregistrez pour appliquer la suppression. Le fichier de travail `.sec.del`
  masque le secteur de l’archive et reste exclu du module distribué.
- Dans le menu contextuel d’un objet, cliquez sur son identifiant pour le
  copier. Pour un objet mobile, cet identifiant correspond au nom de son
  fichier sans l’extension `.mob`.
- Sur un coffre, **Poop** dépose le contenu au sol et laisse le coffre vide.
  **Delete** dépose le contenu et supprime le coffre. **Damage** détruit le
  coffre et remplit d’abord les tas de la case qui ont assez de place.
  Si au moins deux objets restent au sol, l’éditeur crée un autre tas lorsque
  le module fournit le prototype 3043. Un objet isolé reste au sol.
- Dans **Scripts…**, choisissez un événement, saisissez le numéro du script
  puis quittez le champ. Un nouveau numéro charge les 32 indicateurs et les
  quatre compteurs du fichier `.scr`. Si le fichier manque, ils sont remis
  à zéro. Saisir le même numéro conserve les réglages. Le numéro **0** retire
  le script. Gardez chaque compteur entre 0 et 255 pour éviter de modifier
  les compteurs voisins.
- Dans **Environment**, **Items** et **Critters**, choisissez la catégorie
  puis **Select**. Parcourez les prototypes par pages de dix avec **Back**
  et **Next**. Double-cliquez sur une vignette ou validez avec **OK**.
  La catégorie **Empty Chest** contient le coffre de bois. Les autres
  conteneurs figurent dans leurs catégories respectives ou dans
  **unassigned containers**.
- En vue isométrique, maintenez le bouton gauche pour ajuster la position
  d’un objet ou d’une lumière, puis relâchez pour valider la pose.
  Les personnages et les pièges restent centrés sur leur case.
- Avec l’outil lumière, **Select** choisit la forme et **Edit** la couleur.
  Maintenez **Maj** au début de la pose pour assombrir la zone.
- Dans **Environment**, l’outil **F** affiche le numéro de la façade
  au-dessus de son nom. Utilisez **Previous** et **Next** pour changer
  de façade. Maintenez **Ctrl** pour avancer ou reculer de dix numéros.
  Les façades absentes du module sont ignorées. Dans **Build**, le même
  raccourci fait défiler les styles de bâtiment par groupes de dix.
- Sous l’aperçu, **Edit** ouvre les apparences disponibles pour le prototype.
  Pour les objets d’inventaire, ce choix porte sur l’icône. Pour l’or,
  **Edit** règle la quantité. Le choix s’applique aux prochaines poses.
- Un clic droit sur un objet suivi de **Edit** modifie l’instance placée.
  Pour modifier le prototype lui-même, cliquez sur son nom sous l’aperçu.
  La validation de cette fiche écrit le prototype dans le module.
- Dans la fiche d’un conteneur ou d’un PNJ, **Inventory** permet de choisir
  les objets transportés et, pour les PNJ, les pièces équipées. Validez
  aussi la fiche principale pour appliquer les changements.
- Sur une arme, cliquez sur le tableau **Damage** pour régler les dégâts
  minimums, maximums et magiques de chaque type. Chaque case accepte une
  valeur de 0 à 1 000. Validez avec **OK**, puis confirmez la fiche de l’arme.
- **Basic Stats** permet de saisir les huit caractéristiques de base du PNJ
  entre 0 et 1 000. La ligne **Level** indique en rouge les valeurs que les
  effets ou les limites du personnage modifient. **Derived Stats** détaille
  les valeurs calculées. **Hit Points** distingue les points achetés,
  l’ajustement et les dégâts subis.
- Dans **Level…**, choisissez un niveau de 0 à 51. **OK** réinitialise les
  caractéristiques, les compétences, les sorts et les dégâts, puis applique
  le **Level Scheme** choisi, même si vous conservez le niveau actuel.
  Pour consulter le niveau sans recalculer la fiche, fermez avec **Cancel**.
- Sur un PNJ, **Skills…** affiche les niveaux effectifs. Les premières
  flèches ajustent les points dans la limite de la caractéristique associée.
  Les secondes changent le rang de formation. Les trois rangs demandent
  respectivement un niveau de 1, 9 et 18. Baissez d’abord le rang si celui-ci
  empêche de retirer un point.
- Dans **Spells…**, cochez un sort pour apprendre aussi les précédents de
  la même école. La validation ajuste les points de magie et augmente si
  nécessaire l’intelligence et la volonté. Décocher un sort retire aussi
  les suivants de la ligne. Les caractéristiques acquises sont conservées.
  **OK** remet **Level Scheme** sur **No Scheme**, même sans changer les sorts.
- Dans **Generator…**, cliquez sur **No** pour activer le générateur. Vérifiez
  l’identifiant proposé, qui reprend le dernier utilisé. Choisissez la période
  d’activité, la fréquence et le nombre de créatures présentes simultanément.
  Décochez **Ignore Total** pour fixer une limite cumulée de 1 à 127.
- **Blend…** règle l’opacité de 0 à 255. La désactivation conserve la dernière
  valeur validée.
- Dans **Build**, tracez les contours du bâtiment par glissement en vue
  **Top-down**. Revenez en vue **Isometric** et cliquez sur le mur pour
  changer sa variante. À une jonction, **Ctrl** limite le changement au
  pan visé.
- Pour placer une porte, une fenêtre ou une arche, choisissez son outil et
  cliquez sur une portion droite du mur. Cliquez sur un montant pour élargir
  l’ouverture ou sur le panneau central pour changer de variante.
  Si cette variante ne permet pas la largeur demandée, l’ouverture reste
  inchangée. Avec la gomme, cliquez sur un montant pour réduire la largeur
  ou sur un panneau central pour reboucher l’ouverture. Un clic droit sur
  une porte ou une fenêtre suivi de **Delete** rebouche aussi l’ouverture.
- L’outil de dégâts ouvre une brèche si le matériau possède un graphisme
  de ruine. Il peut aussi retirer une porte, briser une fenêtre ou tuer un
  PNJ. Visez directement l’objet en vue isométrique.
- Pour endommager un décor, faites un clic droit et choisissez **Damage**.
  Sur un décor ordinaire, le premier coup affiche sa variante endommagée
  si elle existe. Un deuxième coup retire le décor de la carte.
- Le menu **Tools** permet notamment de rechercher les conteneurs bloqués,
  de vérifier les inventaires et de produire les plans de ville. Certaines
  commandes écrivent sur plusieurs cartes. Conservez une copie du module
  avant de les lancer.

## Limites

Les interfaces conservent les décorations propres au système. Certaines
fiches secondaires, les inventaires et les boîtes de dialogue diffèrent de
la version Win32. L’interface commune traite aussi les chiffres de la rangée
supérieure comme des touches de navigation hors des champs de saisie.

Le rendu du terrain, des murs, des lumières et de la minicarte peut différer
de WorldEd. Les jonctions complexes de bâtiments, les effets conditionnels
sur les statistiques, l’équipement automatique et les conséquences des dégâts
restent partiels. Certaines propriétés utilisent des identifiants numériques.
Les objets dont le prototype manque peuvent être invisibles. Un plan de ville
peut comporter moins de vignettes que celui du jeu.

La commande de retour des monstres aux prototypes est grisée. Le gestionnaire
de WorldEd 1.0.7.4 ne fait rien pour cette commande. L’enregistrement remplace
chaque fichier séparément. Une interruption peut laisser une opération portant
sur plusieurs fichiers inachevée.

## Journaux de diagnostic

Sous Windows, `%TEMP%/worlded-renaissance-v2-navigation.log` conserve un résumé par
séquence de déplacement avec la vue, la vitesse, le nombre de pas, la durée
et le résultat. `%TEMP%/worlded-renaissance-v2-ground.log` indique le nombre de sols
disponibles, la page quittée et le résultat de la sélection. Il consigne aussi
le premier point de chaque tracé et les erreurs de pose.
`%TEMP%/worlded-renaissance-v2-prototypes.log` indique la catégorie sélectionnée,
le nombre de prototypes et le résultat du choix d’apparence. Chaque journal est
limité à 64 Kio. Les coordonnées, le texte saisi et les noms de modules
en sont exclus.

## Vérification

Les tests ordinaires utilisent des données synthétiques. Les tests marqués
`ignored` nécessitent une installation locale.

```powershell
cargo test --locked -p worlded-renaissance-v2
$env:WORLDED_GAME = (Resolve-Path ./game).Path
$env:WORLDED_REFERENCE = (Resolve-Path ../WorldEd.exe).Path
$env:WORLDED_MODULE = "Arcanum"
cargo test --locked -p worlded-renaissance-v2 -- --ignored
```
