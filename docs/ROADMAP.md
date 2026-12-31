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
- [ ] Aggrapparsi: superare muretti fino a 1,2 m tenendo premuto Spazio (`body`)
- [ ] Impostazioni: sensibilità del mouse, campo visivo, volume, qualità; salvate in un file dell'utente (una porta in `game-app`)
- [ ] Modelli veri per armi e mani, al posto dei solidi di `models.rs` (decidere la fonte con l'autore: licenza CC0, o fatti apposta; Higgsfield rifiuta le immagini di armi)
- [ ] Suoni veri: basta mettere `assets/suoni/<nome>.wav` (nomi in `sound.rs`), quelli che mancano restano calcolati

## 3. Prestazioni e luce

- [ ] Non disegnare ciò che sta dietro le case: riprovare `OcclusionCulling` a ogni versione di Bevy (oggi fa sparire ciò che si muove), o tenerlo per la sola città con due telecamere
- [ ] «Cuocere» il pacchetto: immagini BC7 (un quarto della memoria), mesh con 2-3 livelli di dettaglio, un file nostro che si carica in un secondo
- [ ] Dettagli piccoli (persiane, ringhiere, cornici) disegnati solo da vicino
- [ ] Luce indiretta: sonde per zona, calcolate una volta
- [ ] DLSS (funzione `dlss` di Bevy) sulle RTX; altrimenti TAA o FSR
- [ ] Riflessi di vetri e acqua

## 4. Giocare contro qualcuno

- [ ] `enum Mode` in `Session`: poligono e tutti contro tutti
- [ ] Corpi colpibili di altri giocatori, vita, morte, rientro lontano dai nemici
- [ ] Strada da percorrere per chi non è umano (griglia da `liberi` + pavimenti)
- [ ] Nemici guidati dal computer: vedono, si riparano, sparano con un errore umano
- [ ] Personaggio 3D animato

## 5. In rete

- [ ] Server che comanda, 60 passi, stesso `game-domain`; ADR sul trasporto
- [ ] Previsione dal lato di chi gioca, riavvolgimento per i colpi
- [ ] Partite a squadre, fino a 12

## 6. Le altre modalità

- [ ] Zombie a ondate, da soli o insieme
- [ ] Gare d'auto per le strade (l'asfalto vero sta 12 cm sotto i dati; `strade` in `luoghi.json` dà la linea di mezzo)
- [ ] Guardie e ladri
