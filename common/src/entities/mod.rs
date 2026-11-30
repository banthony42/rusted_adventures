use crate::entities::{
    model::EntityModel, monsters::MonsterType, player::PlayerType, traits::GameEntity,
};

pub mod classes;
pub mod model;
pub mod monsters;
pub mod player;
pub mod traits;

pub const ENTITY_MOVE_DURATION_MS: f64 = 225.0;
pub const ENTITY_MOVE_PROGRESS_PER_MS: f64 = 1.0 / ENTITY_MOVE_DURATION_MS;

#[derive(Debug, Clone)]
pub enum EntityType {
    Player(PlayerType),
    Monster(MonsterType),
}

impl GameEntity for EntityType {
    fn model(&self) -> &EntityModel {
        match self {
            EntityType::Player(player) => player.model(),
            EntityType::Monster(monster) => monster.model(),
        }
    }

    fn model_mut(&mut self) -> &mut EntityModel {
        match self {
            EntityType::Player(player) => player.model_mut(),
            EntityType::Monster(monster) => monster.model_mut(),
        }
    }
}
