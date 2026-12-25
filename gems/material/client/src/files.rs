//! The materials of a project, from its files.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use astra_engine_client::prelude::*;
use astra_engine_client::render::{Image, ImageKind, Kind, KindId, MaterialId, TextureId};
use astra_engine_client::scene::Shown;
use serde::{Deserialize, Serialize};

use crate::compile::compile_live;
use crate::{Compiled, Graph, Layer, Library, Mistake, Preset, Quality, Value};

/// A material that is another one with other values.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Look {
    /// The file with the graph, or with another look, by its path in the project.
    pub from: String,
    /// Values for parameters, by their names. Colours are linear.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, Value>,
}

/// What a file `.amaterial` has in it.
#[derive(Clone, Debug, PartialEq)]
pub enum Contents {
    /// Nodes.
    Graph(Graph),
    /// Another file with other values.
    Look(Look),
}

impl Contents {
    /// Reads the text of a file.
    ///
    /// # Errors
    ///
    /// Fails if it is neither of the two.
    pub fn from_json(text: &str) -> Result<Self, Mistake> {
        match serde_json::from_str(text) {
            Ok(look) => Ok(Self::Look(look)),
            Err(_) => Graph::from_json(text).map(Self::Graph),
        }
    }

    /// The text for a file.
    pub fn to_json(&self) -> String {
        match self {
            Self::Graph(graph) => graph.to_json(),
            Self::Look(look) => {
                let mut text = serde_json::to_string_pretty(look).expect("nothing in it can fail");
                text.push('\n');
                text
            }
        }
    }
}

/// So many looks can be based on each other.
const DEEP: usize = 8;

/// One file is looked at in so many pictures.
const PICTURES: u32 = 8;

type Seen = Option<SystemTime>;

fn changed(path: &Path) -> Seen {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// What was in a file.
enum Inside {
    Graph(Box<GraphFile>),
    Look(Look),
    /// It could not be read, which was said once.
    Nothing,
}

struct GraphFile {
    kind: KindId,
    compiled: Compiled,
}

struct File {
    seen: Seen,
    inside: Inside,
    /// The newest graph, and the other files that it uses.
    graph: Option<Box<Graph>>,
    uses: BTreeSet<String>,
    /// Why the newest version is not used.
    mistake: Option<Mistake>,
    /// The kind stays when a file has a mistake for a while.
    kind: Option<KindId>,
    /// What everything with this file has, once something has it.
    material: Option<MaterialId>,
}

/// A material that one thing has for itself.
struct Own {
    file: String,
    values: BTreeMap<String, Value>,
    /// The word for its paint, or 0.
    paint: u32,
}

/// The materials of the project that are in use, by their paths in it, such as
/// `materials/lava.amaterial`.
#[derive(Resource, Default)]
pub struct Materials {
    folder: PathBuf,
    files: BTreeMap<String, File>,
    /// Files that somebody edits. Their numbers do not need a new shader.
    live: BTreeSet<String>,
    /// What graphs use, and when it was changed.
    library: Library,
    used: BTreeMap<String, Seen>,
    own: HashMap<MaterialId, Own>,
    /// Materials that nobody has any more.
    free: Vec<MaterialId>,
    textures: HashMap<(String, ImageKind), (Seen, u32)>,
    /// Meshes in the materials that they were seen in.
    dresses: HashMap<(MeshId, Vec<MaterialId>), MeshId>,
    pictures: u32,
    next: usize,
}

impl Materials {
    /// What is wrong with a file, if it is in use and its newest version cannot be drawn.
    pub fn mistake(&self, file: &str) -> Option<&Mistake> {
        self.files.get(file)?.mistake.as_ref()
    }

    /// What the materials of a file can set, if it is in use.
    pub fn parameters(&self, file: &str) -> &[crate::Parameter] {
        self.graph(file).map_or(&[], |g| &g.compiled.parameters)
    }

    /// Whether materials of a file show what brushes put on things. None if it is not in use.
    pub fn shows_paint(&self, file: &str) -> Option<bool> {
        Some(self.graph(file)?.compiled.paint.is_some())
    }

    /// The four kinds of paint, as the material of a file calls them. The number of each is
    /// [`Brush::kind`](crate::Brush::kind). There are none if the material does not look at paint,
    /// or if the file is not in use; [`shared`](Self::shared) makes it so.
    pub fn paint_layers(&self, file: &str) -> &[Layer] {
        self.graph(file).map_or(&[], |g| &g.compiled.paint_layers)
    }

    /// The same for the eight layers of land.
    pub fn land_layers(&self, file: &str) -> &[Layer] {
        self.graph(file).map_or(&[], |g| &g.compiled.land_layers)
    }

    /// The file that a material is from.
    pub fn file_of(&self, material: MaterialId) -> Option<&str> {
        if let Some(own) = self.own.get(&material) {
            return Some(&own.file);
        }
        let mut files = self.files.iter();
        let (name, _) = files.find(|(_, file)| file.material == Some(material))?;
        Some(name)
    }

    /// Shows a file as if it had this in it, until it changes on the disk. That is for programs
    /// that edit it. Nothing happens if the file is not in use.
    pub fn change(&mut self, scene: &mut Scene, file: &str, contents: &Contents) {
        let is_used = self.library.has(file);
        if is_used {
            self.library.put_contents(file, contents.clone());
            self.make_again(scene, file);
        }
        let is_worn = self.files.contains_key(file);
        if is_worn {
            self.live.insert(file.to_owned());
            self.take(scene, file, Ok(contents.clone()));
        }
        if is_used || is_worn {
            self.refresh(scene);
        }
    }

    /// Brings a node along, or a graph, for every project with this gem: the text of a `.wgsl` or
    /// an `.amaterial` file, under a name like a path that no project has. The last function of
    /// WGSL is the node.
    ///
    /// ```
    /// # use ae_gem_material_client::{MaterialGem, Materials};
    /// # use astra_engine_client::prelude::*;
    /// # let mut app = App::new();
    /// // In `build` of the gem:
    /// let mut materials = app.world_mut().get_resource_or_init::<Materials>();
    /// materials.give("snow/sparkle.wgsl", "
    ///     // Single grains that catch the light.
    ///     //= size 0.01
    ///     fn sparkle(at: Pixel, size: f32) -> f32 {
    ///         return step(0.98, noise(at.world / size + at.eye * 9.0, 1.0));
    ///     }
    /// ");
    /// ```
    pub fn give(&mut self, name: &str, text: &str) {
        self.library.give(name, text);
        if let Some(mistake) = self.library.mistake(name) {
            log::error!(name, "{mistake}");
        }
    }

    /// Makes all graphs again for another quality, with the next frame that is ready. Only those
    /// with a node "By quality" get another shader.
    pub fn set_quality(&mut self, scene: &mut Scene, quality: Quality) {
        if self.library.quality == quality {
            return;
        }
        self.library.quality = quality;
        let graphs = self.files.iter();
        let graphs =
            graphs.filter_map(|(name, f)| Some((name.clone(), f.graph.as_deref()?.clone())));
        for (name, graph) in graphs.collect::<Vec<_>>() {
            self.take(scene, &name, Ok(Contents::Graph(graph)));
        }
        self.refresh(scene);
    }

    /// What graphs here can use.
    pub fn library(&self) -> &Library {
        &self.library
    }

    /// Makes the graphs again that use a file.
    fn make_again(&mut self, scene: &mut Scene, used: &str) {
        let all = self.files.iter().filter(|(_, f)| f.uses.contains(used));
        let all = all.filter_map(|(name, f)| Some((name.clone(), f.graph.as_deref()?.clone())));
        for (name, graph) in all.collect::<Vec<_>>() {
            self.take(scene, &name, Ok(Contents::Graph(graph)));
        }
    }

    /// Sets the folder in which the files are. A scene from a file does that by itself, so this
    /// is for materials without one, or before it is shown.
    pub fn open(&mut self, folder: &Path) {
        if self.folder != folder {
            self.folder = folder.to_owned();
            // Paths mean other files now. What was made stays with those that have it.
            self.files.clear();
            self.live.clear();
            self.textures.clear();
            self.library.clear();
            self.used.clear();
        }
    }

    /// The material of a file, for everything that has it. It stays the same when the file
    /// changes.
    pub fn shared(&mut self, scene: &mut Scene, file: &str) -> MaterialId {
        self.read(scene, file);
        if let Some(known) = self.files[file].material {
            return known;
        }
        let material = self.empty(scene);
        self.files.get_mut(file).expect("it was read").material = Some(material);
        self.fill(scene, file, &BTreeMap::new(), 0, material);
        material
    }

    /// A material of a file for one thing, with values of its own.
    pub(crate) fn own(
        &mut self,
        scene: &mut Scene,
        file: &str,
        values: &BTreeMap<String, Value>,
        paint: u32,
    ) -> MaterialId {
        self.read(scene, file);
        let material = self.empty(scene);
        let own = Own {
            file: file.to_owned(),
            values: values.clone(),
            paint,
        };
        self.own.insert(material, own);
        self.fill(scene, file, values, paint, material);
        material
    }

    /// Other values for one that was made with [`own`](Self::own).
    pub(crate) fn change_own(
        &mut self,
        scene: &mut Scene,
        material: MaterialId,
        values: &BTreeMap<String, Value>,
        paint: u32,
    ) {
        let Some(mut own) = self.own.remove(&material) else {
            return;
        };
        if own.values != *values || own.paint != paint {
            own.values.clone_from(values);
            own.paint = paint;
            self.fill(scene, &own.file, values, paint, material);
        }
        self.own.insert(material, own);
    }

    pub(crate) fn give_back(&mut self, materials: impl IntoIterator<Item = MaterialId>) {
        for material in materials {
            if self.own.remove(&material).is_some() {
                self.free.push(material);
            }
        }
    }

    /// The mesh with other materials.
    pub(crate) fn dress(
        &mut self,
        scene: &mut Scene,
        mesh: MeshId,
        materials: Vec<MaterialId>,
    ) -> MeshId {
        let known = self.dresses.entry((mesh, materials));
        *known.or_insert_with_key(|(mesh, materials)| scene.dress(*mesh, materials))
    }

    /// Takes one that nothing is drawn with any more.
    pub(crate) fn free(&mut self, material: MaterialId) {
        self.free.push(material);
    }

    pub(crate) fn empty(&mut self, scene: &mut Scene) -> MaterialId {
        let free = self.free.pop();
        free.unwrap_or_else(|| scene.add_material(Material::default()))
    }

    /// The graph that a file leads to.
    fn graph(&self, file: &str) -> Option<&GraphFile> {
        let mut file = self.files.get(file)?;
        for _ in 0..DEEP {
            match &file.inside {
                Inside::Graph(graph) => return Some(graph),
                Inside::Look(look) => file = self.files.get(&look.from)?,
                Inside::Nothing => return None,
            }
        }
        None
    }

    /// Reads a file, and those that it is based on, if they are not known.
    fn read(&mut self, scene: &mut Scene, file: &str) {
        let mut name = file.to_owned();
        for _ in 0..DEEP {
            if !self.files.contains_key(&name) {
                let seen = changed(&self.folder.join(&name));
                self.load(scene, &name, seen);
            }
            match &self.files[&name].inside {
                Inside::Look(look) => name = look.from.clone(),
                _ => return,
            }
        }
        self.tell(file, "it is based on itself, or on too many others");
    }

    fn tell(&mut self, file: &str, text: &str) {
        log::error!(file, "{text}");
        if let Some(file) = self.files.get_mut(file) {
            let text = text.to_owned();
            file.mistake = Some(Mistake { node: None, text });
        }
    }

    /// Reads what is in a file now. After a mistake, what was there before stays.
    fn load(&mut self, scene: &mut Scene, name: &str, seen: Seen) {
        let text = std::fs::read_to_string(self.folder.join(name));
        let result = text.map_err(|error| Mistake {
            node: None,
            text: error.to_string(),
        });
        let result = result.and_then(|text| Contents::from_json(&text));
        self.take(scene, name, result);
        if let Some(file) = self.files.get_mut(name) {
            file.seen = seen;
        }
    }

    fn take(&mut self, scene: &mut Scene, name: &str, contents: Result<Contents, Mistake>) {
        let is_live = self.live.contains(name);
        let (mut source, mut uses) = (None, BTreeSet::new());
        let result = contents.and_then(|contents| {
            Ok(match contents {
                Contents::Graph(graph) => {
                    let graph = source.insert(Box::new(graph));
                    uses = self.library.gather(graph, |file| {
                        let path = self.folder.join(file);
                        self.used.insert(file.to_owned(), changed(&path));
                        std::fs::read_to_string(path).map_err(|error| error.to_string())
                    });
                    Read::Graph(if is_live {
                        compile_live(graph, &self.library)?
                    } else {
                        self.library.compile(graph)?
                    })
                }
                Contents::Look(look) => Read::Look(look),
            })
        });
        let known = self.files.entry(name.to_owned());
        let file = known.or_insert_with(|| File {
            seen: None,
            inside: Inside::Nothing,
            graph: None,
            uses: BTreeSet::new(),
            mistake: None,
            kind: None,
            material: None,
        });
        let old = file.mistake.take();
        (file.graph, file.uses) = (source, uses);
        let result = result.and_then(|read| {
            file.inside = match read {
                Read::Look(look) => Inside::Look(look),
                Read::Graph(compiled) => {
                    let shader = Kind {
                        name: name.to_owned(),
                        wgsl: compiled.wgsl.as_str().into(),
                        holes: compiled.holes,
                        both_sides: compiled.both_sides,
                        see_through: compiled.see_through,
                        reach: compiled.reach,
                        decal: compiled.decal,
                        extras: compiled.extras,
                    };
                    let kind = match file.kind {
                        Some(kind) => {
                            scene.set_kind(kind, shader);
                            kind
                        }
                        None => scene.add_kind(shader).ok_or(Mistake {
                            node: None,
                            text: "there are too many graphs. Use one with other values".into(),
                        })?,
                    };
                    file.kind = Some(kind);
                    Inside::Graph(Box::new(GraphFile { kind, compiled }))
                }
            };
            Ok(())
        });
        if let Err(mistake) = result {
            // Once is enough, also if it stays while somebody goes on.
            if old.as_ref() != Some(&mistake) {
                log::error!(file = name, "{mistake}");
            }
            file.mistake = Some(mistake);
        }
    }

    /// Gives a material what a file and further values say.
    fn fill(
        &mut self,
        scene: &mut Scene,
        file: &str,
        values: &BTreeMap<String, Value>,
        paint: u32,
        material: MaterialId,
    ) {
        let Some(graph) = self.graph(file) else {
            scene.set_material(material, Material::default());
            return;
        };
        let kind = graph.kind;
        let count = graph.compiled.words as usize;
        // From the thing itself down to the graph.
        let mut layers = vec![values];
        let mut at = file;
        while let Some(Inside::Look(look)) = self.files.get(at).map(|f| &f.inside) {
            layers.push(&look.values);
            at = &look.from;
        }
        let mut words = vec![0; count];
        let mut pictures = Vec::new();
        for parameter in &graph.compiled.parameters {
            let to = parameter.at as usize;
            let value = layers.iter().find_map(|l| l.get(&parameter.name));
            let numbers = match (value, &parameter.default) {
                (Some(Value::Number(n)), Preset::Number(_)) => vec![*n],
                (Some(Value::Number(n)), Preset::Color(_)) => vec![*n; 3],
                (Some(Value::Numbers(all)), Preset::Color(_)) if all.len() == 3 => all.clone(),
                (Some(Value::Text(file)), Preset::Texture { is_data, .. }) => {
                    pictures.push((to, file.clone(), *is_data));
                    continue;
                }
                (None, Preset::Texture { file, is_data }) => {
                    pictures.push((to, file.clone(), *is_data));
                    continue;
                }
                (value, default) => {
                    if value.is_some() {
                        let name = &parameter.name;
                        log::warn!(file, "\"{name}\" cannot hold such a value");
                    }
                    match default {
                        Preset::Number(n) => vec![*n],
                        Preset::Color(all) => all.to_vec(),
                        // The white texture.
                        Preset::Texture { .. } => continue,
                    }
                }
            };
            for (word, number) in words[to..].iter_mut().zip(numbers) {
                *word = number.to_bits();
            }
        }
        if let Some(at) = graph.compiled.paint {
            words[at as usize] = paint;
        }
        for (at, number) in &graph.compiled.fixed {
            words[*at as usize] = number.to_bits();
        }
        for (to, file, is_data) in pictures {
            words[to] = self.texture(scene, &file, is_data);
        }
        // Before the kind, so that a shader never reads words that are not there.
        scene.set_words(material, &words);
        let kind = Material {
            kind,
            ..Material::default()
        };
        scene.set_material(material, kind);
    }

    /// The word for a picture. 0 is white.
    fn texture(&mut self, scene: &mut Scene, file: &str, is_data: bool) -> u32 {
        if file.is_empty() {
            return 0;
        }
        let kind = if is_data {
            ImageKind::Data
        } else {
            ImageKind::Color
        };
        let key = (file.to_owned(), kind);
        if let Some((_, word)) = self.textures.get(&key) {
            return *word;
        }
        let path = self.folder.join(file);
        let seen = changed(&path);
        let word = Image::read(&path, kind)
            .and_then(|image| scene.add_texture(image).map_err(|error| error.to_string()))
            .inspect_err(|error| log::error!(file, "{error}"))
            .map_or(0, TextureId::word);
        self.textures.insert(key, (seen, word));
        word
    }

    /// Fills everything again that has to do with files that have changed.
    fn refresh(&mut self, scene: &mut Scene) {
        let shared: Vec<_> = (self.files.iter())
            .filter_map(|(name, file)| Some((name.clone(), file.material?)))
            .collect();
        for (name, material) in shared {
            self.read(scene, &name);
            self.fill(scene, &name, &BTreeMap::new(), 0, material);
        }
        let own = std::mem::take(&mut self.own);
        for (material, own) in &own {
            self.read(scene, &own.file);
            self.fill(scene, &own.file, &own.values, own.paint, *material);
        }
        self.own = own;
    }

    /// Looks at one file, and reads it if it has changed.
    /// How many files are in use.
    fn count(&self) -> usize {
        self.files.len() + self.textures.len() + self.used.len()
    }

    fn look_at_next(&mut self, scene: &mut Scene) {
        let count = self.count();
        if count == 0 {
            return;
        }
        self.next = (self.next + 1) % count;
        if let Some((name, file)) = self.files.iter().nth(self.next) {
            let now = changed(&self.folder.join(name));
            // Some programs take a file away for a moment while they save it.
            if now.is_some() && now != file.seen {
                let name = name.clone();
                self.load(scene, &name, now);
                self.refresh(scene);
            }
            return;
        }
        let next = self.next - self.files.len();
        if let Some((key, (seen, _))) = self.textures.iter().nth(next) {
            let now = changed(&self.folder.join(&key.0));
            if now.is_some() && now != *seen {
                let key = key.clone();
                self.textures.remove(&key);
                self.refresh(scene);
            }
            return;
        }
        let next = next - self.textures.len();
        let Some((name, seen)) = self.used.iter_mut().nth(next) else {
            return;
        };
        let path = self.folder.join(name.as_str());
        let now = changed(&path);
        if now.is_some() && now != *seen {
            *seen = now;
            let name = name.clone();
            if let Ok(text) = std::fs::read_to_string(path) {
                self.library.put(&name, &text);
                self.make_again(scene, &name);
                self.refresh(scene);
            }
        }
    }
}

enum Read {
    Graph(Compiled),
    Look(Look),
}

/// Reads files again that somebody has changed, so that a change is seen while the game runs.
pub(crate) fn watch(
    shown: Option<Res<Shown>>,
    mut scene: ResMut<Scene>,
    mut materials: ResMut<Materials>,
) {
    if let Some(shown) = shown.filter(|shown| shown.is_changed()) {
        materials.open(shown.folder());
        // An editor says so when files have changed, and does not draw all the time.
        for _ in 0..materials.count() {
            materials.look_at_next(&mut scene);
        }
        return;
    }
    materials.pictures = materials.pictures.wrapping_add(1);
    if materials.pictures.is_multiple_of(PICTURES) {
        materials.look_at_next(&mut scene);
    }
}
