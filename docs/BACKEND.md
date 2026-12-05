# Backend LLM

`graphrag` puede usar dos proveedores para embeddings y generación:

| `provider` | Cliente | Uso |
|---|---|---|
| `ollama` (por defecto) | API nativa de Ollama | Instalación clásica con `ollama serve` |
| `openai` | Cualquier servidor OpenAI-compatible | llama.cpp, llama-swap, vLLM, OpenAI… |

## Claves de `config.toml`

Todas son opcionales (`~/.config/graphrag/config.toml`).

| Clave | Descripción | Por defecto |
|---|---|---|
| `provider` | `ollama` o `openai` | `ollama` |
| `ollama_url` | URL de Ollama (solo con `provider = "ollama"`) | `http://localhost:11434` |
| `base_url` | Base OpenAI-compatible para **chat**: `…/v1` | `""` (obligatoria con `openai`) |
| `embed_base_url` | Base OpenAI-compatible para **embeddings**; vacía = `base_url` | `""` |
| `api_key_env` | Variable de entorno con la clave; nunca la clave en el TOML | `OPENAI_API_KEY` |
| `embed_model` | Modelo de embeddings | `bge-m3:latest` |
| `ner_model` | Modelo para extracción de entidades | `llama3.2:3b` |
| `summary_model` | Modelo para responder y resumir comunidades | `llama3.2:3b` |

## Stack local (llama.cpp)

Dos endpoints porque los embeddings van a un servidor dedicado y el chat a
llama-swap (que sirve un modelo a la vez):

```toml
provider = "openai"
base_url = "http://127.0.0.1:9292/v1"          # chat: llama-swap
embed_base_url = "http://127.0.0.1:9093/v1"    # embeddings: llama-server + bge-m3
api_key_env = "LOCAL_LLM_KEY"                  # valor dummy; llama-swap no exige clave
embed_model = "bge-m3"
ner_model = "llama3.2:3b"
summary_model = "llama3.2:3b"
```

Si chat y embeddings comparten servidor, omite `embed_base_url` o déjala vacía.

## Contrato HTTP

- `POST {base_url}/embeddings` con `{"model": …, "input": "texto" | ["t1", "t2"]}`;
  se lee `data[i].embedding`.
- `POST {base_url}/chat/completions` con `messages`, `stream: false` y —cuando se
  pide JSON— `response_format: {"type": "json_object"}`; se lee
  `choices[0].message.content`.
- `GET {base_url}/models` para comprobar salud (2xx).
- Cabecera `Authorization: Bearer <api_key>` en todas las peticiones.
- Los errores incluyen el status HTTP y un recorte del cuerpo.

## Prioridad de configuración

1. Flags CLI (`--ollama-url`, `--embed-model`, `--model`…).
2. Variables de entorno.
3. `config.toml`.
4. Valores por defecto.

`--ollama <url>` fuerza `provider = "ollama"` con esa URL.

## Errores esperados

- **Falta la API key**: error que nombra la variable de `api_key_env`; no hay panic.
- **`base_url` vacía con `provider = "openai"`**: error que menciona `base_url`.
- **Backend caído**: `health_check` falla indicando si el que falla es el endpoint
  de chat o el de embeddings, con el status.

## Rollback

Vuelve a `provider = "ollama"` (y `ollama_url`); el resto de la configuración
sigue siendo válida.