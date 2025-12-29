use std::{
    thread,
    time::{Duration, SystemTime},
};

use chrono::{DateTime, Utc};
use json_fix::fix_json_syntax;
use ollama_rs::{Ollama, generation::completion::request::GenerationRequest};
use serde::{Deserialize, Serialize};

mod error;
use error::Error;

mod context;
use context::Context;

mod commands;
use commands::*;

#[derive(Serialize, Clone, Debug)]
pub enum Event {
    Action(Action),
    Thought(Thought),
    TimeStep(SystemTime),
    UserMessage(String),
}

#[derive(Deserialize, Clone, Debug)]
#[serde(tag = "type")]
pub enum OutputEvent {
    COMMAND(Commands),
    THOUGHT(Thought),
}

#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct Thought {
    content: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct Action {
    pub command: Commands,
    pub result: CommandResult,
}

pub struct AppState {
    pub client: Ollama,
    pub model: String,
}

impl AppState {
    fn init() -> Self {
        let client = Ollama::new("http://localhost".to_string(), 11435);
        // let model = "Llama3.2:3B".to_string();
        // let model = "Gemma:7B".to_string();
        let model = "Llama3.1:8B".to_string();
        Self { client, model }
    }
}

async fn step(app_state: &AppState, context: Context) -> Result<Context, Error> {
    let now = SystemTime::now();
    let datetime: DateTime<Utc> = now.into();
    println!("\n\n===== New TimeStep: {} =====\n\n", datetime);

    let mut context = context;
    context.history.push(Event::TimeStep(now));

    let res = app_state
        .client
        .generate(GenerationRequest::new(
            app_state.model.clone(),
            context.generate_prompt(),
        ))
        .await;

    match res {
        Ok(res) => {
            println!("{}", res.response);
            let output_text = clean_output(res.response);
            let output: Result<OutputEvent, serde_json::Error> = serde_json::from_str(&output_text);
            let event = match output {
                Ok(output) => match output {
                    OutputEvent::THOUGHT(thought) => Some(Event::Thought(thought)),
                    OutputEvent::COMMAND(command) => Some(Event::Action(Action {
                        command: command.clone(),
                        result: command.execute(),
                    })),
                },
                Err(err) => {
                    eprintln!("Error: {}", err);
                    None
                }
            };
            if let Some(event) = event {
                context.history.push(event);
            }
            Ok(context)
        }
        Err(err) => {
            eprintln!("{:?}", err);
            Err(err.into())
        }
    }
}

fn sanitize_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());

    for c in input.chars() {
        match c {
            // Allowed whitespace in JSON text
            '\n' | '\r' | '\t' => out.push(c),

            // Disallow other control characters
            c if c.is_control() => {
                // drop it
            }

            _ => out.push(c),
        }
    }

    out
}

fn clean_output(output: String) -> String {
    let mut output = output;
    if let Some(clean) = output.strip_prefix("```json") {
        output = clean.to_string();
    }
    if let Some(clean) = output.strip_prefix("```") {
        output = clean.to_string();
    }
    if let Some(clean) = output.strip_suffix("```") {
        output = clean.to_string();
    }
    output
}

// fn handle_message(message: GenericMessage) -> String {
//     match message {
//         ::Request(_) => "Internal error, message received".to_string(),
//         GenericMessage::Answer(answer) => handle_command(answer.function),
//         GenericMessage::Error(error) => {
//             eprintln!("Error: {error}");
//             format!("Error: {}", error)
//         }
//     }
// }

// fn handle_command(command: Command) -> String {
//     match command {
//         Command::SAVE(save_command) => {}
//         Command::LOAD(load_command) => {
//             let client = redis::Client::open("redis://127.0.0.1/").unwrap();
//             let mut con = client.get_connection().unwrap();
//             // let value: String = con.get(load_command.name).unwrap();
//             format!("Value loaded: ")
//         }
//         Command::TALK(talk_command) => {
//             println!("Talking: {}", talk_command.text);
//             "Success".to_string()
//         }
//     }
// }

#[tokio::main]
async fn main() {
    let app_state = AppState::init();

    let mut context = Context::init();

    loop {
        context = step(&app_state, context).await.unwrap();

        // prompt = handle_message(answer);
        // prompt = "".to_string();
        // println!("\n{:?}\n", prompt);
        thread::sleep(Duration::from_secs(2));
    }
}
