use std::time::Duration;

use common::{
    database::model::{bestiary::PgSpecies, monster::Monster},
    monster::MonsterHandler,
    world::WorldMap,
    CellCoord, MapCoord,
};
use rand::seq::IndexedRandom;
use tokio::sync::mpsc::Sender;

use crate::game::{
    engine::GameEngineComponent,
    events::{MonsterSpawn, GameEvent},
};

const LOG_PREFIX: &str = "Server: WorldEngine: Spawner: ";

struct SpawnOrder {
    species: PgSpecies,
    running: bool,
    timer: Duration,
}

impl SpawnOrder {
    fn spawn_time(&self) -> Duration {
        match self.species {
            PgSpecies::Bouftou => Duration::from_secs(60),
            PgSpecies::Crabedoeuf => Duration::from_secs(30),
        }
    }

    fn spawn(
        &mut self,
        handler: &mut MonsterHandler,
        map: MapCoord,
        tx: &Sender<GameEvent>,
        world_map: &WorldMap,
    ) -> bool {
        let Some(map_data) = world_map.atlas.get(&map) else {
            tracing::warn!("{LOG_PREFIX} MonsterSpawn: {map:?} not found in atlas");
            return false;
        };

        let cell = CellCoord::random_not_collider(&map_data.collider_map);
        match handler.create(&self.species, map, cell) {
            Ok(monster) => {
                self.running = false;
                let mob_spawn_event = GameEvent::MonsterSpawn(MonsterSpawn {
                    map,
                    monster_id: monster.id,
                });
                if let Err(err) = tx.blocking_send(mob_spawn_event) {
                    tracing::error!("{LOG_PREFIX} Fail to send WorldEvent: MonsterSpawn: {err}");
                }
                return true;
            }
            Err(err) => tracing::error!(
                "{LOG_PREFIX} Fail to create monster: {:?} at {map:?} : {err}",
                self.species
            ),
        }
        false
    }
}

const SPAWNER_UPDATE_RATE: Duration = Duration::from_secs(10);

pub struct Spawner {
    species: Vec<PgSpecies>,
    map: MapCoord,
    number: usize,
    update_timer: Duration,
    spawn_orders: Vec<SpawnOrder>,
}

impl Spawner {
    pub fn new(species: Vec<PgSpecies>, map: MapCoord) -> Self {
        assert!(!species.is_empty());
        Self {
            species,
            map,
            number: 4,
            update_timer: Duration::ZERO,
            spawn_orders: Vec::new(),
        }
    }

    fn update_spawn_orders(&mut self, handler: &mut MonsterHandler) {
        // Foreach missing monsters on map, that is not already tracked in spawn_orders list,
        // choose randomly a monster and add it to the spawn_orders
        if let Ok(monsters) = Monster::read_all_by_map(&mut handler.connection, self.map.into()) {
            let missing = self
                .number
                .saturating_sub(monsters.len())
                .saturating_sub(self.spawn_orders.len());
            // Even if several monsters are missing, only spawn one
            // to create delay between each spawn
            if missing > 0 {
                match self.species.choose(&mut rand::rng()) {
                    None => tracing::warn!("{LOG_PREFIX} Failed to randomly choose species"),
                    Some(species) => {
                        let order = SpawnOrder {
                            species: *species,
                            timer: Duration::ZERO,
                            running: true,
                        };
                        tracing::info!(
                            "{LOG_PREFIX} {:?} will spawn in {}s",
                            order.species,
                            order.spawn_time().as_secs()
                        );
                        self.spawn_orders.push(order);
                    }
                }
            }
        }
    }
}

impl GameEngineComponent for Spawner {
    fn update(
        &mut self,
        tick: Duration,
        handler: &mut MonsterHandler,
        tx: &Sender<GameEvent>,
        world_map: &WorldMap,
    ) {
        if self.update_timer > SPAWNER_UPDATE_RATE {
            self.update_timer = Duration::ZERO;
            self.update_spawn_orders(handler);
        } else {
            self.update_timer += tick;
        }
        // Update all spawn orders timer, and, when timer is reached
        // spawn the associated monster on the map
        for order in self.spawn_orders.iter_mut() {
            if order.timer > order.spawn_time() {
                order.spawn(handler, self.map, tx, world_map);
            } else {
                order.timer += tick;
            }
        }
        // Drop all outdated orders
        self.spawn_orders.retain(|order| order.running);
    }
}
