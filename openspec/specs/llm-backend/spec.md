# llm-backend Specification

## Purpose
Permite que GraphRAG use cualquier servidor OpenAI-compatible (`/v1/embeddings`, `/v1/chat/completions`) para embeddings y generación, manteniendo Ollama como opción y sin cambiar el comportamiento por defecto.

## Requirements

### Requirement: Selección de proveedor
El sistema SHALL seleccionar el cliente de embeddings y generación a partir de `provider` en `config.toml`, con `ollama` como valor por defecto y `openai` para backends OpenAI-compatible.

#### Scenario: Configuración por defecto
- **WHEN** el TOML no define `provider`
- **THEN** la configuración resuelve `provider` a `ollama` y todo el comportamiento previo se mantiene.

#### Scenario: Configuración OpenAI-compatible
- **WHEN** el TOML define `provider = "openai"` con `base_url` y `api_key_env`
- **THEN** los tres valores se leen y `make_client` construye el cliente OpenAI-compatible.

### Requirement: Embeddings individuales
El sistema SHALL obtener embeddings con `POST {base_url}/embeddings`, enviando `{"model": <embed_model>, "input": <texto>}` y la cabecera `Authorization: Bearer <api_key>`.

#### Scenario: Embedding correcto
- **WHEN** se solicita el embedding de un texto contra un servidor OpenAI-compatible con `bge-m3`
- **THEN** la respuesta contiene un vector de 1024 dimensiones.

#### Scenario: Base URL con barra final
- **WHEN** `base_url` termina en `/`
- **THEN** la petición se envía a `{base_url}embeddings` sin doble barra.

### Requirement: Embeddings por lote
El sistema SHALL resolver `batch_embed` con una sola petición `POST {base_url}/embeddings` cuyo `input` sea el array de textos.

#### Scenario: Lote de dos textos
- **WHEN** se piden embeddings de dos textos
- **THEN** se envía una única petición con un array de dos elementos y se devuelven dos vectores.

### Requirement: Generación de texto
El sistema SHALL generar texto con `POST {base_url}/chat/completions`, enviando `messages` con el prompt de usuario y `stream: false`, y SHALL añadir `response_format: {"type": "json_object"}` cuando se solicite formato JSON.

#### Scenario: Generación simple
- **WHEN** se solicita una generación sin formato
- **THEN** la petición lleva `messages[0].content` igual al prompt y se devuelve `choices[0].message.content`.

#### Scenario: Generación en JSON
- **WHEN** se solicita la generación con `format = Some("json")`
- **THEN** el cuerpo incluye `response_format` con `type` igual a `json_object`.

### Requirement: Salud y errores de configuración
El sistema SHALL comprobar la disponibilidad del backend con `GET {base_url}/models` y SHALL fallar con un error explícito, sin panic, cuando la respuesta no sea 2xx, falte la variable de entorno de la API key o `base_url` esté vacía con `provider = "openai"`.

#### Scenario: Backend sano
- **WHEN** `GET {base_url}/models` responde 200
- **THEN** `health_check` devuelve éxito.

#### Scenario: Backend caído
- **WHEN** el servidor responde 500
- **THEN** el error incluye el status HTTP.

#### Scenario: Falta la API key
- **WHEN** `provider = "openai"` y la variable indicada en `api_key_env` no existe
- **THEN** el error menciona el nombre de esa variable.

#### Scenario: Falta base_url
- **WHEN** `provider = "openai"` y `base_url` está vacía
- **THEN** el error menciona `base_url`.

### Requirement: Endpoints separables para embeddings y chat
El sistema SHALL aceptar `embed_base_url` en `config.toml` (por defecto vacía) para usar un servidor de embeddings distinto del de chat; cuando está vacía, embeddings y generación usan `base_url`. `OpenAiClient` SHALL enrutar `embed`/`batch_embed` contra el endpoint de embeddings y `generate` contra el de chat.

#### Scenario: Embeddings y chat en endpoints distintos
- **WHEN** `embed_base_url` no está vacía y difiere de `base_url`
- **THEN** `embed`/`batch_embed` envían sus peticiones al endpoint de `embed_base_url` y `generate` al de `base_url`.

#### Scenario: Un único endpoint
- **WHEN** `embed_base_url` está vacía
- **THEN** tanto los embeddings como la generación usan `base_url`.
