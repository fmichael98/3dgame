//! Every word the player reads.

use game_app::domain::range::{Phase, Score};
use game_app::domain::weapon::Gun;
use game_app::ports::Stage;

/// The name of the game, for now.
pub const TITLE: &str = "3DGAME";
/// Under it.
pub const SUBTITLE: &str = "Rimini, centro storico";
/// The first thing said while waiting.
pub const STARTING: &str = "Un momento…";
/// While targets are placed.
pub const LAYING: &str = "Preparo il poligono…";
/// While meshes and pictures are handed to the renderer.
pub const DRESSING: &str = "Vesto la città…";
/// The licence of the map asks for this line.
pub const CREDIT: &str = "Mappa © OpenStreetMap contributors (ODbL) · rilievi: Regione Emilia-Romagna (CC BY 4.0) · catasto: Agenzia delle Entrate (CC BY 4.0) · texture: Poly Haven (CC0)";
/// When the city cannot be shown.
pub const FAILED: &str = "Il gioco non può partire";
/// What to do about it.
pub const FAILED_HINT: &str = "La cartella «rimini-mappa» va messa accanto al programma, oppure: --map CARTELLA.   Esc per uscire.";
/// While the game waits.
pub const PAUSED: &str = "PAUSA";
/// What one can do then.
pub const PAUSED_HINT: &str = "Clic o Esc: riprendi     I: crediti     Q: esci";
/// Title of the page with the sources.
pub const CREDITS: &str = "CREDITI";
/// The keys, shown at the start.
pub const KEYS: &str = "WASD muovi · Maiusc corri · Spazio salta · Ctrl abbassati (in corsa: scivola) · mouse spara e mira · R ricarica · 1 2 cambia arma · E inizia la prova · T torna al poligono · F3 numeri";

/// What is being done while waiting.
pub fn stage(stage: Stage) -> &'static str {
    match stage {
        Stage::Reading => "Leggo la mappa…",
        Stage::Pictures => "Preparo i materiali…",
        Stage::Sorting => "Preparo muri e strade per i colpi…",
    }
}

/// The name of a gun.
pub fn gun(gun: Gun) -> &'static str {
    match gun {
        Gun::Corso => "CORSO",
        Gun::Pigna => "PIGNA",
    }
}

/// The large line at the top: the clock, or what to do.
pub fn headline(phase: Phase) -> String {
    match phase {
        Phase::Practice => "TIRO LIBERO".to_owned(),
        Phase::Countdown(left) => format!("{}", left.seconds().ceil()),
        Phase::Running(left, _) => {
            let seconds = left.seconds().ceil() as u32;
            format!("{}:{:02}", seconds / 60, seconds % 60)
        }
        Phase::Over(score) => format!("{} PUNTI", score.points),
    }
}

/// The line under it.
pub fn subline(phase: Phase) -> String {
    let told = |score: Score| {
        let accuracy = score
            .accuracy()
            .map_or_else(String::new, |part| format!(" · mira {part}%"));
        format!(
            "{} a terra · {} alla testa{accuracy}",
            score.downed, score.heads
        )
    };
    match phase {
        Phase::Practice => "E per la prova a tempo: un minuto".to_owned(),
        Phase::Countdown(_) => "Pronti…".to_owned(),
        Phase::Running(_, score) => format!("{} punti · {}", score.points, told(score)),
        Phase::Over(score) => format!("{} · E per riprovare", told(score)),
    }
}

#[cfg(test)]
mod tests {
    use game_app::domain::units::Ticks;

    use super::*;

    #[test]
    fn the_clock_and_the_result_are_written() {
        let score = Score {
            points: 250,
            downed: 2,
            heads: 1,
            shots: 5,
            hits: 4,
        };
        assert_eq!(headline(Phase::Running(Ticks(3600), score)), "1:00");
        assert_eq!(headline(Phase::Running(Ticks(61), score)), "0:02");
        assert_eq!(headline(Phase::Countdown(Ticks(1))), "1");
        assert_eq!(headline(Phase::Over(score)), "250 PUNTI");
        assert_eq!(
            subline(Phase::Over(score)),
            "2 a terra · 1 alla testa · mira 80% · E per riprovare"
        );
        assert!(!subline(Phase::Running(Ticks(9), Score::default())).contains("mira"));
    }
}
