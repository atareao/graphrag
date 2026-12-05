//! Clientes LLM: embeddings y generación de texto.
//!
//! Un único [`LlmConfig`] describe el backend (Ollama u API compatible OpenAI)
//! y los modelos a usar; [`make_client`] construye el cliente correspondiente.

use anyhow::{anyhow, Result};

use crate::config::GraphRagConfig;

pub mod ollama;
pub mod openai;

/// URL por defecto del servidor Ollama (también default de `--ollama`).
pub const DEFAULT_OLLAMA_URL: &str = "http://localhost:11434";
/// Modelo de embeddings por defecto de los flags CLI.
pub const DEFAULT_EMBED_MODEL: &str = "nomic-embed-text";
/// Modelo de generación por defecto de los flags CLI.
pub const DEFAULT_GEN_MODEL: &str = "llama3.2:3b";

/// Interfaz común de los proveedores LLM soportados.
pub trait LlmClient: Send + Sync {
    /// Devuelve el embedding de un texto.
    fn embed(&self, text: &str) -> Result<Vec<f32>>;

    /// Devuelve los embeddings de varios textos.
    fn batch_embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;

    /// Genera texto a partir de un prompt.
    fn generate(&self, prompt: &str, model: &str, format: Option<&str>) -> Result<String>;

    /// Comprueba que el backend responde.
    fn health_check(&self) -> Result<()>;

    /// Dimensión de los embeddings del modelo configurado.
    fn embedding_dimension(&self) -> usize;
}

/// Configuración resuelta del backend LLM.
///
/// Se deriva de [`GraphRagConfig`] más los overrides de CLI y concentra todo lo
/// necesario para construir un cliente sin duplicar lógica en los call sites.
#[derive(Debug, Clone)]
pub struct LlmConfig {
    /// `"ollama"` u `"openai"`.
    pub provider: String,
    /// URL base del API compatible OpenAI (sólo `provider = "openai"`).
    pub base_url: String,
    /// URL base del endpoint de embeddings (vacía = usar `base_url`).
    pub embed_base_url: String,
    /// Nombre de la variable de entorno con la API key.
    pub api_key_env: String,
    /// URL del servidor Ollama (sólo `provider = "ollama"`).
    pub ollama_url: String,
    /// Modelo de embeddings (lo usa `embed`/`batch_embed`).
    pub embed_model: String,
    /// Modelo de generación por defecto (resúmenes, respuestas RAG).
    pub summary_model: String,
    /// Modelo para extracción de entidades (NER).
    pub ner_model: String,
}

impl LlmConfig {
    /// Deriva la configuración LLM de la configuración general.
    pub fn from_graphrag(cfg: &GraphRagConfig) -> Self {
        let provider = if cfg.provider.trim().is_empty() {
            "ollama".to_string()
        } else {
            cfg.provider.clone()
        };

        Self {
            provider,
            base_url: cfg.base_url.clone(),
            embed_base_url: cfg.embed_base_url.clone(),
            api_key_env: cfg.api_key_env.clone(),
            ollama_url: cfg.ollama_url.clone(),
            embed_model: cfg.embed_model.clone(),
            summary_model: cfg.summary_model.clone(),
            ner_model: cfg.ner_model.clone(),
        }
    }

    /// Deriva la configuración aplicando los flags CLI.
    ///
    /// Precedencia: flags CLI > `config.toml` > defaults. Pasar `--ollama <url>`
    /// distinto del default fuerza `provider = "ollama"` con esa URL.
    pub fn from_cli(cfg: &GraphRagConfig, cli_ollama_url: &str, cli_embed_model: &str) -> Self {
        let mut llm = Self::from_graphrag(cfg);

        if cli_ollama_url != DEFAULT_OLLAMA_URL {
            llm.provider = "ollama".to_string();
            llm.ollama_url = cli_ollama_url.to_string();
        }
        if cli_embed_model != DEFAULT_EMBED_MODEL {
            llm.embed_model = cli_embed_model.to_string();
        }

        llm
    }

    /// Copia la configuración usando otro modelo de embeddings.
    pub fn with_embed_model(&self, model: &str) -> Self {
        let mut llm = self.clone();
        llm.embed_model = model.to_string();
        llm
    }
}

impl From<ollama::OllamaClient> for Box<dyn LlmClient> {
    fn from(client: ollama::OllamaClient) -> Self {
        Box::new(client)
    }
}

impl From<openai::OpenAiClient> for Box<dyn LlmClient> {
    fn from(client: openai::OpenAiClient) -> Self {
        Box::new(client)
    }
}

impl LlmClient for openai::OpenAiClient {
    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        openai::OpenAiClient::embed(self, text)
    }

    fn batch_embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        openai::OpenAiClient::batch_embed(self, texts)
    }

    fn generate(&self, prompt: &str, model: &str, format: Option<&str>) -> Result<String> {
        openai::OpenAiClient::generate(self, prompt, model, format)
    }

    fn health_check(&self) -> Result<()> {
        openai::OpenAiClient::health_check(self)
    }

    fn embedding_dimension(&self) -> usize {
        openai::OpenAiClient::embedding_dimension(self)
    }
}

impl LlmClient for ollama::OllamaClient {
    fn embed(&self, text: &str) -> Result<Vec<f32>> {
        ollama::OllamaClient::embed(self, text)
    }

    fn batch_embed(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        ollama::OllamaClient::batch_embed(self, texts)
    }

    fn generate(&self, prompt: &str, model: &str, format: Option<&str>) -> Result<String> {
        ollama::OllamaClient::generate(self, prompt, model, format)
    }

    fn health_check(&self) -> Result<()> {
        ollama::OllamaClient::health_check(self)
    }

    fn embedding_dimension(&self) -> usize {
        ollama::OllamaClient::embedding_dimension(self)
    }
}

/// Construye el cliente LLM descrito por `llm`.
///
/// Con `provider = "openai"` valida `base_url` y lee la API key de la variable
/// de entorno `api_key_env`; con `"ollama"` usa `ollama_url`.
pub fn make_client(llm: &LlmConfig) -> Result<Box<dyn LlmClient>> {
    match llm.provider.as_str() {
        "ollama" | "" => Ok(Box::new(ollama::OllamaClient::new(
            &llm.ollama_url,
            &llm.embed_model,
        ))),
        "openai" => {
            let chat_base = llm.base_url.trim_end_matches('/');
            if chat_base.is_empty() {
                return Err(anyhow!(
                    "base_url está vacía: es obligatoria cuando provider = \"openai\""
                ));
            }

            let embed_base = llm.embed_base_url.trim();
            let embed_base = if embed_base.is_empty() {
                chat_base
            } else {
                embed_base.trim_end_matches('/')
            };

            let api_key = std::env::var(&llm.api_key_env).map_err(|_| {
                anyhow!(
                    "la variable de entorno '{}' no está definida (api_key_env)",
                    llm.api_key_env
                )
            })?;
            if api_key.trim().is_empty() {
                return Err(anyhow!(
                    "la variable de entorno '{}' está vacía (api_key_env)",
                    llm.api_key_env
                ));
            }

            Ok(Box::new(openai::OpenAiClient::new(
                embed_base,
                chat_base,
                &api_key,
                &llm.embed_model,
            )))
        }
        other => Err(anyhow!(
            "provider desconocido: '{other}' (usa \"ollama\" u \"openai\")"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn make_client_openai_missing_api_key_env_reports_variable_name() {
        let var = "GRAPHRAG_TEST_MISSING_KEY_9F3A";
        std::env::remove_var(var);

        let cfg = GraphRagConfig {
            provider: "openai".into(),
            base_url: "https://api.openai.com/v1".into(),
            api_key_env: var.into(),
            ..GraphRagConfig::default()
        };

        let err = make_client(&LlmConfig::from_graphrag(&cfg))
            .err()
            .expect("debe fallar si la variable no existe");
        assert!(
            err.to_string().contains(var),
            "el error debe mencionar la variable {var}: {err}"
        );
    }

    #[test]
    fn make_client_openai_empty_base_url_reports_field() {
        let var = "GRAPHRAG_TEST_DUMMY_KEY_B71C";
        std::env::set_var(var, "dummy");

        let cfg = GraphRagConfig {
            provider: "openai".into(),
            base_url: String::new(),
            api_key_env: var.into(),
            ..GraphRagConfig::default()
        };

        let err = make_client(&LlmConfig::from_graphrag(&cfg))
            .err()
            .expect("debe fallar con base_url vacía");
        assert!(
            err.to_string().contains("base_url"),
            "el error debe mencionar base_url: {err}"
        );
    }

    /// Servidor local de prueba que registra las rutas de `requests`
    /// peticiones y responde JSON acorde al endpoint (embeddings o chat).
    fn spawn_recording_server(requests: usize) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind local");
        let base = format!("http://{}", listener.local_addr().expect("local_addr"));

        let handle = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for _ in 0..requests {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut raw = Vec::new();
                let mut chunk = [0u8; 1024];
                let header_end = loop {
                    let n = stream.read(&mut chunk).expect("leer petición");
                    if n == 0 {
                        break raw.len();
                    }
                    raw.extend_from_slice(&chunk[..n]);
                    if let Some(pos) = raw.windows(4).position(|w| w == b"\r\n\r\n") {
                        break pos + 4;
                    }
                };
                let head = String::from_utf8_lossy(&raw[..header_end]).to_string();
                let path = head
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or_default()
                    .to_string();
                paths.push(path.clone());

                let body = if path.ends_with("/embeddings") {
                    r#"{"data":[{"embedding":[1.0,2.0]}]}"#
                } else {
                    r#"{"choices":[{"message":{"role":"assistant","content":"ok"}}]}"#
                };
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                stream.write_all(response.as_bytes()).expect("responder");
                stream.flush().ok();
            }
            paths
        });

        (base, handle)
    }

    fn openai_cfg(base_url: String, embed_base_url: String, api_key_env: &str) -> LlmConfig {
        let cfg = GraphRagConfig {
            provider: "openai".into(),
            base_url,
            embed_base_url,
            api_key_env: api_key_env.into(),
            embed_model: "bge-m3".into(),
            ..GraphRagConfig::default()
        };
        LlmConfig::from_graphrag(&cfg)
    }

    /// Cableado extremo a extremo sin red real: `provider = "openai"` +
    /// `base_url` a un `TcpListener` local emite peticiones a
    /// `/v1/embeddings` y `/v1/chat/completions`.
    #[test]
    fn openai_llm_config_wires_embed_and_generate() {
        let (base, server) = spawn_recording_server(2);

        let var = "GRAPHRAG_TEST_E2E_OPENAI_KEY_C42D";
        std::env::set_var(var, "e2e-key");
        let llm = openai_cfg(format!("{base}/v1"), String::new(), var);

        let client = make_client(&llm).expect("make_client openai");
        let embedding = client.embed("hola").expect("embed");
        assert_eq!(embedding.len(), 2);
        let answer = client
            .generate("hola", "gpt-4o-mini", None)
            .expect("generate");
        assert_eq!(answer, "ok");

        let paths = server.join().expect("join servidor");
        assert_eq!(paths, vec!["/v1/embeddings", "/v1/chat/completions"]);
    }

    /// Con `embed_base_url` vacía, embeddings y chat usan `base_url`.
    #[test]
    fn openai_empty_embed_base_url_uses_base_url_for_both() {
        let (base, server) = spawn_recording_server(2);

        let var = "GRAPHRAG_TEST_E2E_OPENAI_KEY_D53E";
        std::env::set_var(var, "e2e-key");
        let llm = openai_cfg(format!("{base}/v1"), String::new(), var);

        let client = make_client(&llm).expect("make_client openai");
        client.embed("hola").expect("embed");
        client
            .generate("hola", "gpt-4o-mini", None)
            .expect("generate");

        let paths = server.join().expect("join servidor");
        assert_eq!(paths, vec!["/v1/embeddings", "/v1/chat/completions"]);
    }

    /// Con `embed_base_url` distinta, cada método va a su endpoint.
    #[test]
    fn openai_embed_base_url_routes_embeddings_to_its_endpoint() {
        let (chat_base, chat_server) = spawn_recording_server(1);
        let (embed_base, embed_server) = spawn_recording_server(1);

        let var = "GRAPHRAG_TEST_E2E_OPENAI_KEY_E64F";
        std::env::set_var(var, "e2e-key");
        let llm = openai_cfg(format!("{chat_base}/v1"), format!("{embed_base}/v1"), var);

        let client = make_client(&llm).expect("make_client openai");
        client.embed("hola").expect("embed");
        client
            .generate("hola", "gpt-4o-mini", None)
            .expect("generate");

        let embed_paths = embed_server.join().expect("join servidor embeddings");
        assert_eq!(embed_paths, vec!["/v1/embeddings"]);
        let chat_paths = chat_server.join().expect("join servidor chat");
        assert_eq!(chat_paths, vec!["/v1/chat/completions"]);
    }
}
