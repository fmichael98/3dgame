//! The city as Bevy draws it.
//!
//! Everything heavy (tangents, packing the vertices) happens in
//! [`prepare`], away from the main thread; [`spawn`] only hands the results
//! to the renderer. Vertices are packed to less than half their size: the whole
//! city must fit beside its pictures in the memory of the card.

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::VisibilityRange;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::NotShadowCaster;
use bevy::mesh::{
    Indices, MeshAttributeCompressionFlags, MeshCompressionArgs, PrimitiveTopology,
    VertexAttributeValues,
};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat, TextureUsages};
use bevy::tasks::ComputeTaskPool;
use game_app::domain::matter::Matter;
use game_app::scenery::{self, Content, Picture, Scenery, Surface, Tree};

/// From how far a tree is a dot and is not drawn, in metres.
const NO_CROWNS: f32 = 1500.0;
/// Pictures repeated more times than this keep whole coordinates.
const MOST_REPEATED: f32 = 48.0;

/// A piece ready for the renderer.
#[derive(Debug)]
pub struct Dressed {
    surface: usize,
    mesh: Mesh,
    /// Flat ground shades nothing.
    casts_shadow: bool,
}

/// A city ready to be shown.
#[derive(Debug)]
pub struct Prepared {
    /// Its geometry.
    pub pieces: Vec<Dressed>,
    /// Where trees stand.
    pub trees: Vec<Tree>,
    /// How many triangles it has, each crown counted once.
    pub triangles: usize,
    crowns: Vec<[Mesh; 2]>,
    surfaces: Vec<Surface>,
    pictures: Vec<Image>,
    leaves: Option<usize>,
    far_from: f32,
    towards_sun: Vec3,
}

/// Which way the sun is, as the map suggests.
#[derive(Resource, Debug, Clone, Copy)]
pub struct TowardsSun(pub Vec3);

/// How large the box around some points is, on its longest side.
fn extent<const N: usize>(points: &[[f32; N]]) -> f32 {
    (0..N)
        .map(|axis| {
            let (low, high) = points
                .iter()
                .fold((f32::MAX, f32::MIN), |(low, high), point| {
                    (low.min(point[axis]), high.max(point[axis]))
                });
            high - low
        })
        .fold(0.0, f32::max)
}

/// A mesh with tangents and packed vertices.
fn dress(from: scenery::Mesh) -> Mesh {
    let mut packing = MeshCompressionArgs::regular();
    // Packed positions make the pieces vanish in Bevy 0.20.1 (seen on this
    // map), and would save four bytes only.
    packing.compress_attributes -= MeshAttributeCompressionFlags::COMPRESS_POSITION;
    if extent(&from.uvs) > MOST_REPEATED {
        packing.compress_attributes -= MeshAttributeCompressionFlags::COMPRESS_UV0;
    }
    // Only the renderer needs the triangles: no copy stays in main memory.
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, from.positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, from.normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, from.uvs)
    .with_inserted_indices(Indices::U32(from.indices));
    if !from.tints.is_empty() {
        let tints: Vec<[f32; 4]> = from
            .tints
            .iter()
            .map(|tint| tint.map(|part| f32::from(part) / 255.0))
            .collect();
        mesh.insert_attribute(
            Mesh::ATTRIBUTE_COLOR,
            VertexAttributeValues::Float32x4(tints),
        );
    }
    if let Err(problem) = mesh.generate_tangents() {
        // Without them the relief is flat: seen, not fatal.
        warn!("a piece without tangents: {problem}");
    }
    match mesh.compressed_mesh(&packing) {
        Ok(mesh) => mesh,
        Err((mesh, problems)) => {
            warn!("a piece is not packed: {problems:?}");
            mesh
        }
    }
}

fn is_flat_ground(piece: &scenery::Piece) -> bool {
    matches!(
        piece.matter,
        Matter::Paving | Matter::Asphalt | Matter::Gravel | Matter::Earth | Matter::Water
    ) && piece.mesh.normals.iter().all(|normal| normal[1] > 0.5)
}

fn image_of(picture: Picture) -> Image {
    let format = match picture.content {
        Content::Colour | Content::CutOut => TextureFormat::Rgba8UnormSrgb,
        Content::Data => TextureFormat::Rgba8Unorm,
    };
    let size = Extent3d {
        width: picture.size,
        height: picture.size,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(picture.pixels);
    image.texture_descriptor.mip_level_count = picture.levels;
    image.texture_descriptor.usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..default()
    });
    image
}

/// Does the heavy work. Slow: call it from a thread of its own.
pub fn prepare(scenery: Scenery) -> Prepared {
    let triangles = scenery.triangles();
    let pool = ComputeTaskPool::get();
    let pieces = pool.scope(|scope| {
        for piece in scenery.pieces {
            scope.spawn(async move {
                Dressed {
                    surface: piece.surface,
                    casts_shadow: !is_flat_ground(&piece),
                    mesh: dress(piece.mesh),
                }
            });
        }
    });
    let crowns = pool.scope(|scope| {
        for crown in scenery.crowns {
            scope.spawn(async move { [dress(crown.near), dress(crown.far)] });
        }
    });
    Prepared {
        pieces,
        crowns,
        triangles,
        trees: scenery.trees,
        surfaces: scenery.surfaces,
        pictures: scenery.pictures.into_iter().map(image_of).collect(),
        leaves: scenery.leaves,
        far_from: scenery.far_from,
        towards_sun: scenery.towards_sun,
    }
}

/// The material of a surface: the package says colour, relief and
/// roughness; what shines and lets light through is ours to say.
fn material_of(surface: &Surface, pictures: &[Handle<Image>]) -> StandardMaterial {
    let picture = |index: Option<usize>| index.and_then(|index| pictures.get(index)).cloned();
    let [red, green, blue, alpha] = surface.base;
    let base = StandardMaterial {
        base_color: Color::linear_rgba(red, green, blue, alpha),
        base_color_texture: picture(surface.colour),
        normal_map_texture: picture(surface.relief),
        metallic_roughness_texture: picture(surface.occlusion_roughness),
        occlusion_texture: picture(surface.occlusion_roughness),
        perceptual_roughness: surface.roughness,
        metallic: 0.0,
        ..default()
    };
    if surface.cut_out {
        // The normals of leaves say how the crown faces, not the card: they
        // must not be turned for who sees its back (`double_sided`).
        return StandardMaterial {
            alpha_mode: AlphaMode::Mask(0.5),
            cull_mode: None,
            double_sided: false,
            diffuse_transmission: 0.25,
            reflectance: 0.2,
            ..base
        };
    }
    match surface.name.as_str() {
        "glass" | "window" => StandardMaterial {
            reflectance: 0.5,
            ..base
        },
        "water" => StandardMaterial {
            reflectance: 0.6,
            ..base
        },
        _ => base,
    }
}

/// Hands a prepared city to the renderer.
pub fn spawn(
    commands: &mut Commands,
    prepared: Prepared,
    meshes: &mut Assets<Mesh>,
    images: &mut Assets<Image>,
    materials: &mut Assets<StandardMaterial>,
) {
    let pictures: Vec<Handle<Image>> = prepared
        .pictures
        .into_iter()
        .map(|image| images.add(image))
        .collect();
    let looks: Vec<Handle<StandardMaterial>> = prepared
        .surfaces
        .iter()
        .map(|surface| materials.add(material_of(surface, &pictures)))
        .collect();
    commands.insert_resource(TowardsSun(prepared.towards_sun));
    for piece in prepared.pieces {
        let Some(look) = looks.get(piece.surface) else {
            continue;
        };
        let mut spawned =
            commands.spawn((Mesh3d(meshes.add(piece.mesh)), MeshMaterial3d(look.clone())));
        if !piece.casts_shadow {
            spawned.insert(NotShadowCaster);
        }
    }
    let Some(leaves) = prepared.leaves.and_then(|index| looks.get(index)) else {
        return;
    };
    let crowns: Vec<[Handle<Mesh>; 2]> = prepared
        .crowns
        .into_iter()
        .map(|pair| pair.map(|mesh| meshes.add(mesh)))
        .collect();
    // At once and not little by little: crowns full of holes fade to ghosts.
    let ranges = [(0.0, prepared.far_from), (prepared.far_from, NO_CROWNS)];
    for tree in &prepared.trees {
        let Some(crown) = crowns.get(tree.crown) else {
            continue;
        };
        for (mesh, (from, to)) in crown.iter().zip(ranges) {
            commands.spawn((
                Mesh3d(mesh.clone()),
                MeshMaterial3d(leaves.clone()),
                Transform {
                    translation: tree.at,
                    rotation: tree.turn,
                    scale: tree.scale,
                },
                VisibilityRange::abrupt(from, to),
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(side: f32, tint: bool) -> scenery::Mesh {
        scenery::Mesh {
            positions: vec![
                [0.0, 0.0, 0.0],
                [0.0, 0.0, side],
                [side, 0.0, side],
                [side, 0.0, 0.0],
            ],
            normals: vec![[0.0, 1.0, 0.0]; 4],
            uvs: vec![[0.0, 0.0], [0.0, side], [side, side], [side, 0.0]],
            tints: if tint {
                vec![[255, 0, 0, 255]; 4]
            } else {
                Vec::new()
            },
            indices: vec![0, 1, 2, 0, 2, 3],
        }
    }

    fn bytes(mesh: &Mesh) -> u64 {
        mesh.get_vertex_size()
    }

    #[test]
    fn vertices_are_packed_as_far_as_nothing_is_lost() {
        let (small, large) = (dress(square(20.0, true)), dress(square(5000.0, false)));
        // Whole positions; packed normal, coordinates, tangent and tint.
        assert_eq!(bytes(&small), 12 + 4 + 4 + 4 + 4);
        // Repeated many times, the coordinates stay whole too.
        assert_eq!(bytes(&large), 12 + 4 + 8 + 4);
        assert!(matches!(small.indices(), Some(Indices::U16(_))));
    }

    #[test]
    fn leaves_have_holes_and_unknown_surfaces_are_just_drawn() {
        let surface = |name: &str, cut_out| Surface {
            name: name.to_owned(),
            base: [1.0; 4],
            roughness: 1.0,
            colour: Some(0),
            relief: Some(9),
            occlusion_roughness: None,
            cut_out,
        };
        let pictures = [Handle::default()];
        let leaves = material_of(&surface("fronds", true), &pictures);
        assert!(leaves.cull_mode.is_none() && !leaves.double_sided);
        let new = material_of(&surface("moonstone", false), &pictures);
        assert!(new.base_color_texture.is_some() && new.normal_map_texture.is_none());
    }

    #[test]
    fn only_flat_ground_shades_nothing() {
        let piece = |matter, mesh| scenery::Piece {
            name: String::new(),
            surface: 0,
            matter,
            mesh,
        };
        assert!(is_flat_ground(&piece(Matter::Paving, square(3.0, false))));
        assert!(!is_flat_ground(&piece(
            Matter::Terracotta,
            square(3.0, false)
        )));
        let mut step = square(3.0, false);
        step.normals[0] = [1.0, 0.0, 0.0];
        assert!(!is_flat_ground(&piece(Matter::Paving, step)));
    }
}
