//! Minimaler Client für OpenAI-kompatible Chat-APIs (llama-server, Ollama,
//! LM Studio, OpenAI …).

use crate::i18n::tr;
use serde_json::{json, Value};
use std::time::Duration;

/// Mehr schickt kein Dienst für einen Text. Ohne Grenze könnte er den Speicher füllen und
/// mit der App auch ein laufendes Meeting beenden.
pub const MAX_RESPONSE: usize = 8 * 1024 * 1024;

pub fn too_large() -> anyhow::Error {
    anyhow::anyhow!(tr("Antwort des Dienstes ist zu groß", "The service’s response is too large"))
}

pub struct ChatRequest<'a> {
    pub base_url: &'a str,
    pub api_key: Option<&'a str>,
    pub model: &'a str,
    pub system: &'a str,
    pub user: &'a str,
    pub max_tokens: u32,
    pub timeout: Duration,
    /// Thinking über das Chat-Template abschalten (llama-server).
    pub disable_thinking: bool,
    /// Eine am Token-Limit abgeschnittene Antwort ist besser als keine (Notizen). Sonst ist
    /// sie ein Fehler: Der Rest des Diktats fehlte, ohne dass es jemand merkt.
    pub allow_truncated: bool,
}

/// OpenAI schickt `{"error": {"message": …}}`, manche Server nur `{"error": "…"}`.
pub fn error_message(value: &Value) -> &str {
    value["error"]["message"]
        .as_str()
        .or_else(|| value["error"].as_str())
        .unwrap_or_else(|| tr("unbekannter Fehler", "unknown error"))
}

/// Neuere OpenAI-Modelle lehnen `max_tokens` und eine eigene `temperature` ab.
fn rejects_classic_parameters(status: reqwest::StatusCode, message: &str) -> bool {
    status == reqwest::StatusCode::BAD_REQUEST && (message.contains("max_tokens") || message.contains("temperature"))
}

pub async fn chat(req: ChatRequest<'_>) -> anyhow::Result<String> {
    let url = format!("{}/chat/completions", req.base_url.trim_end_matches('/'));
    let mut body = json!({
        "model": req.model,
        "messages": [
            { "role": "system", "content": req.system },
            { "role": "user", "content": req.user },
        ],
        "temperature": 0.2,
        "max_tokens": req.max_tokens,
        "stream": false,
    });
    if req.disable_thinking {
        body["chat_template_kwargs"] = json!({ "enable_thinking": false });
    }
    let client = reqwest::Client::builder().timeout(req.timeout).build()?;
    let (mut status, mut value) = post(&client, &url, &req, &body).await?;
    if rejects_classic_parameters(status, error_message(&value)) {
        let fields = body.as_object_mut().expect("body ist ein Objekt");
        fields.remove("temperature");
        fields.remove("max_tokens");
        // Zählt dort auch die unsichtbaren Denkschritte mit.
        fields.insert("max_completion_tokens".into(), json!(req.max_tokens + 4096));
        (status, value) = post(&client, &url, &req, &body).await?;
    }
    if !status.is_success() {
        anyhow::bail!("{} {status}: {}", tr("API-Fehler", "API error"), error_message(&value));
    }
    if !req.allow_truncated && value["choices"][0]["finish_reason"] == "length" {
        anyhow::bail!(tr("Antwort des Modells abgeschnitten", "The model’s response was cut off"));
    }
    let content = value["choices"][0]["message"]["content"]
        .as_str()
        .ok_or_else(|| anyhow::anyhow!(tr("Antwort ohne Text", "Response without text")))?;
    Ok(content.to_string())
}

async fn post(
    client: &reqwest::Client,
    url: &str,
    req: &ChatRequest<'_>,
    body: &Value,
) -> anyhow::Result<(reqwest::StatusCode, Value)> {
    let mut request = client.post(url).json(body);
    if let Some(key) = req.api_key.filter(|k| !k.is_empty()) {
        request = request.bearer_auth(key);
    }
    let response = request.send().await.map_err(|e| {
        if e.is_timeout() {
            anyhow::anyhow!(tr("Zeitüberschreitung", "Timed out"))
        } else if e.is_connect() {
            anyhow::anyhow!("{} {}", tr("Keine Verbindung zu", "Could not connect to"), req.base_url)
        } else {
            anyhow::anyhow!("{e}")
        }
    })?;
    let status = response.status();
    Ok((status, json_limited(response).await?))
}

/// Liest die Antwort bis `MAX_RESPONSE`. Kein JSON ergibt `Null`.
pub async fn json_limited(mut response: reqwest::Response) -> anyhow::Result<Value> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > MAX_RESPONSE {
            return Err(too_large());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// Beantwortet nacheinander je eine Anfrage und liefert deren JSON-Körper.
    fn server(answers: Vec<(&'static str, &'static str)>) -> (String, std::thread::JoinHandle<Vec<Value>>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/v1", listener.local_addr().unwrap());
        let handle = std::thread::spawn(move || {
            answers
                .into_iter()
                .map(|(status, answer)| {
                    let (mut conn, _) = listener.accept().unwrap();
                    let mut request = Vec::new();
                    let mut buf = [0u8; 4096];
                    let body = loop {
                        let n = conn.read(&mut buf).unwrap();
                        request.extend_from_slice(&buf[..n]);
                        let text = String::from_utf8_lossy(&request).to_string();
                        if let Some(body) = text.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()) {
                            break body;
                        }
                    };
                    write!(conn, "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{answer}", answer.len()).ok();
                    body
                })
                .collect()
        });
        (url, handle)
    }

    fn request(base_url: &str) -> ChatRequest<'_> {
        ChatRequest {
            base_url, api_key: None, model: "m", system: "s", user: "u", max_tokens: 100,
            timeout: Duration::from_secs(5), disable_thinking: false, allow_truncated: false,
        }
    }

    #[tokio::test]
    async fn neuere_openai_modelle_bekommen_andere_parameter() {
        let (url, handle) = server(vec![
            ("400 Bad Request", r#"{"error":{"message":"Unsupported parameter: 'max_tokens'"}}"#),
            ("200 OK", r#"{"choices":[{"message":{"content":"Hallo"},"finish_reason":"stop"}]}"#),
        ]);
        assert_eq!(chat(request(&url)).await.unwrap(), "Hallo");
        let bodies = handle.join().unwrap();
        assert_eq!(bodies[0]["max_tokens"], 100);
        assert!(bodies[1].get("max_tokens").is_none() && bodies[1].get("temperature").is_none());
        assert!(bodies[1]["max_completion_tokens"].is_number());
    }

    #[tokio::test]
    async fn abgeschnittene_antwort_ist_ein_fehler() {
        const CUT: &str = r#"{"choices":[{"message":{"content":"Halb"},"finish_reason":"length"}]}"#;
        let (url, handle) = server(vec![("200 OK", CUT), ("200 OK", CUT)]);
        assert!(chat(request(&url)).await.is_err());
        assert_eq!(chat(ChatRequest { allow_truncated: true, ..request(&url) }).await.unwrap(), "Halb");
        handle.join().unwrap();
    }

    #[tokio::test]
    async fn riesige_antwort_wird_abgebrochen() {
        let huge: &'static str = Box::leak("x".repeat(MAX_RESPONSE + 1).into_boxed_str());
        let (url, _handle) = server(vec![("200 OK", huge)]);
        assert!(chat(request(&url)).await.unwrap_err().to_string().contains("zu groß"));
    }

    #[test]
    fn fehlertext_auch_als_reiner_string() {
        assert_eq!(error_message(&json!({"error": "model not found"})), "model not found");
        assert_eq!(error_message(&json!({"error": {"message": "nope"}})), "nope");
        assert_eq!(error_message(&Value::Null), "unbekannter Fehler");
    }
}
