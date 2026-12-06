//! The preset scenes WiZ bulbs have built in.

use serde::{Deserialize, Serialize};

/// A preset scene, as offered to the user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneInfo {
    /// WiZ `sceneId`, sent in a set request's `scene` field.
    pub id: u16,
    /// Display name.
    pub name: String,
}

/// Scene ids and display names, in the WiZ app's order.
///
/// Rhythm (1000) is left out: it follows music through the WiZ app's
/// microphone and does nothing when set from here.
const SCENES: &[(u16, &str)] = &[
    (1, "Ocean"),
    (2, "Romance"),
    (3, "Sunset"),
    (4, "Party"),
    (5, "Fireplace"),
    (6, "Cozy"),
    (7, "Forest"),
    (8, "Pastel colors"),
    (9, "Wake up"),
    (10, "Bedtime"),
    (11, "Warm white"),
    (12, "Daylight"),
    (13, "Cool white"),
    (14, "Night light"),
    (15, "Focus"),
    (16, "Relax"),
    (17, "True colors"),
    (18, "TV time"),
    (19, "Plant growth"),
    (20, "Spring"),
    (21, "Summer"),
    (22, "Fall"),
    (23, "Deep dive"),
    (24, "Jungle"),
    (25, "Mojito"),
    (26, "Club"),
    (27, "Christmas"),
    (28, "Halloween"),
    (29, "Candlelight"),
    (30, "Golden white"),
    (31, "Pulse"),
    (32, "Steampunk"),
    (33, "Diwali"),
    (35, "Alarm"),
    (36, "Warm feeling"),
];

/// Returns every scene that can be set from this app.
pub fn scenes() -> Vec<SceneInfo> {
    SCENES
        .iter()
        .map(|&(id, name)| SceneInfo {
            id,
            name: name.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use wiz_lights_rs::SceneMode;

    use super::*;

    #[test]
    fn every_listed_scene_is_known_to_the_library() {
        for scene in scenes() {
            assert!(
                SceneMode::create(scene.id).is_some(),
                "scene {} ({}) is not a library SceneMode",
                scene.id,
                scene.name
            );
        }
    }

    #[test]
    fn scene_ids_are_unique() {
        let mut ids: Vec<u16> = scenes().iter().map(|scene| scene.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SCENES.len());
    }
}
