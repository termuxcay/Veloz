# ⚡ Veloz

**Cole o link. Baixe na hora.** — Plataforma open-source de download de mídias (vídeo, áudio, imagem e álbuns) com backend 100% em **Rust**, motor `yt-dlp` + `ffmpeg` e interface limpa, rápida e sem anúncios.

🌐 **Página do projeto (GitHub Pages):** https://termuxcay.github.io/Veloz/

---

## 💡 Por que o Veloz existe?

O Veloz nasceu de um incômodo real: **a maioria dos sites de download na internet é inútil**.  
Eles enchem a tela de pop-ups, redirecionamentos suspeitos, botões falsos de "Download", limites artificiais de qualidade, marcas d'água ou simplesmente quebram sem explicar o motivo.

A proposta do **Veloz** é fazer o oposto:
- **Zero anúncios, zero trackers, zero enrolação** — código aberto e auditável.
- **Qualidade real** — escolha resolução (até 4K/60fps), MP3 (320/192/128 kbps), M4A ou áudio original sem transcoding.
- **Progresso de verdade** — bytes baixados, velocidade em tempo real, ETA e etapa de mescla/conversão (`ffmpeg`).
- **Rápido e leve** — backend assíncrono em Rust (`axum` + `tokio`), cache em memória (`moka`), rate limit por IP e frontend em HTML/CSS/JS puro sem build step.

---

## ✨ Funcionalidades

- **Detecção instantânea (offline):** reconhece plataforma e tipo de conteúdo (`vídeo`, `shorts`, `reels`, `imagem`, `álbum`, `áudio`) antes mesmo de tocar na rede.
- **Plataformas com suporte dedicado:** YouTube, TikTok, Instagram, X (Twitter), Facebook, Pinterest — além de **+1.800 sites** compatíveis via `yt-dlp`.
- **Álbuns e carrosséis:** empacota automaticamente múltiplos arquivos em `.zip`.
- **Subprocessos isolados:** cada extração/download roda em um processo isolado com timeout e cancelamento imediato (`kill_on_drop`).
- **Histórico local:** salvo no `localStorage` do seu navegador, com re-análise em 1 clique e sem necessidade de conta.
- **Tema claro / escuro** e layout responsivo para desktop e celular.

---

## 🏗️ Arquitetura e Stack

| Camada | Tecnologia | Papel |
|---|---|---|
| **API / Servidor** | Rust + `axum 0.8` + `tokio` | I/O assíncrono, rotas REST, streaming de arquivos |
| **Motor de extração** | `yt-dlp` (subprocesso) | Extração de metadados (`-J`) e download isolado por job |
| **Mescla / Áudio** | `ffmpeg` | Mescla vídeo+áudio em MP4 e conversão para MP3 |
| **Cache** | `moka` (TTL 5 min) | Evita re-extrair a mesma URL repetidamente |
| **Rate Limit** | Token bucket por IP e classe | Protege contra abuso sem bloquear uso normal |
| **Frontend** | HTML + CSS + JS puro (`static/`) | Zero build step, servido direto pelo binário |

Detalhes completos da arquitetura em [`ARCHITECTURE.md`](ARCHITECTURE.md).

---

## 🚀 Como rodar localmente

### Pré-requisitos
- **Rust** (`cargo`) — [rustup.rs](https://rustup.rs)
- **`yt-dlp`** no `PATH` — `winget install yt-dlp` (Windows) ou `pip install -U yt-dlp`
- **`ffmpeg`** no `PATH` — necessário para mesclar vídeo+áudio e gerar MP3

### Executando

```bash
git clone https://github.com/termuxcay/Veloz.git
cd veloz
cargo run --release
```

Acesse **`http://127.0.0.1:8181`** no navegador.

### Rodando com Docker

```bash
docker build -t veloz .
docker run -p 8181:8181 veloz
```

### Variáveis de ambiente

| Variável | Padrão | Descrição |
|---|---|---|
| `VELOZ_ADDR` | `0.0.0.0:8181` | Endereço e porta do servidor |
| `VELOZ_DOWNLOADS` | `./downloads` | Pasta temporária dos arquivos |
| `VELOZ_STATIC` | `./static` | Pasta dos arquivos do frontend |
| `RUST_LOG` | `veloz=info` | Nível de log (`tracing`) |

---

## 📡 API REST

| Método | Rota | Descrição |
|---|---|---|
| `GET` | `/api/health` | Status do servidor, versão do `yt-dlp` e `ffmpeg`, jobs ativos |
| `GET` | `/api/detect?url=` | Detecção offline instantânea de plataforma e tipo |
| `POST` | `/api/extract` | Extrai metadados e formatos (`{ "url": "..." }`) |
| `POST` | `/api/download` | Inicia job de download (`{ "url": "...", "format_id": "..." }`) |
| `GET` | `/api/jobs/{id}` | Consulta progresso (bytes, %, velocidade, ETA, etapa) |
| `POST` | `/api/jobs/{id}/cancel` | Cancela o job e encerra o subprocesso |
| `GET` | `/api/jobs/{id}/file/{idx}` | Faz o stream do arquivo pronto |

---

## 🧪 Testes

```bash
cargo test --all-targets
cargo clippy --all-targets -- -D warnings
```

Teste ponta-a-ponta com servidor ativo (Windows PowerShell):

```powershell
powershell -ExecutionPolicy Bypass -File smoke.ps1
```

---

## ⚠️ Limitações honestas

- Conteúdo privado, que exige login/cookies ou bloqueado por região **não** é suportado (o Veloz retorna uma mensagem clara explicando o motivo).
- O usuário e o operador da instância são responsáveis por respeitar os termos de uso e os direitos autorais de cada plataforma.

---

## 📄 Licença

Distribuído sob a licença **MIT**. Veja [`LICENSE`](LICENSE) para mais detalhes.
