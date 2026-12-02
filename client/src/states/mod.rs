pub mod game;
pub mod loading;
pub mod login;

use std::{fmt::Display, marker::PhantomData};

use piston_window::*;

use crate::{
    chat::controller::ChatController,
    entities::{controller::EntityController, model::ClientEntity},
    states::{
        game::{Game, GameCredentials},
        loading::{Loading, LoadingNextState},
        login::Login,
    },
    tasks::task::TaskInterface,
    ui::font::Font,
};

#[derive(Clone)]
pub enum GameData {
    Login(String),
    Token(String),
    Message(String),
    Player(ClientEntity),
    Entities(Vec<ClientEntity>),
}

pub enum StateTransition {
    Switch(Box<dyn GameState>),
}

pub trait GameComponent {
    fn get_font(&mut self) -> Vec<&mut Font>;

    fn render(&mut self, evnt: &Event, window: &mut PistonWindow);
    fn update(&mut self, _delta_ts: u128) {}
    fn fixed_update(&mut self, _delta_ts: u128) {}
    fn key_press(&mut self, _args: &Button) {}
    fn key_release(&mut self, _args: &Button) {}
    fn text_input(&mut self, _args: &String) {}
    fn mouse_cursor_args(&mut self, _args: &[f64; 2]) {}
    fn mouse_scroll_args(&mut self, _args: &[f64; 2]) {}
    fn resize_window(&mut self, args: &ResizeArgs);

    fn handle_resize(new_size: [f64; 2], max_width: usize, max_height: usize) -> Size
    where
        Self: Sized,
    {
        Size {
            width: (new_size[0] as usize).saturating_sub(max_width) as f64 / 2.0,
            height: (new_size[1] as usize).saturating_sub(max_height) as f64 / 2.0,
        }
    }

    /// Submits all text commands to be rendered.
    /// Not calling this function may result in text rendered partially.
    ///
    /// According to flush documentation:
    ///
    /// Calling flush too often however will result in a performance hit. It is generally recommended to call flush once per frame, when all draw calls have been made.
    fn font_flush(&mut self, evnt: &Event, window: &mut PistonWindow) {
        window.draw_2d(evnt, |_, _, device| {
            self.get_font()
                .iter_mut()
                .for_each(|f| f.get().factory.encoder.flush(device));
        });
    }
}

pub trait GameState: GameComponent {
    fn state_update(self: Box<Self>, window: &mut PistonWindow) -> StateTransition;
}

pub enum GameStateError {
    GameData,
    Credential,
    PlayerData,
}

impl Display for GameStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GameStateError::GameData => {
                write!(f, "Can't enter Game without game data.")
            }
            GameStateError::Credential => {
                write!(f, "Can't enter Game without credential.")
            }
            GameStateError::PlayerData => {
                write!(f, "Can't enter Game without player data.")
            }
        }
    }
}

pub enum StateFactoryError {
    FailToCreateState(GameStateError),
}

impl Display for StateFactoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StateFactoryError::FailToCreateState(err) => {
                write!(f, "State creation failed: {}", err)
            }
        }
    }
}

pub struct StateFactory<T>
where
    T: GameState,
{
    __unused: PhantomData<T>,
}

// Factory state Code common to all states
impl<T> StateFactory<T>
where
    T: GameState,
{
    fn init_state(state: &mut T, window: &mut PistonWindow) {
        state.resize_window(&ResizeArgs {
            window_size: window.size().into(),
            draw_size: window.draw_size().into(),
        });
    }
}

impl StateFactory<Login> {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(window: &mut PistonWindow, game_data: Option<Vec<GameData>>) -> Box<dyn GameState> {
        let message: Option<String> = match game_data {
            None => None,
            Some(gd) => Some(
                gd.iter()
                    .filter_map(|e| match e {
                        GameData::Message(msg) => Some(msg.clone()),
                        _ => None,
                    })
                    .collect::<Vec<String>>()
                    .join("\n"),
            ),
        };

        let mut new_state = Login::new(window, message);
        Self::init_state(&mut new_state, window);
        Box::new(new_state)
    }
}

impl StateFactory<Loading> {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(
        window: &mut PistonWindow,
        next_state: LoadingNextState,
        task: Box<dyn TaskInterface>,
    ) -> Box<dyn GameState> {
        let mut new_state = Loading::new(next_state, task, window);
        Self::init_state(&mut new_state, window);
        Box::new(new_state)
    }
}

impl StateFactory<Game> {
    #[allow(clippy::new_ret_no_self)]
    pub fn new(
        window: &mut PistonWindow,
        game_data: Option<Vec<GameData>>,
    ) -> Result<Box<dyn GameState>, StateFactoryError> {
        let Some(game_data) = game_data else {
            return Err(StateFactoryError::FailToCreateState(
                GameStateError::GameData,
            ));
        };

        let mut login: Option<String> = None;
        let mut token: Option<String> = None;
        let mut player: Option<ClientEntity> = None;
        let mut entities: Option<Vec<ClientEntity>> = None;

        game_data.into_iter().for_each(|gd| match gd {
            GameData::Login(l) => login = Some(l.to_owned()),
            GameData::Token(t) => token = Some(t.to_owned()),
            GameData::Player(p) => player = Some(p),
            GameData::Entities(e) => entities = Some(e),
            _ => {}
        });

        let (Some(login), Some(token)) = (login, token) else {
            return Err(StateFactoryError::FailToCreateState(
                GameStateError::Credential,
            ));
        };

        let Some(player) = player else {
            return Err(StateFactoryError::FailToCreateState(
                GameStateError::PlayerData,
            ));
        };

        // Allow the game state to run without entities
        // Therefore the entities list will be populated with events receive from the server
        let entities = entities.unwrap_or_default();
        let credz = GameCredentials { login, token };
        let ent_ctl = EntityController::new(credz.clone(), player, entities, window);
        let chat_ctl = ChatController::new(credz.clone(), window);

        let mut new_state = Game::new(window, credz, chat_ctl, ent_ctl);
        Self::init_state(&mut new_state, window);
        Ok(Box::new(new_state))
    }
}
