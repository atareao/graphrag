# PLAN-001: Backend OpenAI-compatible en graphrag — Issue #33

## Estado

**Completado** el 2026-12-05. Issue: `atareao/graphrag#33` · PR: #34. Change archivado: `openspec/changes/archive/2026-12-05-openai-compatible-backend`.

## Contexto

`graphrag` llama solo a la API nativa de Ollama (`src/embed/ollama.rs`). La retirada de Ollama (atareao/llm-gateway#58) deja el backend local en `llama-server`: embeddings con `bge-m3` en un servidor dedicado `127.0.0.1:9093` y chat en llama-swap `:9292`, ambos OpenAI-compatibles. `graphrag ask` necesita ambos en la misma operación.

## Objetivo

Añadir un backend OpenAI-compatible (`/v1/embeddings`, `/v1/chat/completions`, `/v1/models`) manteniendo Ollama como opción y sin romper la configuración existente.

## Alcance

- `provider`, `base_url` y `api_key_env` en `GraphRagConfig` (TOML plano, defaults compatibles).
- `trait LlmClient` + `make_client` como único punto de construcción.
- `OpenAiClient` con `reqwest::blocking`; `format=json` → `response_format`.
- Tests con `std::net::TcpListener` embebido, sin dependencias nuevas.

## Fuera de alcance

- Streaming, async, cambio de modelos o dimensiones por defecto.

## Decisiones

- Trait + factory en vez de `if provider` disperso.
- `api_key_env`: el secreto vive en el entorno, nunca en el TOML.
- Errores con status HTTP y cuerpo recortado; sin panic ante configuración inválida.

## Tareas (TDD)

- [x] 1. Issue #33 y change OpenSpec.
- [x] 2. RED: campos de config, andamiaje y 12 tests; 9 en rojo, 181 verdes, `cargo check` limpio.
- [x] 3. GREEN: `OpenAiClient` y `make_client`; 190 tests verdes.
- [x] 4. REFACTOR: llamadores por el trait; `cargo clippy -- -D warnings` y `cargo fmt --check`.
- [x] 5. Verificación real: `graphrag ask` contra `:9093` + `:9292` con Ollama parado.
- [x] 6. Doc, PR a `development`, archive del change y de este plan.

## Verificación

| Prueba | Criterio |
|---|---|
| `cargo test` | 190 verdes, 16 ignored, 0 fallos |
| `cargo clippy -- -D warnings` | limpio |
| `graphrag ask` con `provider="openai"` | responde sin Ollama |
| `provider="ollama"` (regresión) | 178 tests previos verdes y `ask` igual que antes |
| Falta de API key | error que nombra la variable, sin panic |

## Rollback

`provider = "ollama"` en `config.toml`; ningún cambio de esquema en la base de datos.