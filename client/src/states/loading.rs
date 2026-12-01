use core::panic;
use graphics::{clear, color};
use piston_window::*;
use rectangle::Shape;
use std::sync::Arc;
use std::sync::Mutex;
use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;
use tokio::time::{sleep, Duration};

use crate::states::GameData;
use crate::states::GameState;
use crate::states::StateFactory;
use crate::states::StateTransition;
use crate::tasks::task::TaskData;
use crate::tasks::task::TaskInterface;
use crate::ui::font::Font;
use common::constants::*;

use super::game::Game;
use super::login::Login;

pub enum LoadingNextState {
    Game,
    Login,
}

pub struct Loading {
    _rt: Runtime,
    timeout: u128,
    task: JoinHandle<()>,
    task_data: Arc<Mutex<TaskData>>,
    next_state: LoadingNextState,
    margin: Size,
    progress: u128,
    pub font: Font,
}

/*
** Loading state take the next state, an async task to run and a timeout
** This state launch the async task and display a progress bar at the same time.
** When the task is finished the state pass to next_state
*/
impl Loading {
    pub fn new(
        next_state: LoadingNextState,
        task: Box<dyn TaskInterface>,
        window: &mut PistonWindow,
    ) -> Self {
        let runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("Failed to get runtime.");

        let amt = task.get_shared_data();
        let timeout = task.get_timeout();

        let master_task = runtime.spawn(async move {
            tokio::select! {
                _ = async { sleep(Duration::from_millis(task.get_timeout())).await; } => {},
                _ = task.task() => {},
            };
        });

        Loading {
            _rt: runtime,
            task: master_task,
            task_data: amt,
            timeout: timeout as u128,
            progress: 0,
            next_state,
            font: Font::new(TITLE_FONT_SIZE).load(window),
            margin: Size {
                width: 0.0,
                height: 0.0,
            },
        }
    }
}

const TITLE: &str = "Loading";
const TITLE_FONT_SIZE: u32 = 28;
const PROGRESS_BAR_HEIGHT: f64 = WINDOW_HEIGHT as f64 / 2.0;
const LOGIN_TITLE_POS: [f64; 2] = [WINDOW_WIDTH_CENTER as f64, PROGRESS_BAR_HEIGHT - 20.0];

impl GameState for Loading {
    fn state_update(self: Box<Self>, window: &mut PistonWindow) -> StateTransition {
        // timeout + 100 => keep displaying progress bar during 100ms when it reached it's maximum
        if !self.task.is_finished() || self.progress < self.timeout + 100 {
            return StateTransition::Switch(self);
        }

        let task = self.task_data.lock().unwrap();
        let data = task.data.clone();

        let next_state = match task.success {
            false => StateFactory::<Login>::new(window, Some(data)),
            true => match self.next_state {
                LoadingNextState::Login => StateFactory::<Login>::new(window, Some(data)),
                LoadingNextState::Game => {
                    match StateFactory::<Game>::new(window, Some(data)) {
                        Ok(new_state) => new_state,
                        // On any error while creating the Game state
                        // Fallback to Login state with an error message.
                        Err(err) => StateFactory::<Login>::new(
                            window,
                            Some(vec![GameData::Message(err.to_string())]),
                        ),
                    }
                }
            },
        };

        StateTransition::Switch(next_state)
    }

    fn render(&mut self, evnt: &Event, window: &mut PistonWindow) {
        window.draw_2d(evnt, |_ctx, gl, _device| {
            clear(color::BLACK, gl);

            let rect = Rectangle::new([1.0; 4]).color(color::hex("2d2d2d"));
            let mut final_position = [0.0, 0.0, WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64];
            final_position[0] += self.margin.width;
            final_position[1] += self.margin.height;
            rect.draw(final_position, &_ctx.draw_state, _ctx.transform, gl);

            let width = 200.0;
            let height = 20.0;
            let mut rect = [
                self.margin.width + WINDOW_WIDTH_CENTER as f64 - width / 2.0,
                self.margin.height + WINDOW_HEIGHT as f64 / 2.0,
                width,
                height,
            ];

            // Draw progress bar background
            Rectangle::new([1.0; 4])
                .color(color::BLACK)
                .shape(Shape::Round(8.0, 32))
                .draw(rect, &_ctx.draw_state, _ctx.transform, gl);

            // Compute progress bar size according to the tasks progress
            let progress_width = (self.progress as f64 / self.timeout as f64).min(1.0) * width;
            rect[2] = progress_width;
            // Draw progress bar foreground
            if progress_width > 10.0 {
                Rectangle::new([1.0; 4])
                    .color(color::WHITE)
                    .shape(Shape::Round(8.0, 32))
                    .draw(rect, &_ctx.draw_state, _ctx.transform, gl);
            }
        });

        self.font.set_color(color::WHITE).render_centered(
            TITLE,
            evnt,
            window,
            [LOGIN_TITLE_POS[0], LOGIN_TITLE_POS[1]],
            &self.margin,
        );
    }

    fn update(&mut self, _delta_ts: u128) {
        if self.task.is_finished() {
            self.progress += _delta_ts * 20; // quickly increase progress bar to it's maximum
        } else {
            let task_data = self.task_data.lock().unwrap();
            let time_prog = self.timeout * task_data.step as u128 / (task_data.steps) as u128;
            if self.progress < time_prog {
                self.progress = time_prog;
            }
        }
    }

    fn resize_window(&mut self, args: &ResizeArgs) {
        let window_width = args.window_size[0];
        let window_height = args.window_size[1];
        self.margin = self.handle_resize(
            Size {
                width: window_width,
                height: window_height,
            },
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
        );
    }

    fn handle_resize(&mut self, new_size: Size, max_width: usize, max_height: usize) -> Size {
        let mut margin: Size = Size {
            width: 0.0,
            height: 0.0,
        };
        if new_size.width as usize >= max_width {
            margin.width = ((new_size.width as usize - max_width) / 2) as f64;
        } else {
            margin.width = 0.0;
        }

        if new_size.height as usize >= max_height {
            margin.height = ((new_size.height as usize - max_height) / 2) as f64;
        } else {
            margin.height = 0.0;
        }
        margin
    }

    fn get_font(&mut self) -> Vec<&mut Font> {
        vec![&mut self.font]
    }
}
