//! Development commands for independently sampling a native provider.
use serde::{de::DeserializeOwned, Serialize};
pub use serde_json::json;
use serde_json::Value;
use splat_provider::Provider;
use std::io::{self, Read};
use std::process::ExitCode;

pub struct Sample {
    name: &'static str,
    revision: u32,
    example: Value,
    run: fn(u64, Value) -> Result<Value, String>,
}

pub fn sample<P: Provider>(example: Value) -> Sample
where
    P::Input: DeserializeOwned,
    P::Output: Serialize,
{
    Sample {
        name: P::NAME,
        revision: P::REVISION,
        example,
        run: |seed, input| {
            let site = serde_json::from_value(input).map_err(|e| e.to_string())?;
            let output = P::generate(seed, site).map_err(|e| format!("invalid {}", e.0))?;
            serde_json::to_value(output).map_err(|e| e.to_string())
        },
    }
}

// JavaScript cannot represent all 64-bit identity values as numbers.
fn portable(value: &mut Value) {
    match value {
        Value::Array(items) => items.iter_mut().for_each(portable),
        Value::Object(obj) => obj.values_mut().for_each(portable),
        Value::Number(n) if n.as_u64().is_some_and(|v| v >= 1 << 53) => {
            *value = Value::String(n.to_string())
        }
        _ => {}
    }
}

const USAGE: &str = "list | sample NAME SEED [JSON|-]";

fn command(samples: &[Sample], args: &[String], stdin: impl Read) -> Result<Value, String> {
    if args == ["list"] {
        return Ok(Value::Array(
            samples
                .iter()
                .map(|s| json!({"name":s.name, "revision":s.revision,"example":s.example}))
                .collect(),
        ));
    }
    let [action, name, seed, rest @ ..] = args else {
        return Err(USAGE.into());
    };
    if action != "sample" || rest.len() > 1 {
        return Err(USAGE.into());
    }
    let s = samples
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("unknown provider {name}"))?;
    let seed = seed
        .parse::<u64>()
        .map_err(|_| "expected an unsigned 64-bit seed")?;
    let input: Value = match rest.first().map(String::as_str) {
        None => s.example.clone(),
        Some("-") => serde_json::from_reader(stdin).map_err(|e| e.to_string())?,
        Some(raw) => serde_json::from_str(raw).map_err(|e| e.to_string())?,
    };
    if !input.is_object() {
        return Err("expected an input object".into());
    }
    let output = (s.run)(seed, input.clone())?;
    let mut result = json!({"name":s.name,"revision":s.revision,"seed":seed.to_string(),"input":input,"output":output});
    portable(&mut result);
    Ok(result)
}

pub fn main(samples: &[Sample]) -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["--help"] {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match command(samples, &args, io::stdin().lock()) {
        Ok(answer) => {
            println!("{answer}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{}", json!({"error":error}));
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replay_and_errors() {
        let samples = [Sample {
            name: "kit.test",
            revision: 2,
            example: json!({"x":1}),
            run: |seed, input| Ok(json!([seed, input["x"]])),
        }];
        let mut args = ["sample", "kit.test", "18446744073709551615"]
            .map(String::from)
            .to_vec();
        let expected = command(&samples, &args, io::empty()).unwrap();
        assert_eq!(expected["output"], json!([u64::MAX.to_string(), 1]));
        args.push("-".into());
        assert_eq!(
            expected,
            command(&samples, &args, br#"{"x":1}"#.as_slice()).unwrap()
        );
        assert!(command(&samples, &args, io::empty()).is_err());
        args.pop();
        args[1] = "unknown".into();
        assert!(command(&samples, &args, io::empty()).is_err());
        args[1] = "kit.test".into();
        args[2] = "-1".into();
        assert!(command(&samples, &args, io::empty()).is_err());
    }
}
