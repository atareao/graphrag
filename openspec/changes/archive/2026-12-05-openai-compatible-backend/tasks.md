# Tasks

## 1. Preparación
- [x] 1.1 Issue de entrada atareao/graphrag#33 creado y asignado.
- [x] 1.2 Change `openai-compatible-backend` creado y spec aprobado.

## 2. RED
- [x] 2.1 Campos `provider`, `base_url`, `api_key_env` en `GraphRagConfig` con defaults (`ollama`, vacío, `OPENAI_API_KEY`).
- [x] 2.2 Andamiaje `src/embed/openai.rs`, `trait LlmClient` y `make_client` con `not implemented`.
- [x] 2.3 12 tests nuevos (11 escenarios + defaults); `cargo test` en rojo con 9 fallos y 181 verdes. `cargo check` limpio.

## 3. GREEN
- [x] 3.1 Implementar `OpenAiClient` (`embed`, `batch_embed`, `generate`, `health_check`, `embedding_dimension`) con `reqwest::blocking`.
- [x] 3.2 Implementar `make_client`: `openai` lee la API key del entorno y valida `base_url`; `ollama` devuelve `OllamaClient`.
- [x] 3.3 `cargo test` 100% verde (190 tests, 16 ignored) y `cargo check` sin warnings.

## 4. REFACTOR
- [x] 4.1 Enrutar los llamadores de `OllamaClient` por `make_client`/`LlmClient` sin duplicar ramas.
- [x] 4.2 `cargo clippy -- -D warnings` limpio y `cargo fmt --check`.
- [x] 4.3 `embed_base_url` opcional: `OpenAiClient::new(embed_base, chat_base, api_key, embed_model)` enruta embeddings/chat por separado; vacía = `base_url`; `health_check` comprueba ambos endpoints.

## 5. Verificación real
- [x] 5.1 `config.toml` con `provider = "openai"`, `base_url = "http://127.0.0.1:9093/v1"`, `api_key_env` apuntando a una variable con valor dummy.
- [x] 5.2 `graphrag ask` funciona contra `:9093` (embeddings) y `:9292` (chat) con Ollama parado.
- [x] 5.3 Regresión: `provider = "ollama"` sigue funcionando.

## 6. Cierre
- [x] 6.1 `docs/` con la feature (config, endpoints, ejemplos).
- [x] 6.2 PR a `development`, `openspec archive openai-compatible-backend`, plan archivado.