//! Graphs that use other files: graphs, whole materials, and WGSL.

use ae_gem_material_client::*;

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

fn library(files: &[(&str, String)]) -> Library {
    let mut library = Library::default();
    for (name, text) in files {
        library.put(name, text);
        assert!(
            library.mistake(name).is_none(),
            "{:?}",
            library.mistake(name)
        );
    }
    library
}

/// Doubles a number, and gives a colour that a texture has.
fn part() -> Graph {
    let mut graph = Graph::default();
    let size = graph.add("own-number");
    graph.set(size, "name", text("Size"));
    graph.set(size, "value", 0.25.into());
    let twice = graph.add("multiply");
    graph.set(twice, "b", 2.0.into());
    graph.link((size, "out"), (twice, "a"));
    let out = graph.add("output");
    graph.set(out, "name", text("Twice"));
    graph.link((twice, "out"), (out, "a"));
    let skin = graph.add("own-texture");
    graph.set(skin, "name", text("Skin"));
    graph.set(skin, "value", text("textures/a.png"));
    let sample = graph.add("sample");
    graph.link((skin, "out"), (sample, "texture"));
    let seen = graph.add("output");
    graph.set(seen, "name", text("Seen"));
    graph.link((sample, "color"), (seen, "a"));
    graph
}

/// A material with a colour of its own.
fn paint() -> Graph {
    let mut graph = Graph::default();
    let surface = graph.add("surface");
    let color = graph.add("own-color");
    graph.set(color, "name", text("Tint"));
    graph.set(color, "value", [0.5, 0.25, 0.125].into());
    graph.link((color, "out"), (surface, "color"));
    graph
}

fn uses(kind: &str, file: &str) -> (Graph, u64, u64) {
    let mut graph = Graph::default();
    let surface = graph.add("surface");
    let node = graph.add(kind);
    graph.set(node, "file", text(file));
    (graph, surface, node)
}

const PART: &str = "materials/part.amaterial";
const PAINT: &str = "materials/paint.amaterial";
const RED: &str = "materials/red.amaterial";
const CODE: &str = "materials/rings.wgsl";
const OTHER: &str = "materials/other.wgsl";

fn all() -> Library {
    let red = r#"{ "from": "materials/paint.amaterial", "values": { "Tint": [1.0, 0.0, 0.0] } }"#;
    let rings = "//= size 0.5
fn help(a: f32) -> f32 { return sin(a); }
struct Rings { high: f32, tint: vec3f }
fn rings(at: Pixel, uv: vec2f, size: f32, skin: u32) -> Rings {
    return Rings(help(length(uv) / size), look_up(skin, uv).rgb);
}";
    let other = "fn help(a: f32) -> f32 { return a; }\nfn other(a: f32) -> f32 { return help(a); }";
    library(&[
        (PART, part().to_json()),
        (PAINT, paint().to_json()),
        (RED, red.into()),
        (CODE, rings.into()),
        (OTHER, other.into()),
    ])
}

/// Every material of the example can be drawn, with the files that it uses.
#[test]
fn the_materials_of_the_example_work() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/ae-editor/examples/project"
    );
    let folder = std::path::Path::new(folder);
    let read =
        |file: &str| std::fs::read_to_string(folder.join(file)).map_err(|error| error.to_string());
    for kind in ["materials", "nodes"] {
        for file in std::fs::read_dir(folder.join(kind)).unwrap() {
            let name = file.unwrap().file_name().into_string().unwrap();
            let path = format!("{kind}/{name}");
            if !name.ends_with(".amaterial") {
                continue;
            }
            let Contents::Graph(graph) = Contents::from_json(&read(&path).unwrap()).unwrap() else {
                continue;
            };
            let mut library = Library::default();
            library.gather(&graph, read);
            if let Err(mistake) = library.compile(&graph) {
                panic!("{path}: {mistake}");
            }
        }
    }
}

#[test]
fn a_graph_works_inside_of_another_one() {
    let library = all();
    let (mut graph, surface, node) = uses("part", PART);
    let form = library.form(graph.node(node).unwrap()).unwrap();
    let keys = |ports: &[Port]| -> Vec<String> { ports.iter().map(|p| p.key.clone()).collect() };
    assert_eq!(keys(&form.inputs), ["uv", "Size", "Skin"]);
    assert_eq!(form.inputs[1].preset, Some(0.25.into()));
    assert_eq!(keys(&form.outputs), ["Twice", "Seen"]);

    graph.link((node, "Twice"), (surface, "roughness"));
    let made = library.compile(&graph).unwrap();
    assert!(made.wgsl.contains("0.25f"), "{}", made.wgsl);
    // The texture leads to nothing that is used.
    assert!(made.parameters.is_empty());

    graph.set(node, "Size", 0.75.into());
    assert!(library.compile(&graph).unwrap().wgsl.contains("0.75f"));
    let time = graph.add("time");
    graph.link((time, "out"), (node, "Size"));
    let made = library.compile(&graph).unwrap();
    assert!(made.wgsl.contains("at.time") && !made.wgsl.contains("0.75f"));

    graph.link((node, "Seen"), (surface, "color"));
    let made = library.compile(&graph).unwrap();
    assert_eq!(made.parameters[0].name, "part: Skin");
    assert_eq!(made.parameters[0].node, node);
    assert!(made.wgsl.contains("at.uv"));
    let place = graph.add("tile");
    graph.set(place, "by", 3.0.into());
    graph.link((place, "out"), (node, "uv"));
    let made = library.compile(&graph).unwrap();
    assert!(made.wgsl.contains("3.0f"), "{}", made.wgsl);

    // By itself, it shows its first output.
    assert!(library.compile(&part()).is_ok());
}

#[test]
fn materials_lie_over_each_other() {
    let library = all();
    let (mut graph, surface, below) = uses("part", PAINT);
    let above = graph.add("part");
    graph.set(above, "file", text(RED));
    let layers = graph.add("layers");
    graph.link((below, "look"), (layers, "below"));
    graph.link((above, "look"), (layers, "above"));
    graph.link((layers, "out"), (surface, "look"));
    let made = library.compile(&graph).unwrap();
    assert!(made.wgsl.contains("vec3f(0.5f, 0.25f, 0.125f)"));
    assert!(made.wgsl.contains("vec3f(1.0f, 0.0f, 0.0f)"));
    assert!(made.wgsl.contains("laid("));
    // Only the roughness is another one than in the layers.
    let rough = graph.add("number");
    graph.link((rough, "out"), (surface, "roughness"));
    let wgsl = library.compile(&graph).unwrap().wgsl;
    assert!(wgsl.contains("out.roughness = v"));
    assert!(
        !wgsl.contains("out.metallic = 0.0f;\n    out.normal"),
        "{wgsl}"
    );
    // What moves the corners goes along if somebody links it.
    graph.link((below, "moved"), (surface, "moved"));
    assert!(library.compile(&graph).unwrap().wgsl.contains("fn moved"));
}

#[test]
fn files_with_wgsl_are_nodes() {
    let library = all();
    let (mut graph, surface, node) = uses("code", CODE);
    let skin = graph.add("own-texture");
    graph.set(skin, "name", text("Skin"));
    graph.link((skin, "out"), (node, "skin"));
    graph.link((node, "tint"), (surface, "color"));
    graph.link((node, "high"), (surface, "metallic"));
    let other = graph.add("code");
    graph.set(other, "file", text(OTHER));
    let made = library.compile(&graph).unwrap();
    assert!(!made.wgsl.contains("other("), "{}", made.wgsl);
    graph.link((node, "high"), (other, "a"));
    graph.link((other, "out"), (surface, "roughness"));
    // Both files have a function with the same name.
    library.compile(&graph).unwrap();
    graph.link((node, "tint"), (surface, "moved"));
    let mistake = library.compile(&graph).unwrap_err();
    assert_eq!(mistake.node, Some(node), "{mistake}");
}

#[test]
fn mistakes_name_the_node_outside() {
    let mut library = all();
    let fails = |library: &Library, graph: &Graph, node: u64, part: &str| {
        let mistake = library.compile(graph).unwrap_err();
        assert_eq!(mistake.node, Some(node), "{mistake}");
        assert!(mistake.text.contains(part), "{mistake}");
    };
    let (mut graph, surface, node) = uses("part", "materials/gone.amaterial");
    graph.link((node, "Twice"), (surface, "roughness"));
    fails(&library, &graph, node, "is not there");
    graph.set(node, "file", text(PART));
    graph.link((node, "Thrice"), (surface, "roughness"));
    fails(&library, &graph, node, "Thrice");

    let mut wrong = part();
    let normal = wrong.add("normal");
    let place = wrong.add("uv");
    let sum = wrong.add("add");
    wrong.link((normal, "out"), (sum, "a"));
    wrong.link((place, "out"), (sum, "b"));
    let out = wrong.add("output");
    wrong.set(out, "name", text("Sum"));
    wrong.link((sum, "out"), (out, "a"));
    library.put(PART, &wrong.to_json());
    graph.link((node, "Sum"), (surface, "color"));
    graph.links.retain(|link| link.from.1 != "Thrice");
    fails(&library, &graph, node, &format!("{PART}: node {sum}"));

    // A graph inside of itself.
    let (mut inside, _, own) = uses("part", PAINT);
    inside.link((own, "look"), (1, "look"));
    library.put(PAINT, &inside.to_json());
    fails(&library, &inside, own, "inside of itself");
    let file = std::collections::BTreeSet::from([PAINT.to_owned()]);
    assert_eq!(library.gather(&inside, |_| Err(String::new())), file);
}
