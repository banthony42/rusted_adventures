use std::{ops::Range, time::Duration};

use common::{
    database::model::{location::UpdateLocation, monster::Monster, EntityIdentifiable},
    monster::MonsterHandler,
    world::WorldMap,
    CellCoord, MapCoord, Orientation, Position,
};
use tokio::sync::mpsc::Sender;

use crate::game::{
    engine::GameEngineComponent,
    events::{MonsterMove, GameEvent},
};

type BehaviourTaskCallback =
    Box<dyn Fn(i32, &mut MonsterHandler, &Sender<GameEvent>, &WorldMap) -> bool + Send + 'static>;

const LOG_PREFIX: &str = "Server: WorldEngine: Behaviour:";
const MONSTER_PM: i64 = 5;

#[derive(Clone)]
enum BehaviourTaskInterval {
    Range(Range<u64>),
}

struct BehaviourTask {
    monster_id: i32,
    running: bool,
    timer: Duration,
    interval: BehaviourTaskInterval,
    callback: BehaviourTaskCallback,
}

impl BehaviourTask {
    fn new(
        monster_id: i32,
        callback: BehaviourTaskCallback,
        interval: BehaviourTaskInterval,
    ) -> Self {
        let mut task = BehaviourTask {
            monster_id,
            interval,
            timer: Duration::ZERO,
            running: true,
            callback,
        };
        task.reset_timer();
        task
    }

    fn reset_timer(&mut self) {
        self.timer = match self.interval.clone() {
            BehaviourTaskInterval::Range(range) => Duration::from_millis(rand::random_range(range)),
        }
    }

    fn execute(
        &mut self,
        handler: &mut MonsterHandler,
        world_tx: &Sender<GameEvent>,
        world_map: &WorldMap,
    ) {
        self.running = (self.callback)(self.monster_id, handler, world_tx, world_map);
        if self.running {
            self.reset_timer();
        }
    }
}

fn move_behaviour(
    monster_id: i32,
    handler: &mut MonsterHandler,
    world_tx: &Sender<GameEvent>,
    world_map: &WorldMap,
) -> bool {
    let monster = match Monster::read_info(&mut handler.connection, &monster_id) {
        Ok(info) => info,
        Err(e) => {
            tracing::error!("{LOG_PREFIX} Drop behaviour task for monster id: {monster_id}: {e}");
            return false;
        }
    };

    let m = MapCoord {
        x: monster.map.0 as i8,
        y: monster.map.1 as i8,
    };

    let Some(map_data) = world_map.atlas.get(&m) else {
        tracing::warn!("{LOG_PREFIX} Drop behaviour task for monster id: {monster_id}: {m:?} not found in atlas");
        return false;
    };

    let mut new_destination = CellCoord {
        x: monster.cell.0 as i64,
        y: monster.cell.1 as i64,
    };

    let mut last_orientation: Option<Orientation> = None;
    for _ in 0..MONSTER_PM {
        loop {
            let orientation = loop {
                match rand::random::<Orientation>() {
                    pick if last_orientation.is_none() => break pick,
                    // We don't want the entity to go back (should not be the invert of the last)
                    pick if last_orientation.is_some_and(|inner| inner.invert() != pick) => {
                        break pick
                    }
                    _ => { /* pick is same from the last loop, retry */ }
                }
            };
            let step = match orientation {
                Orientation::North => CellCoord { x: 0, y: -1 },
                Orientation::Est => CellCoord { x: 1, y: 0 },
                Orientation::South => CellCoord { x: 0, y: 1 },
                Orientation::West => CellCoord { x: -1, y: 0 },
            };
            let cell = (new_destination + step).limit();
            if map_data
                .collider_map
                .is_not_collider(cell.y as usize, cell.x as usize)
            {
                last_orientation = Some(orientation);
                new_destination = cell;
                break;
            }
        }
    }

    let new_loc = UpdateLocation {
        map: monster.map,
        cell: new_destination.into(),
    };

    // We accept that players who appear on the map
    // will see the monster directly at its new location,
    // while players already on the map will see the monster move to a new location

    if let Err(err) = handler.update_location(monster.entity_id, new_loc) {
        tracing::error!(
            "{LOG_PREFIX} Drop behaviour task for monster id: {monster_id}: Update location: {err}",
        );
        return false;
    }

    // send MonsterMove event through tx
    let move_event = GameEvent::MonsterMove(MonsterMove {
        identifier: monster.identifier(),
        destination: Position {
            map: monster.map.into(),
            cell: new_destination,
        },
        map: monster.map.into(),
    });

    if let Err(err) = world_tx.blocking_send(move_event) {
        tracing::error!("{LOG_PREFIX} Fail to send WorldEvent: MonsterMove: {err}");
    }
    // Return true, therefore this behaviour never stop
    // It will be dropped when the associated monster disappear from database
    true
}

pub struct BehaviourHandler {
    tasks: Vec<BehaviourTask>,
    timer: Duration,
    rate: Duration,
}

impl BehaviourHandler {
    pub fn new() -> Self {
        BehaviourHandler {
            rate: Duration::from_secs(10),
            tasks: Vec::new(),
            timer: Duration::ZERO,
        }
    }

    fn add(&mut self, new_task: BehaviourTask) {
        self.tasks.push(new_task);
    }

    fn task_exist_with(&self, monster_id: i32) -> bool {
        self.tasks
            .iter()
            .any(|task| monster_id.eq(&task.monster_id))
    }
}

impl GameEngineComponent for BehaviourHandler {
    fn update(
        &mut self,
        tick: Duration,
        handler: &mut MonsterHandler,
        tx: &Sender<GameEvent>,
        world_map: &WorldMap,
    ) {
        // Periodically load Monsters from DB
        // Create behaviours (timer + callback) for each monster.id
        if self.timer > self.rate {
            if let Ok(monsters) = Monster::read_all(&mut handler.connection) {
                // Drop all BehaviourTask associated to inexistant monster id in DB
                self.tasks.retain(|task| {
                    monsters
                        .iter()
                        .any(|monster| monster.id.eq(&task.monster_id))
                });

                // Create Move BehaviourTask for each monster id not already registered
                for monster in monsters.iter() {
                    if !self.task_exist_with(monster.id) {
                        self.add(BehaviourTask::new(
                            monster.id,
                            Box::new(move_behaviour),
                            BehaviourTaskInterval::Range(4000..8000),
                        ));
                    }
                }
            }
            self.timer = Duration::ZERO;
        } else {
            self.timer += tick;
        }

        for task in self.tasks.iter_mut() {
            if task.timer == Duration::ZERO {
                task.execute(handler, tx, world_map);
            } else {
                task.timer = task.timer.saturating_sub(tick);
            }
        }
        // Drop all finished BehaviourTasks
        self.tasks.retain(|task| task.running);
    }
}
