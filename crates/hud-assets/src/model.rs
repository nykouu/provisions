//! Reads the game's 3D models and draws them standing still, for screens that
//! use one as a backdrop.

use crate::Picture;

/// A model, as it stands when nothing moves it.
#[derive(Clone, Debug)]
pub struct Model {
    /// For each look, the materials to try for it, best first.
    materials: Vec<Vec<String>>,
    /// For each skin, which look each material number stands for.
    skins: Vec<Vec<usize>>,
    /// The groups of parts that can be swapped, such as a badge's stars.
    groups: Vec<Group>,
    meshes: Vec<Mesh>,
}

/// Parts of a model that take turns: only one of them is drawn.
#[derive(Clone, Debug)]
struct Group {
    name: String,
    /// What the choice for this group counts for in a body number.
    base: usize,
    /// How many there are to choose from.
    choices: usize,
}

#[derive(Clone, Debug)]
struct Mesh {
    material: usize,
    /// Which group, and which choice in it, this is part of.
    group: usize,
    choice: usize,
    triangles: Vec<[Vertex; 3]>,
}

#[derive(Clone, Copy, Debug, Default)]
struct Vertex {
    at: [f32; 3],
    texture: [f32; 2],
}

/// What a part of a model is covered in.
#[derive(Clone, Debug)]
pub struct Cover {
    /// The picture, which repeats.
    pub picture: Picture,
    /// Whether what's behind shows through its clear parts.
    pub clear: bool,
    /// How bright it is, where 1 is as bright as the picture.
    pub light: f32,
}

/// Where a model stands, and how it's looked at.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    /// How far away, how far to the left and how high.
    pub origin: [f32; 3],
    /// Tilt, turn and roll in degrees.
    pub angles: [f32; 3],
    /// How wide the view is in degrees on a 4:3 screen.
    pub view: f32,
    /// Which set of materials to use.
    pub skin: usize,
    /// Which of each group's parts to draw, as one number: see
    /// [`Model::body`]. 0 draws the first of each.
    pub body: usize,
}

/// More than any model in the game has.
const MOST: usize = 1 << 20;

/// A file, with every read checked.
#[derive(Clone, Copy)]
struct Bytes<'a>(&'a [u8]);

impl Bytes<'_> {
    fn word(self, at: usize) -> Option<i32> {
        let bytes = self.0.get(at..at.checked_add(4)?)?;
        Some(i32::from_le_bytes(bytes.try_into().ok()?))
    }

    /// A count or a place, which can't be negative.
    fn number(self, at: usize) -> Option<usize> {
        usize::try_from(self.word(at)?)
            .ok()
            .filter(|&n| n <= 1 << 28)
    }

    fn short(self, at: usize) -> Option<usize> {
        let bytes = self.0.get(at..at.checked_add(2)?)?;
        Some(usize::from(u16::from_le_bytes(bytes.try_into().ok()?)))
    }

    fn decimal(self, at: usize) -> Option<f32> {
        let bytes = self.0.get(at..at.checked_add(4)?)?;
        Some(f32::from_le_bytes(bytes.try_into().ok()?))
    }

    fn text(self, at: usize) -> Option<String> {
        let rest = self.0.get(at..)?;
        let end = rest.iter().position(|&b| b == 0)?;
        Some(String::from_utf8_lossy(&rest[..end]).into_owned())
    }

    /// A list, from two numbers that say how long it is and where it starts,
    /// counting from `base`.
    fn list(self, count: usize, place: usize, base: usize, size: usize) -> Option<Vec<usize>> {
        let (count, start) = (self.number(count)?, base + self.number(place)?);
        if count > MOST {
            return None;
        }
        Some((0..count).map(|i| start + i * size).collect())
    }
}

impl Model {
    /// Reads the three files that make up a model: `.mdl`, `.vvd` and
    /// `.dx90.vtx`. `None` if they're damaged or from another game.
    pub fn read(mdl: &[u8], vvd: &[u8], vtx: &[u8]) -> Option<Self> {
        let (mdl, vtx) = (Bytes(mdl), Bytes(vtx));
        if !mdl.0.starts_with(b"IDST") || !(44..=48).contains(&mdl.word(4)?) || vtx.word(0)? != 7 {
            return None;
        }
        let vertices = vertices(Bytes(vvd), &bones(mdl)?)?;

        let folders: Vec<String> = mdl
            .list(212, 216, 0, 4)?
            .into_iter()
            .map(|at| mdl.text(mdl.number(at)?))
            .collect::<Option<_>>()?;
        let materials = mdl
            .list(204, 208, 0, 64)?
            .into_iter()
            .map(|at| {
                let name = mdl.text(at + mdl.number(at)?)?;
                Some(folders.iter().map(|f| format!("{f}{name}")).collect())
            })
            .collect::<Option<_>>()?;
        let (width, start) = (mdl.number(220)?, mdl.number(228)?);
        if width > MOST || mdl.number(224)? > MOST {
            return None;
        }
        let skins = (0..mdl.number(224)?)
            .map(|skin| {
                (0..width)
                    .map(|i| mdl.short(start + (skin * width + i) * 2))
                    .collect()
            })
            .collect::<Option<_>>()?;

        let mut meshes = Vec::new();
        let mut groups = Vec::new();
        let parts = mdl.list(232, 236, 0, 16)?;
        for (group, (part, drawn_part)) in
            parts.into_iter().zip(vtx.list(28, 32, 0, 8)?).enumerate()
        {
            // Each group has some parts to pick from. The first version of
            // each is the most detailed.
            let choices = mdl.list(part + 4, part + 12, part, 148)?;
            groups.push(Group {
                name: mdl.text(part + mdl.number(part)?).unwrap_or_default(),
                base: mdl.number(part + 8)?.max(1),
                choices: choices.len().max(1),
            });
            let drawn = vtx.list(drawn_part, drawn_part + 4, drawn_part, 8)?;
            for (choice, (model, drawn)) in choices.into_iter().zip(drawn).enumerate() {
                let Some(&drawn) = vtx.list(drawn, drawn + 4, drawn, 12)?.first() else {
                    continue;
                };
                let base = mdl.number(model + 84)? / 48;
                let drawn = vtx.list(drawn, drawn + 4, drawn, 9)?;
                for (mesh, drawn) in mdl
                    .list(model + 72, model + 76, model, 116)?
                    .into_iter()
                    .zip(drawn)
                {
                    let offset = base + mdl.number(mesh + 12)?;
                    let mut triangles = Vec::new();
                    for group in vtx.list(drawn, drawn + 4, drawn, 25)? {
                        let corners = vtx.list(group, group + 4, group, 9)?;
                        let order = vtx.list(group + 8, group + 12, group, 2)?;
                        let corner = |i: usize| -> Option<Vertex> {
                            let corner = *corners.get(vtx.short(*order.get(i)?)?)?;
                            vertices.get(offset + vtx.short(corner + 4)?).copied()
                        };
                        for strip in vtx.list(group + 16, group + 20, group, 27)? {
                            let (count, from) = (vtx.number(strip)?, vtx.number(strip + 4)?);
                            let alternates = vtx.0.get(strip + 18)? & 2 != 0;
                            let (steps, size) = if alternates {
                                (count.saturating_sub(2), 1)
                            } else {
                                (count / 3, 3)
                            };
                            if steps > MOST {
                                return None;
                            }
                            for i in 0..steps {
                                let at = from + i * size;
                                triangles.push([corner(at)?, corner(at + 1)?, corner(at + 2)?]);
                            }
                        }
                    }
                    meshes.push(Mesh {
                        material: mdl.number(mesh)?,
                        group,
                        choice,
                        triangles,
                    });
                }
            }
        }
        Some(Self {
            materials,
            skins,
            groups,
            meshes,
        })
    }

    /// The body number that picks these parts from the groups named, as the
    /// game works it out. Groups not named keep their first part.
    pub fn body(&self, picks: &[(&str, usize)]) -> usize {
        picks
            .iter()
            .filter_map(|(name, choice)| {
                let group = self
                    .groups
                    .iter()
                    .find(|g| g.name.eq_ignore_ascii_case(name))?;
                Some(group.base * (choice % group.choices))
            })
            .sum()
    }

    /// For each material, the names to try for it, best first.
    pub fn materials(&self) -> &[Vec<String>] {
        &self.materials
    }

    /// Draws the model on nothing. `covers` goes with [`Self::materials`], and
    /// parts without one are left out.
    pub fn draw(
        &self,
        covers: &[Option<Cover>],
        pose: &Pose,
        width: usize,
        height: usize,
    ) -> Picture {
        // Twice as big, then shrunk, for smooth edges.
        let (wide, tall) = (width * 2, height * 2);
        let mut canvas = Canvas {
            width: wide,
            height: tall,
            pixels: vec![[0.0; 4]; wide * tall],
            near: vec![0.0; wide * tall],
        };
        // The game keeps the height of the view when the shape changes.
        let up = (pose.view.clamp(1.0, 170.0).to_radians() / 2.0).tan() * 0.75;
        let across = up * width as f32 / height as f32;
        let turn = turn(pose.angles);
        let skin = self.skins.get(pose.skin).or(self.skins.first());
        // See-through parts go last, over what's behind them.
        for clear in [false, true] {
            for mesh in &self.meshes {
                let picked = self
                    .groups
                    .get(mesh.group)
                    .map_or(0, |g| (pose.body / g.base) % g.choices);
                if mesh.choice != picked {
                    continue;
                }
                let look = skin
                    .and_then(|skin| skin.get(mesh.material).copied())
                    .unwrap_or(mesh.material);
                let Some(cover) = covers.get(look).and_then(Option::as_ref) else {
                    continue;
                };
                if cover.clear != clear {
                    continue;
                }
                for triangle in &mesh.triangles {
                    let seen = triangle.map(|v| {
                        let at: [f32; 3] = std::array::from_fn(|i| {
                            (0..3).map(|j| turn[i][j] * v.at[j]).sum::<f32>() + pose.origin[i]
                        });
                        (at, v.texture)
                    });
                    canvas.triangle(seen, cover, across, up);
                }
            }
        }
        canvas.shrink()
    }
}

/// Three rows of a matrix, each with a shift at the end.
type Matrix = [[f32; 4]; 3];

fn apply(m: &Matrix, at: [f32; 3]) -> [f32; 3] {
    m.map(|row| row[0] * at[0] + row[1] * at[1] + row[2] * at[2] + row[3])
}

/// Does `inner` first, then `outer`.
fn both(outer: &Matrix, inner: &Matrix) -> Matrix {
    std::array::from_fn(|i| {
        std::array::from_fn(|j| {
            let sum: f32 = (0..3).map(|k| outer[i][k] * inner[k][j]).sum();
            sum + if j == 3 { outer[i][3] } else { 0.0 }
        })
    })
}

fn matrix([x, y, z, w]: [f32; 4], at: [f32; 3]) -> Matrix {
    [
        [
            1.0 - 2.0 * (y * y + z * z),
            2.0 * (x * y - w * z),
            2.0 * (x * z + w * y),
            at[0],
        ],
        [
            2.0 * (x * y + w * z),
            1.0 - 2.0 * (x * x + z * z),
            2.0 * (y * z - w * x),
            at[1],
        ],
        [
            2.0 * (x * z - w * y),
            2.0 * (y * z + w * x),
            1.0 - 2.0 * (x * x + y * y),
            at[2],
        ],
    ]
}

/// Where each bone takes the vertices that hang on it, at the start of the
/// first animation.
fn bones(mdl: Bytes) -> Option<Vec<Matrix>> {
    let bones = mdl.list(156, 160, 0, 216)?;
    // What the animation says: only the bones that it holds still are read,
    // and the rest stay as they were modelled.
    let mut places = vec![None; bones.len()];
    let mut turns = vec![None; bones.len()];
    let first = mdl.list(180, 184, 0, 100)?.first().copied();
    if let Some(first) = first.filter(|&at| mdl.word(at + 52) == Some(0)) {
        let mut at = first + mdl.number(first + 56)?;
        for _ in 0..bones.len() {
            let (Some(&bone), Some(&flags)) = (mdl.0.get(at), mdl.0.get(at + 1)) else {
                break;
            };
            let Some(bone) = Some(usize::from(bone)).filter(|&b| b < bones.len()) else {
                break;
            };
            let mut data = at + 4;
            if flags & 0x02 != 0 {
                turns[bone] = Some(turn_of_48_bits(mdl, data)?);
                data += 6;
            } else if flags & 0x20 != 0 {
                turns[bone] = Some(turn_of_64_bits(mdl, data)?);
                data += 8;
            }
            if flags & 0x01 != 0 {
                let half = |i: usize| Some(small_decimal(mdl.short(data + i * 2)? as u16));
                places[bone] = Some([half(0)?, half(1)?, half(2)?]);
            }
            match mdl.short(at + 2)? {
                0 => break,
                next => at += next,
            }
        }
    }
    let mut stand: Vec<Matrix> = Vec::with_capacity(bones.len());
    let mut result = Vec::with_capacity(bones.len());
    for (i, at) in bones.into_iter().enumerate() {
        let three = |at| Some([mdl.decimal(at)?, mdl.decimal(at + 4)?, mdl.decimal(at + 8)?]);
        let [x, y, z] = three(at + 44)?;
        let place = places[i].or(three(at + 32))?;
        let own = matrix(turns[i].unwrap_or([x, y, z, mdl.decimal(at + 56)?]), place);
        let outer = usize::try_from(mdl.word(at + 4)?).ok();
        let full = outer
            .and_then(|outer| stand.get(outer))
            .map_or(own, |outer| both(outer, &own));
        stand.push(full);
        let mut back = [[0.0; 4]; 3];
        for (j, number) in back.as_flattened_mut().iter_mut().enumerate() {
            *number = mdl.decimal(at + 96 + j * 4)?;
        }
        result.push(both(&full, &back));
    }
    Some(result)
}

fn turn_of_48_bits(mdl: Bytes, at: usize) -> Option<[f32; 4]> {
    let x = (mdl.short(at)? as f32 - 32768.0) / 32768.0;
    let y = (mdl.short(at + 2)? as f32 - 32768.0) / 32768.0;
    let last = mdl.short(at + 4)?;
    let z = ((last & 0x7FFF) as f32 - 16384.0) / 16384.0;
    Some([x, y, z, rest(x, y, z, last >> 15 == 1)])
}

fn turn_of_64_bits(mdl: Bytes, at: usize) -> Option<[f32; 4]> {
    let bits = u64::from_le_bytes(mdl.0.get(at..at.checked_add(8)?)?.try_into().ok()?);
    let part = |from: u32| ((bits >> from & 0x1F_FFFF) as f32 - 1_048_576.0) / 1_048_576.5;
    let (x, y, z) = (part(0), part(21), part(42));
    Some([x, y, z, rest(x, y, z, bits >> 63 == 1)])
}

/// The last of four numbers whose squares add up to one.
fn rest(x: f32, y: f32, z: f32, negative: bool) -> f32 {
    let w = (1.0 - x * x - y * y - z * z).max(0.0).sqrt();
    if negative {
        -w
    } else {
        w
    }
}

/// A decimal number stored in two bytes.
fn small_decimal(bits: u16) -> f32 {
    let size = f32::from(bits & 0x3FF);
    let power = i32::from(bits >> 10 & 31);
    let value = match power {
        0 => size * 2f32.powi(-24),
        _ => (1024.0 + size) * 2f32.powi(power - 25),
    };
    if bits >> 15 == 1 {
        -value
    } else {
        value
    }
}

fn vertices(vvd: Bytes, bones: &[Matrix]) -> Option<Vec<Vertex>> {
    if !vvd.0.starts_with(b"IDSV") || vvd.word(4)? != 4 {
        return None;
    }
    let data = vvd.number(56)?;
    let read = |i: usize| -> Option<Vertex> {
        let at = data + i * 48;
        let place = [
            vvd.decimal(at + 16)?,
            vvd.decimal(at + 20)?,
            vvd.decimal(at + 24)?,
        ];
        // Up to three bones share each one.
        let mut moved = [0.0; 3];
        for i in 0..usize::from(*vvd.0.get(at + 15)?).min(3) {
            let weight = vvd.decimal(at + i * 4)?;
            let bone = bones.get(usize::from(*vvd.0.get(at + 12 + i)?))?;
            for (moved, part) in moved.iter_mut().zip(apply(bone, place)) {
                *moved += part * weight;
            }
        }
        Some(Vertex {
            at: moved,
            texture: [vvd.decimal(at + 40)?, vvd.decimal(at + 44)?],
        })
    };
    let count = vvd.number(16)?;
    let fixes = vvd.list(48, 52, 0, 12)?;
    if count > MOST {
        return None;
    }
    if fixes.is_empty() {
        return (0..count).map(read).collect();
    }
    // Less detailed versions share some, so they're stored in another order.
    let mut all = Vec::new();
    for fix in fixes {
        let (from, count) = (vvd.number(fix + 4)?, vvd.number(fix + 8)?);
        if all.len() + count > MOST {
            return None;
        }
        for i in from..from + count {
            all.push(read(i)?);
        }
    }
    Some(all)
}

/// What a tilt, turn and roll do to a point.
fn turn([tilt, turn, roll]: [f32; 3]) -> [[f32; 3]; 3] {
    let (sp, cp) = tilt.to_radians().sin_cos();
    let (sy, cy) = turn.to_radians().sin_cos();
    let (sr, cr) = roll.to_radians().sin_cos();
    [
        [cp * cy, sr * sp * cy - cr * sy, cr * sp * cy + sr * sy],
        [cp * sy, sr * sp * sy + cr * cy, cr * sp * sy - sr * cy],
        [-sp, sr * cp, cr * cp],
    ]
}

/// A place in space, and one on the picture that covers it.
type Corner = ([f32; 3], [f32; 2]);

struct Canvas {
    width: usize,
    height: usize,
    /// Already multiplied by their opacity.
    pixels: Vec<[f32; 4]>,
    /// One over how far away each pixel is.
    near: Vec<f32>,
}

impl Canvas {
    fn triangle(&mut self, corners: [Corner; 3], cover: &Cover, across: f32, up: f32) {
        /// Nothing closer than this shows.
        const NEAR: f32 = 1.0;
        // Cut off what's behind the viewer.
        let mut shape: Vec<Corner> = Vec::with_capacity(4);
        for i in 0..3 {
            let (a, b) = (corners[i], corners[(i + 1) % 3]);
            if a.0[0] >= NEAR {
                shape.push(a);
            }
            if (a.0[0] >= NEAR) != (b.0[0] >= NEAR) {
                let t = (NEAR - a.0[0]) / (b.0[0] - a.0[0]);
                shape.push((
                    std::array::from_fn(|i| a.0[i] + (b.0[i] - a.0[i]) * t),
                    std::array::from_fn(|i| a.1[i] + (b.1[i] - a.1[i]) * t),
                ));
            }
        }
        // On the picture: across, down, one over the distance, and the place
        // on the cover over the distance.
        let (width, height) = (self.width as f32, self.height as f32);
        let flat: Vec<[f32; 5]> = shape
            .iter()
            .map(|&([far, left, high], [u, v])| {
                let near = 1.0 / far;
                [
                    (1.0 - left * near / across) * width / 2.0,
                    (1.0 - high * near / up) * height / 2.0,
                    near,
                    u * near,
                    v * near,
                ]
            })
            .collect();
        for i in 2..flat.len() {
            self.flat_triangle([flat[0], flat[i - 1], flat[i]], cover);
        }
    }

    fn flat_triangle(&mut self, [a, b, c]: [[f32; 5]; 3], cover: &Cover) {
        let side = |p: [f32; 5], q: [f32; 5], x: f32, y: f32| {
            (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0])
        };
        let whole = side(a, b, c[0], c[1]);
        // Triangles only show from the front, like in the game.
        if whole.is_nan() || whole <= 1e-6 {
            return;
        }
        let bound = |i: usize, most: usize| {
            let low = a[i].min(b[i]).min(c[i]).max(0.0) as usize;
            let high = a[i].max(b[i]).max(c[i]).ceil().clamp(0.0, most as f32) as usize;
            low..high
        };
        for y in bound(1, self.height) {
            for x in bound(0, self.width) {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let parts = [side(b, c, px, py), side(c, a, px, py), side(a, b, px, py)];
                if parts.iter().any(|&part| part < 0.0) {
                    continue;
                }
                let mix = |i: usize| (parts[0] * a[i] + parts[1] * b[i] + parts[2] * c[i]) / whole;
                let near = mix(2);
                let at = y * self.width + x;
                if near <= self.near[at] {
                    continue;
                }
                let [r, g, b, a] = around(&cover.picture, mix(3) / near, mix(4) / near);
                let opacity = if cover.clear { a / 255.0 } else { 1.0 };
                let new = [r, g, b].map(|c| (c * cover.light).min(255.0) * opacity);
                let pixel = &mut self.pixels[at];
                for (old, new) in pixel.iter_mut().zip([new[0], new[1], new[2], opacity]) {
                    *old = new + *old * (1.0 - opacity);
                }
                if !cover.clear {
                    self.near[at] = near;
                }
            }
        }
    }

    fn shrink(&self) -> Picture {
        let (width, height) = (self.width / 2, self.height / 2);
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0.0; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let pixel = self.pixels[(y * 2 + dy) * self.width + x * 2 + dx];
                    for (sum, part) in sum.iter_mut().zip(pixel) {
                        *sum += part / 4.0;
                    }
                }
                let [r, g, b, a] = sum;
                let whole = |c: f32| (c / a.max(1e-3)).round().clamp(0.0, 255.0) as u8;
                pixels.push([whole(r), whole(g), whole(b), (a * 255.0).round() as u8]);
            }
        }
        Picture {
            width,
            height,
            pixels,
        }
    }
}

/// The colour at a point of a picture that repeats, blended from the nearest
/// four pixels.
fn around(picture: &Picture, u: f32, v: f32) -> [f32; 4] {
    let axis = |at: f32, size: usize| {
        let at = (at - at.floor()) * size as f32 - 0.5;
        let low = at.floor();
        let first = (low as i64).rem_euclid(size as i64) as usize;
        (first, (first + 1) % size, at - low)
    };
    let (left, right, across) = axis(u, picture.width);
    let (top, bottom, down) = axis(v, picture.height);
    let pixel = |x: usize, y: usize| picture.pixels[y * picture.width + x].map(f32::from);
    let [a, b, c, d] = [
        pixel(left, top),
        pixel(right, top),
        pixel(left, bottom),
        pixel(right, bottom),
    ];
    std::array::from_fn(|i| {
        let high = a[i] + (b[i] - a[i]) * across;
        let low = c[i] + (d[i] - c[i]) * across;
        high + (low - high) * down
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(flip: bool) -> Model {
        // Ten units wide and high, facing the viewer.
        let corner = |y: f32, z: f32| Vertex {
            at: [0.0, y, z],
            texture: [(5.0 - y) / 10.0, (5.0 - z) / 10.0],
        };
        let [a, b, c, d] = [
            corner(5.0, 5.0),
            corner(-5.0, 5.0),
            corner(-5.0, -5.0),
            corner(5.0, -5.0),
        ];
        let mut triangles = vec![[a, b, c], [a, c, d]];
        if flip {
            triangles.iter_mut().for_each(|t| t.reverse());
        }
        Model {
            materials: vec![vec!["x".to_owned()]],
            skins: vec![vec![0]],
            groups: Vec::new(),
            meshes: vec![Mesh {
                material: 0,
                group: 0,
                choice: 0,
                triangles,
            }],
        }
    }

    #[test]
    fn near_things_are_the_right_size_and_way_up() {
        let picture = Picture {
            width: 2,
            height: 2,
            pixels: vec![
                [255, 0, 0, 255],
                [0, 255, 0, 255],
                [0, 0, 255, 255],
                [9, 9, 9, 255],
            ],
        };
        let covers = [Some(Cover {
            picture,
            clear: false,
            light: 1.0,
        })];
        // 90 degrees at this distance shows 40 by 30 units.
        let pose = Pose {
            origin: [20.0, 0.0, 0.0],
            angles: [0.0; 3],
            view: 90.0,
            skin: 0,
            body: 0,
        };
        let drawn = square(false).draw(&covers, &pose, 40, 30);
        let at = |x: usize, y: usize| drawn.pixels[y * 40 + x];
        assert_eq!(at(14, 15)[3], 0);
        assert_eq!(at(15, 10)[3], 255);
        assert_eq!(at(24, 19)[3], 255);
        assert_eq!(at(25, 15)[3], 0);
        assert!(at(17, 12)[0] > 200);
        assert!(at(22, 12)[1] > 200);
        assert!(at(17, 17)[2] > 200);
        // From behind, there's nothing to see.
        let behind = square(true).draw(&covers, &pose, 40, 30);
        assert!(behind.pixels.iter().all(|p| p[3] == 0));
    }

    #[test]
    fn small_numbers() {
        assert_eq!(small_decimal(0x3C00), 1.0);
        assert_eq!(small_decimal(0xC500), -5.0);
        // A quarter turn to the left takes forward to left.
        let half = 0.5f32.sqrt();
        let m = matrix([0.0, 0.0, half, half], [1.0, 0.0, 0.0]);
        let [x, y, z] = apply(&both(&m, &m), [1.0, 0.0, 0.0]);
        assert!((x - 0.0).abs() < 1e-5 && (y - 1.0).abs() < 1e-5 && z == 0.0);
    }

    #[test]
    fn damaged_files_are_refused() {
        let mut mdl = vec![0xFF; 400];
        mdl[..8].copy_from_slice(b"IDST\x30\0\0\0");
        let mut vvd = vec![0x7F; 400];
        vvd[..8].copy_from_slice(b"IDSV\x04\0\0\0");
        let mut vtx = vec![0x7F; 400];
        vtx[..4].copy_from_slice(&[7, 0, 0, 0]);
        assert!(Model::read(&mdl, &vvd, &vtx).is_none());
        assert!(Model::read(b"IDST", b"", b"").is_none());
    }
}
