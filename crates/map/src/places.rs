//! `luoghi.json`: the places with a name, where to begin, the sun.

use game_domain::grid::Area;
use game_domain::math::yaw_of_bearing;
use game_domain::streets::{Street, Streets};
use game_domain::world::{Place, PlaceKind};
use glam::{Vec2, Vec3};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct File {
    confini: Bounds,
    partenza: Point,
    sole: Sun,
    luoghi: Vec<Named>,
    #[serde(default)]
    strade: Vec<Road>,
}

#[derive(Debug, Deserialize)]
struct Road {
    nome: Option<String>,
    #[serde(default)]
    tipo: String,
    #[serde(default)]
    larghezza: f32,
    punti: Vec<f32>,
}

#[derive(Debug, Deserialize)]
struct Bounds {
    ovest: f32,
    sud: f32,
    est: f32,
    nord: f32,
}

#[derive(Debug, Deserialize)]
struct Point {
    x: f32,
    y: f32,
}

#[derive(Debug, Deserialize)]
struct Sun {
    verso_il_sole: [f32; 3],
}

#[derive(Debug, Deserialize)]
struct Named {
    nome: String,
    #[serde(default)]
    tipo: String,
    x: f32,
    y: f32,
    guarda_da: View,
}

#[derive(Debug, Deserialize)]
struct View {
    x: f32,
    y: f32,
    bussola_gradi: f32,
}

/// What the file tells.
#[derive(Debug, Clone)]
pub struct Places {
    /// The rectangle of the city, without the lawn up to the horizon.
    pub bounds: Area,
    /// A good place to begin.
    pub start: Vec2,
    /// Unit direction towards the sun, in the world.
    pub towards_sun: Vec3,
    /// The places with a name.
    pub places: Vec<Place>,
    /// The streets, by their middle line.
    pub streets: Streets,
}

impl Road {
    fn street(self) -> Option<Street> {
        // Where a car goes; what we do not know yet is not for cars.
        let wide = self.larghezza >= 2.6;
        let kind = self.tipo.as_str();
        let drivable = matches!(kind, "principale" | "locale" | "servizio" | "pedonale");
        let (points, _) = self.punti.as_chunks::<2>();
        let line = points.iter().copied().map(Vec2::from).collect();
        Street::new(self.nome, line, drivable && wide)
    }
}

/// Reads the file.
pub fn read(text: &[u8]) -> Result<Places, serde_json::Error> {
    let file: File = serde_json::from_slice(text)?;
    Ok(Places {
        bounds: Area {
            min: Vec2::new(file.confini.ovest, file.confini.sud),
            max: Vec2::new(file.confini.est, file.confini.nord),
        },
        start: Vec2::new(file.partenza.x, file.partenza.y),
        towards_sun: Vec3::from(file.sole.verso_il_sole).normalize_or(Vec3::Y),
        places: file
            .luoghi
            .into_iter()
            .map(|one| Place {
                kind: match one.tipo.as_str() {
                    "piazza" => PlaceKind::Square,
                    "monumento" => PlaceKind::Monument,
                    "chiesa" => PlaceKind::Church,
                    _ => PlaceKind::Other,
                },
                name: one.nome,
                at: Vec2::new(one.x, one.y),
                seen_from: Vec2::new(one.guarda_da.x, one.guarda_da.y),
                yaw: yaw_of_bearing(one.guarda_da.bussola_gradi),
            })
            .collect(),
        streets: Streets::new(file.strade.into_iter().filter_map(Road::street).collect()),
    })
}
