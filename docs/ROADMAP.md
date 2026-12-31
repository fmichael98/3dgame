# Che cosa viene dopo

Un compito alla volta, nell'ordine scritto. Un compito = un ramo = una pull
request piccola. Finito, si spunta qui nella stessa pull request.

## 1. Le fondamenta

- [x] Progetto, regole, CI
- [x] Leggere il pacchetto della mappa (formato 1)
- [x] Camminare, correre, saltare, abbassarsi, scivolare
- [x] Colpi sui triangoli, con la materia

## 2. Il poligono (modalità di prova)

- [x] La mappa in Bevy, un'arma in mano, bersagli, segni per materia, suoni, prova a tempo
- [ ] **Misurare sul PC dell'autore** (F3, piazza e Corso, `medium` e `high`) e scrivere i numeri in `docs/PRESTAZIONI.md`
- [x] Scavalcare: in salto Ctrl tira su le gambe; con il balzo si passano due metri e mezzo (`body`)
- [x] Volo libero (V), cannocchiale (C e rotella)
- [x] Menu e impostazioni: mouse, campo visivo, volume, grafica; salvate in un file dell'utente (`ports::Drawer`)
- [x] La notte, con le luci della mappa; il giorno si sceglie dal menu
- [x] Modelli dettagliati per armi e mani, fatti da noi con Blender (`scripts/armi.py`); quelli di `models.rs` restano in mano agli altri
- [ ] La mano sinistra che cambia davvero il caricatore, l'otturatore che si muove sparando: due pezzi in più in `scripts/armi.py`
- [x] Passi e colpi veri (Kenney, CC0)
- [ ] Spari veri: basta mettere `assets/suoni/sparo_corso.wav` e gli altri nomi di `sound.rs`, quelli che mancano restano calcolati
- [ ] Una mitraglietta e un fucile a pompa: `Gun::ALL`, `models.rs`, la forma in `scripts/armi.py`, la posa in `scripts/personaggio.py`

## 3. Prestazioni e luce

- [ ] Non disegnare ciò che sta dietro le case: riprovare `OcclusionCulling` a ogni versione di Bevy (oggi fa sparire ciò che si muove), o tenerlo per la sola città con due telecamere
- [ ] «Cuocere» il pacchetto: immagini BC7 (un quarto della memoria), mesh con 2-3 livelli di dettaglio, un file nostro che si carica in un secondo
- [x] Dettagli piccoli (persiane, ringhiere) disegnati solo da vicino
- [ ] Ombre dei lampioni più vicini (oggi la luce passa attraverso i muri)
- [ ] Luce indiretta: sonde per zona, calcolate una volta
- [ ] DLSS (funzione `dlss` di Bevy) sulle RTX; altrimenti TAA o FSR
- [ ] Riflessi di vetri e acqua
- [ ] Texture che non si ripetono: lo shader descritto in `docs/PACCHETTO.md` della mappa («Non far vedere che si ripete»)

## 4. Giocare contro qualcuno

- [x] `Mode` in `Session`: poligono e scontro (`skirmish`)
- [x] Corpi colpibili, vita, rientro lontano dai nemici (`fighter`)
- [x] Percorsi a piedi per chi non è umano (`nav`)
- [x] Avversari guidati dal computer (`mind`): vedono, sentono, si riparano, sbagliano come una mano che trema
- [x] Personaggio 3D animato (`people`)
- [x] Tutti contro tutti e a squadre, tre difficoltà, menu, tabellone
- [x] Tutta la città come campo (`skirmish::Field::City`): i percorsi di tutta la mappa si camminano una volta al caricamento
- [x] Balzo tenendo Spazio
- [x] Minimappa disegnata dai triangoli della città (`chart`), grande con M
- [x] Interfaccia ridisegnata: menu, punti, vita, colpi, cronaca
- [ ] In città una ricerca di percorso lunga costa fino a 5–10 ms: cercarla a pezzi, su più passi
- [x] Avversari meno infallibili, dopo la prima prova: `Level::skill` e `Level::damage` in `mind.rs`; un test dice quanto dura chi sta fermo
- [ ] Granate; una seconda vita per l'arma (accessori)
- [ ] Obiettivi: tenere una piazza, portare qualcosa

## 5. In rete

- [ ] Server che comanda, 60 passi, stesso `game-domain`; ADR sul trasporto
- [ ] Previsione dal lato di chi gioca, riavvolgimento per i colpi
- [ ] Partite a squadre, fino a 12

## 6. Le altre modalità

- [ ] Zombie a ondate, da soli o insieme
- [x] Guida libera (`car`, `drive`, `streets`): un'auto, tutta la città, tastiera e controller Xbox, quattro visuali
- [ ] Tarare la guida con le prove dell'autore: i numeri sono le costanti in cima a `car.rs`
- [ ] Volante che gira, specchietti che riflettono, marce a mano
- [ ] Gare d'auto per le strade: percorso, giri, avversari (`Drive::along_the_street` segue già una strada)
- [ ] Il controller anche nello sparatutto
- [ ] Guardie e ladri
