# 0002 — Il pacchetto lo legge un lettore nostro, non quello di Bevy

**31/12/2026.**

Bevy sa aprire `citta.glb` da solo. Lo leggiamo invece noi (`game-map`, crate
`gltf`), perché:

- **i colpi** hanno bisogno dei triangoli con la loro materia, nel dominio, e
  il lettore di Bevy li darebbe solo dentro Bevy;
- **le copie piccole delle immagini** (mip) il lettore di Bevy non le fa per
  JPEG e PNG: da lontano la città sfarfalla. Le facciamo noi, mescolando i
  colori come luce e tenendo piene le fronde;
- **la memoria**: i vertici vengono impacchettati da 64 a 28 byte (normali e
  tangenti ottaedriche, UV e tinte compatte): circa 235 MB invece di 540. Le
  posizioni restano intere: quelle compresse di Bevy 0.20.1 fanno sparire le
  mesh di questa mappa. Le texture ripetute più di 48 volte tengono UV intere.

Il contratto resta quello del pacchetto: glTF senza estensioni. Se un giorno
il caricamento sarà troppo lungo, si aggiunge un passo che «cuoce» il
pacchetto in un formato nostro (ROADMAP 3), sempre dietro `CitySource`.
