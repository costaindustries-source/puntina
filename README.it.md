# Puntina

*[Read in English](README.md)*

Note adesive che restano sullo schermo, per GNOME su Wayland.

> **Stato: prima versione.** Tutto ciò che è descritto qui funziona nelle prove
> automatiche, ma è ancora stato usato poco in sessioni vere. Sviluppato e provato su
> Ubuntu 26.04 con GNOME 50.

![Una nota con il menu aperto, accanto all'elenco di tutte le note](docs/images/notes.it.png)

## Che cosa fa

- **Le note restano sopra le altre finestre**, su tutte le aree di lavoro. Puoi
  liberare quelle che non devono starci.
- **Tornano dove le hai lasciate**, anche all'accesso, sul monitor giusto. Se lo
  scolleghi passano a quello principale, finché non torna.
- **<kbd>Super</kbd>+<kbd>Alt</kbd>+<kbd>N</kbd> crea una nota** da qualsiasi
  applicazione. La scorciatoia si può cambiare.
- **La ricerca nella panoramica di GNOME le trova.** Si disattiva nelle impostazioni
  di GNOME, alla voce Ricerca.
- **Le note eliminate vanno in un cestino**, per 30 giorni se non scegli altro.

## Installare

Su Ubuntu 26.04, a 64 bit, Intel o AMD:

```bash
sudo wget -O /usr/share/keyrings/puntina-archive-keyring.asc \
    https://costaindustries-source.github.io/puntina/puntina-archive-keyring.asc
sudo wget -O /etc/apt/sources.list.d/puntina.sources \
    https://costaindustries-source.github.io/puntina/puntina.sources
sudo apt update
sudo apt install puntina
```

Poi esci dalla sessione e rientra, apri Puntina e premi **Attiva** per accendere la sua
estensione di GNOME. Gli aggiornamenti arrivano con quelli del sistema e hanno pieno
effetto dall'accesso successivo.

`sudo apt purge puntina` la rimuove. Le note restano in `~/.local/share/puntina`.

## Sicurezza

- **Niente rete.** Un profilo AppArmor, fatto rispettare dal sistema, impedisce
  all'applicazione di usare la rete, avviare altri programmi e leggere i tuoi
  documenti. L'estensione di GNOME ne è fuori, come tutte le estensioni; non usa mai il
  testo delle note.
- **Pacchetti firmati.** APT rifiuta i pacchetti non firmati con la
  [chiave del progetto](debian/puntina-archive-keyring.asc).
- **Le note le può leggere solo il tuo utente**, ma non sono cifrate.

## Come funziona

Su Wayland un'applicazione non può tenere le proprie finestre sopra le altre, né
scegliere dove appaiono: può farlo solo il gestore delle finestre. Per questo Puntina
ha due parti.

- **L'applicazione** mostra le note e conserva tutti i dati. Senza l'estensione
  funziona lo stesso, e le note si comportano come finestre normali.
- **Una piccola estensione di GNOME Shell** tiene le note fissate sopra le altre
  finestre, le mostra su tutte le aree di lavoro, le rimette al loro posto e ascolta
  la scorciatoia. Non conserva dati.

Le due parti comunicano tramite D-Bus. Le ragioni di questa scelta e le alternative
scartate sono nell'[ADR 0001](docs/adr/0001-architecture.md) (in inglese).

## Tappe

1. Prototipo di fissaggio e ripristino della posizione: **fatto**
2. Logica e archivio SQLite, in Rust: **fatto**
3. Interfaccia GTK 4 e libadwaita: **fatto**
4. Integrazione con GNOME: ricerca, scorciatoia globale, avvio al login, più monitor:
   **fatto**
5. Pacchetto Debian, profilo AppArmor e aggiornamenti tramite APT: **fatto**

## Compilare e avviare

```bash
sudo apt install cargo rustfmt rust-clippy libsqlite3-dev libgtk-4-dev \
    libadwaita-1-dev meson blueprint-compiler gettext
meson setup build -Dprofile=development
meson compile -C build
meson devenv -C build ./puntina
```

Avviata così, senza installarla, Puntina non ha l'estensione, quindi le note sono
finestre normali. Per vedere il resto, esegui i test qui sotto e guarda le schermate.

Le note sono salvate in `~/.local/share/puntina/notes.db`.

## Test

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
tests/e2e/run.sh build
```

L'ultimo comando usa l'applicazione vera e la sua estensione, con tastiera, mouse e
secondo monitor simulati, in GNOME Shell separati e invisibili. Non installa nulla e
non tocca il desktop in uso. Registri e schermate finiscono in `build/e2e/`.

`tests/e2e/confined.sh build` ripete le stesse prove sotto il profilo AppArmor, poi
controlla che un programma con quel profilo non possa uscirne. Chiede la password,
perché solo un amministratore può caricare un profilo.

## Creare i pacchetti

```bash
sudo apt install --no-install-recommends debhelper dh-apparmor apt-utils bubblewrap
packaging/build.sh build/packages
tests/package/run.sh build/packages
```

L'ultimo comando installa, aggiorna e rimuove i pacchetti in una copia usa e getta
del sistema. Per installare quelli creati da te, senza l'archivio:

```bash
sudo apt install ./build/packages/puntina_*.deb
```

Una nuova versione richiede lo stesso numero in `debian/changelog`, `meson.build` e
`Cargo.toml`. `packaging/archive.sh` la firma e la aggiunge a un archivio, e
`packaging/publish.sh` pubblica l'archivio. Per ricevere gli aggiornamenti sul tuo
computer senza pubblicarli, esegui una volta `sudo packaging/use-local-archive.sh`.

| Cartella | Contenuto |
|---|---|
| `crates/puntina-core` | Che cos'è una nota e quali valori sono validi. Nessun accesso a file. |
| `crates/puntina-store` | Archivio SQLite: aggiornamenti con backup, ricerca, cestino. |
| `crates/puntina-app` | L'applicazione e le sue finestre. |
| `extension` | L'estensione di GNOME Shell: puntina, posizione, monitor e scorciatoia. |
| `data`, `po` | Impostazioni, icona, traduzioni e i file che la collegano a GNOME. |
| `debian`, `packaging` | Pacchetti, profilo AppArmor e archivio APT. |
| `tests/e2e` | Prove di tutto il programma dentro GNOME Shell. |
| `tests/package` | Prove di installazione, aggiornamento e rimozione. |

## Contribuire

Segnalazioni e pull request sono benvenute, in italiano o in inglese. Finché il
progetto è così giovane, conviene aprire una segnalazione prima di iniziare un
lavoro grande.

## Licenza

[GPL-3.0-or-later](LICENSE).
