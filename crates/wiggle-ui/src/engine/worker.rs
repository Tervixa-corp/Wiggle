//! Owns the OpenCode ACP child process off the UI thread.

use std::path::PathBuf;
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

use super::acp::{Engine, EngineEvent, PermissionChoice};

#[allow(dead_code)]
pub enum Command {
    Prompt {
        text: String,
        attachments: Vec<PathBuf>,
    },
    Cancel,
    AnswerPermission {
        request_id: u64,
        choice: PermissionChoice,
    },
    AnswerPermissionOption {
        request_id: u64,
        option_id: String,
    },
    ForkSession {
        session_id: String,
        cwd: PathBuf,
        model: Option<String>,
    },
    SetConfig {
        config_id: String,
        value: String,
    },
    NewSession {
        cwd: PathBuf,
        model: Option<String>,
    },
    LoadSession {
        session_id: String,
        cwd: PathBuf,
    },
    DeleteSession {
        session_id: String,
    },
    ListSessions {
        cwd: PathBuf,
    },
}

pub struct EngineWorker {
    commands: Sender<Command>,
    events: Arc<Mutex<Vec<EngineEvent>>>,
}

impl EngineWorker {
    pub fn start(workspace: PathBuf, model: Option<String>) -> EngineWorker {
        let (command_tx, command_rx) = channel::<Command>();
        let events = Arc::new(Mutex::new(Vec::new()));

        let queue = events.clone();
        std::thread::spawn(move || {
            let mut engine = match Engine::start(&workspace) {
                Ok(engine) => engine,
                Err(err) => {
                    queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::Failed(err));
                    return;
                }
            };

            if let Ok(sessions) = engine.list_sessions(&workspace) {
                queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionsListed(sessions));
            }

            match engine.new_session(&workspace) {
                Ok((session_id, mut config)) => {
                    if let Some(model) = model.as_deref() {
                        if let Ok(updated) = engine.set_model(model) {
                            if !updated.models.is_empty() {
                                config = updated;
                            } else {
                                config.current_model = model.to_string();
                            }
                        }
                    }
                    queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionReady {
                        session_id,
                        config,
                        replayed: false,
                    });
                }
                Err(err) => queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::Failed(err)),
            }

            loop {
                while let Some(event) = engine.try_event() {
                    let exited = matches!(event, EngineEvent::Exited);
                    queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(event);
                    if exited {
                        return;
                    }
                }
                match command_rx.recv_timeout(std::time::Duration::from_millis(40)) {
                    Ok(Command::Prompt { text, attachments }) => {
                        if let Err(err) = engine.prompt_with_attachments(&text, &attachments) {
                            queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::Failed(err));
                        }
                    }
                    Ok(Command::Cancel) => {
                        let _ = engine.cancel();
                    }
                    Ok(Command::AnswerPermission { request_id, choice }) => {
                        if let Err(err) = engine.answer_permission(request_id, choice) {
                            queue
                                .lock()
                                .unwrap()
                                .push(EngineEvent::Diagnostic(format!("permission · {err}")));
                        }
                    }
                    Ok(Command::AnswerPermissionOption {
                        request_id,
                        option_id,
                    }) => {
                        if let Err(err) = engine.answer_permission_option(request_id, &option_id) {
                            queue
                                .lock()
                                .unwrap()
                                .push(EngineEvent::Diagnostic(format!("question · {err}")));
                        }
                    }
                    Ok(Command::ForkSession {
                        session_id,
                        cwd,
                        model,
                    }) => {
                        let res = engine.fork_session(&session_id, &cwd).or_else(|_| {
                            engine.new_session(&cwd)
                        });
                        match res {
                            Ok((new_sid, mut config)) => {
                                if let Some(model) = model.as_deref() {
                                    if let Ok(updated) = engine.set_model(model) {
                                        if !updated.models.is_empty() {
                                            config = updated;
                                        }
                                    }
                                }
                                queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionReady {
                                    session_id: new_sid,
                                    config,
                                    replayed: false,
                                });
                            }
                            Err(err) => queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::Failed(err)),
                        }
                    }
                    Ok(Command::SetConfig { config_id, value }) => {
                        match engine.set_config_option(&config_id, &value) {
                            Ok(config) => {
                                if !config.models.is_empty()
                                    || !config.efforts.is_empty()
                                    || !config.modes.is_empty()
                                {
                                    queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::ConfigUpdated(config));
                                }
                            }
                            Err(err) => {
                                queue
                                    .lock()
                                    .unwrap()
                                    .push(EngineEvent::Diagnostic(format!("{config_id} · {err}")));
                            }
                        }
                    }
                    Ok(Command::NewSession { cwd, model }) => {
                        match engine.new_session(&cwd) {
                            Ok((session_id, mut config)) => {
                                if let Some(model) = model.as_deref() {
                                    if let Ok(updated) = engine.set_model(model) {
                                        if !updated.models.is_empty() {
                                            config = updated;
                                        }
                                    }
                                }
                                queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionReady {
                                    session_id,
                                    config,
                                    replayed: false,
                                });
                            }
                            Err(err) => queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::Failed(err)),
                        }
                        if let Ok(sessions) = engine.list_sessions(&cwd) {
                            queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionsListed(sessions));
                        }
                    }
                    Ok(Command::LoadSession { session_id, cwd }) => {
                        match engine.load_session(&session_id, &cwd) {
                            Ok(config) => {
                                // Drain any replayed notifications queued during load
                                while let Some(event) = engine.try_event() {
                                    queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(event);
                                }
                                queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionReady {
                                    session_id,
                                    config,
                                    replayed: true,
                                });
                            }
                            Err(err) => {
                                queue
                                    .lock()
                                    .unwrap()
                                    .push(EngineEvent::Diagnostic(format!("session load · {err}")));
                            }
                        }
                    }
                    Ok(Command::DeleteSession { session_id }) => {
                        let _ = engine.delete_session(&session_id);
                    }
                    Ok(Command::ListSessions { cwd }) => {
                        if let Ok(sessions) = engine.list_sessions(&cwd) {
                            queue.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).push(EngineEvent::SessionsListed(sessions));
                        }
                    }
                    Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                    Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
        });

        EngineWorker {
            commands: command_tx,
            events,
        }
    }

    pub fn prompt(&self, text: impl Into<String>, attachments: Vec<PathBuf>) {
        let _ = self.commands.send(Command::Prompt {
            text: text.into(),
            attachments,
        });
    }

    pub fn cancel(&self) {
        let _ = self.commands.send(Command::Cancel);
    }

    pub fn answer_permission(&self, request_id: u64, choice: PermissionChoice) {
        let _ = self
            .commands
            .send(Command::AnswerPermission { request_id, choice });
    }

    pub fn answer_permission_option(&self, request_id: u64, option_id: impl Into<String>) {
        let _ = self.commands.send(Command::AnswerPermissionOption {
            request_id,
            option_id: option_id.into(),
        });
    }

    pub fn fork_session(
        &self,
        session_id: impl Into<String>,
        cwd: PathBuf,
        model: Option<String>,
    ) {
        let _ = self.commands.send(Command::ForkSession {
            session_id: session_id.into(),
            cwd,
            model,
        });
    }

    pub fn set_config(&self, config_id: impl Into<String>, value: impl Into<String>) {
        let _ = self.commands.send(Command::SetConfig {
            config_id: config_id.into(),
            value: value.into(),
        });
    }

    pub fn new_session(&self, cwd: PathBuf, model: Option<String>) {
        let _ = self.commands.send(Command::NewSession { cwd, model });
    }

    pub fn load_session(&self, session_id: impl Into<String>, cwd: PathBuf) {
        let _ = self.commands.send(Command::LoadSession {
            session_id: session_id.into(),
            cwd,
        });
    }

    pub fn delete_session(&self, session_id: impl Into<String>) {
        let _ = self.commands.send(Command::DeleteSession {
            session_id: session_id.into(),
        });
    }

    #[allow(dead_code)]
    pub fn list_sessions(&self, cwd: PathBuf) {
        let _ = self.commands.send(Command::ListSessions { cwd });
    }

    pub fn drain(&self) -> Vec<EngineEvent> {
        let mut queue = self.events.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *queue)
    }
}
