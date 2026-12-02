# HANDOFF — projeto veloz (ler antes de continuar)

> documento feito pra outra IA (ou pra a próxima sessão) retomar o projeto sem
> precisar descobrir nada do zero. arquitetura detalhada: `ARCHITECTURE.md`.
> uso básico: `README.md`. teste ponta a ponta: `smoke.ps1`.

## 1. o que é

**veloz**: plataforma de download de mídias (vídeo/áudio/imagem) com backend
100% Rust, detecção inteligente de link por plataforma, escolha de qualidade,
progresso real de download, histórico e tema claro/escuro.

**status: funcional e testado de verdade** (não é mock):

- smoke OK em 2026-12-02: detect → extract (14 formatos, até 4K) → job com
  progresso → mp3 de 3.409.580 bytes conferido byte a byte → erro 400 controlado
  em link inválido.
- a interface já foi usada de verdade (logs mostram jobs `video:best` e
  `audio:best` criados pela UI).

## 2. onde está / como rodar

caminho atual: **`E:\arquivos\A1rquivos APPS\veloz`**

```powershell
cd "E:\arquivos\A1rquivos APPS\veloz"
cargo run --release
# abre http://localhost:8181  (NÃO 8080 — ver armadilha 7.1)

# teste automatizado ponta a ponta (servidor precisa estar no ar):
powershell -ExecutionPolicy Bypass -File smoke.ps1
```

pré-requisitos na máquina: rust (cargo 1.100), yt-dlp, ffmpeg. todos presentes.

## 3. stack

| parte | escolha |
|---|---|
| api | rust + axum 0.8 + tokio (async, concorrente) |
| extração/download | `yt-dlp` em subprocesso isolado (1 processo por tarefa) |
| mescla/transcode | ffmpeg (invocado pelo yt-dlp) |
| cache | moka (TTL 5 min, 500 entradas) |
| fila | tokio task + `Semaphore(3 downloads / 8 extrações)` |
| rate limit | token bucket por IP em memória |
| frontend | html/css/js puro em `static/` — sem build step |
| histórico | localStorage do cliente (sem contas na v1) |

por que yt-dlp e não scraper próprio: manutenção impossível (assinação de URL
muda toda semana), e processo isolado = extractor quebrado afeta só a tarefa
dela. por que não Go na v1: gargalo é rede/subprocesso, não linguagem — Go está
reservado pra fase 5 (ver ARCHITECTURE.md).

## 4. mapa de arquivos

```
veloz/
├── ARCHITECTURE.md      # arquitetura completa, decisões, fases 1-5, limites
├── README.md            # quickstart
├── HANDOFF.md           # este documento
├── smoke.ps1            # teste ponta a ponta (detect/extract/download/erros)
├── Cargo.toml
├── src/
│   ├── main.rs          # bootstrap: rotas, middleware, cleanup periódico, bind
│   ├── config.rs        # TUNABLES — mexer só aqui (porta, limites, TTLs)
│   ├── error.rs         # AppError -> JSON {error:{code,message}} + status http
│   ├── state.rs         # SharedState (cache, jobs, limiter, info do motor)
│   ├── api/
│   │   ├── mod.rs       # middleware de rate limit por IP
│   │   └── handlers.rs  # rotas: health/detect/extract/download/jobs/file
│   └── core/
│       ├── detect.rs    # detecção OFFLINE de plataforma (host + path)
│       ├── extractor.rs # yt-dlp -J + timeout 45s + erros amigáveis traduzidos
│       ├── formats.rs   # JSON do yt-dlp -> opções (video:720, audio:mp3:320...)
│       ├── downloader.rs# monta comando de download por format_id + mime + headers
│       ├── jobs.rs      # fila, progresso, cancelamento (abort mata o yt-dlp), zip
│       ├── cache.rs     # cache TTL de extrações
│       ├── ratelimit.rs # token bucket por IP
│       ├── model.rs     # DTOs serializados (DetectedLink, MediaInfo, FormatOption)
│       └── platforms/   # mod.rs (registro/lookup) + youtube, tiktok, instagram,
│                        # facebook, twitter, pinterest, generic
└── static/              # index.html, styles.css, app.js (tema, animações, states)
```

## 5. contrato da API (não quebrar sem mudar o front)

| método | rota | entrada → saída |
|---|---|---|
| GET | `/api/health` | versão do motor, jobs ativos |
| GET | `/api/detect?url=` | `DetectedLink {platform{id,name,color}, content_type, supported}` |
| POST | `/api/extract` | `{url}` → `MediaInfo {title,duration,thumbnail,formats[]}` (cache 5min) |
| POST | `/api/download` | `{url, format_id}` → `202 {id,title}` |
| GET | `/api/jobs/{id}` | `JobView {status, progress{downloaded,total,speed_bps,eta_s,percent,phase}, files[]}` |
| POST | `/api/jobs/{id}/cancel` | mata o processo (kill_on_drop) |
| GET | `/api/jobs/{id}/file/{idx}` | stream com Content-Disposition |

`status` do job: `queued → running → done | failed | canceled`.

**format ids são contrato backend↔frontend**: `video:best`, `video:{altura}`,
`video:all`, `audio:mp3:{320|192|128}`, `audio:m4a`, `audio:best`,
`image:original`, `image:all`. se mudar um lado, muda o outro.

erros: `{ "error": { "code", "message" } }` — códigos: `INVALID_URL`,
`BAD_SCHEME`, `ENGINE_MISSING`, `EXTRACT_FAILED`, `TIMEOUT`, `RATE_LIMITED`,
`BAD_FORMAT`, `JOB_NOT_FOUND`, `INTERNAL`. mensagens em PT-BR, amigáveis
(privado/geo/login/429 são traduzidos do stderr do yt-dlp em
`extractor.rs::friendly_engine_error`).

## 6. como adicionar uma plataforma

criar `src/core/platforms/<site>.rs` com um `pub static X: Platform`:

```rust
Platform {
    id, name, color,               // identidade visual (icone em static/index.html)
    hosts: &["exemplo.com"],       // dominios aceitos (sem www.)
    path_hint: |url| ...,          // deteccao offline: /reels/, /photo/ ...
    allow_playlist: |url| ...,     // true pra carrossel/album
    args: &[],                     // args extras do yt-dlp se precisar
}
```

registrar em `ALL` no `platforms/mod.rs`. extrair continua sendo yt-dlp —
não precisa de código novo de extração na maioria dos casos. não esquecer o
ícone SVG em `static/index.html` e a entrada em `ICONS` no `app.js`.

## 7. ARMADILHAS DO AMBIENTE (já bati a cabeça, não repita)

1. **porta 8181, não 8080**: tem OUTRO serviço local escutando em
   `127.0.0.1:8080` (não é nosso, não mexer). `localhost` cai nele e devolve
   404 nas nossas rotas. porta configurável via `VELOZ_ADDR`.
2. **yt-dlp é do pip em `C:\Python314\Scripts`** (o `python` do PATH é o
   C:\Python315 — não confundir). `yt-dlp -U` NÃO funciona em instalação pip.
   atualizar com:
   `C:\Python314\python.exe -m pip install -U yt-dlp`
   versão mínima testada: **2026.11.23** — com 2026.06.09 o YouTube devolvia
   `HTTP 403 Forbidden` no download (extração passava, download falhava).
3. **PowerShell 5.1 + `localhost` tenta IPv6 (`::1`) primeiro** e o servidor
   binda só IPv4 → timeout misterioso. em scripts usar `127.0.0.1`.
4. **ffmpeg 7.1.1** presente (gyan.dev) — precisa estar no PATH pra mesclar
   vídeo+áudio e gerar mp3; se sumir, o boot loga warning e /api/health mostra.
5. **exe rodando trava o `cargo build`** (erro "Acesso negado"): matar o
   servidor antes de rebuildar.
6. nomes de arquivo com `[]` quebram `-OutFile` do PowerShell (o smoke já
   sanitiza).
7. jobs e arquivos expiram em **30 min** (cleanup a cada 10 min) — é intencional.

## 8. estado atual / o que já passou

- fase 1 ✅ núcleo (detecção, extração, formatos, API)
- fase 2 ✅ jobs + progresso real + cancel + stream + zip de álbum + histórico
- fase 3 ✅ cache, rate limit, erros amigáveis, tema, responsivo, estados
- fase 4 ⬜ **próxima**: contas/opções, fila Redis, storage (S3/disco),
  thumbnails pré-geradas, compartilhamento
- fase 5 ⬜ workers Go de transcodificação, fila distribuída, CDN,
  Prometheus/Grafana, matriz de testes automatizados por plataforma

testado: YouTube real (extração + download mp3 + video:best). as demais
plataformas têm detecção implementada mas **não testadas com download real** —
antes de anunciar cobertura, rodar o smoke adaptado pra cada uma (regra do
projeto: não prometer compatibilidade universal sem teste).

## 9. limites conhecidos (dizer pro usuário, não esconder)

- conteúdo privado, com login ou geobloqueado: não suportado (mensagem clara).
- termos de uso e direitos autorais de cada plataforma: responsabilidade de
  quem opera o serviço e de quem baixa.
- carrossel/álbum: empacotado em zip quando tem >1 arquivo.

## 10. comandos úteis

```powershell
# rodar com log detalhado
$env:RUST_LOG="veloz=debug"; cargo run

# ver se ta no ar
Invoke-RestMethod "http://127.0.0.1:8181/api/health"

# limpar downloads de teste
Remove-Item "E:\arquivos\A1rquivos APPS\veloz\downloads\*" -Recurse -Force

# matar o servidor
netstat -ano | findstr ":8181"   # pega o PID e taskkill /PID <pid> /F
```

variáveis: `VELOZ_ADDR` (bind), `VELOZ_DOWNLOADS` (pasta de saída),
`VELOZ_STATIC` (front), `RUST_LOG`.
