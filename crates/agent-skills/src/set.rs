//! A loaded, de-duplicated collection of skills.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use agent_core::{Skill, SkillId, ToolName};

use crate::{SkillError, SkillSpec};

/// Every skill the agent loaded, keyed and ordered by id.
#[derive(Debug, Clone, Default)]
pub struct SkillSet {
    skills: BTreeMap<SkillId, Skill>,
}

impl SkillSet {
    /// An empty set.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Load every `*.toml` file directly inside `dir`, in file-name order.
    pub fn load_dir(dir: &Path) -> Result<Self, SkillError> {
        let read = |source| SkillError::Read {
            path: dir.to_path_buf(),
            source,
        };
        let mut paths = Vec::new();
        for entry in fs::read_dir(dir).map_err(read)? {
            let path = entry.map_err(read)?.path();
            if path.extension().is_some_and(|ext| ext == "toml") {
                paths.push(path);
            }
        }
        paths.sort();

        let mut set = Self::new();
        for path in paths {
            let text = fs::read_to_string(&path).map_err(|source| SkillError::Read {
                path: path.clone(),
                source,
            })?;
            let origin = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            set.insert(SkillSpec::compile(&text, &origin)?)?;
        }
        Ok(set)
    }

    /// Add one skill; a repeated id is an error.
    pub fn insert(&mut self, skill: Skill) -> Result<(), SkillError> {
        let id = skill.id().clone();
        if self.skills.contains_key(&id) {
            return Err(SkillError::Duplicate { id: id.into() });
        }
        self.skills.insert(id, skill);
        Ok(())
    }

    /// The skill named `id`.
    #[must_use]
    pub fn get(&self, id: &SkillId) -> Option<&Skill> {
        self.skills.get(id)
    }

    /// Every skill, in id order.
    pub fn iter(&self) -> impl Iterator<Item = &Skill> {
        self.skills.values()
    }

    /// Number of skills.
    #[must_use]
    pub fn len(&self) -> usize {
        self.skills.len()
    }

    /// True when no skill is loaded.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.skills.is_empty()
    }

    /// Every tool any skill names, de-duplicated, in name order.
    #[must_use]
    pub fn tool_names(&self) -> Vec<ToolName> {
        let mut names: Vec<ToolName> = self
            .skills
            .values()
            .flat_map(|skill| skill.tools().iter().cloned())
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// The skills rendered as one preamble section for the model.
    #[must_use]
    pub fn preamble(&self) -> String {
        let mut text = String::new();
        for skill in self.skills.values() {
            text.push_str("## Skill: ");
            text.push_str(skill.title());
            text.push('\n');
            text.push_str(skill.instructions());
            text.push_str("\n\n");
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(id: &str) -> Result<Skill, SkillError> {
        let text = format!(
            "id = \"{id}\"\ntitle = \"T\"\ndescription = \"D\"\ninstructions = \"I\"\ntools = [\"clock_now\"]\n"
        );
        SkillSpec::compile(&text, "<inline>")
    }

    #[test]
    fn duplicate_id_is_rejected() -> Result<(), SkillError> {
        let mut set = SkillSet::new();
        set.insert(skill("a")?)?;
        assert!(matches!(
            set.insert(skill("a")?),
            Err(SkillError::Duplicate { .. })
        ));
        Ok(())
    }

    #[test]
    fn tool_names_are_deduplicated() -> Result<(), SkillError> {
        let mut set = SkillSet::new();
        set.insert(skill("a")?)?;
        set.insert(skill("b")?)?;
        assert_eq!(set.tool_names().len(), 1);
        assert!(set.preamble().contains("## Skill: T"));
        Ok(())
    }
}
