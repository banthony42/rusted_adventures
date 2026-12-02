use std::collections::{HashMap, VecDeque};

use piston::{Button, MouseButton, Size};
use piston_window::PistonWindow;

use crate::{
    entities::{
        client::EntityClientError,
        model::{ClientEntity, UIEntityModel},
    },
    states::game::GameCredentials,
    ui::font::Font,
    world::{MapData, World},
};

use super::{client::EntityClient, view::EntityView};

use common::{
    constants::*,
    entities::{player::PlayerType, traits::GameEntity},
    network::events::ServerEvent,
    path_finding::{astar::AStar, PathFinder, PathFindingStrategy},
    CellCoord, MapCoord,
};

// TODO: Ensure all channels used are handling correctly Disconnected Error

pub struct EntityController {
    player: ClientEntity,
    entities: Vec<ClientEntity>, // TODO: change collection to HashMap id:entity
    path_finder: PathFinder<AStar>,
    view: EntityView,
    mouse_pos: [f64; 2],
    pub margin: Size,
    client: EntityClient,
    client_messages: VecDeque<ServerEvent>,
}

impl EntityController {
    pub fn new(
        credentials: GameCredentials,
        player: ClientEntity,
        entities: Vec<ClientEntity>,
        window: &mut PistonWindow,
    ) -> Self {
        let mut client = EntityClient::new(credentials);
        client.run();

        EntityController {
            client,
            client_messages: VecDeque::default(),
            entities,
            player,
            mouse_pos: [0.0, 0.0],
            path_finder: PathFinder::new(AStar::new()),
            view: EntityView::new(window),
            margin: Size {
                width: 0.0,
                height: 0.0,
            },
        }
    }

    pub fn font(&mut self) -> Vec<&mut Font> {
        self.view.font()
    }

    pub fn player_map(&self) -> MapCoord {
        self.player.model().position.map
    }

    /// Foreach entities handled in this controller, gather data for interface rendering.
    ///
    /// This function is best effort, if a data can't be retrieve for an entity
    /// then it will be no entry in the HashMap for this entity.
    pub fn entities_ui_models(&self) -> HashMap<String, UIEntityModel> {
        let mut ui_models =
            HashMap::from([(self.player.model().name().clone(), self.player.ui_model())]);

        for entity in self.entities.iter() {
            ui_models.insert(entity.model().name().clone(), entity.ui_model());
        }

        ui_models
    }

    pub fn render(&mut self, evnt: &piston::Event, window: &mut PistonWindow) {
        self.view.render(evnt, window, &self.player);
        self.entities.iter().for_each(|entity| {
            self.view.render(evnt, window, entity);
        });
    }

    pub fn fixed_update(&mut self, delta_ts: u128, world: &World) {
        while let Some(message) = self.client_messages.pop_front() {
            match message {
                ServerEvent::Spawn(entity_type) => self.entities.push(entity_type.into()),
                ServerEvent::Despawn(uuid) => self.entities.retain(|e| !e.model().uuid().eq(&uuid)),
                ServerEvent::Move(uuid, position) => {
                    self.entities
                        .iter_mut()
                        .filter(|entity| uuid.eq(entity.model().uuid()))
                        // Set a new destination therefore the new path will be compute at the next update call
                        .for_each(|entity| {
                            let Some(map) = world.world.get(&position.map) else {
                                return;
                            };

                            if self.path_finder.compute(
                                entity.model().position.cell,
                                position.cell,
                                &map.collider_map,
                            ) {
                                entity.model_mut().path = Some(self.path_finder.get_path());
                            }
                        });
                }
                ServerEvent::AcceptedPath(seq, positions) => todo!(),
            }
        }

        self.player.update(delta_ts);
        self.entities.iter_mut().for_each(|entity| {
            entity.update(delta_ts);
        });
    }

    pub fn update(&mut self, delta_ts: u128, world: &World) {
        // Read server events from client channels, store it to be processed in fixed_update
        match self.client.receive_events() {
            Ok(server_event) => self.client_messages.push_back(server_event),
            Err(EntityClientError::CommunicationBreak) => self.client.run(),
            Err(EntityClientError::NoEvent) => {}
        }

        self.view.update(delta_ts, &mut self.player);

        self.entities.iter_mut().for_each(|entity| {
            self.view.update(delta_ts, entity);
        });
    }

    pub fn resize(&mut self, margin: &Size) {
        self.margin = *margin;
        self.view.resize(margin);
    }

    pub fn mouse_cursor_args(&mut self, args: &[f64; 2]) {
        self.mouse_pos = *args;
    }

    pub fn key_press(&mut self, args: &Button, world: &HashMap<MapCoord, MapData>) {
        if let &Button::Keyboard(key) = args {
            // Call simple gRPC to request server on spell launch
            // succeess -> feedback or simulate spell
            // failure -> feedback
            match key {
                piston::Key::D1 => match self.player.class() {
                    Ok(PlayerType::Mage(m)) => m.classes.fireball(),
                    Ok(PlayerType::Warrior(w)) => w.classes.charge(),
                    Err(err) => println!("{err}"),
                },
                piston::Key::D2 => match self.player.class() {
                    Ok(PlayerType::Mage(m)) => m.classes.ice_trap(),
                    Ok(PlayerType::Warrior(w)) => w.classes.absorption(),
                    Err(err) => println!("{err}"),
                },
                _ => {}
            }
        }

        if let Button::Mouse(MouseButton::Left) = args {
            let mouse_x = (self.mouse_pos[0] - self.margin.width) as i64;
            let mouse_y = (self.mouse_pos[1] - self.margin.height) as i64;

            if !MAP_WIDTH_RANGE.contains(&mouse_x) || !MAP_HEIGHT_RANGE.contains(&mouse_y) {
                return;
            }

            let destination = CellCoord {
                x: mouse_x / 64,
                y: mouse_y / 64,
            }
            .limit();
            let position = self.player.model().position.clone();
            if let Some(map_data) = world.get(&position.map) {
                if self
                    .path_finder
                    .compute(position.cell, destination, &map_data.collider_map)
                {
                    // Request server with new destination
                    if self.client.request_path(position, destination).is_err() {
                        self.client.run();
                    }

                    // Meanwhile, set computed path to start the move animation (client prediction)
                    self.player.model_mut().path = Some(self.path_finder.get_path());
                }
            }
        }
    }
}
