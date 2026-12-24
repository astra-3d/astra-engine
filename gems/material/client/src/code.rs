//! Nodes whose WGSL is in a file of the project, or comes from a gem.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::ops::Range;

use astra_engine_client::render::SURFACE_WGSL;
use astra_engine_client::render::wgpu::naga;
use naga::{ScalarKind, TypeInner};

use crate::Mistake;
use crate::compile::{FRAME_WGSL, LIBRARY};
use crate::nodes::{Holds, Input, Output, Unlinked};

/// Functions that compare a pixel with those beside it, so that they do not work for corners.
const PIXELS: &[&str] = &[
    "look_up",
    "dpdx",
    "dpdy",
    "dpdxFine",
    "dpdyFine",
    "dpdxCoarse",
    "dpdyCoarse",
    "fwidth",
    "fwidthFine",
    "fwidthCoarse",
    // Those of the library that use them.
    "noise",
    "bent",
    "bent_by",
    "raised",
    "sunk",
    "varied",
    "scattered",
    "three_sides",
];
/// Functions that only a see-through surface has.
const BEHIND: &[&str] = &["gap", "picture_behind"];

/// The last function of a WGSL file, as a node.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Code {
    pub name: String,
    pub about: String,
    text: String,
    /// The names in the file that others could have too, by their places in the text.
    own: Vec<Range<usize>>,
    function: String,
    /// What it takes, or none for the pixel itself.
    takes: Vec<Option<Takes>>,
    gives: Vec<Gives>,
    pub needs: Vec<&'static str>,
    /// It works for corners too.
    pub is_for_corners: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Takes {
    key: String,
    name: String,
    holds: Holds,
    default: Default,
}

#[derive(Clone, Debug, PartialEq)]
enum Default {
    Numbers(Vec<f32>),
    Code(&'static str),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
struct Gives {
    key: String,
    name: String,
    holds: Holds,
    code: String,
}

impl Code {
    /// Reads a file.
    pub fn read(file: &str, text: &str) -> Result<Self, Mistake> {
        let mistake = |text: String| Mistake { node: None, text };
        let words = words(text);
        let library: String = LIBRARY.replace("//# ", "// ");
        let before = format!("{}\n{FRAME_WGSL}\n{library}\n", SURFACE_WGSL.source);
        let whole = format!("{before}{text}");
        let above = before.matches('\n').count() as u32;
        let place = |place: Option<naga::SourceLocation>| match place {
            Some(place) if place.line_number > above => {
                format!("line {}: ", place.line_number - above)
            }
            _ => String::new(),
        };
        let module = naga::front::wgsl::parse_str(&whole).map_err(|error| {
            let line = place(error.location(&whole));
            mistake(format!("{line}{}", error.message()))
        })?;
        let flags = naga::valid::ValidationFlags::all();
        let mut check = naga::valid::Validator::new(flags, naga::valid::Capabilities::all());
        check.validate(&module).map_err(|error| {
            let line = place(error.location(&whole));
            let mut text = error.as_inner().to_string();
            let mut source = std::error::Error::source(error.as_inner());
            while let Some(inner) = source {
                _ = write!(text, ": {inner}");
                source = inner.source();
            }
            mistake(format!("{line}{text}"))
        })?;
        if !module.entry_points.is_empty()
            || !module.global_variables.is_empty()
            || !module.overrides.is_empty()
        {
            let text = "it can only have functions, structs and constants";
            return Err(mistake(text.into()));
        }
        // The last one that is written in the file itself.
        let own = module.functions.iter().filter_map(|(handle, function)| {
            let place = module.functions.get_span(handle).to_range()?;
            (place.start >= before.len()).then_some((place.start, function))
        });
        let last = own.max_by_key(|(start, _)| *start);
        let Some((_, function)) = last else {
            return Err(mistake("it has no function".into()));
        };
        let holds = |handle: naga::Handle<naga::Type>| {
            let made = &module.types[handle];
            Some(match (&made.inner, made.name.as_deref()) {
                (TypeInner::Scalar(s), _) if s.kind == ScalarKind::Float => Holds::Wide(1),
                (TypeInner::Scalar(s), _) if s.kind == ScalarKind::Uint => Holds::Texture,
                (TypeInner::Vector { size, scalar }, _) if scalar.kind == ScalarKind::Float => {
                    Holds::Wide(*size as u8)
                }
                (TypeInner::Struct { .. }, Some("Surface")) => Holds::Look,
                _ => return None,
            })
        };
        let preset = presets(text);
        let mut takes = Vec::new();
        for argument in &function.arguments {
            let key = argument.name.clone().unwrap_or_default();
            if module.types[argument.ty].name.as_deref() == Some("Pixel") {
                takes.push(None);
                continue;
            }
            let Some(holds) = holds(argument.ty) else {
                let text = format!(
                    "\"{key}\" has to be f32, vec2f, vec3f or vec4f, u32 for a texture, Surface or Pixel"
                );
                return Err(mistake(text));
            };
            let own = preset.iter().find(|(name, _)| *name == key);
            let default = match (own, key.as_str(), holds) {
                (_, _, Holds::Texture | Holds::Look) => Default::Nothing,
                (Some((_, numbers)), ..) => Default::Numbers(numbers.clone()),
                (None, "uv", Holds::Wide(2)) => Default::Code("at.uv"),
                (None, "normal", Holds::Wide(3)) => Default::Code("at.normal"),
                (None, "place", Holds::Wide(3)) => Default::Code("at.world"),
                _ => Default::Numbers(vec![0.0]),
            };
            takes.push(Some(Takes {
                name: said(&key),
                key,
                holds,
                default,
            }));
        }
        let Some(result) = &function.result else {
            return Err(mistake("its last function has no result".into()));
        };
        let gives = if let Some(holds) = holds(result.ty) {
            vec![Gives {
                key: "out".into(),
                name: "Result".into(),
                holds,
                code: "{it}".into(),
            }]
        } else if let TypeInner::Struct { members, .. } = &module.types[result.ty].inner {
            let each = members.iter().map(|member| {
                let key = member.name.clone().unwrap_or_default();
                let holds = holds(member.ty).filter(|h| *h != Holds::Texture);
                let holds = holds
                    .ok_or_else(|| mistake(format!("\"{key}\" of the result has to be numbers")))?;
                Ok(Gives {
                    name: said(&key),
                    holds,
                    code: format!("{{it}}.{key}"),
                    key,
                })
            });
            each.collect::<Result<_, Mistake>>()?
        } else {
            return Err(mistake("its result has to be numbers".into()));
        };
        let called: BTreeSet<&str> = words.iter().map(|w| &text[w.clone()]).collect();
        let needs = needs(&called);
        let has = |names: &[&str]| names.iter().any(|name| called.contains(name));
        let (is_for_corners, is_behind) = (!has(PIXELS) && !has(BEHIND), has(BEHIND));
        let mut needs: Vec<_> = needs.into_iter().collect();
        if is_behind {
            needs.push("behind");
        }
        let stem = file.rsplit('/').next().unwrap_or(file);
        Ok(Self {
            name: said(stem.split('.').next().unwrap_or(stem)),
            about: about(text),
            own: own_names(text, &words),
            function: function.name.clone().unwrap_or_default(),
            text: text.to_owned(),
            takes,
            gives,
            needs,
            is_for_corners,
        })
    }

    /// The text with names that no other file has, as several can be in one shader.
    pub fn text(&self, prefix: &str) -> String {
        let mut text = String::with_capacity(self.text.len() + 256);
        let mut end = 0;
        for place in &self.own {
            text += &self.text[end..place.start];
            text += prefix;
            end = place.start;
        }
        text += &self.text[end..];
        text.push('\n');
        text
    }

    /// How it is called.
    pub fn call(&self, prefix: &str) -> String {
        let all = self.takes.iter().map(|takes| match takes {
            Some(takes) => format!("{{{}}}", takes.key),
            None => "at".into(),
        });
        let all: Vec<_> = all.collect();
        format!("{prefix}{}({})", self.function, all.join(", "))
    }

    pub fn inputs(&self) -> Vec<Input<'_>> {
        let all = self.takes.iter().flatten().map(|takes| Input {
            key: &takes.key,
            name: &takes.name,
            holds: takes.holds,
            unlinked: match &takes.default {
                Default::Numbers(all) => Unlinked::Numbers(all),
                Default::Code(code) => Unlinked::Code(code),
                Default::Nothing => Unlinked::Nothing,
            },
        });
        all.collect()
    }

    pub fn outputs(&self) -> Vec<Output<'_>> {
        let all = self.gives.iter().map(|gives| Output {
            key: &gives.key,
            name: &gives.name,
            holds: gives.holds,
            code: &gives.code,
        });
        all.collect()
    }
}

/// `how_deep` as "How deep".
fn said(key: &str) -> String {
    let text = key.replace(['_', '-'], " ");
    let mut all = text.chars();
    let first = all.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(all).collect()
}

/// What the lines at the top say.
fn about(text: &str) -> String {
    let lines = text.lines().map_while(|line| line.strip_prefix("//"));
    let lines = lines.filter(|line| !line.starts_with('='));
    let lines: Vec<_> = lines.map(str::trim).filter(|l| !l.is_empty()).collect();
    lines.join(" ")
}

/// What inputs have without a link: lines such as `//= size 0.5`.
fn presets(text: &str) -> Vec<(&str, Vec<f32>)> {
    let lines = text.lines().filter_map(|l| l.trim().strip_prefix("//="));
    let read = lines.filter_map(|line| {
        let (name, numbers) = line.trim().split_once(char::is_whitespace)?;
        let numbers: Result<Vec<f32>, _> = numbers.split(',').map(|n| n.trim().parse()).collect();
        Some((name, numbers.ok()?))
    });
    read.collect()
}

/// Where the words of WGSL are, without comments.
fn words(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        if rest.starts_with(b"//") {
            at += rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            let mut deep = 0;
            while at < bytes.len() {
                if bytes[at..].starts_with(b"/*") {
                    deep += 1;
                    at += 2;
                } else if bytes[at..].starts_with(b"*/") {
                    deep -= 1;
                    at += 2;
                    if deep == 0 {
                        break;
                    }
                } else {
                    at += 1;
                }
            }
        } else if is_letter(rest[0]) || rest[0].is_ascii_digit() {
            let long = rest
                .iter()
                .position(|b| !is_letter(*b) && !b.is_ascii_digit());
            let long = long.unwrap_or(rest.len());
            if is_letter(rest[0]) {
                found.push(at..at + long);
            }
            at += long;
        } else {
            at += 1;
        }
    }
    found
}

/// Everything that is no plain ASCII can be part of a name.
fn is_letter(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || !byte.is_ascii()
}

/// Every place of a name that the file gives to a function, a struct or a constant.
fn own_names(text: &str, words: &[Range<usize>]) -> Vec<Range<usize>> {
    let is_word = |word: &str| ["fn", "struct", "const", "alias"].contains(&word);
    // Constants inside of functions are renamed as well, which changes nothing.
    let pairs = words.windows(2).filter(|p| is_word(&text[p[0].clone()]));
    let names: BTreeSet<&str> = pairs.map(|p| &text[p[1].clone()]).collect();
    let is_own = |place: &&Range<usize>| {
        let is_member = text[..place.start].trim_end().ends_with('.');
        names.contains(&text[(*place).clone()]) && !is_member
    };
    words.iter().filter(is_own).cloned().collect()
}

fn names_in(text: &str) -> BTreeSet<&str> {
    words(text).into_iter().map(|place| &text[place]).collect()
}

/// The parts of the library that have these functions, and what those need.
fn needs(called: &BTreeSet<&str>) -> BTreeSet<&'static str> {
    let parts = LIBRARY.split("//# ").skip(1);
    let parts = parts.filter_map(|part| part.split_once('\n'));
    let parts: Vec<_> = parts
        .map(|(name, code)| {
            let functions = code.split("fn ").skip(1);
            let functions = functions.filter_map(|f| Some(f.split_once('(')?.0));
            let functions: Vec<&str> = functions.collect();
            (name.trim(), functions, names_in(code))
        })
        .collect();
    let mut found = BTreeSet::new();
    let mut open: Vec<&BTreeSet<&str>> = vec![called];
    while let Some(called) = open.pop() {
        for (name, functions, own) in &parts {
            if functions.iter().any(|f| called.contains(f)) && found.insert(*name) {
                open.push(own);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIPPLES: &str = "// Rings on water.
//= size 0.5
const FAST = 3.0;
fn ring(a: f32) -> f32 { return sin(a * FAST); } // ring
fn ripples(at: Pixel, uv: vec2f, size: f32) -> f32 {
    return ring(length(uv) * size + at.time) * noise(at.world, 1.0);
}";

    #[test]
    fn the_last_function_is_the_node() {
        let code = Code::read("materials/water_ripples.wgsl", RIPPLES).unwrap();
        assert_eq!(code.name, "Water ripples");
        assert_eq!(code.about, "Rings on water.");
        assert_eq!(code.call("a_"), "a_ripples(at, {uv}, {size})");
        let inputs = code.inputs();
        assert_eq!(inputs[0].unlinked, Unlinked::Code("at.uv"));
        assert_eq!(inputs[1].unlinked, Unlinked::Numbers(&[0.5]));
        assert!(code.needs.contains(&"noise"));
        assert!(!code.is_for_corners);
        let text = code.text("a_");
        assert!(text.contains("fn a_ring(a: f32) -> f32 { return sin(a * a_FAST); } // ring"));
        assert!(text.contains("noise(at.world"));
    }

    #[test]
    fn mistakes_have_their_line() {
        let wrong = |text: &str| Code::read("a.wgsl", text).unwrap_err().text;
        assert!(wrong("fn a() -> f32 {\n    return b;\n}").starts_with("line 2: "));
        assert!(wrong("fn a() -> f32 {\n    return vec2f();\n}").starts_with("line "));
        assert!(wrong("fn a(b: mat3x3f) -> f32 { return 1.0; }").contains("\"b\""));
        assert!(wrong("// nothing").contains("no function"));
        let bound = "@group(0) @binding(0) var a: sampler; fn b() -> f32 { return 1.0; }";
        assert!(wrong(bound).contains("only have functions"));
    }
}
