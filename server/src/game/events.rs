use common::{
    character::CharacterHandler,
    network::events::ClientCommand,
    path_finding::{PathFinder, PathFindingStrategy},
    world::WorldMap,
    MapCoord, Position,
};

pub struct MonsterSpawn {
    pub map: MapCoord,
    pub monster_id: i32,
}

pub struct MonsterMove {
    pub identifier: String,
    pub destination: Position,
    pub map: MapCoord,
}

pub enum GameEvent {
    MonsterSpawn(MonsterSpawn),
    MonsterMove(MonsterMove),
}

pub trait HandleNetEvent {
    fn proceed<T: PathFindingStrategy>(
        &self,
        sender: String,
        world_map: &WorldMap,
        path_finder: &mut PathFinder<T>,
    );
}

impl HandleNetEvent for ClientCommand {
    fn proceed<T: PathFindingStrategy>(
        &self,
        sender: String,
        world_map: &WorldMap,
        path_finder: &mut PathFinder<T>,
    ) {
        let mut char_handler = CharacterHandler::new(&sender).unwrap();
        match self {
            ClientCommand::RequestPath(position, destination) => {
                let Ok(player_position) = char_handler.location() else {
                    tracing::error!("failed to retrieve player location");
                    return;
                };

                if player_position != *position {
                    tracing::error!("client and server player location mismatch");
                    // TODO: Send Update ?
                    return;
                }

                let Some(map) = world_map.atlas.get(&player_position.map) else {
                    tracing::error!(
                        "player map not found in world atlas: {:?}",
                        player_position.map
                    );
                    return;
                };

                // Compute authoritative A* path.
                match path_finder.compute(player_position.cell, *destination, &map.collider_map) {
                    true => {
                        // TODO: Evaluate if the end of the path lead to another map (map adjacency or portal)
                        // TODO: Launch player movements simulation
                        // TODO: Send AcceptedPath to the sender containing :
                        // - authoritative full path
                        // - Next map to reach at the end of the path (Optional)
                        // TODO: Broadcast movement event
                        // todo!("handle new path for player")
                    }
                    false => {
                        // TODO: Send RejectedPath to the sender
                        // todo!("Reject path to player")
                    }
                }
            }
        }
    }
}

pub struct EntityNetEvent {
    pub sender: String,
    pub event: ClientCommand,
}

impl EntityNetEvent {
    pub fn new(sender: String, event: ClientCommand) -> Self {
        Self { sender, event }
    }
}
