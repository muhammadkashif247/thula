//! Loads `config/sounds.json` (SPEC section 6).

use std::{collections::HashSet, fs, path::Path};

use anyhow::{bail, Context};
use thulla_protocol::SoundDef;

pub fn load(path: &Path) -> anyhow::Result<Vec<SoundDef>> {
    let text = fs::read_to_string(path)
        .with_context(|| format!("reading sounds config {}", path.display()))?;
    parse(&text).with_context(|| format!("parsing sounds config {}", path.display()))
}

pub fn parse(text: &str) -> anyhow::Result<Vec<SoundDef>> {
    let sounds: Vec<SoundDef> = serde_json::from_str(text)?;
    let mut seen = HashSet::new();
    for s in &sounds {
        if !seen.insert(s.id.as_str()) {
            bail!("duplicate sound id {}", s.id);
        }
    }
    Ok(sounds)
}

#[cfg(test)]
mod tests {
    use thulla_protocol::Pack;

    use super::*;

    #[test]
    fn repo_config_parses() {
        let sounds = parse(include_str!("../../../config/sounds.json")).unwrap();
        assert_eq!(sounds.len(), 13);
        assert_eq!(sounds[0].id, "fahhh");
        assert_eq!(sounds.iter().filter(|s| s.pack == Pack::Adult).count(), 1);
        assert_eq!(sounds.last().unwrap().id, "tmkb");
    }

    #[test]
    fn duplicate_ids_rejected() {
        let text = r#"[
          {"id":"a","label":"A","file":"/a.mp3","pack":"classic"},
          {"id":"a","label":"A2","file":"/a2.mp3","pack":"classic"}
        ]"#;
        assert!(parse(text).is_err());
    }
}
