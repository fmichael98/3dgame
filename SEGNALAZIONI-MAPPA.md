# Segnalazioni per chi costruisce la mappa

Le scrive il gioco; le passa l'autore. Coordinate in pianta: est, nord, in
metri dall'origine della mappa. Qui non si corregge niente.

## `Rimini3D`, commit `d767280` (31/12/2026)

Prima mappa presa dalla repo nuova: formato e nomi sono gli stessi, il gioco
non ha dovuto cambiare niente. Provata anche in auto: 69 partenze, 38 km di
strade seguite da `strade` in `luoghi.json`.

1. **«Parco 25 Aprile» non ha strade per auto entro 160 metri**: se è giusto
   così, niente da fare.
2. **Una strada per auto passa sulla loggia di Palazzo dell'Arengo**: senza
   nome, da est -145,1 nord 3,8 a est -149,1 nord 9,2. Lì il pavimento è a
   5,95 m, in cima ai gradini, e sopra c'è il soffitto: un'auto non ci arriva.
   In `luoghi.json` dovrebbe essere solo per chi va a piedi. Il gioco evita di
   partire da lì.

## Commit `cce5c1d` (31/12/2026)

Niente di nuovo da segnalare. Prove fatte: 480.000 passi a caso per la città,
correndo, saltando e scavalcando, e chi cammina ha sempre qualcosa di disegnato
sotto i piedi; sei piazze e l'intera città giocabili. Dal parapetto di un ponte
ora si salta nel fiume: il gioco lo sa, non è un difetto. Restano le due del
commit `014eade`.

## Commit `a98f32a` (31/12/2026)

Niente di nuovo da segnalare. La patina (`stains`) si legge e si disegna come
dice il documento: velo trasparente, senza ombra, e non ferma i colpi. Le luci
sono 2.825. Restano le due del commit `014eade`.

## Commit `a8d3454` (31/12/2026)

Le due qui sotto valgono ancora: il documento dice sempre `righe`. Le luci
(`luci.json`, 1.894) si leggono bene e il gioco le usa tutte.

## Commit `014eade` (30/12/2026)

1. **Contratto e file non coincidono: `camminabile.json`, `liberi`.**
   `docs/PACCHETTO.md` dice che le righe di caratteri stanno in `righe`; nel
   file `righe` è un numero (916) e le stringhe stanno in `celle`. Il gioco
   legge `celle`. Da correggere il documento (se si corregge il file, cambia il
   formato).
2. **Il prato fino all'orizzonte sta dentro le zone.** Otto mesh di un
   triangolo solo (`o32s02_grass_earth`, `o19n14_…`, `o15s19_…`, `o15n18_…`,
   `e02s31_…`, `e02n30_…`, `e18s15_…`, `e31n01_…`) arrivano a ±7.013 est e
   ±6.916 nord, in zone lontane chilometri. Un motore che carica o scarta per
   zona, o che calcola l'ingombro della città, si confonde. Proposta: un nodo a
   parte, `orizzonte`. Inoltre a nord-est al posto del mare c'è prato.
