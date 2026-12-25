//! Graphs become shaders, and mistakes are found.

use ae_gem_material_client::*;

fn text(text: &str) -> Value {
    Value::Text(text.into())
}

/// A graph with a surface, whose number is 1.
fn graph() -> Graph {
    let mut graph = Graph::default();
    graph.add("surface");
    graph
}

fn fails(graph: &Graph, node: Option<u64>, part: &str) {
    let mistake = compile(graph).unwrap_err();
    assert_eq!(mistake.node, node, "{mistake}");
    assert!(mistake.text.contains(part), "{mistake}");
}

/// Every output of every node, with numbers and with links of each width that fits.
#[test]
fn every_node_becomes_a_shader() {
    for kind in NODES
        .iter()
        .filter(|kind| ![Role::Surface, Role::Part, Role::Code].contains(&kind.role))
    {
        for output in kind.outputs {
            for wide in ["number", "uv", "color"] {
                let mut graph = graph();
                graph.set(1, "see-through", text("yes"));
                let node = graph.add(kind.key);
                graph.set(node, "name", text("Mine"));
                for input in kind.inputs {
                    if input.holds == Holds::Texture {
                        let texture = graph.add("own-texture");
                        graph.set(texture, "name", text("Picture"));
                        graph.link((texture, "out"), (node, input.key));
                    } else if input.holds == Holds::Look {
                        let look = graph.add("look");
                        graph.link((look, "out"), (node, input.key));
                    } else if input.holds == Holds::Fit {
                        let from = graph.add(wide);
                        graph.link((from, "out"), (node, input.key));
                    }
                }
                if output.holds == Holds::Look {
                    graph.link((node, output.key), (1, "look"));
                    if let Err(mistake) = compile(&graph) {
                        panic!("{} {}: {mistake}", kind.key, output.key);
                    }
                    continue;
                }
                let mut from = (node, output.key);
                if output.holds == Holds::Texture {
                    let sample = graph.add("sample");
                    graph.link(from, (sample, "texture"));
                    from = (sample, "red");
                }
                // Takes any width, and its parts do not matter here.
                let length = graph.add("absolute");
                graph.link(from, (length, "a"));
                let to_one = match (output.holds, wide) {
                    (Holds::Wide(2), _) | (Holds::Fit, "uv") => {
                        let tile = graph.add("tile");
                        graph.link((length, "out"), (tile, "uv"));
                        let noise = graph.add("sample");
                        let texture = graph.add("own-texture");
                        graph.set(texture, "name", text("Another"));
                        graph.link((texture, "out"), (noise, "texture"));
                        graph.link((tile, "out"), (noise, "uv"));
                        (noise, "color")
                    }
                    _ => (length, "out"),
                };
                graph.link(to_one, (1, "color"));
                if let Err(mistake) = compile(&graph) {
                    panic!("{} {} {wide}: {mistake}", kind.key, output.key);
                }
            }
        }
    }
}

#[test]
fn only_what_is_used_is_written_and_nothing_twice() {
    let mut graph = graph();
    let unused = graph.add("noise");
    let [a, b] = [(); 2].map(|()| {
        let texture = graph.add("own-texture");
        graph.set(texture, "name", text("Skin"));
        let sample = graph.add("sample");
        graph.link((texture, "out"), (sample, "texture"));
        sample
    });
    graph.link((a, "color"), (1, "color"));
    graph.link((b, "green"), (1, "roughness"));
    let shader = compile(&graph).unwrap();
    assert_eq!(
        shader.wgsl.matches("look_up(").count(),
        1,
        "{}",
        shader.wgsl
    );
    assert!(!shader.wgsl.contains("fn noise"));
    assert_eq!((shader.parameters.len(), shader.words), (1, 1));
    graph.link((unused, "out"), (1, "metallic"));
    assert!(compile(&graph).unwrap().wgsl.contains("fn noise"));
}

#[test]
fn parameters_have_places_and_defaults() {
    let mut graph = graph();
    let color = graph.add("own-color");
    graph.set(color, "name", text("Tint"));
    graph.set(color, "value", Value::Numbers(vec![1.0, 0.5, 0.0]));
    let dull = graph.add("own-number");
    graph.set(dull, "name", text("Dull"));
    graph.set(dull, "value", Value::Number(0.25));
    graph.link((color, "out"), (1, "color"));
    graph.link((dull, "out"), (1, "roughness"));
    let shader = compile(&graph).unwrap();
    assert_eq!(shader.words, 4);
    let all: Vec<_> = shader
        .parameters
        .iter()
        .map(|p| (p.name.as_str(), p.at, p.default.clone()))
        .collect();
    assert_eq!(
        all,
        [
            ("Tint", 0, Preset::Color([1.0, 0.5, 0.0])),
            ("Dull", 3, Preset::Number(0.25)),
        ]
    );
    // The same name with another value cannot be one parameter.
    let other = graph.add("own-number");
    graph.set(other, "name", text("Dull"));
    graph.link((other, "out"), (1, "metallic"));
    fails(&graph, Some(other), "Dull");
}

#[test]
fn mistakes_name_their_node() {
    fails(&Graph::default(), None, "Surface");
    let mut two = graph();
    let second = two.add("surface");
    fails(&two, Some(second), "only one");
    let mut unknown = graph();
    let node = unknown.add("magic");
    fails(&unknown, Some(node), "magic");

    let mut circle = graph();
    let [a, b] = [(); 2].map(|()| circle.add("add"));
    circle.link((a, "out"), (b, "a"));
    circle.link((b, "out"), (a, "a"));
    circle.link((a, "out"), (1, "roughness"));
    assert!(compile(&circle).unwrap_err().text.contains("own result"));

    let mut wide = graph();
    let uv = wide.add("uv");
    wide.link((uv, "out"), (1, "color"));
    fails(&wide, Some(1), "needs 3 numbers and gets 2");

    let mut empty = graph();
    let sample = empty.add("sample");
    empty.link((sample, "red"), (1, "roughness"));
    fails(&empty, Some(sample), "needs a link");

    let mut broken = graph();
    broken.set(1, "roughness", Value::Number(f32::NAN));
    fails(&broken, Some(1), "not a number");
    broken.set(1, "roughness", text("); evil("));
    fails(&broken, Some(1), "has to be a number");
}

#[test]
fn a_very_long_graph_does_not_use_up_the_stack() {
    let mut graph = graph();
    let mut last = graph.add("time");
    for _ in 0..3_000 {
        let next = graph.add("one-minus");
        graph.link((last, "out"), (next, "a"));
        last = next;
    }
    graph.link((last, "out"), (1, "roughness"));
    let shader = compile(&graph).unwrap();
    assert!(shader.wgsl.lines().count() > 3_000);
}

#[test]
fn a_file_keeps_everything() {
    let mut graph = graph();
    let color = graph.add("own-color");
    graph.set(color, "name", text("Tint"));
    graph.set(color, "value", Value::Numbers(vec![1.0, 0.5, 0.0]));
    graph.link((color, "out"), (1, "color"));
    assert_eq!(Graph::from_json(&graph.to_json()).unwrap(), graph);
    assert!(Graph::from_json("{").is_err());
}

#[test]
fn a_new_parameter_leaves_the_words_of_the_others() {
    let mut graph = graph();
    let old = graph.add("own-number");
    graph.set(old, "name", text("Old"));
    graph.link((old, "out"), (1, "opacity"));
    let new = graph.add("own-color");
    graph.set(new, "name", text("New"));
    // This one is used first.
    graph.link((new, "out"), (1, "color"));
    let shader = compile(&graph).unwrap();
    let all: Vec<_> = shader.parameters.iter().map(|p| (&*p.name, p.at)).collect();
    assert_eq!(all, [("Old", 0), ("New", 1)]);
}

/// Whatever works without pixels can move corners, and the rest says why not.
#[test]
fn corners_are_moved_by_a_function_of_their_own() {
    for kind in NODES.iter().filter(|k| k.role == Role::Plain) {
        for output in kind.outputs.iter().filter(|o| o.holds != Holds::Look) {
            let mut graph = graph();
            let node = graph.add(kind.key);
            for input in kind.inputs {
                if input.holds == Holds::Look {
                    let look = graph.add("look");
                    graph.link((look, "out"), (node, input.key));
                }
                if input.holds == Holds::Texture {
                    let texture = graph.add("own-texture");
                    graph.set(texture, "name", text("Picture"));
                    graph.link((texture, "out"), (node, input.key));
                }
            }
            // One number of whatever it gives.
            let mut from = (node, output.key);
            let is_two = output.holds == Holds::Wide(2);
            if is_two {
                let sample = graph.add("sample");
                let texture = graph.add("own-texture");
                graph.set(texture, "name", text("Another"));
                graph.link((texture, "out"), (sample, "texture"));
                graph.link(from, (sample, "uv"));
                from = (sample, "red");
            }
            graph.link(from, (1, "moved"));
            if kind.corner == Corner::Never {
                fails(&graph, Some(node), "pixels");
                continue;
            }
            let shader = compile(&graph).unwrap_or_else(|m| panic!("{}: {m}", kind.key));
            let (_, moved) = shader.wgsl.split_once("fn moved(").unwrap();
            for never in ["dpd", "look_up(", " noise("] {
                assert!(!moved.contains(never), "{}: {moved}", kind.key);
            }
            assert_eq!(shader.reach, REACH);
        }
    }
}

#[test]
fn a_surface_has_holes_and_two_sides_if_it_says_so() {
    let mut graph = graph();
    let shader = compile(&graph).unwrap();
    assert_eq!((shader.holes, shader.both_sides), (false, false));
    // Nothing moves without a link, whatever is written there.
    graph.set(1, "reach", Value::Number(3.0));
    assert_eq!(compile(&graph).unwrap().reach, 0.0);
    graph.set(1, "holes", text("yes"));
    graph.set(1, "both-sides", text("yes"));
    let wind = graph.add("wind");
    graph.link((wind, "out"), (1, "moved"));
    let shader = compile(&graph).unwrap();
    assert_eq!((shader.holes, shader.both_sides), (true, true));
    assert_eq!(shader.reach, 3.0);
    graph.set(1, "reach", Value::Number(0.0));
    fails(&graph, Some(1), "reach");
    graph.set(1, "holes", text("maybe"));
    graph.set(1, "reach", Value::Number(1.0));
    fails(&graph, Some(1), "holes");
}

/// The size of a picture far away follows from coordinates without the jumps that depth makes.
#[test]
fn depth_does_not_make_textures_coarse_at_its_edges() {
    let mut graph = graph();
    let [height, color] = ["Height", "Colour"].map(|name| {
        let texture = graph.add("own-texture");
        graph.set(texture, "name", text(name));
        texture
    });
    let [tile, deep, again, sample] =
        ["tile", "parallax", "tile", "sample"].map(|kind| graph.add(kind));
    graph.set(tile, "times", Value::Number(2.0));
    graph.set(again, "times", Value::Number(4.0));
    graph.link((height, "out"), (deep, "texture"));
    graph.link((tile, "out"), (deep, "uv"));
    graph.link((deep, "uv"), (again, "uv"));
    graph.link((again, "out"), (sample, "uv"));
    graph.link((color, "out"), (sample, "texture"));
    graph.link((sample, "color"), (1, "color"));
    let wgsl = compile(&graph).unwrap().wgsl;
    let body = wgsl.split_once("fn surface(").unwrap().1;
    // The name of what a line makes, and what it says.
    let line = |part: &str| {
        let line = body.lines().find(|line| line.contains(part)).unwrap();
        let (name, code) = line.trim().split_once(" = ").unwrap();
        (name.trim_start_matches("let ").to_owned(), code.to_owned())
    };
    let calm = line("look_up_at(").1;
    let calm = calm.split("dpdx(").nth(1).unwrap().split(')').next();
    let (first, _) = line("at.uv *");
    assert!(
        line(&format!("let {} =", calm.unwrap()))
            .1
            .starts_with(&first),
        "{body}"
    );
}

#[test]
fn only_a_see_through_surface_knows_what_is_behind_it() {
    let mut graph = graph();
    let edge = graph.add("soft-edge");
    graph.link((edge, "out"), (1, "opacity"));
    fails(&graph, Some(edge), "see-through");
    graph.set(1, "see-through", text("yes"));
    assert!(compile(&graph).unwrap().see_through);
}

#[test]
fn a_graph_names_its_paint_and_its_land() {
    let mut graph = graph();
    let [paint, land] = ["paint", "land"].map(|kind| graph.add(kind));
    graph.set(paint, "second", text("Moss"));
    graph.set(land, "fifth", text(" Snow "));
    // What leads nowhere is not looked at, whatever its name is.
    let made = compile(&graph).unwrap();
    assert!(made.paint_layers.is_empty() && made.land_layers.is_empty());
    graph.link((paint, "second"), (1, "roughness"));
    graph.link((land, "fifth"), (1, "metallic"));
    let made = compile(&graph).unwrap();
    let all = |layers: &[Layer]| -> Vec<(String, bool)> {
        layers.iter().map(|l| (l.name.clone(), l.is_used)).collect()
    };
    let one = |name: &str, is_used| (name.to_owned(), is_used);
    assert_eq!(
        all(&made.paint_layers),
        [
            one("First", false),
            one("Moss", true),
            one("Third", false),
            one("Fourth", false)
        ]
    );
    assert_eq!(made.land_layers.len(), 8);
    assert_eq!(made.land_layers[4].name, "Snow");
    let form = Library::default().form(graph.node(land).unwrap()).unwrap();
    assert_eq!(
        (&*form.outputs[4].name, &*form.outputs[4].key),
        ("Snow", "fifth")
    );
}

/// What is not chosen is not in the shader, and may even be wrong.
#[test]
fn a_choice_costs_only_what_is_chosen() {
    let mut graph = graph();
    let switch = graph.add("switch");
    let noise = graph.add("noise");
    let cells = graph.add("cells");
    graph.link((noise, "out"), (switch, "no"));
    graph.link((cells, "edge"), (switch, "yes"));
    graph.link((switch, "out"), (1, "roughness"));
    let wgsl = compile(&graph).unwrap().wgsl;
    assert!(wgsl.contains("noise(") && !wgsl.contains("stones("));
    graph.set(switch, "on", text("yes"));
    assert!(compile(&graph).unwrap().wgsl.contains("stones("));

    let quality = graph.add("quality");
    graph.link((switch, "out"), (quality, "high"));
    graph.links.retain(|link| link.to.0 != 1);
    graph.link((quality, "out"), (1, "roughness"));
    let mut library = Library::default();
    let high = library.compile(&graph).unwrap().wgsl;
    assert!(high.contains("stones("));
    library.quality = Quality::Low;
    let low = library.compile(&graph).unwrap().wgsl;
    assert!(!low.contains("stones("));
}

/// Varnish, fuzz and the rest are only there if something is more than 0.
#[test]
fn extras_are_only_there_if_used() {
    let mut graph = graph();
    assert_eq!(compile(&graph).unwrap().extras, Default::default());
    graph.set(1, "coat", Value::Number(0.0));
    assert!(!compile(&graph).unwrap().extras.coat);
    graph.set(1, "coat", Value::Number(1.0));
    graph.set(1, "mirrors", text("yes"));
    // Also in a look that lies over another one.
    let [below, above, over] = ["look", "look", "layers"].map(|kind| graph.add(kind));
    graph.set(above, "fuzz", Value::Numbers(vec![0.2, 0.0, 0.0]));
    graph.link((below, "out"), (over, "below"));
    graph.link((above, "out"), (over, "above"));
    graph.link((over, "out"), (1, "look"));
    let extras = compile(&graph).unwrap().extras;
    assert!(extras.fuzz && extras.mirrors && !extras.inside && !extras.stretch);
    graph.set(1, "decal", text("yes"));
    assert!(compile(&graph).unwrap().decal);
}

#[test]
fn coordinates_can_be_split() {
    let mut graph = graph();
    let [uv, split] = ["uv", "split"].map(|kind| graph.add(kind));
    graph.link((uv, "out"), (split, "a"));
    graph.link((split, "y"), (1, "roughness"));
    compile(&graph).unwrap();
}
