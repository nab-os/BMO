use std::{thread, time::Duration};

use json_fix::fix_json_syntax;
use ollama_rs::{Ollama, generation::completion::request::GenerationRequest};
use redis::Commands;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug)]
enum Command {
    SAVE(SaveCommand),
    LOAD(LoadCommand),
    TALK(TalkCommand),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct SaveCommand {
    name: String,
    value: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct LoadCommand {
    name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct TalkCommand {
    text: String,
}

#[derive(Serialize, Debug)]
struct FullPrompt {
    pre_prompt: String,
    functions: Vec<Command>,
    history: Vec<GenericMessage>,
    prompt: String,
}

#[derive(Serialize, Clone, Debug)]
struct PromptInit {
    pre_prompt: String,
    functions: Vec<Command>,
    history: Vec<GenericMessage>,
}

#[derive(Serialize, Clone, Debug)]
enum GenericMessage {
    Request(String),
    Answer(Answer),
    Error(String),
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Answer {
    function: Command,
}

#[derive(Clone, Debug)]
struct Context {
    client: Ollama,
    model: String,
    prompt_init: PromptInit,
}

#[derive(thiserror::Error, Debug)]
pub enum Error {
    #[error("{0}")]
    OllamaError(#[from] ollama_rs::error::OllamaError),
    #[error("{0}")]
    SerdeError(#[from] serde_json::Error),

    #[error("Internal Error: {0}")]
    Internal(String),
}

fn init_context() -> Context {
    let ollama = Ollama::new("http://localhost".to_string(), 11435);
    // let model = "Llama3.2:3B".to_string();
    // let model = "Gemma:7B".to_string();
    let model = "Llama3.1:8B".to_string();

    let pre_prompt = "Please answer only in json format and satisfying this json schema:
```json
{
  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",
  \"title\": \"Answer\",
  \"type\": \"object\",
  \"required\": [\"function\"],
  \"additionalProperties\": false,
  \"properties\": {
    \"function\": {
      \"oneOf\": [
        {
          \"type\": \"object\",
          \"required\": [\"SAVE\"],
          \"additionalProperties\": false,
          \"properties\": {
            \"SAVE\": {
              \"type\": \"object\",
              \"required\": [\"name\", \"value\"],
              \"additionalProperties\": false,
              \"properties\": {
                \"name\": { \"type\": \"string\" },
                \"value\": { \"type\": \"string\" }
              }
            }
          }
        },
        {
          \"type\": \"object\",
          \"required\": [\"LOAD\"],
          \"additionalProperties\": false,
          \"properties\": {
            \"LOAD\": {
              \"type\": \"object\",
              \"required\": [\"name\"],
              \"additionalProperties\": false,
              \"properties\": {
                \"name\": { \"type\": \"string\" }
              }
            }
          }
        },
        {
          \"type\": \"object\",
          \"required\": [\"TALK\"],
          \"additionalProperties\": false,
          \"properties\": {
            \"TALK\": {
              \"type\": \"object\",
              \"required\": [\"text\"],
              \"additionalProperties\": false,
              \"properties\": {
                \"text\": { \"type\": \"string\" }
              }
            }
          }
        }
      ]
    }
  }
}
```
Output MUST validate against the schema.
You MUST output exactly one JSON value and nothing else.

The output MUST be valid JSON according to RFC 8259 and parsable by Rust serde_json.

Rules (MANDATORY):
- Do NOT include any text before or after the JSON.
- Do NOT use markdown or code blocks.
- All strings MUST be valid JSON strings.
- Escape all special characters correctly:
  - Newlines as \n
  - Tabs as \t
  - Quotes as \"
- Do NOT include raw control characters (U+0000 to U+001F).
- Do NOT include comments.
- Do NOT include trailing commas.
- Do NOT include NaN, Infinity, or undefined.

If the content would normally contain multiple lines, represent line breaks using \n inside strings.
Be sure to check if there is enough closing braces.

Before outputting, internally validate that the JSON is syntactically valid.
If you cannot comply with the schema, output this exact JSON instead:

{\"error\":\"invalid_output\"}

Please call only one function in your answer.
You can use functions defined in the 'functions' field.
If you just want to answer, use the 'talk' function."
        .to_string();

    let functions = vec![
        Command::SAVE(SaveCommand {
            name: "value name to save".to_string(),
            value: "value to save".to_string(),
        }),
        Command::LOAD(LoadCommand {
            name: "value name to load".to_string(),
        }),
        Command::TALK(TalkCommand {
            text: "text".to_string(),
        }),
    ];
    Context {
        client: ollama,
        model,
        prompt_init: PromptInit {
            pre_prompt,
            functions,
            history: vec![],
        },
    }
}

fn generate_full_prompt(context: &Context, prompt: String) -> FullPrompt {
    FullPrompt {
        functions: context.prompt_init.functions.clone(),
        pre_prompt: context.prompt_init.pre_prompt.clone(),
        history: context.prompt_init.history.clone(),
        prompt,
    }
}

async fn send_request(
    context: &mut Context,
    full_prompt: FullPrompt,
) -> Result<GenericMessage, Error> {
    println!("Sending:\n{}", full_prompt.prompt);
    let text_prompt = serde_json::to_string(&full_prompt).unwrap();
    context
        .prompt_init
        .history
        .push(GenericMessage::Request(full_prompt.prompt));

    let res = context
        .client
        .generate(GenerationRequest::new(context.model.clone(), text_prompt))
        .await;

    match res {
        Ok(res) => {
            println!("{}", res.response);
            let answer: Result<Answer, serde_json::Error> =
                serde_json::from_str(&clean_output(res.response));
            match answer {
                Ok(answer) => {
                    context
                        .prompt_init
                        .history
                        .push(GenericMessage::Answer(answer.clone()));
                    Ok(GenericMessage::Answer(answer))
                }
                Err(err) => {
                    context
                        .prompt_init
                        .history
                        .push(GenericMessage::Error(err.to_string()));
                    eprintln!("{:?}", err);
                    Ok(GenericMessage::Error(err.to_string()))
                }
            }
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
    let mut output = sanitize_json(&output);
    if let Some(clean) = output.strip_prefix("```json") {
        output = clean.to_string();
    }
    if let Some(clean) = output.strip_prefix("```") {
        output = clean.to_string();
    }
    if let Some(clean) = output.strip_suffix("```") {
        output = clean.to_string();
    }
    output = fix_json_syntax(&output).fixed;
    output
}

fn handle_message(message: GenericMessage) -> String {
    match message {
        GenericMessage::Request(_) => "Internal error, message received".to_string(),
        GenericMessage::Answer(answer) => handle_command(answer.function),
        GenericMessage::Error(error) => {
            eprintln!("Error: {error}");
            format!("Error: {}", error)
        }
    }
}

fn handle_command(command: Command) -> String {
    match command {
        Command::SAVE(save_command) => {
            let client = redis::Client::open("redis://127.0.0.1/").unwrap();
            let mut con = client.get_connection().unwrap();
            con.set::<String, String, String>(save_command.name, save_command.value)
                .unwrap();
            "Value saved with success.".to_string()
        }
        Command::LOAD(load_command) => {
            let client = redis::Client::open("redis://127.0.0.1/").unwrap();
            let mut con = client.get_connection().unwrap();
            let value: String = con.get(load_command.name).unwrap();
            format!("Value loaded: {}", &value)
        }
        Command::TALK(talk_command) => {
            println!("Talking: {}", talk_command.text);
            "Success".to_string()
        }
    }
}

#[tokio::main]
async fn main() {
    let mut context = init_context();

    let mut prompt = "Could you tell me a poem ?".to_string();

    loop {
        let full_prompt = generate_full_prompt(&context.clone(), prompt.clone());
        let answer = send_request(&mut context, full_prompt).await.unwrap();

        prompt = handle_message(answer);
        println!("\n{:?}\n", prompt);
        thread::sleep(Duration::from_secs(2));
    }
}
