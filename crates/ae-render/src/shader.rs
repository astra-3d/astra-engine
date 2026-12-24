//! Shaders made of parts from several crates.
//!
//! WGSL has no imports. A crate that wants to share structs or functions exports a [`Wgsl`]
//! constant, and whoever needs it names it as a part. Cargo then takes care of versions, and
//! a part that does not exist is a compile error.
//!
//! All parts share one set of names, so shared parts should use specific ones.

use std::fmt::Write;

use crate::Gpu;

/// A piece of WGSL. Make one with [`wgsl!`](crate::wgsl).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wgsl {
    /// What messages call it.
    pub name: &'static str,
    /// The code.
    pub source: &'static str,
}

/// Includes a WGSL file as a [`Wgsl`]. The path is relative to the Rust file.
///
/// ```ignore
/// /// How grass bends in the wind.
/// pub const WIND: Wgsl = wgsl!("wind.wgsl");
///
/// let module = gpu.shader("grass", &[SCENE_WGSL, WIND, wgsl!("grass.wgsl")]);
/// ```
#[macro_export]
macro_rules! wgsl {
    ($path:literal) => {
        $crate::Wgsl {
            name: concat!(module_path!(), "/", $path),
            source: include_str!($path),
        }
    };
}

/// Joins the parts. Lines with `enable` have to come first in WGSL, so they move to the
/// first line, and empty lines take their places.
fn join(parts: &[Wgsl]) -> String {
    let is_enable = |line: &&str| line.trim_start().starts_with("enable ");
    let lines = || parts.iter().flat_map(|part| part.source.lines());
    let mut all: String = lines().filter(is_enable).collect();
    all.push('\n');
    for line in lines() {
        all += if is_enable(&line) { "" } else { line };
        all.push('\n');
    }
    all
}

/// The part and the line in it, for a line of the joined parts. Both count from 1.
fn origin(parts: &[Wgsl], line: usize) -> Option<(&Wgsl, usize)> {
    let mut line = line.checked_sub(2)?;
    for part in parts {
        let count = part.source.lines().count();
        if line < count {
            return Some((part, line + 1));
        }
        line -= count;
    }
    None
}

impl Gpu {
    /// Compiles a shader made of parts.
    ///
    /// # Panics
    ///
    /// If it has mistakes, naming the files and lines. wgpu's own message leaves those out.
    pub fn shader(&self, label: &str, parts: &[Wgsl]) -> wgpu::ShaderModule {
        let module = self.try_shader(label, parts, "");
        module.unwrap_or_else(|error| panic!("{error}"))
    }

    /// The same with one more part that was made while the program runs, and with what is wrong
    /// as a text.
    pub(crate) fn try_shader(
        &self,
        label: &str,
        parts: &[Wgsl],
        last: &str,
    ) -> Result<wgpu::ShaderModule, String> {
        let errors = self.device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl((join(parts) + last).into()),
            });
        let Some(error) = pollster::block_on(errors.pop()) else {
            return Ok(module);
        };
        let mut text = format!("the shader `{label}` has mistakes");
        for message in pollster::block_on(module.get_compilation_info()).messages {
            let line = message.location.map_or(0, |l| l.line_number as usize);
            let _ = match origin(parts, line) {
                Some((part, line)) => write!(text, "\n  {}:{line}: {}", part.name, message.message),
                None => write!(text, "\n  {}", message.message),
            };
        }
        Err(format!("{text}\n{error}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: Wgsl = Wgsl {
        name: "one",
        source: "// Shared.\nenable f16;\nconst A = 1u;\n",
    };
    const TWO: Wgsl = Wgsl {
        name: "two",
        // No line break at the end.
        source: "const B = A;\nconst C = B;",
    };

    #[test]
    fn enable_comes_first_and_lines_keep_their_numbers() {
        let parts = [ONE, TWO];
        let all = join(&parts);
        let lines: Vec<&str> = all.lines().collect();
        assert_eq!(lines[0], "enable f16;");
        assert!(!lines[1..].contains(&"enable f16;"));
        for (place, name, line) in [(4, "one", 3), (5, "two", 1), (6, "two", 2)] {
            let (part, found) = origin(&parts, place).unwrap();
            assert_eq!((part.name, found), (name, line));
            assert_eq!(lines[place - 1], part.source.lines().nth(line - 1).unwrap());
        }
        assert_eq!(origin(&parts, 1), None);
        assert_eq!(origin(&parts, 7), None);
    }

    #[test]
    #[should_panic(expected = "two:2:")]
    fn mistakes_name_the_file_and_the_line() {
        let Some(gpu) = Gpu::for_test() else {
            panic!("two:2: cannot be tested without a GPU");
        };
        let one = Wgsl {
            source: "const A = 1u;",
            ..ONE
        };
        let two = Wgsl {
            source: "const B = A;\nconst C = missing;",
            ..TWO
        };
        gpu.shader("test", &[one, two]);
    }
}
