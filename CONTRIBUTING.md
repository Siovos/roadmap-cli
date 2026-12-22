# Contribuer à roadmap-cli

Merci de votre intérêt ! Les rapports de bugs, les idées et les pull requests sont les bienvenus.

## Signaler un bug ou proposer une idée

Ouvrez une [issue](https://github.com/Siovos/roadmap-cli/issues). Pour un bug, indiquez :

- la version (`roadmap --version`) et votre système ;
- la commande lancée ;
- le résultat obtenu et celui que vous attendiez.

Si un fichier de `.phases/` est en cause, joignez un extrait minimal, sans données privées.

Pour un changement important, ouvrez une issue avant de coder, afin d'en discuter.

## Compiler et tester

Il faut Rust 1.88 ou plus récent. Sous Linux, la compilation demande aussi `pkg-config` et les en-têtes OpenSSL. Sous Debian ou Ubuntu :

```bash
sudo apt-get install pkg-config libssl-dev
```

Ensuite :

```bash
git clone https://github.com/Siovos/roadmap-cli.git
cd roadmap-cli
cargo build
cargo test
```

Pour essayer votre version sans toucher à une vraie roadmap, lancez le binaire `target/debug/roadmap-cli` depuis un dossier vide, en commençant par `init`.

Les tests n'ont pas besoin de base de données.

## Proposer un changement

1. Forkez le dépôt et créez une branche depuis `main` : `feat/…`, `fix/…` ou `docs/…`.
2. Faites un changement par pull request.
3. Ajoutez un test dans `tests/cli.rs` pour toute nouvelle commande ou tout bug corrigé.
4. Mettez à jour `docs/` et le `README.md` si le comportement visible change.
5. Vérifiez que `cargo test` passe, puis ouvrez la pull request vers `main`.

## Messages de commit

Le projet suit les [Conventional Commits](https://www.conventionalcommits.org/fr/). `roadmap changelog` s'appuie sur ces préfixes pour classer les commits :

| Préfixe | Usage |
|---------|-------|
| `feat` | Nouvelle fonctionnalité |
| `fix` | Correction de bug |
| `perf` | Performances |
| `refactor` | Réorganisation du code sans changement de comportement |
| `docs` | Documentation |
| `test` | Tests |
| `chore` | Maintenance |

Exemple : `feat(list): filtrer les tâches par date de fin`

## Licence

En contribuant, vous acceptez que votre code soit distribué sous la [licence MIT](LICENSE) du projet.
