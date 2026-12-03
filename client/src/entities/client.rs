use common::constants::SERVER_ENDPOINT;
use common::grpc_codegen::rpg_entity_client::RpgEntityClient;
use common::grpc_codegen::server_entity_event::Event::AcceptedPath;
use common::grpc_codegen::{ClientEntityEvent, ServerEntityEvent};

use common::network::conversion::{IntoClientEntityEvent, NetConversionError};
use common::network::events::{ClientCommand, EntityEventSequences, EventKind, ServerEvent};
use common::{CellCoord, Position};
use std::error::Error;
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};
use tokio::select;
use tokio::sync::mpsc::error::{SendError, TryRecvError, TrySendError};
use tokio::sync::mpsc::{self, Receiver, Sender};
use tokio::time::sleep;
use tokio_stream::wrappers::ReceiverStream;
use tonic::metadata::MetadataValue;
use tonic::transport::Endpoint;
use tonic::{Request, Response, Status, Streaming};

use crate::states::game::GameCredentials;

type ResponseStreamingServerEntityEvent = Response<Streaming<ServerEntityEvent>>;

#[derive(Debug, thiserror::Error)]
enum CommunicationError {
    #[error("Entity client event to stream: {0}")]
    EventError(#[from] NetConversionError),

    #[error("Entity client EventBus gRPC error: {0}")]
    Status(#[from] tonic::Status),

    #[error("Entity client EventBus gRPC stream closed by the server.")]
    StreamClosed,

    #[error("Entity client channel toward controller closed. (receiver)")]
    ReceiverFromClientClosed,

    #[error("Entity client channel toward server stream closed.")]
    SenderToStreamClosed(#[from] SendError<ClientEntityEvent>),

    #[error("Entity client channel toward server stream closed.")]
    SenderFromClientClosed(#[from] TrySendError<ClientCommand>),

    #[error("Entity client channel toward controller closed. (sender)")]
    SenderToClientClosed(#[from] SendError<ServerEvent>),

    #[error("Entity client channel toward controller is missing.")]
    MissingSenderToClient,
}

#[derive(Debug, thiserror::Error)]
pub enum EntityClientError {
    #[error("Client channels or server stream was closed.")]
    CommunicationBreak,

    #[error("No event received from server.")]
    NoEvent,
}

pub struct EntityClient {
    _runtime: Runtime,
    credentials: GameCredentials,
    client_tx: Option<Sender<ClientCommand>>,
    server_rx: Option<Receiver<ServerEvent>>,
}

impl EntityClient {
    pub fn new(credentials: GameCredentials) -> Self {
        let _runtime = Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("Fail to invoke async context.");

        Self {
            _runtime,
            credentials,
            client_tx: None,
            server_rx: None,
        }
    }

    /// Spawn a task that connect to the server and handle communication.
    ///
    /// Then bi-directional communication is available done thanks to:
    ///
    /// `EntityClient::send_event` allow caller to send message to server.
    ///
    /// `EntityClient::receive_events` allow caller to get message from server.
    pub fn run(&mut self) {
        let credentials = self.credentials.clone();
        let (client_tx, mut client_rx) = mpsc::channel::<ClientCommand>(10);
        let (server_tx, server_rx) = mpsc::channel::<ServerEvent>(10);

        let connection_loop = async move {
            loop {
                println!("EntityClient: EntityEventBus: try to connect ...");
                if let Ok((stream_tx, response)) = Self::connect(credentials.clone()).await {
                    println!("EntityClient: EntityEventBus connection succeed.");
                    let mut stream = response.into_inner();
                    let mut sequences = EntityEventSequences::default();
                    loop {
                        let result = select! {
                            event = stream.message() => {
                                match event {
                                    Ok(Some(event)) => Self::server_messages(&sequences, event, &server_tx).await,
                                    Ok(None) => Err(CommunicationError::StreamClosed),
                                    Err(err) => Err(CommunicationError::Status(err)),
                                }
                            },
                            event = client_rx.recv() => {
                                match event {
                                    Some(event) => Self::client_messages(&mut sequences, &stream_tx, event).await,
                                    None => Err(CommunicationError::ReceiverFromClientClosed),
                                }
                            }
                        };

                        match result {
                            // If stream to server closed, just end the loop to trigger re-connection
                            Err(CommunicationError::StreamClosed) => break,
                            // If a channel is closed end the whole task, new task need to be spawned
                            Err(CommunicationError::SenderToStreamClosed(_)) => return,
                            Err(CommunicationError::ReceiverFromClientClosed) => return,
                            _ => {}
                        }
                    }
                    println!("Client: EntityController: EntityEventBus: connection failed.");
                }
                // The EntityEventBus connexion has failed, or has been shutdown
                // Wait some time before trying to reconnect
                sleep(Duration::from_millis(5000)).await;
            }
        };
        self._runtime.spawn(connection_loop);
        self.client_tx = Some(client_tx);
        self.server_rx = Some(server_rx);
    }

    pub fn receive_events(&mut self) -> Result<ServerEvent, EntityClientError> {
        if let Some(server_rx) = &mut self.server_rx {
            return match server_rx.try_recv() {
                Ok(event) => Ok(event),
                Err(TryRecvError::Empty) => Err(EntityClientError::NoEvent),
                Err(TryRecvError::Disconnected) => {
                    // Channel to receive from server stream is break, user need to call Self::run again
                    self.server_rx = None;
                    self.client_tx = None;
                    Err(EntityClientError::CommunicationBreak)
                }
            };
        }
        Err(EntityClientError::CommunicationBreak)
    }

    pub fn request_path(
        &mut self,
        location: Position,
        destination: CellCoord,
    ) -> Result<(), EntityClientError> {
        self.send_event(ClientCommand::RequestPath(location, destination))
            .map_err(|_| {
                self.server_rx = None;
                self.client_tx = None;
                EntityClientError::CommunicationBreak
            })
    }

    fn send_event(&self, event: ClientCommand) -> Result<(), CommunicationError> {
        if let Some(client_tx) = &self.client_tx {
            return Ok(client_tx.try_send(event)?);
        }
        Err(CommunicationError::MissingSenderToClient)
    }

    async fn server_messages(
        sequences: &EntityEventSequences,
        server_event: ServerEntityEvent,
        controller: &Sender<ServerEvent>,
    ) -> Result<(), CommunicationError> {
        match server_event.event {
            Some(AcceptedPath(ref accepted_path)) => {
                if accepted_path.sequence_number < sequences.get(EventKind::RequestPath) {
                    // When client-side sequence number is higher than this request
                    // it mean this AcceptedPath is outdated, we can ignore it.
                    return Ok(());
                }
                controller.send(server_event.event.try_into()?).await?;
            }
            Some(sevent) => {
                controller.send(sevent.try_into()?).await?;
            }
            None => {}
        }

        Ok(())
    }

    async fn client_messages(
        sequences: &mut EntityEventSequences,
        stream_tx: &Sender<ClientEntityEvent>,
        event: ClientCommand,
    ) -> Result<(), CommunicationError> {
        stream_tx.send(event.into_net_event(sequences)?).await?;
        Ok(())
    }

    async fn connect(
        credentials: GameCredentials,
    ) -> Result<
        (
            Sender<ClientEntityEvent>,
            ResponseStreamingServerEntityEvent,
        ),
        Box<dyn Error + Send + Sync>,
    > {
        let endpoint = Endpoint::from_static(SERVER_ENDPOINT).connect().await?;

        let mut client = RpgEntityClient::with_interceptor(
            endpoint,
            Self::auth_interceptor(credentials.login, credentials.token),
        );

        // Pass the channel rx therefore we can easily write to the stream using tx
        let (tx, rx) = mpsc::channel::<ClientEntityEvent>(10);
        let response = client.entity_event_bus(ReceiverStream::new(rx)).await?;

        Ok((tx, response))
    }

    fn auth_interceptor(
        login: String,
        token: String,
    ) -> impl Fn(tonic::Request<()>) -> Result<tonic::Request<()>, Status> {
        move |mut req: Request<()>| -> Result<Request<()>, Status> {
            let login_md: MetadataValue<_> = login
                .parse()
                .map_err(|err| Status::invalid_argument(format!("Login: {}", err)))?;

            let token_md: MetadataValue<_> = token
                .parse()
                .map_err(|err| Status::invalid_argument(format!("Token: {}", err)))?;

            req.metadata_mut().insert("login", login_md);
            req.metadata_mut().insert("authorization", token_md);
            Ok(req)
        }
    }
}
