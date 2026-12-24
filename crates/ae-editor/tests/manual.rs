//! Keeps `docs/manual/parts.md` like the parts themselves. After a change of a part, run
//! `UPDATE_MANUAL=1 cargo test -p ae-editor --test manual`.

use std::fmt::Write;
use std::path::Path;

use ae_gem_ai::AiGem;
use ae_gem_animation_client::AnimationClientGem;
use ae_gem_audio_client::AudioClientGem;
use ae_gem_film_client::FilmClientGem;
use ae_gem_material_client::MaterialGem;
use ae_gem_navigation::NavigationGem;
use ae_gem_physics::PhysicsGem;
use ae_gem_ui_client::UiClientGem;
use ae_gem_vfx_client::{VfxGem, VfxViewGem};
use astra_engine_client::prelude::*;
use astra_engine_client::scene::{Holds, PartKind, PartKinds, Property, SceneFileGem};

fn page(kinds: &PartKinds) -> String {
    let mut page =
        "---\ntitle: \"Parts\"\ndescription: \"Everything that the inspector can set.\"\n\
                    generated: true\n---\n\n# Parts\n\nWhat objects are made of, with all their \
                    settings. Those of gems are only there if the project has the gem. A part in \
                    a scene file has the name in brackets. Scripts change settings by their keys: \
                    `me.set(\"light\", \"strength\", 5.0)`.\n\n"
            .to_owned();
    for kind in kinds.iter() {
        _ = writeln!(page, "- [{}](#{})", kind.name, kind.name.to_lowercase());
    }
    for kind in kinds.iter() {
        _ = write!(
            page,
            "\n## {}\n\n{} (`{}`)\n",
            kind.name, kind.about, kind.key
        );
        page += "\n| Setting | Key | What it does | Values | Default |\n|---|---|---|---|---|\n";
        for property in kind.properties {
            page += &row(kind, property);
        }
    }
    page
}

fn row(kind: &PartKind, property: &Property) -> String {
    let three = |v: [f32; 3]| v.map(|v| v.to_string()).join(", ");
    let (values, default) = match property.holds {
        Holds::Switch(on) => ("On or off".into(), if on { "On" } else { "Off" }.into()),
        Holds::Number {
            default,
            range: (low, high),
            unit,
        } => {
            let values = format!("{low} to {high} {unit}");
            (values.trim_end().to_owned(), default.to_string())
        }
        Holds::Whole {
            default,
            range: (low, high),
        } => (format!("{low} to {high}"), default.to_string()),
        Holds::Vector(default) => ("Three numbers".into(), three(default)),
        Holds::Color(default) => ("A colour".into(), three(default)),
        Holds::Choice(names) => (names.join(", "), names[0].into()),
        Holds::File(endings) => (format!("A file: {}", endings.join(", ")), String::new()),
        Holds::Object => ("An object".into(), "None".into()),
        Holds::Text(default) => ("Text".into(), default.into()),
        Holds::List { .. } => ("A list".into(), String::new()),
        Holds::Group(_) => ("Several settings".into(), String::new()),
    };
    let only = property.only.map(|(key, names)| {
        let of = kind.property(key).map_or(key, |p| p.label);
        format!(" Only if {of} is {}.", names.join(" or "))
    });
    format!(
        "| {} | `{}` | {}{} | {values} | {default} |\n",
        property.label,
        property.key,
        property.about,
        only.unwrap_or_default()
    )
}

#[test]
fn the_manual_has_all_parts() {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(PhysicsGem)
        .add_gem(NavigationGem)
        .add_gem(AiGem)
        .add_gem(UiClientGem)
        .add_gem(AnimationClientGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .add_gem(FilmClientGem)
        .add_gem(MaterialGem)
        .add_gem(AudioClientGem::silent());
    app.build().unwrap();
    let page = page(app.world().resource());
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/manual/parts.md");
    if std::env::var_os("UPDATE_MANUAL").is_some() {
        std::fs::write(&path, &page).unwrap();
    }
    let now = std::fs::read_to_string(&path).unwrap_or_default();
    // Git can change the ends of lines on Windows.
    assert!(
        now.replace('\r', "") == page,
        "docs/manual/parts.md is old: run UPDATE_MANUAL=1 cargo test -p ae-editor --test manual"
    );
}
