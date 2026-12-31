# Provare il gioco

Serve un PC con una scheda video che regga Vulkan o DirectX 12 (provata: ancora nessuna; il gioco è pensato per una RTX 3070 Ti) e circa 4 GB di memoria libera.

1. Metti la cartella `rimini-mappa` (il pacchetto della mappa) accanto a `3dgame.exe`:

       3dgame/
         3dgame.exe
         assets/
         rimini-mappa/
           citta.glb, camminabile.json, luoghi.json…

2. Avvia `3dgame.exe`. Se si chiude senza dire niente, aprilo da un terminale con `3dgame.exe --windowed --quality medium`.

## Comandi

| Tasto | Che cosa fa |
|---|---|
| W A S D | muoversi |
| Maiusc | correre |
| Spazio | saltare |
| Ctrl (o C) | abbassarsi; in corsa, scivolare |
| Mouse sinistro / destro | sparare / mirare |
| R | ricaricare |
| 1, 2, Q | cambiare arma |
| E | iniziare la prova a tempo, o lasciarla |
| T | tornare al poligono |
| F3 | fotogrammi al secondo e posizione in pianta |
| Esc | pausa; da lì I crediti, Q esce |

## Opzioni

`--quality low|medium|high`, `--windowed`, `--size 1920x1080`, `--vsync`, `--map CARTELLA`, `--place "Piazza Tre Martiri"` (un altro luogo della mappa), `--seed N` (altri bersagli), `--skip-hidden`.

## Che cosa ci serve sapere

- I numeri di **F3** in piazza Cavour e lungo il Corso, con `high` e con `medium`.
- Gli stessi numeri con `--skip-hidden` (la scheda salta ciò che sta dietro le case: i bersagli che si muovono spariscono a tratti, è un difetto noto; ci interessa solo quanto si guadagna).
- Dove ci si incastra o si passa attraverso qualcosa: F3 dà est e nord, bastano quelli.
