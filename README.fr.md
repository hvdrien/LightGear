![LightGear](docs/images/header.png)

**Une petite application native Windows 11, dans la zone de notification, pour ta souris et ton clavier gaming, sans logiciel constructeur.**

LightGear remplace Razer Synapse et Logitech G HUB au quotidien : batterie, DPI, fréquence d'interrogation, mise en veille, éclairage du clavier et profils d'éclairage par jeu. C'est un seul exécutable de 350 Ko, qui utilise environ 3 Mo de mémoire et aucun processeur au repos. Il n'installe aucun service, ne demande aucun compte et ne fait aucune connexion réseau.

![Panneaux LightGear : souris (gauche) et clavier (droite)](docs/images/flyout-dark.png)

[English version](README.md)

> **État :** jeune projet (0.x). Testé sur une souris Razer et un clavier Logitech (voir [Matériel pris en charge](#matériel-pris-en-charge)). L'interface est en français quand Windows l'est, en anglais sinon.

## Fonctionnalités

**Souris (Razer)**
- Niveau de batterie et charge, affichés dans l'icône (symbole ou pourcentage coloré).
- Curseur DPI (100 à 6400, par pas de 50) et paliers en un clic.
- Fréquence d'interrogation (125 / 500 / 1000 Hz) et délai de mise en veille.
- *Blocage du bouton DPI* (facultatif) : les paliers de la souris se réduisent au DPI actuel, et le bouton sous la molette ne peut plus le changer par accident.

**Clavier (Logitech)**
- Niveau de batterie (calculé d'après la tension) et charge.
- Effets : éteint, couleur fixe (8 couleurs + le sélecteur de couleur Windows), cycle de couleurs et vague, en 3 vitesses.
- **Profils par application**, comme G HUB : l'éclairage suit le programme au premier plan, avec *Bureau* par défaut. Un profil se crée en un clic pour le jeu en cours.
- **Économie d'énergie**, comme le faisait G HUB : le rétroéclairage baisse après 1 minute sans frappe, s'éteint 4 minutes plus tard et revient à la première touche.
- À la fermeture, LightGear rend l'éclairage à l'effet interne du clavier.

**Les deux**
- Un seul programme, **deux icônes** : chacune s'épingle ou se masque séparément.
- Un panneau au look natif (acrylique, thème clair ou sombre, couleur d'accentuation, adapté aux écrans haute résolution) et des menus sombres.
- **Alertes de batterie faible à 20, 10 et 5 %**, dessinées par l'application et toujours au premier plan. Elles s'affichent même en mode *Ne pas déranger*, contrairement aux notifications Windows.
- Lancement au démarrage de Windows (activé par défaut, désactivable dans le menu).

## Matériel pris en charge

| Appareil | Connexion | État |
|---|---|---|
| Razer Viper V3 HyperSpeed | Dongle HyperSpeed | Testé |
| Logitech G915 TKL | Récepteur LIGHTSPEED | Testé |

La détection est générique : toute souris Razer qui utilise le protocole Razer standard, et tout clavier Logitech HID++ 2.0 qui a la fonction `RGB_EFFECTS` (0x8071), *devrait* fonctionner, peut-être avec des fonctions en moins. Si tu as un autre modèle, [ouvre un signalement d'appareil](../../issues/new/choose) : il suffit d'y joindre la sortie des outils de diagnostic (voir [CONTRIBUTING.md](CONTRIBUTING.md)).

## Installation

1. Quitte Razer Synapse et Logitech G HUB, idéalement désinstalle-les : les deux prennent la main sur les appareils et entreraient en conflit avec LightGear.
2. Télécharge `lightgear.exe` depuis la [dernière version](../../releases/latest).
3. Place-le dans un dossier à toi, par exemple `%LOCALAPPDATA%\Programs\LightGear\`, puis lance-le.

Au premier lancement, LightGear s'ajoute au démarrage de Windows. Ses réglages sont dans `%APPDATA%\LightGear\config.txt`.

**Désinstaller :** clic droit sur l'une des icônes → *Désinstaller…*. Cela retire le lancement au démarrage, les réglages et, si l'exécutable est dans `%LOCALAPPDATA%\Programs\LightGear\`, le programme lui-même. Le clavier reprend son éclairage intégré.

> **Windows SmartScreen.** L'exécutable n'est pas encore signé : au premier lancement, Windows peut afficher *Windows a protégé votre ordinateur*. Clique sur *Informations complémentaires* → *Exécuter quand même*. Chaque version indique l'empreinte SHA-256 du fichier pour le vérifier (`Get-FileHash lightgear.exe`).

## Ce que tu perds par rapport aux logiciels constructeurs

- **Les mises à jour du firmware** : réinstalle le logiciel constructeur le temps d'une mise à jour.
- L'éclairage avancé : couleur par touche, respiration ou ondulation, effets qui suivent l'écran ou le son, intégrations aux jeux (Chroma, LIGHTSYNC).
- Les macros et la réassignation de touches ou de boutons.
- La calibration du capteur et la distance de décollage (Razer).

Les touches Fn, le mode jeu et la mémoire interne des appareils fonctionnent sans aucun logiciel.

## Compiler

Prérequis : Windows 10 ou 11 et la [chaîne d'outils Rust](https://rustup.rs) (MSVC). **Aucune bibliothèque tierce** : tout passe par Win32, GDI+ et HID.

```powershell
cargo build --release
# -> target\release\lightgear.exe
```

Voir [CONTRIBUTING.md](CONTRIBUTING.md) pour les options de développement et les outils de diagnostic, et [docs/](docs/) pour l'architecture et les notes sur les protocoles.

## Remerciements

LightGear s'appuie sur la documentation de protocoles publiée par d'autres projets open source :

- [OpenRazer](https://github.com/openrazer/openrazer) : format des rapports et commandes Razer.
- [Solaar](https://github.com/pwr-Solaar/Solaar) : HID++ 2.0 de Logitech et la courbe tension → batterie.
- [OpenRGB](https://gitlab.com/CalcProgrammer1/OpenRGB) : paramètres des effets d'éclairage Logitech.

Razer, Logitech, G HUB, Synapse et les noms de produits sont des marques de leurs propriétaires. LightGear est un projet indépendant, sans lien avec eux ni leur approbation.

## Licence

[GPL-3.0 ou ultérieure](LICENSE). Copyright © 2026 les contributeurs de LightGear.
