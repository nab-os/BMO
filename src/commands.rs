use kokoro_tiny::TtsEngine;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(tag = "type", content = "data")]
pub enum Commands {
    SAVE(SaveCommand),
    LOAD(LoadCommand),
    SPEAK(SpeakCommand),
}

impl Command for Commands {
    async fn execute(&self) -> CommandResult {
        match self {
            Commands::SAVE(save_command) => save_command.execute().await,
            Commands::LOAD(load_command) => load_command.execute().await,
            Commands::SPEAK(speak_command) => speak_command.execute().await,
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub enum CommandResult {
    SUCCESS(String),
    ERROR(String),
}

pub trait Command {
    async fn execute(&self) -> CommandResult;
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SaveCommand {
    pub name: String,
    pub value: String,
}

impl Command for SaveCommand {
    async fn execute(&self) -> CommandResult {
        let client = redis::Client::open("redis://127.0.0.1/").unwrap();
        let mut con = client.get_connection().unwrap();
        // con.set::<String, String, String>(save_command.name, save_command.value)
        // .unwrap();
        CommandResult::SUCCESS("Value saved with success".to_string())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct LoadCommand {
    pub name: String,
}

impl Command for LoadCommand {
    async fn execute(&self) -> CommandResult {
        let client = redis::Client::open("redis://127.0.0.1/").unwrap();
        let mut con = client.get_connection().unwrap();
        CommandResult::SUCCESS("Value loaded with success".to_string())
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SpeakCommand {
    pub text: String,
}

impl Command for SpeakCommand {
    async fn execute(&self) -> CommandResult {
        let mut tts = TtsEngine::new().await.unwrap();
        let audio = tts.synthesize(&self.text, Some("af_heart")).unwrap();

        tts.play(&audio, 0.8).unwrap(); // 80% volume
        CommandResult::SUCCESS("Value loaded with success".to_string())
    }
}
