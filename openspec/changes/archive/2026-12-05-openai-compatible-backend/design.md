# Design

## Context

`src/embed/ollama.rs` implementa `embed`, `batch_embed`, `generate`, `health_check` y `embedding_dimension` contra la API nativa de Ollama, con `reqwest::blocking`. Los llamadores construyen `OllamaClient` directamente.

## Goals / Non-Goals

**Goals:** convivir con dos backends bajo un contrato único; configurar el proveedor sin recompilar; no romper la configuración existente.

**Non-Goals:** streaming; migrar a async; cambiar modelos o dimensiones por defecto; soportar proveedores distintos de «OpenAI-compatible genérico».

## Decisions

- **Trait `LlmClient` + factory `make_client`.** Evita duplicar `if provider == ...` en cada llamador y permite testear ambos clientes por separado.
- **`api_key_env` en vez de `api_key`.** El TOML no contiene secretos; la clave se lee del entorno al construir el cliente.
- **`reqwest::blocking`.** Coherente con el resto del binario; no se introduce runtime async.
- **Tests con `std::net::TcpListener`.** No hace falta `wiremock` (async) ni dependencias nuevas: el test levanta un servidor de un solo uso en `127.0.0.1:0` y devuelve JSON enlatado.
- **`embed_base_url` opcional para separar embeddings y chat.** El backend local expone embeddings (`:9093`) y chat (`:9292`) en endpoints distintos. Se añade `embed_base_url` vacía por defecto; si está vacía, `make_client` la resuelve a `base_url`, preservando el comportamiento de un único endpoint.

## Risks / Trade-offs

- [Riesgo] Divergencia de comportamiento entre Ollama y OpenAI en el parseo de errores.
  → [Mitigación] Mensajes de error que incluyen status y cuerpo recortado en ambos.
- [Riesgo] `batch_embed` con input array no soportado por algún servidor.
  → [Mitigación] Los backends objetivo (llama-server, OpenAI) lo soportan; documentado.

## Migration Plan

1. `provider = "openai"`, `base_url = "http://127.0.0.1:9093/v1"`, `embed_model = "bge-m3"`.
2. `summary_model`/`ner_model` = `llama3.2:3b` servidos por llama-swap (`:9292`), o la misma `base_url` si el chat está en el mismo endpoint.
3. Rollback: `provider = "ollama"` y `ollama_url` como antes.

## Open Questions

(Ninguna.)