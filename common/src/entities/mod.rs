use crate::entities::{
    model::EntityModel, monsters::MonsterType, player::PlayerType, traits::GameEntity,
};

pub mod classes;
pub mod model;
pub mod monsters;
pub mod player;
pub mod traits;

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
