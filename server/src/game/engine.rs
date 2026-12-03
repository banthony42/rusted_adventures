use std::{
    thread,
    time::{Duration, Instant},
};

use crate::game::{
    behaviour::BehaviourHandler,
    events::{EntityNetEvent, GameEvent, HandleNetEvent},
};

use super::spawner::Spawner;
use common::{
    constants::GAME_TICK,
    database::model::bestiary::PgSpecies,
    monster::MonsterHandler,
    path_finding::{astar::AStar, PathFinder, PathFindingStrategy},
    world::WorldMap,
    MapCoord,
};
use tokio::sync::mpsc::{self, error::TryRecvError, Receiver, Sender};

pub trait GameEngineComponent {
    fn update(
        &mut self,
        tick: Duration,
        handler: &mut MonsterHandler,
        tx: &Sender<GameEvent>,
        world_map: &WorldMap,
    );
}

pub struct GameEngine {
    world: WorldMap,
    path_finder: PathFinder<AStar>,
    gtx_to_net: Sender<GameEvent>,
    monster_handler: MonsterHandler,
    spawners: Vec<Spawner>,
    behaviours: BehaviourHandler,
    net_rx: Receiver<EntityNetEvent>,
}

impl GameEngine {
    pub fn new() -> (Self, Receiver<GameEvent>, Sender<EntityNetEvent>) {
        let (game_tx, game_rx) = mpsc::channel::<GameEvent>(10);
        let (net_tx, net_rx) = mpsc::channel::<EntityNetEvent>(10);
        (
            GameEngine {
                net_rx,
                world: WorldMap::new(),
                path_finder: PathFinder::new(AStar::new()),
                behaviours: BehaviourHandler::new(),
                gtx_to_net: game_tx,
                monster_handler: MonsterHandler::new(),
                spawners: vec![
                    Spawner::new(vec![PgSpecies::Bouftou], MapCoord { x: 0, y: 0 }),
                    Spawner::new(vec![PgSpecies::Crabedoeuf], MapCoord { x: 1, y: 0 }),
                ],
            },
            game_rx,
            net_tx,
        )
    }

    pub fn run(&mut self) {
        let mut previous = Instant::now();
        let mut accumulator = Duration::ZERO;

        loop {
            let now = Instant::now();
            accumulator += now - previous;
            previous = now;

            while accumulator >= GAME_TICK {
                // Handle NetworkEvent
                self.receive_events();
                // Update Game simulation
                self.update(GAME_TICK);
                // Broadcast to players

                accumulator -= GAME_TICK;
            }

            let sleep_time = GAME_TICK.saturating_sub(accumulator);

            if !sleep_time.is_zero() {
                thread::sleep(sleep_time);
            }
        }
    }

    fn receive_events(&mut self) {
        match self.net_rx.try_recv() {
            Ok(net) => net
                .event
                .proceed(net.sender, &self.world, &mut self.path_finder),
            Err(TryRecvError::Empty) => { /* Don't log on empty channel */ }
            Err(err) => {
                tracing::error!("WorldEngine: error trying to receive EntityNetEvent: {err}")
            }
        }
    }

    fn update(&mut self, tick: Duration) {
        for spawner in self.spawners.iter_mut() {
            spawner.update(
                tick,
                &mut self.monster_handler,
                &self.gtx_to_net,
                &self.world,
            );
        }
        self.behaviours.update(
            tick,
            &mut self.monster_handler,
            &self.gtx_to_net,
            &self.world,
        );
    }
}
