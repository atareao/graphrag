# Proposal

## Why

`graphrag` habla únicamente con la API nativa de Ollama (`/api/embeddings`, `/api/chat`, `/api/tags`): `ollama_url` es el único endpoint configurable. Con la retirada de Ollama (atareao/llm-gateway#58) el backend pasa a ser `llama-server`/llama-swap, que exponen una API OpenAI-compatible, y `graphrag ask` necesita embeddings (`bge-m3` en `127.0.0.1:9093`) y generación (`127.0.0.1:9292`) sin depender de Ollama.

## What Changes

- `GraphRagConfig` gana `provider` (`ollama` | `openai`, por defecto `ollama`), `base_url` y `api_key_env` (por defecto `OPENAI_API_KEY`); la clave se lee del entorno y nunca del TOML.
- Nuevo cliente HTTP OpenAI-compatible junto al de Ollama, tras el trait `LlmClient` (`embed`, `batch_embed`, `generate`, `health_check`, `embedding_dimension`).
- `make_client(&GraphRagConfig)` se convierte en el único punto de construcción del cliente.
- `format = Some("json")` se traduce a `response_format: {"type": "json_object"}`.
- Tests con un servidor HTTP embebido (`std::net::TcpListener`), sin dependencias nuevas.

## Capabilities

### New Capabilities
- `llm-backend`: selección del proveedor de embeddings/generación y contrato del cliente OpenAI-compatible.

### Modified Capabilities
- (Ninguna. Con `provider = "ollama"` el comportamiento observable no cambia.)