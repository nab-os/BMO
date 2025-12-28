use ollama_rs::{Ollama, generation::completion::request::GenerationRequest};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Command {
    name: String,
    parameters: Vec<Parameter>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Parameter {
    name: String,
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
    let model = "Llama3.2:3B".to_string();

    let pre_prompt = "Please answer only in json format and satisfying this json schema:
```
{
  \"$schema\": \"https://json-schema.org/draft/2020-12/schema\",
  \"title\": \"Answer\",
  \"type\": \"object\",
  \"required\": [\"function\"],
  \"additionalProperties\": false,
  \"properties\": {
    \"function\": {
      \"type\": \"object\",
      \"required\": [\"name\", \"parameters\"],
      \"additionalProperties\": false,
      \"properties\": {
        \"name\": { \"type\": \"string\" },
        \"parameters\": {
          \"type\": \"array\",
          \"minItems\": 1,
          \"items\": {
            \"type\": \"object\",
            \"required\": [\"name\", \"value\"],
            \"additionalProperties\": false,
            \"properties\": {
              \"name\": { \"type\": \"string\" },
              \"value\": { \"type\": \"string\" },
            }
          }
        }
      }
    }
  }
}
```
Here is an example:
```
{\"function\": {\"name\": \"save\", \"parameters\": [{\"name\": \"test_value\", \"value\": \"auie\"}]}}
``` 
\"parameters\" MUST be an array, even if it contains only one element.
Don't escape strings.
Don't put text before or after the json data.
You can use functions defined in the 'functions' field.
If you just want to answer, use the 'talk' function."
        .to_string();

    let functions = vec![
        Command {
            name: String::from("save"),
            parameters: vec![
                Parameter {
                    name: String::from("name"),
                },
                Parameter {
                    name: String::from("value"),
                },
            ],
        },
        Command {
            name: String::from("load"),
            parameters: vec![Parameter {
                name: String::from("name"),
            }],
        },
        Command {
            name: String::from("talk"),
            parameters: vec![Parameter {
                name: String::from("text"),
            }],
        },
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
            let answer: Result<Answer, serde_json::Error> = serde_json::from_str(&res.response);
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

#[tokio::main]
async fn main() -> Result<(), Error> {
    let mut context = init_context();

    let prompt = "How are you today?".to_string();

    let full_prompt = generate_full_prompt(&context.clone(), prompt);
    let answer = send_request(&mut context, full_prompt).await?;
    dbg!(answer.clone());

    dbg!(context);

    Ok(())
}
