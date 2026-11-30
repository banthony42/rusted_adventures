use common::{
    entities::{
        model::EntityModel, monsters::MonsterType, player::PlayerType, traits::GameEntity,
        EntityType, ENTITY_MOVE_PROGRESS_PER_MS,
    },
    grpc_codegen::{entity::Family, Entity},
    network::conversion::NetConversionError,
    CellCoord, MapCoord, Orientation,
};
use graphics::{color, types::Color};

use crate::import::assets::{Animations, EntityAssets};

#[derive(Debug, thiserror::Error)]
pub enum EntityError {
    #[error("Can't retrieve class for Monster object.")]
    UnexpectedMonster,
}

/// User Interface version of an EntityModel
#[derive(Clone, PartialEq)]
pub struct UIEntityModel {
    pub real_position: CellCoord,
    pub map: MapCoord,
    pub render_offset: [f64; 2],
}

/// Entity data needed by the graphic client
#[derive(Debug, Clone)]
pub struct GraphicEntityModel {
    render_offset: [f64; 2],
    font_color: Color,
    cell_offset: CellCoord,
    state: Animations,
    step: f64,
    frame: u8,
    timer: u128,
    orientation: Orientation,
}

impl GraphicEntityModel {
    fn new(render_offset: [f64; 2], font_color: Color) -> Self {
        GraphicEntityModel {
            render_offset,
            font_color,
            cell_offset: CellCoord::default(),
            state: Animations::default(),
            orientation: Orientation::Est,
            timer: 0,
            frame: 0,
            step: 0.0,
        }
    }

    pub fn get_timer(&self) -> u128 {
        self.timer
    }

    pub fn set_timer(&mut self, timer: u128) {
        self.timer = timer;
    }

    pub fn get_frame(&self) -> usize {
        self.frame as usize
    }

    pub fn set_frame(&mut self, frame: u8) {
        self.frame = frame;
    }

    fn set_state(&mut self, state: Animations) {
        if self.state != state {
            self.state = state;
            self.frame = 0;
            self.timer = 0;
        }
    }

    pub fn font_color(&self) -> Color {
        self.font_color
    }

    pub fn render_offset(&self) -> [f64; 2] {
        self.render_offset
    }

    pub fn get_orientation(&self) -> &Orientation {
        &self.orientation
    }
}

#[derive(Debug, Clone)]
pub struct ClientEntity {
    pub entity: EntityType,
    pub graphic: GraphicEntityModel,
}

impl From<EntityType> for ClientEntity {
    fn from(value: EntityType) -> Self {
        match value {
            EntityType::Player(_) => ClientEntity {
                entity: value,
                graphic: GraphicEntityModel::new([0.0, 64.0], color::hex("0017ad")),
            },
            EntityType::Monster(_) => ClientEntity {
                entity: value,
                graphic: GraphicEntityModel::new([0.0, 0.0], color::hex("c5c9e8")),
            },
        }
    }
}

impl TryFrom<Entity> for ClientEntity {
    type Error = NetConversionError;

    fn try_from(value: Entity) -> Result<Self, Self::Error> {
        match value.family {
            None => Err(NetConversionError::MissingFamily),
            Some(Family::Class(_)) => Ok(ClientEntity::from(EntityType::Player(value.try_into()?))),
            Some(Family::Species(_)) => {
                Ok(ClientEntity::from(EntityType::Monster(value.try_into()?)))
            }
        }
    }
}

impl GameEntity for ClientEntity {
    fn model(&self) -> &EntityModel {
        self.entity.model()
    }

    fn model_mut(&mut self) -> &mut EntityModel {
        self.entity.model_mut()
    }
}

impl ClientEntity {
    pub fn class(&self) -> Result<&PlayerType, EntityError> {
        match &self.entity {
            EntityType::Monster(_) => Err(EntityError::UnexpectedMonster),
            EntityType::Player(player_type) => Ok(player_type),
        }
    }

    pub fn ui_model(&self) -> UIEntityModel {
        UIEntityModel {
            real_position: self.get_screen_pos(),
            map: self.entity.model().position.map,
            render_offset: self.graphic.render_offset(),
        }
    }

    pub fn get_screen_pos(&self) -> CellCoord {
        let cell = self.entity.model().position.cell;
        CellCoord {
            x: cell.x * 64 + self.graphic.cell_offset.x,
            y: cell.y * 64 + self.graphic.cell_offset.y,
        }
    }

    pub fn asset(&self) -> EntityAssets {
        match &self.entity {
            EntityType::Player(PlayerType::Mage(_)) => EntityAssets::Mage(self.graphic.state),
            EntityType::Player(PlayerType::Warrior(_)) => EntityAssets::Warrior(self.graphic.state),
            EntityType::Monster(MonsterType::Bouftou(_)) => {
                EntityAssets::Bouftou(self.graphic.state)
            }
            EntityType::Monster(MonsterType::Crabedoeuf(_)) => {
                EntityAssets::Crabedoeuf(self.graphic.state)
            }
        }
    }

    pub fn update(&mut self, delta_ts: u128) {
        let entity_model_mut = &mut self.entity.model_mut();
        let Some(path) = &mut entity_model_mut.path else {
            self.graphic.set_state(Animations::Idle);
            return;
        };

        self.graphic.set_state(Animations::Run);
        if let Some(target) = path.last() {
            // Compute unit vector (x and y could be 1, -1 or 0)
            let mut direction = *target - entity_model_mut.position.cell;
            if self.graphic.step > 1.0 {
                if let Some(cell) = path.pop() {
                    entity_model_mut.position.cell = cell;
                    self.graphic.cell_offset.x = 0;
                    self.graphic.cell_offset.y = 0;
                    self.graphic.step = 0.0;
                }
            } else {
                // Convert world grid coord to screen coordinates
                direction *= 64.0;
                self.graphic.cell_offset = CellCoord {
                    x: lerp(0.0, direction.x as f64, self.graphic.step) as i64,
                    y: lerp(0.0, direction.y as f64, self.graphic.step) as i64,
                };
                self.graphic.step += delta_ts as f64 * ENTITY_MOVE_PROGRESS_PER_MS;
            }

            match direction {
                dir if dir.x > 0 => self.graphic.orientation = Orientation::Est,
                dir if dir.x < 0 => self.graphic.orientation = Orientation::West,
                dir if dir.y > 0 => self.graphic.orientation = Orientation::South,
                dir if dir.y < 0 => self.graphic.orientation = Orientation::North,
                _ => {}
            }
        } else {
            // We failed to get last element, it mean path is empty
            entity_model_mut.path = None;
        }
    }
}

fn lerp(v0: f64, v1: f64, t: f64) -> f64 {
    (1.0 - t) * v0 + t * v1
}
