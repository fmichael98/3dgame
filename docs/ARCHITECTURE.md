# Architettura

Esagono a crate. Le dipendenze puntano verso l'interno; `cargo xtask arch` lo
controlla a ogni CI con la tabella in `xtask/src/main.rs`.

```
              ┌──────────── src/main.rs (radice: sceglie i pezzi) ───────────┐
              │                                                              │
   game-map ──┤  legge il pacchetto            disegna, suona, ascolta  ├── game-client
 (adattatore) │                                                              │  (Bevy)
              └────────►  game-app  ◄────────────────────────────────────────┘
                     partita, porte, scenario
                              │
                              ▼
                         game-domain
                 regole pure e deterministiche
```

| Crate | Che cosa fa | Che cosa NON sa |
|---|---|---|
| `game-domain` | movimento, colpi, armi, bersagli, poligono, materie | file, motore, rete, orologio |
| `game-app` | `Session` (la partita), `ports::CitySource` (da dove viene la città), `scenery` (ciò che si disegna, in numeri) | glTF, Bevy |
| `game-map` | legge il pacchetto della mappa e dà `World` + `Scenery` | Bevy |
| `game-client` | finestra, luce, arma in mano, effetti, suoni, scritte | il formato della mappa |
| `game` (radice) | riga di comando, mette insieme `game-map` e `game-client` | tutto il resto |

`game-client` e `game-map` non si conoscono. Per questo un giorno un altro
motore (Unreal, per esempio) può stare al posto di `game-client` senza toccare
le regole: vedi `docs/adr/0001-bevy.md`.

## La città, due volte

La stessa città arriva in due forme, e non si mescolano:

- **`World`** (dominio), per le regole. `walkable`: dove si sta e che cosa
  ferma un corpo, da `camminabile.json`. `solid`: i triangoli che fermano un
  colpo, ordinati in alberi di scatole, una per zona. `places`: i luoghi.
- **`Scenery`** (app), per gli occhi: mesh, superfici, immagini, alberi.

Per camminare **non** si leggono i triangoli, tranne in due casi: sull'asfalto
(disegnato 12 cm sotto i dati) e per non attraversare un soffitto saltando.

## Il tempo

60 passi al secondo (`units::TICK_RATE`), sempre. `Session::step(&Input)` fa un
passo e lascia gli `Event` accaduti. Il client:

1. legge tasti e mouse in `Asked` (un clic più breve di un passo non si perde);
2. in `FixedUpdate` chiama `step` (solo `flow.rs` cambia la `Session`);
3. disegna fra gli ultimi due passi (`Seen`), e trasforma gli eventi in suoni,
   segni, scritte.

Stessa città + stesso seme + stessi `Input` = stessa partita, bit per bit: è
ciò che servirà al server. C'è un test che lo controlla.

## Stati che non si possono scrivere

| Tipo | Che cosa impedisce |
|---|---|
| `Axis` | un comando fuori da −1…1, o non numero |
| `Ray` | una direzione non unitaria |
| `Block`, `Terrain`, `FreePlaces` | triangoli senza vertici, reticoli incompleti |
| `weapon::Doing` | ricaricare e sparare insieme |
| `range::Phase` | un punteggio senza una prova, un conto alla rovescia dopo la fine |
| `target::Pose` | colpire un bersaglio a terra |
| `body::Gait` | correre abbassati |

## Aggiungere una modalità

Una modalità è un modulo del dominio come `range`: ha il suo stato, un
`step`, i suoi eventi. `Session` la fa avanzare e le passa i colpi. Quando ce
ne saranno due, `Session` avrà un `enum Mode` con i dati di ognuna (ROADMAP).
