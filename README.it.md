# Puntina

*[Read in English](README.md)*

Note adesive che restano sullo schermo, per GNOME su Wayland.

> **Stato: primo prototipo.** Non c'è ancora nulla da installare. Per ora il
> repository contiene l'architettura e un prototipo usa e getta che ne dimostra la
> parte più rischiosa. Sviluppato e provato su Ubuntu 26.04 con GNOME 50.

![Una nota fissata sopra la finestra attiva, nel prototipo](docs/images/prototype-pinned-note.png)

## Come funziona

Su Wayland un'applicazione non può tenere le proprie finestre sopra le altre, né
scegliere dove appaiono: può farlo solo il gestore delle finestre. Per questo Puntina
ha due parti.

- **L'applicazione** mostra le note e conserva tutti i dati. Senza l'estensione
  funziona lo stesso, e le note si comportano come finestre normali.
- **Una piccola estensione di GNOME Shell** tiene le note fissate sopra le altre
  finestre, le mostra su tutte le aree di lavoro e le rimette al loro posto. Non
  conserva dati.

Le due parti comunicano tramite D-Bus. Le ragioni di questa scelta e le alternative
scartate sono nell'[ADR 0001](docs/adr/0001-architecture.md) (in inglese).

## Tappe

1. Prototipo di fissaggio e ripristino della posizione: **fatto**
2. Logica e archivio SQLite, in Rust
3. Interfaccia GTK 4 e libadwaita
4. Integrazione con GNOME: ricerca, scorciatoia globale, avvio al login, più monitor
5. Pacchetto Debian, profilo AppArmor e aggiornamenti tramite APT

## Provare il prototipo

Su un sistema con GNOME Shell 50, GJS, GTK 4 e libadwaita (tutti presenti in un
normale desktop Ubuntu 26.04):

```bash
git clone https://github.com/costaindustries-source/puntina.git
cd puntina
prototype/tests/run.sh
```

Il comando avvia un GNOME Shell separato e invisibile, esegue i controlli e salva
registri e immagini in `prototype/output/`. Non installa nulla e non tocca il
desktop in uso.

## Contribuire

Segnalazioni e pull request sono benvenute, in italiano o in inglese. Finché il
progetto è così giovane, conviene aprire una segnalazione prima di iniziare un
lavoro grande.

## Licenza

[GPL-3.0-or-later](LICENSE).
