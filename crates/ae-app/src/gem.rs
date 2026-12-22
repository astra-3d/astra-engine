//! Gems: optional packages that add a feature to a project.

use std::any::{TypeId, type_name};
use std::collections::BTreeMap;
use std::fmt;

use crate::App;

/// A package that adds a feature to a project.
///
/// A gem describes what it needs and what it adds. The application sorts gems by their
/// requirements, so the order in which a project lists them does not matter.
pub trait Gem: Send + Sync + 'static {
    /// The gem's name and version, usually [`gem_info!()`](crate::gem_info).
    fn info(&self) -> GemInfo;

    /// Names the gems that have to be present. They are built first.
    fn requires(&self, needs: &mut Requirements) {
        let _ = needs;
    }

    /// Adds systems, resources and entities to the application.
    ///
    /// Keep state in the application's world and never in a `static` or in the gem: later
    /// milestones run several worlds in one process and build each from the same gems.
    fn build(&self, app: &mut App);
}

/// The name and version of a gem.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GemInfo {
    /// The name of the gem's package.
    pub name: &'static str,
    /// The version of the gem's package.
    pub version: &'static str,
}

impl fmt::Display for GemInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.name, self.version)
    }
}

/// The [`GemInfo`] of the crate that calls it, from its `Cargo.toml`.
#[macro_export]
macro_rules! gem_info {
    () => {
        $crate::GemInfo {
            name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
        }
    };
}

/// The gems that a gem cannot work without.
#[derive(Default)]
pub struct Requirements {
    gems: Vec<GemType>,
}

impl Requirements {
    /// Requires the gem `G`.
    pub fn gem<G: Gem>(&mut self) -> &mut Self {
        self.gems.push(GemType::of::<G>());
        self
    }
}

/// A gem's type, with the name to show for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct GemType {
    id: TypeId,
    path: &'static str,
}

impl GemType {
    fn of<G: Gem>() -> Self {
        Self {
            id: TypeId::of::<G>(),
            path: type_name::<G>(),
        }
    }
}

/// A gem that a project has added.
pub(crate) struct AddedGem {
    kind: GemType,
    pub(crate) gem: Box<dyn Gem>,
}

impl AddedGem {
    pub(crate) fn new<G: Gem>(gem: G) -> Self {
        Self {
            kind: GemType::of::<G>(),
            gem: Box::new(gem),
        }
    }

    pub(crate) fn path(&self) -> &'static str {
        self.kind.path
    }
}

/// What is wrong with a project's list of gems. Everything is reported together.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GemErrors {
    /// Requirements that no added gem meets, as the gem that asks and the one it needs.
    pub missing: Vec<(&'static str, &'static str)>,
    /// Gems that were added more than once.
    pub duplicates: Vec<&'static str>,
    /// Gems that require each other in a circle, or require one that does.
    pub cycle: Vec<&'static str>,
    /// Gems added from inside [`Gem::build`], where it is too late to sort them.
    pub added_while_building: Vec<&'static str>,
}

impl GemErrors {
    pub(crate) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl fmt::Display for GemErrors {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the gems of this project do not fit together")?;
        for (gem, needs) in &self.missing {
            // The type path starts with the crate, whose package usually has hyphens.
            let package = needs.split("::").next().unwrap_or(needs).replace('_', "-");
            write!(
                f,
                "\n  {gem} needs {needs}, which was not added\
                 \n    in Cargo.toml:  cargo add {package}\
                 \n    in the App:     .add_gem({needs} ..)"
            )?;
        }
        for gem in &self.duplicates {
            write!(f, "\n  {gem} was added more than once")?;
        }
        if !self.cycle.is_empty() {
            write!(
                f,
                "\n  these gems require each other: {}",
                self.cycle.join(", ")
            )?;
        }
        for gem in &self.added_while_building {
            write!(
                f,
                "\n  {gem} was added inside Gem::build; name it in Gem::requires instead"
            )?;
        }
        Ok(())
    }
}

impl std::error::Error for GemErrors {}

/// Puts gems in the order to build them: requirements first, otherwise by type path, so
/// that the result does not depend on the order they were added in.
pub(crate) fn sort(mut gems: Vec<AddedGem>) -> Result<Vec<AddedGem>, GemErrors> {
    let mut errors = GemErrors::default();
    gems.sort_by_key(AddedGem::path);

    // By type and not by path: two versions of one crate share their paths.
    let mut seen: Vec<TypeId> = Vec::new();
    for gem in &gems {
        if seen.contains(&gem.kind.id) {
            if !errors.duplicates.contains(&gem.path()) {
                errors.duplicates.push(gem.path());
            }
        } else {
            seen.push(gem.kind.id);
        }
    }

    let mut needs = Vec::with_capacity(gems.len());
    for gem in &gems {
        let mut requirements = Requirements::default();
        gem.gem.requires(&mut requirements);
        for need in &requirements.gems {
            let missing = (gem.path(), need.path);
            if !seen.contains(&need.id) && !errors.missing.contains(&missing) {
                errors.missing.push(missing);
            }
        }
        needs.push(requirements.gems);
    }
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut waiting: BTreeMap<usize, (AddedGem, Vec<GemType>)> =
        gems.into_iter().zip(needs).enumerate().collect();
    let mut sorted: Vec<AddedGem> = Vec::with_capacity(waiting.len());
    while !waiting.is_empty() {
        let ready = waiting.iter().find_map(|(&i, (_, needs))| {
            needs
                .iter()
                .all(|need| sorted.iter().any(|done| done.kind.id == need.id))
                .then_some(i)
        });
        let Some(ready) = ready else {
            errors.cycle = waiting.values().map(|(gem, _)| gem.path()).collect();
            return Err(errors);
        };
        let (gem, _) = waiting.remove(&ready).expect("it was just found");
        sorted.push(gem);
    }
    Ok(sorted)
}

#[cfg(test)]
mod tests {
    use super::*;

    macro_rules! gems {
        ($($name:ident needs [$($need:ident),*];)*) => {$(
            struct $name;
            impl Gem for $name {
                fn info(&self) -> GemInfo {
                    gem_info!()
                }
                fn requires(&self, needs: &mut Requirements) {
                    let _ = &needs;
                    $(needs.gem::<$need>();)*
                }
                fn build(&self, _app: &mut App) {}
            }
        )*};
    }

    gems! {
        Alone needs [];
        Terrain needs [];
        Water needs [Terrain];
        Boats needs [Water, Terrain];
        Chicken needs [Egg];
        Egg needs [Chicken];
    }

    fn names(gems: &[AddedGem]) -> Vec<&'static str> {
        gems.iter()
            .map(|g| g.path().rsplit("::").next().unwrap())
            .collect()
    }

    #[test]
    fn requirements_come_first_in_any_order_of_adding() {
        let expected = ["Alone", "Terrain", "Water", "Boats"];
        let one = sort(vec![
            AddedGem::new(Boats),
            AddedGem::new(Water),
            AddedGem::new(Alone),
            AddedGem::new(Terrain),
        ]);
        let two = sort(vec![
            AddedGem::new(Terrain),
            AddedGem::new(Alone),
            AddedGem::new(Water),
            AddedGem::new(Boats),
        ]);
        assert_eq!(names(&one.ok().unwrap()), expected);
        assert_eq!(names(&two.ok().unwrap()), expected);
    }

    #[test]
    fn everything_wrong_is_reported_at_once() {
        let errors = sort(vec![
            AddedGem::new(Boats),
            AddedGem::new(Alone),
            AddedGem::new(Alone),
        ])
        .err()
        .unwrap();
        assert_eq!(errors.missing.len(), 2);
        assert_eq!(errors.duplicates.len(), 1);
        let text = errors.to_string();
        assert!(text.contains("Boats needs"), "{text}");
        assert!(text.contains("cargo add ae-app"), "{text}");
        assert!(text.contains("Alone was added more than once"), "{text}");
    }

    #[test]
    fn a_circle_is_an_error_and_not_a_hang() {
        let errors = sort(vec![
            AddedGem::new(Chicken),
            AddedGem::new(Egg),
            AddedGem::new(Alone),
        ])
        .err()
        .unwrap();
        assert_eq!(errors.cycle.len(), 2);
    }
}
