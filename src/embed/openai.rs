//! Cliente HTTP para APIs compatibles con OpenAI (embeddings y chat completions).

use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::time::Duration;

/// Tiempo máximo de espera de las peticiones HTTP.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
/// Longitud máxima del cuerpo de error incluido en los mensajes.
const ERROR_BODY_PREVIEW: usize = 300;

/// Cliente de un endpoint compatible con la API de OpenAI.
#[derive(Clone)]
pub struct OpenAiClient {
    /// URL base del endpoint de embeddings, sin barra final
    embed_base_url: String,
    /// URL base del endpoint de chat completions, sin barra final
    chat_base_url: String,
    /// API key enviada como `Authorization: Bearer <api_key>`
    api_key: String,
    /// Modelo de embeddings, p. ej. `bge-m3`
    embed_model: String,
    client: reqwest::blocking::Client,
}

#[derive(Deserialize)]
struct EmbeddingsResponse {
    data: Vec<EmbeddingData>,
}

#[derive(Deserialize)]
struct EmbeddingData {
    embedding: Vec<f32>,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: Option<String>,
}

impl OpenAiClient {
    /// Crea un cliente con endpoints separados para embeddings y chat.
    ///
    /// Normaliza la barra final de ambos; si `embed_base` es vacío el llamador
    /// debe haberlo resuelto a `chat_base` (lo hace `make_client`).
    pub fn new(embed_base: &str, chat_base: &str, api_key: &str, embed_model: &str) -> Self {
        let client = reqwest::blocking::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .unwrap_or_default();

        Self {
            embed_base_url: embed_base.trim_end_matches('/').to_string(),
            chat_base_url: chat_base.trim_end_matches('/').to_string(),
            api_key: api_key.to_string(),
            embed_model: embed_model.to_string(),
            client,
        }
    }

    /// Genera el embedding de un texto vía `POST {embed_base}/embeddings`.
    pub fn embed(&self, text: &str) -> Result<Vec<f32>> {
        let body = serde_json::json!({
            "model": self.embed_model,
            "input": text,
        });

        let resp = self
            .client
            .post(format!("{}/embeddings", self.embed_base_url))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .map_err(|e| anyhow!("error de red en embed: {e}"))?;
        let data: EmbeddingsResponse = ensure_success(resp, "embeddings")?.json()?;

        data.data
            .into_iter()
            .next()
            .map(|d| d.embedding)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| anyhow!("la respuesta no contiene 'data[0].embedding'"))
    }

    /// Genera embeddings para varios textos en una sola petición.
    pub fn batch_embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        let body = serde_json::json!({
            "model": self.embed_model,
            "input": texts,
        });

        let resp = self
            .client
            .post(format!("{}/embeddings", self.embed_base_url))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .map_err(|e| anyhow!("error de red en batch_embed: {e}"))?;
        let data: EmbeddingsResponse = ensure_success(resp, "embeddings")?.json()?;

        if data.data.is_empty() && !texts.is_empty() {
            return Err(anyhow!("la respuesta no contiene embeddings para el lote"));
        }

        Ok(data.data.into_iter().map(|d| d.embedding).collect())
    }

    /// Genera texto vía `POST {chat_base}/chat/completions`.
    pub fn generate(&self, prompt: &str, model: &str, format: Option<&str>) -> Result<String> {
        let mut body = serde_json::json!({
            "model": model,
            "messages": [{"role": "user", "content": prompt}],
            "stream": false,
        });
        if format == Some("json") {
            body["response_format"] = serde_json::json!({"type": "json_object"});
        }

        let resp = self
            .client
            .post(format!("{}/chat/completions", self.chat_base_url))
            .bearer_auth(&self.api_key)
            .json(&body)
            .send()
            .map_err(|e| anyhow!("error de red en generate: {e}"))?;
        let data: ChatResponse = ensure_success(resp, "chat/completions")?.json()?;

        data.choices
            .first()
            .and_then(|choice| choice.message.content.clone())
            .ok_or_else(|| anyhow!("la respuesta no contiene 'choices[0].message.content'"))
    }

    /// Comprueba `GET {chat_base}/models` y, si el endpoint de embeddings es
    /// distinto, también `GET {embed_base}/models`.
    pub fn health_check(&self) -> Result<()> {
        self.check_models(&self.chat_base_url, "chat")?;
        if self.embed_base_url != self.chat_base_url {
            self.check_models(&self.embed_base_url, "embeddings")?;
        }
        Ok(())
    }

    /// Comprueba `GET {base_url}/models` identificando el endpoint en el error.
    fn check_models(&self, base_url: &str, role: &str) -> Result<()> {
        let resp = self
            .client
            .get(format!("{base_url}/models"))
            .bearer_auth(&self.api_key)
            .send()
            .map_err(|e| anyhow!("error de red en health_check ({role}): {e}"))?;
        ensure_success(resp, &format!("models ({role})"))?;
        Ok(())
    }

    /// Dimensión de los embeddings del modelo configurado.
    pub fn embedding_dimension(&self) -> usize {
        1024
    }
}

/// Devuelve la respuesta si el status es 2xx; si no, un error con el status y
/// un recorte del cuerpo.
fn ensure_success(
    resp: reqwest::blocking::Response,
    context: &str,
) -> Result<reqwest::blocking::Response> {
    let status = resp.status();
    if status.is_success() {
        return Ok(resp);
    }

    let body = resp.text().unwrap_or_default();
    let preview: String = body.chars().take(ERROR_BODY_PREVIEW).collect();
    Err(anyhow!("{context}: HTTP {status} — {preview}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread::JoinHandle;

    /// Petición HTTP capturada por el servidor de pruebas.
    #[derive(Debug)]
    struct CapturedRequest {
        method: String,
        path: String,
        headers: HashMap<String, String>,
        body: String,
    }

    /// Arranca un servidor HTTP de un solo uso en `127.0.0.1:0`.
    ///
    /// Responde siempre con `status` y `body`, y devuelve la URL base
    /// (`http://host:puerto`, sin `/v1`) y un handle con la petición recibida.
    fn spawn_one_server(status: u16, body: &'static str) -> (String, JoinHandle<CapturedRequest>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind al puerto efímero");
        let addr = listener.local_addr().expect("local_addr");
        let base = format!("http://{addr}");

        let handle = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            let mut raw = Vec::new();
            let mut chunk = [0u8; 1024];

            // Cabeceras: leer hasta el doble CRLF.
            let mut header_end = None;
            while header_end.is_none() {
                let n = stream.read(&mut chunk).expect("leer cabeceras");
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..n]);
                header_end = find_subsequence(&raw, b"\r\n\r\n").map(|pos| pos + 4);
            }
            let header_end = header_end.unwrap_or(raw.len());

            let raw_headers = String::from_utf8_lossy(&raw[..header_end]).to_string();
            let mut lines = raw_headers.split("\r\n");
            let request_line = lines.next().unwrap_or_default();
            let mut parts = request_line.split_whitespace();
            let method = parts.next().unwrap_or_default().to_string();
            let path = parts.next().unwrap_or_default().to_string();

            let mut headers = HashMap::new();
            for line in lines {
                if let Some((name, value)) = line.split_once(':') {
                    headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
                }
            }

            // Cuerpo: exactamente `Content-Length` bytes tras las cabeceras.
            let content_length = headers
                .get("content-length")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            while raw.len() < header_end + content_length {
                let n = stream.read(&mut chunk).expect("leer cuerpo");
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&chunk[..n]);
            }
            let body_end = (header_end + content_length).min(raw.len());
            let request_body = String::from_utf8_lossy(&raw[header_end..body_end]).to_string();

            let response = format!(
                "HTTP/1.1 {status} OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(response.as_bytes())
                .expect("escribir respuesta");
            stream.flush().ok();

            CapturedRequest {
                method,
                path,
                headers,
                body: request_body,
            }
        });

        (base, handle)
    }

    /// Servidor de un solo uso con el mismo cuerpo para un único endpoint.
    fn spawn_server(status: u16, body: &'static str) -> (String, JoinHandle<CapturedRequest>) {
        spawn_one_server(status, body)
    }

    /// Levanta DOS servidores (embeddings y chat) con cuerpos distintos.
    #[allow(clippy::type_complexity)]
    fn spawn_two_servers(
        embed_body: &'static str,
        chat_body: &'static str,
    ) -> (
        String,
        String,
        JoinHandle<CapturedRequest>,
        JoinHandle<CapturedRequest>,
    ) {
        let (embed_base, embed_handle) = spawn_one_server(200, embed_body);
        let (chat_base, chat_handle) = spawn_one_server(200, chat_body);
        (embed_base, chat_base, embed_handle, chat_handle)
    }

    /// Cliente apuntando ambos endpoints al mismo servidor de pruebas.
    fn client_for(base: &str) -> OpenAiClient {
        let url = format!("{base}/v1");
        OpenAiClient::new(&url, &url, "test-key", "bge-m3")
    }

    fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
        haystack
            .windows(needle.len())
            .position(|window| window == needle)
    }

    /// Cuerpo JSON de respuesta con `dims` ceros como embedding.
    fn embedding_body(dims: usize) -> &'static str {
        let zeros = vec!["0.0"; dims].join(",");
        Box::leak(format!(r#"{{"data":[{{"embedding":[{zeros}]}}]}}"#).into_boxed_str())
    }

    fn parse_body(req: &CapturedRequest) -> serde_json::Value {
        serde_json::from_str(&req.body).expect("el cuerpo debe ser JSON válido")
    }

    #[test]
    fn embed_posts_embeddings_with_bearer_and_returns_vector() {
        let (base, handle) = spawn_server(200, embedding_body(1024));
        let client = client_for(&base);

        let vector = client.embed("hola").expect("embed debe funcionar");
        assert_eq!(vector.len(), 1024);

        let req = handle.join().expect("el servidor debe terminar");
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/v1/embeddings");
        assert_eq!(
            req.headers.get("authorization").map(String::as_str),
            Some("Bearer test-key")
        );

        let json = parse_body(&req);
        assert_eq!(json["model"], "bge-m3");
        assert_eq!(json["input"], "hola");
    }

    #[test]
    fn batch_embed_sends_single_request_with_array_input() {
        let (base, handle) = spawn_server(
            200,
            r#"{"data":[{"embedding":[0.1,0.2]},{"embedding":[0.3,0.4]}]}"#,
        );
        let client = client_for(&base);

        let vectors = client
            .batch_embed(&["uno", "dos"])
            .expect("batch_embed debe funcionar");
        assert_eq!(vectors.len(), 2);

        let req = handle.join().expect("el servidor debe terminar");
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/v1/embeddings");

        let json = parse_body(&req);
        let input = json["input"].as_array().expect("input debe ser array");
        assert_eq!(input.len(), 2);
        assert_eq!(input[0], "uno");
        assert_eq!(input[1], "dos");
    }

    #[test]
    fn generate_posts_chat_completions_and_extracts_content() {
        let (base, handle) = spawn_server(
            200,
            r#"{"choices":[{"message":{"role":"assistant","content":"respuesta"}}]}"#,
        );
        let client = client_for(&base);

        let content = client
            .generate("dime algo", "gpt-4o-mini", None)
            .expect("generate debe funcionar");
        assert_eq!(content, "respuesta");

        let req = handle.join().expect("el servidor debe terminar");
        assert_eq!(req.method, "POST");
        assert_eq!(req.path, "/v1/chat/completions");

        let json = parse_body(&req);
        assert_eq!(json["messages"][0]["role"], "user");
        assert_eq!(json["messages"][0]["content"], "dime algo");
        assert_eq!(json["stream"], false);
    }

    #[test]
    fn generate_with_json_format_sets_response_format() {
        let (base, handle) = spawn_server(
            200,
            r#"{"choices":[{"message":{"role":"assistant","content":"{}"}}]}"#,
        );
        let client = client_for(&base);

        client
            .generate("devuelve json", "gpt-4o-mini", Some("json"))
            .expect("generate con json debe funcionar");

        let req = handle.join().expect("el servidor debe terminar");
        let json = parse_body(&req);
        assert_eq!(json["response_format"]["type"], "json_object");
    }

    #[test]
    fn health_check_accepts_2xx_and_reports_500() {
        let (base, handle) = spawn_server(200, r#"{"data":[]}"#);
        let client = client_for(&base);

        client.health_check().expect("200 debe ser Ok");
        let req = handle.join().expect("el servidor debe terminar");
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/v1/models");

        let (base, handle) = spawn_server(500, r#"{"error":"boom"}"#);
        let client = client_for(&base);
        let err = client.health_check().expect_err("500 debe ser Err");
        assert!(
            err.to_string().contains("500"),
            "el error debe mencionar el status 500: {err}"
        );

        let req = handle.join().expect("el servidor debe terminar");
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/v1/models");
    }

    #[test]
    fn new_normalizes_trailing_slash() {
        let (base, handle) = spawn_server(200, embedding_body(1024));
        let url = format!("{base}/v1/");
        let client = OpenAiClient::new(&url, &url, "test-key", "bge-m3");

        client.embed("hola").expect("embed debe funcionar");

        let req = handle.join().expect("el servidor debe terminar");
        assert_eq!(req.path, "/v1/embeddings");
    }

    #[test]
    fn embedding_dimension_is_1024_for_bge_m3() {
        let client = OpenAiClient::new(
            "http://localhost:1/v1",
            "http://localhost:1/v1",
            "test-key",
            "bge-m3",
        );
        assert_eq!(client.embedding_dimension(), 1024);
    }

    #[test]
    fn embed_uses_embed_base_and_generate_uses_chat_base() {
        let (embed_base, chat_base, embed_handle, chat_handle) = spawn_two_servers(
            embedding_body(4),
            r#"{"choices":[{"message":{"role":"assistant","content":"hola"}}]}"#,
        );
        let client = OpenAiClient::new(
            &format!("{embed_base}/v1"),
            &format!("{chat_base}/v1"),
            "test-key",
            "bge-m3",
        );

        let embedding = client.embed("hola").expect("embed");
        assert_eq!(embedding.len(), 4);
        let answer = client
            .generate("hola", "gpt-4o-mini", None)
            .expect("generate");
        assert_eq!(answer, "hola");

        let embed_req = embed_handle.join().expect("servidor embeddings");
        assert_eq!(embed_req.path, "/v1/embeddings");
        let chat_req = chat_handle.join().expect("servidor chat");
        assert_eq!(chat_req.path, "/v1/chat/completions");
    }
}
