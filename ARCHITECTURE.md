# Veloz — Arquitetura

Plataforma de download de mídias. Backend 100% Rust, motor de extração = yt-dlp
(subprocesso isolado por tarefa), frontend sem build step.

## 1. Decisões de stack

| Parte | Escolha | Motivo |
|---|---|---|
| API / servidor | Rust + axum 0.8 + tokio | performance de I/O concorrente, memória previsível, binário único |
| Extração de links | `yt-dlp -J` (subprocesso) | engenharia battle-tested, 1800+ sites, atualiza quando o site muda |
| Download | `yt-dlp` (subprocesso) | mescla de streams (video+audio), playlists, pós-processos |
| Transcodificação / mescla | ffmpeg (invocado pelo yt-dlp) | padrão de mercado, já presente na máquina |
| Cache de metadados | moka (in-memory, TTL 5 min) | evita re-extrair a mesma URL, sem dependência externa |
| Fila de downloads | tokio task + `Semaphore(3)` | concorrência limitada, sem Redis na v1 |
| Progresso | `--progress-template` parseado linha a linha | progresso real (bytes, velocidade, ETA), sem gambiarra |
| Rate limit | token-bucket em memória por IP | abuso controlado sem dependência externa |
| Frontend | HTML/CSS/JS puro | zero build, carregamento instantâneo, fácil de servir do próprio binário |
| Histórico | localStorage no cliente | sem contas na v1, privacidade, zero custo de banco |

### Por que yt-dlp e não scraper próprio

Escrever scraper por conta própria para YouTube/TikTok/Instagram significa reimplementar
assinação de URL, dash, expiração de token, anti-bot — e refazer isso toda vez que a
plataforma muda (ou seja, toda semana). yt-dlp resolve isso, é atualizado continuamente
e roda como processo isolado: se um extractor quebra, só aquela tarefa falha com erro
controlado, o resto da plataforma continua de pé.

### Por que Go não entra agora

O gargalo real é rede + subprocesso do yt-dlp, não a linguagem da API. tokio já serve
milhares de conexões. Go entra na **fase 5** quando houver vantagem real: worker de
transcodificação em lote, fila distribuída, serviço auxiliar separado.

## 2. Estrutura de pastas

```
veloz/
├── Cargo.toml
├── ARCHITECTURE.md
├── README.md
├── src/
│   ├── main.rs              # bootstrap, rotas, servidor, cleanup periódico
│   ├── config.rs            # tunables (um lugar só pra mexer)
│   ├── error.rs             # AppError -> JSON {error:{code,message}}
│   ├── state.rs             # SharedState (cache, jobs, limiter, motor)
│   ├── api/
│   │   ├── mod.rs
│   │   └── handlers.rs      # /api/detect /extract /download /jobs
│   └── core/
│       ├── mod.rs
│       ├── model.rs         # DTOs serializáveis (DetectedLink, MediaInfo, FormatOption)
│       ├── detect.rs        # detecção offline de plataforma/conteúdo
│       ├── extractor.rs     # wrapper do yt-dlp -J (+ erros amigáveis)
│       ├── formats.rs       # mapeia JSON do yt-dlp -> opções de qualidade
│       ├── downloader.rs    # monta o comando de download por format_id
│       ├── jobs.rs          # fila, progresso, cancelamento, arquivos, zip de álbuns
│       ├── cache.rs         # cache TTL de extrações
│       ├── ratelimit.rs     # token bucket por IP
│       └── platforms/
│           ├── mod.rs       # registro + lookup por host
│           ├── youtube.rs
│           ├── tiktok.rs
│           ├── instagram.rs
│           ├── facebook.rs
│           ├── twitter.rs
│           └── pinterest.rs
└── static/
    ├── index.html
    ├── styles.css
    └── app.js
```

## 3. Pipeline de dados

```
colar link
   │
   ▼
GET /api/detect?url=...          (offline: host + path, instantâneo)
   │  -> {platform:{id,name,color}, content_type, supported}
   ▼
POST /api/extract {url}          (yt-dlp -J, cache 5min, timeout 45s, semáforo 8)
   │  -> MediaInfo {title, duration, thumbnail, formats[]}
   ▼
POST /api/download {url, format_id}
   │  -> valida format_id contra MediaInfo, cria job, semaphore(3)
   ▼
GET /api/jobs/:id                (poll: status + bytes + velocidade + ETA + etapa)
   │  -> done
   ▼
GET /api/jobs/:id/file/:idx      (stream do arquivo com Content-Disposition)
```

Format IDs sintéticos (contrato backend <-> frontend):

- `video:best`, `video:{height}` — mescla vídeo+áudio em MP4
- `video:all` — playlist/álbum de vídeos completo
- `audio:mp3:{320|192|128}` — transcode pra MP3 (ffmpeg)
- `audio:m4a` — container M4A, sem reencode quando possível
- `audio:best` — áudio original, zero perda
- `image:original` — imagem na resolução original
- `image:all` — álbum completo (empacotado em zip)

## 4. Módulos de plataforma

Cada plataforma é uma `struct Platform` estática:

```rust
Platform {
    id, name, color,        // identidade visual
    hosts: &[...],          // domínios aceitos
    path_hint: fn(&Url) -> Option<ContentType>,  // /shorts/, /reels/, /pin/ ...
    allow_playlist: fn(&Url) -> bool,
    args: &[...],           // args extras do yt-dlp se precisar
}
```

Para adicionar uma plataforma: criar `src/core/platforms/<site>.rs`, adicionar em
`ALL` no `mod.rs`. Detecção e extração são independentes — a extração continua
sendo yt-dlp (genérico), então um site que muda de estrutura gera erro controlado
só naquela tarefa (`EXTRACT_FAILED` com mensagem amigável), sem derrubar as demais.

Detecção tem duas camadas:
1. **pré-rede** (host + path): mostra ícone/nome/tipo instantaneamente.
2. **extração** (JSON do yt-dlp): refina o tipo real (ex.: `/p/` do Instagram
   pode ser 1 imagem ou carrossel → vira `image` ou `album` de verdade).

## 5. API

| Método | Rota | Descrição |
|---|---|---|
| GET | `/api/health` | status, versões do motor, jobs ativos |
| GET | `/api/detect?url=` | detecção offline de link |
| POST | `/api/extract` | extração completa (cacheada) |
| POST | `/api/download` | cria job de download |
| GET | `/api/jobs/{id}` | progresso/status do job |
| POST | `/api/jobs/{id}/cancel` | mata o processo |
| GET | `/api/jobs/{id}/file/{idx}` | stream do arquivo pronto |

Erros: `{ "error": { "code": "INVALID_URL", "message": "..." } }`
Códigos: `INVALID_URL`, `BAD_SCHEME`, `ENGINE_MISSING`, `EXTRACT_FAILED`,
`TIMEOUT`, `RATE_LIMITED`, `BAD_FORMAT`, `JOB_NOT_FOUND`, `INTERNAL`.

## 6. Abuso e proteção

- Rate limit por IP (token bucket): extract/download 8/min, detect 60/min, resto 120/min.
- Extrações concorrentes limitadas a 8, downloads a 3.
- Timeout de 45s por extração, processo morto com `kill_on_drop`.
- Jobs e arquivos expiram em 30 min (cleanup a cada 10 min).
- Arquivos servidos só pelo índice do job (sem path traversal).

## 7. Monitoramento

- `tracing` com `RUST_LOG` (erros com code + mensagem em todo handler).
- `/api/health` com versão do yt-dlp, presença do ffmpeg, jobs ativos.
- Roadmap fase 5: métricas Prometheus + alerta de taxa de `EXTRACT_FAILED`
  por plataforma (detecta mudança de estrutura antes do usuário).

## 8. Fases de desenvolvimento

- **Fase 1 ✅** núcleo: detecção, extração, mapeamento de formatos, API.
- **Fase 2 ✅** jobs com progresso real, cancelamento, stream de arquivos, zip de álbuns, histórico no cliente.
- **Fase 3 ✅** cache, rate limit, erros amigáveis, tema claro/escuro, responsivo, estados de loading/erro/sucesso.
- **Fase 4 ⬜** contas/opções: fila Redis, storage (S3/disco separado), thumbnails pré-geradas, compartilhamento de links, métricas por usuário.
- **Fase 5 ⬜** workers Go de transcodificação em lote, fila distribuída, CDN de borda, Prometheus/Grafana, matriz de testes automatizados por plataforma.

## 9. Limitações honestas

- Conteúdo privado, com login ou bloqueado por geolocalização **não** é suportado.
- Cada plataforma tem seus termos de uso: a operação do serviço é responsabilidade
  do operador, e o conteúdo baixado é responsabilidade de quem baixa (direitos autorais).
- Não prometemos compatibilidade universal sem testes reais: a matriz de plataformas
  testadas deve ser publicada antes de qualquer anúncio de cobertura.
